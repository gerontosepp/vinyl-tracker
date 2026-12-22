use axum::{
    body::Body,
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use backend_rs::{
    auth::jwt::generate_token, config::Config, db::init_pool, db::migrations::run_migrations,
    routes::create_app, state::AppState,
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::types::Uuid;
use tower::ServiceExt;
use webauthn_authenticator_rs::{AuthenticatorBackendHashedClientData, softpasskey::SoftPasskey};
use webauthn_rs_proto::{
    AllowCredentials, PublicKeyCredentialCreationOptions, PublicKeyCredentialRequestOptions,
    ResidentKeyRequirement,
};

async fn setup() -> (axum::Router, AppState) {
    dotenvy::dotenv().ok();
    let mut config = Config::from_env();
    // Ceremony flows issue several auth requests per test; keep the per-IP limiter out of the way.
    config.auth_rate_limit_for_period = 1_000;
    let pool = init_pool(&config)
        .await
        .expect("PostgreSQL must be accessible for integration tests");
    run_migrations(&pool)
        .await
        .expect("Database migrations must succeed for integration tests");
    let state = AppState::new(pool, config);
    let app = create_app(state.clone());
    (app, state)
}

fn uniq(prefix: &str) -> String {
    format!(
        "{prefix}_{}_{}",
        std::process::id(),
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
    )
}

fn base64url(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

fn sha256(bytes: &[u8]) -> Vec<u8> {
    Sha256::digest(bytes).to_vec()
}

fn response_origin(state: &AppState) -> String {
    state.config.webauthn_rp_origins[0].clone()
}

fn json_request(method: Method, uri: &str, body: &Value) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

fn authed_json_request(method: Method, uri: &str, token: &str, body: &Value) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

async fn send(app: &axum::Router, request: Request<Body>) -> (StatusCode, HeaderMap, Value) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, headers, body)
}

struct TestUser {
    id: i64,
    username: String,
    token: String,
}

async fn register_user(app: &axum::Router, username: &str, password: &str) -> TestUser {
    let (status, _, body) = send(
        app,
        json_request(
            Method::POST,
            "/api/users/register",
            &json!({ "username": username, "password": password }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "register failed: {body}");
    TestUser {
        id: body["id"].as_i64().expect("user id"),
        username: username.to_string(),
        token: body["token"].as_str().expect("token").to_string(),
    }
}

/// Inserts an admin directly (the shared test DB already has users, so `/register` would not
/// make the new account an admin).
async fn insert_admin(state: &AppState, username: &str) -> TestUser {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO app_user (username, password, is_admin, is_active)
         VALUES ($1, 'placeholder-not-a-bcrypt-hash', TRUE, TRUE) RETURNING id",
    )
    .bind(username)
    .fetch_one(&state.pool)
    .await
    .expect("insert admin");
    let token = generate_token(
        username,
        &state.config.jwt_secret,
        state.config.jwt_expiration_secs,
    )
    .expect("generate token");
    TestUser {
        id,
        username: username.to_string(),
        token,
    }
}

struct RegisteredPasskey {
    id: i64,
    credential_id: Vec<u8>,
    user_handle: Uuid,
}

async fn register_passkey(
    app: &axum::Router,
    state: &AppState,
    user: &TestUser,
    soft: &mut SoftPasskey,
    password: &str,
    name: Option<&str>,
) -> RegisteredPasskey {
    let (status, _, body) = send(
        app,
        authed_json_request(
            Method::POST,
            "/api/users/passkeys/register/start",
            &user.token,
            &json!({ "password": password }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "register/start failed: {body}");
    let challenge_id = body["challengeId"]
        .as_str()
        .expect("challengeId")
        .to_string();

    let options: PublicKeyCredentialCreationOptions =
        serde_json::from_value(body["options"].clone()).expect("creation options JSON");

    // Decision from #429: discoverable (resident) credentials for usernameless login.
    let selection = options
        .authenticator_selection
        .as_ref()
        .expect("authenticatorSelection in creation options");
    assert_eq!(
        selection.resident_key,
        Some(ResidentKeyRequirement::Required),
        "registration must request a resident (discoverable) passkey"
    );
    assert!(selection.require_resident_key);

    let origin = response_origin(state);
    let client_data = format!(
        r#"{{"type":"webauthn.create","challenge":"{}","origin":"{origin}","crossOrigin":false}}"#,
        base64url(&options.challenge)
    );

    // The soft authenticator does not support resident keys or user verification; relax those
    // hints on the client copy only – the server still verified the signed attestation.
    let mut client_options = options.clone();
    if let Some(selection) = client_options.authenticator_selection.as_mut() {
        selection.resident_key = Some(ResidentKeyRequirement::Discouraged);
        selection.require_resident_key = false;
    }
    let mut credential = soft
        .perform_register(sha256(client_data.as_bytes()), client_options, 60_000)
        .expect("softpasskey registration");
    credential.response.client_data_json = client_data.into_bytes();

    let mut finish = json!({
        "challengeId": challenge_id,
        "credential": serde_json::to_value(&credential).unwrap(),
    });
    if let Some(name) = name {
        finish["name"] = json!(name);
    }

    let (status, _, body) = send(
        app,
        authed_json_request(
            Method::POST,
            "/api/users/passkeys/register/finish",
            &user.token,
            &finish,
        ),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "register/finish failed: {body}"
    );

    RegisteredPasskey {
        id: body["id"].as_i64().expect("passkey id"),
        credential_id: credential.raw_id.clone(),
        user_handle: Uuid::from_slice(&options.user.id).expect("UUID user handle"),
    }
}

async fn passkey_login_finish_payload(
    app: &axum::Router,
    state: &AppState,
    soft: &mut SoftPasskey,
    passkey: &RegisteredPasskey,
) -> Value {
    let (status, _, body) = send(
        app,
        Request::builder()
            .method(Method::POST)
            .uri("/api/users/passkeys/login/start")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "login/start failed: {body}");
    let challenge_id = body["challengeId"]
        .as_str()
        .expect("challengeId")
        .to_string();

    let mut options: PublicKeyCredentialRequestOptions =
        serde_json::from_value(body["options"].clone()).expect("request options JSON");
    assert!(
        options.allow_credentials.is_empty(),
        "usernameless challenges must not enumerate credentials"
    );

    // A real browser picks the resident credential by rp_id; the soft authenticator needs the
    // credential id instead, so hand it the registered one.
    options.allow_credentials.push(AllowCredentials {
        type_: "public-key".to_string(),
        id: passkey.credential_id.clone(),
        transports: None,
    });
    let origin = response_origin(state);
    let client_data = format!(
        r#"{{"type":"webauthn.get","challenge":"{}","origin":"{origin}","crossOrigin":false}}"#,
        base64url(&options.challenge)
    );
    let mut assertion = soft
        .perform_auth(sha256(client_data.as_bytes()), options, 60_000)
        .expect("softpasskey authentication");
    assertion.response.client_data_json = client_data.into_bytes();
    assertion.response.user_handle = Some(passkey.user_handle.as_bytes().to_vec());

    json!({
        "challengeId": challenge_id,
        "credential": serde_json::to_value(&assertion).unwrap(),
    })
}

/// Builds the login/start + authenticator response and sends login/finish.
async fn finish_passkey_login(
    app: &axum::Router,
    state: &AppState,
    soft: &mut SoftPasskey,
    passkey: &RegisteredPasskey,
) -> (StatusCode, HeaderMap, Value) {
    let payload = passkey_login_finish_payload(app, state, soft, passkey).await;
    send(
        app,
        json_request(Method::POST, "/api/users/passkeys/login/finish", &payload),
    )
    .await
}

#[tokio::test]
async fn test_passkey_registration_login_roundtrip() {
    let (app, state) = setup().await;
    let password = "SecurePassword123!";
    let user = register_user(&app, &uniq("pk_roundtrip"), password).await;
    let mut soft = SoftPasskey::new(true);

    // Wrong password on re-auth is a 400 (not 401) so the existing session stays valid.
    let (status, _, _) = send(
        &app,
        authed_json_request(
            Method::POST,
            "/api/users/passkeys/register/start",
            &user.token,
            &json!({ "password": "wrong-password" }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Start + finish enrollment with a custom name.
    let passkey = register_passkey(&app, &state, &user, &mut soft, password, Some("MacBook")).await;

    let (status, _, list) = send(
        &app,
        Request::builder()
            .method(Method::GET)
            .uri("/api/users/passkeys")
            .header(header::AUTHORIZATION, format!("Bearer {}", user.token))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["name"], "MacBook");
    assert!(list[0]["createdAt"].as_str().unwrap().ends_with('Z'));
    assert!(list[0]["lastUsedAt"].is_null());
    // Only metadata is listed, never key material.
    assert!(list[0].get("passkey").is_none());
    assert!(list[0].get("credentialId").is_none());

    // First usernameless login.
    let (status, headers, logged_in) =
        finish_passkey_login(&app, &state, &mut soft, &passkey).await;
    assert_eq!(status, StatusCode::OK, "passkey login failed: {logged_in}");
    assert!(
        headers
            .get(header::SET_COOKIE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|c| c.contains("vinyl_token=")),
        "passkey login must set the auth cookie"
    );
    assert_eq!(logged_in["username"], user.username.as_str());
    let token = logged_in["token"].as_str().expect("token").to_string();

    // The issued token works on authenticated endpoints.
    let (status, _, me) = send(
        &app,
        Request::builder()
            .method(Method::GET)
            .uri("/api/users/me")
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["username"], user.username.as_str());

    // last_used_at is now populated.
    let (_, _, list) = send(
        &app,
        Request::builder()
            .method(Method::GET)
            .uri("/api/users/passkeys")
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert!(!list[0]["lastUsedAt"].is_null());

    // A second assertion with the advanced counter works (state persisted).
    let (status, _, _) = finish_passkey_login(&app, &state, &mut soft, &passkey).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn test_passkey_challenge_is_single_use_and_user_bound() {
    let (app, state) = setup().await;
    let password = "SecurePassword123!";
    let user_a = register_user(&app, &uniq("pk_chal_a"), password).await;
    let user_b = register_user(&app, &uniq("pk_chal_b"), password).await;
    let mut soft = SoftPasskey::new(true);

    let (status, _, start) = send(
        &app,
        authed_json_request(
            Method::POST,
            "/api/users/passkeys/register/start",
            &user_a.token,
            &json!({ "password": password }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let challenge_id = start["challengeId"].as_str().unwrap().to_string();

    // User B cannot complete user A's challenge.
    let (status, _, _) = send(
        &app,
        authed_json_request(
            Method::POST,
            "/api/users/passkeys/register/finish",
            &user_b.token,
            &json!({
                "challengeId": challenge_id,
                "credential": {
                    "id": "AA", "rawId": "AA", "type": "public-key",
                    "response": { "attestationObject": "AA", "clientDataJSON": "AA" }
                }
            }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // The foreign attempt consumed the challenge; a fresh one can be completed once only.
    let passkey = register_passkey(&app, &state, &user_a, &mut soft, password, None).await;
    assert_eq!(passkey.user_handle, {
        let stored: Uuid =
            sqlx::query_scalar("SELECT webauthn_user_id FROM app_user WHERE id = $1")
                .bind(user_a.id)
                .fetch_one(&state.pool)
                .await
                .unwrap();
        stored
    });

    // Login challenge is single-use: replaying the same signed response fails.
    let login_payload = passkey_login_finish_payload(&app, &state, &mut soft, &passkey).await;
    let (status, _, _) = send(
        &app,
        json_request(
            Method::POST,
            "/api/users/passkeys/login/finish",
            &login_payload,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (replay_status, _, _) = send(
        &app,
        json_request(
            Method::POST,
            "/api/users/passkeys/login/finish",
            &login_payload,
        ),
    )
    .await;
    assert_eq!(replay_status, StatusCode::UNAUTHORIZED);
    // A stale/unknown challenge id is rejected.
    let (status, _, _) = send(
        &app,
        json_request(
            Method::POST,
            "/api/users/passkeys/login/finish",
            &json!({
                "challengeId": "does-not-exist",
                "credential": {
                    "id": "AA", "rawId": "AA", "type": "public-key",
                    "response": {
                        "authenticatorData": "AA",
                        "clientDataJSON": "AA",
                        "signature": "AA"
                    }
                }
            }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_passkey_registration_validation_and_default_name() {
    let (app, state) = setup().await;
    let password = "SecurePassword123!";
    let user = register_user(&app, &uniq("pk_name"), password).await;
    let mut soft = SoftPasskey::new(true);

    // Reusing a challenge with an oversized name must not consume it (validation first).
    let (status, _, start) = send(
        &app,
        authed_json_request(
            Method::POST,
            "/api/users/passkeys/register/start",
            &user.token,
            &json!({ "password": password }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let challenge_id = start["challengeId"].as_str().unwrap().to_string();
    let options: PublicKeyCredentialCreationOptions =
        serde_json::from_value(start["options"].clone()).unwrap();
    let origin = response_origin(&state);
    let client_data = format!(
        r#"{{"type":"webauthn.create","challenge":"{}","origin":"{origin}","crossOrigin":false}}"#,
        base64url(&options.challenge)
    );
    let mut client_options = options.clone();
    if let Some(selection) = client_options.authenticator_selection.as_mut() {
        selection.resident_key = Some(ResidentKeyRequirement::Discouraged);
        selection.require_resident_key = false;
    }
    let mut credential = soft
        .perform_register(sha256(client_data.as_bytes()), client_options, 60_000)
        .unwrap();
    credential.response.client_data_json = client_data.into_bytes();
    let credential_json = serde_json::to_value(&credential).unwrap();

    let long_name = "x".repeat(101);
    let (status, _, _) = send(
        &app,
        authed_json_request(
            Method::POST,
            "/api/users/passkeys/register/finish",
            &user.token,
            &json!({ "challengeId": challenge_id, "name": long_name, "credential": credential_json }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Same challenge, blank name -> stored with the default name.
    let (status, _, stored) = send(
        &app,
        authed_json_request(
            Method::POST,
            "/api/users/passkeys/register/finish",
            &user.token,
            &json!({ "challengeId": challenge_id, "name": "   ", "credential": credential_json }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{stored}");
    assert_eq!(stored["name"], "Passkey");
}

#[tokio::test]
async fn test_passkey_endpoints_require_authentication() {
    let (app, _state) = setup().await;

    let (status, _, _) = send(
        &app,
        json_request(
            Method::POST,
            "/api/users/passkeys/register/start",
            &json!({ "password": "whatever" }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _, _) = send(
        &app,
        json_request(
            Method::POST,
            "/api/users/passkeys/register/finish",
            &json!({ "challengeId": "x", "credential": {} }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _, _) = send(
        &app,
        Request::builder()
            .method(Method::GET)
            .uri("/api/users/passkeys")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_passkey_delete_requires_password_and_invalidates_login() {
    let (app, state) = setup().await;
    let password = "SecurePassword123!";
    let user = register_user(&app, &uniq("pk_delete"), password).await;
    let mut soft = SoftPasskey::new(true);
    let passkey = register_passkey(&app, &state, &user, &mut soft, password, Some("iPhone")).await;

    // Another user must not delete it, even with the right password.
    let other = register_user(&app, &uniq("pk_delete_other"), password).await;
    let (status, _, _) = send(
        &app,
        authed_json_request(
            Method::DELETE,
            &format!("/api/users/passkeys/{}", passkey.id),
            &other.token,
            &json!({ "password": password }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Wrong password -> 400, passkey stays.
    let (status, _, _) = send(
        &app,
        authed_json_request(
            Method::DELETE,
            &format!("/api/users/passkeys/{}", passkey.id),
            &user.token,
            &json!({ "password": "wrong-password" }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Correct password removes it.
    let (status, _, _) = send(
        &app,
        authed_json_request(
            Method::DELETE,
            &format!("/api/users/passkeys/{}", passkey.id),
            &user.token,
            &json!({ "password": password }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (_, _, list) = send(
        &app,
        Request::builder()
            .method(Method::GET)
            .uri("/api/users/passkeys")
            .header(header::AUTHORIZATION, format!("Bearer {}", user.token))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert!(list.as_array().unwrap().is_empty());

    // The removed passkey can no longer sign in.
    let (status, _, _) = finish_passkey_login(&app, &state, &mut soft, &passkey).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_blocked_user_cannot_login_with_passkey() {
    let (app, state) = setup().await;
    let password = "SecurePassword123!";
    let user = register_user(&app, &uniq("pk_blocked"), password).await;
    let mut soft = SoftPasskey::new(true);
    let passkey = register_passkey(&app, &state, &user, &mut soft, password, None).await;

    let admin = insert_admin(&state, &uniq("pk_admin")).await;
    let (status, _, _) = send(
        &app,
        authed_json_request(
            Method::POST,
            &format!("/api/users/{}/block", user.id),
            &admin.token,
            &json!({}),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, headers, body) = finish_passkey_login(&app, &state, &mut soft, &passkey).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert!(headers.get(header::SET_COOKIE).is_none());
    assert!(
        body["detail"]
            .as_str()
            .is_some_and(|d| d.contains("disabled"))
    );
}

#[tokio::test]
async fn test_admin_reset_user_passkeys() {
    let (app, state) = setup().await;
    let password = "SecurePassword123!";
    let user = register_user(&app, &uniq("pk_reset"), password).await;
    let mut soft = SoftPasskey::new(true);
    let passkey = register_passkey(&app, &state, &user, &mut soft, password, None).await;
    let admin = insert_admin(&state, &uniq("pk_admin_reset")).await;

    // Non-admin cannot reset passkeys.
    let (status, _, _) = send(
        &app,
        Request::builder()
            .method(Method::DELETE)
            .uri(format!("/api/users/{}/passkeys", user.id))
            .header(header::AUTHORIZATION, format!("Bearer {}", user.token))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Admins cannot bypass password re-auth for their own passkeys via the admin route.
    let (status, _, _) = send(
        &app,
        Request::builder()
            .method(Method::DELETE)
            .uri(format!("/api/users/{}/passkeys", admin.id))
            .header(header::AUTHORIZATION, format!("Bearer {}", admin.token))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _, body) = send(
        &app,
        Request::builder()
            .method(Method::DELETE)
            .uri(format!("/api/users/{}/passkeys", user.id))
            .header(header::AUTHORIZATION, format!("Bearer {}", admin.token))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["removed"], 1);

    let (_, _, list) = send(
        &app,
        Request::builder()
            .method(Method::GET)
            .uri("/api/users/passkeys")
            .header(header::AUTHORIZATION, format!("Bearer {}", user.token))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert!(list.as_array().unwrap().is_empty());

    let (status, _, _) = finish_passkey_login(&app, &state, &mut soft, &passkey).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
