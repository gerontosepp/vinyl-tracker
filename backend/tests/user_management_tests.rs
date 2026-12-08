use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use backend_rs::{
    auth::jwt::generate_token, config::Config, db::init_pool, db::migrations::run_migrations,
    routes::create_app, state::AppState,
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

async fn setup() -> (axum::Router, AppState) {
    dotenvy::dotenv().ok();
    let config = Config::from_env();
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

/// Inserts a user with a placeholder password (only for tests that authenticate via JWT).
async fn insert_user(pool: &sqlx::PgPool, username: &str, is_admin: bool) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO app_user (username, password, is_admin, is_active)
         VALUES ($1, $2, $3, TRUE) RETURNING id",
    )
    .bind(username)
    .bind("placeholder-not-a-bcrypt-hash")
    .bind(is_admin)
    .fetch_one(pool)
    .await
    .expect("insert user")
}

fn token(state: &AppState, username: &str) -> String {
    generate_token(
        username,
        &state.config.jwt_secret,
        state.config.jwt_expiration_secs,
    )
    .expect("generate token")
}

fn json_req(method: Method, uri: &str, body: &Value) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

fn authed_get(uri: &str, token: &str) -> Request<Body> {
    Request::builder()
        .method(Method::GET)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap()
}

fn authed_json(method: Method, uri: &str, token: &str, body: &Value) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

async fn json_body(res: axum::response::Response) -> Value {
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

#[tokio::test]
async fn test_setup_status_is_public() {
    let (app, _state) = setup().await;
    let res = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/users/setup-status")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = json_body(res).await;
    assert!(body.get("needsSetup").is_some());
}

#[tokio::test]
async fn test_register_is_closed_after_first_user() {
    let (_app, state) = setup().await;
    // Ensure at least one user exists so the first-run window is over.
    insert_user(&state.pool, &uniq("gate_admin"), true).await;

    let mut config = (*state.config).clone();
    config.allow_public_registration = false;
    let gate_state = AppState::new(state.pool.clone(), config);
    let gate_app = create_app(gate_state);

    let res = gate_app
        .oneshot(json_req(
            Method::POST,
            "/api/users/register",
            &json!({"username": uniq("latecomer"), "password": "Password123!"}),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn test_non_admin_cannot_list_users() {
    let (app, state) = setup().await;
    let username = uniq("plain");
    insert_user(&state.pool, &username, false).await;
    let token = token(&state, &username);

    let res = app.oneshot(authed_get("/api/users", &token)).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn test_admin_lists_and_creates_users_without_leaking_passwords() {
    let (app, state) = setup().await;
    let admin = uniq("admin");
    insert_user(&state.pool, &admin, true).await;
    let token = token(&state, &admin);

    // List
    let res = app
        .clone()
        .oneshot(authed_get("/api/users", &token))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let list = json_body(res).await;
    for user in list.as_array().expect("list must be an array") {
        assert!(user.get("password").is_none(), "must not leak passwords");
        assert!(user.get("isAdmin").is_some());
        assert!(user.get("isActive").is_some());
    }

    // Create
    let new_username = uniq("created");
    let res = app
        .clone()
        .oneshot(authed_json(
            Method::POST,
            "/api/users",
            &token,
            &json!({"username": new_username, "password": "Password123!", "isAdmin": false}),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let created = json_body(res).await;
    assert_eq!(created["username"], new_username);
    assert_eq!(created["isAdmin"], false);
    let id = created["id"].as_i64().expect("id");

    // Promote to admin
    let res = app
        .clone()
        .oneshot(authed_json(
            Method::PATCH,
            &format!("/api/users/{id}"),
            &token,
            &json!({"isAdmin": true}),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(json_body(res).await["isAdmin"], true);
}

#[tokio::test]
async fn test_blocked_user_cannot_login_and_session_is_invalidated() {
    let (app, state) = setup().await;
    let admin = uniq("admin");
    insert_user(&state.pool, &admin, true).await;
    let admin_token = token(&state, &admin);

    let username = uniq("blocktarget");
    let res = app
        .clone()
        .oneshot(authed_json(
            Method::POST,
            "/api/users",
            &admin_token,
            &json!({"username": username, "password": "Password123!", "isAdmin": false}),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let id = json_body(res).await["id"].as_i64().expect("id");

    // A previously valid session token for the user.
    let user_token = token(&state, &username);

    let res = app
        .clone()
        .oneshot(authed_json(
            Method::POST,
            &format!("/api/users/{id}/block"),
            &admin_token,
            &json!({}),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NO_CONTENT);

    // The old token is now rejected.
    let res = app
        .clone()
        .oneshot(authed_get("/api/users/me", &user_token))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    // Login is refused with the blocked message.
    let res = app
        .oneshot(json_req(
            Method::POST,
            "/api/users/login",
            &json!({"username": username, "password": "Password123!"}),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn test_self_protection_and_delete_confirmation() {
    let (app, state) = setup().await;
    let admin = uniq("admin");
    let admin_id = insert_user(&state.pool, &admin, true).await;
    let admin_token = token(&state, &admin);

    // Cannot block self.
    let res = app
        .clone()
        .oneshot(authed_json(
            Method::POST,
            &format!("/api/users/{admin_id}/block"),
            &admin_token,
            &json!({}),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CONFLICT);

    // Cannot rename self (would invalidate the own token).
    let res = app
        .clone()
        .oneshot(authed_json(
            Method::PATCH,
            &format!("/api/users/{admin_id}"),
            &admin_token,
            &json!({"username": uniq("renamed_admin")}),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CONFLICT);

    // Cannot delete self.
    let res = app
        .clone()
        .oneshot(authed_json(
            Method::DELETE,
            &format!("/api/users/{admin_id}"),
            &admin_token,
            &json!({"confirmUsername": admin}),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CONFLICT);

    // Create a target and require exact confirmation.
    let target = uniq("victim");
    let res = app
        .clone()
        .oneshot(authed_json(
            Method::POST,
            "/api/users",
            &admin_token,
            &json!({"username": target, "password": "Password123!", "isAdmin": false}),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let target_id = json_body(res).await["id"].as_i64().expect("id");

    let res = app
        .clone()
        .oneshot(authed_json(
            Method::DELETE,
            &format!("/api/users/{target_id}"),
            &admin_token,
            &json!({"confirmUsername": "wrong-name"}),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    let res = app
        .clone()
        .oneshot(authed_json(
            Method::DELETE,
            &format!("/api/users/{target_id}"),
            &admin_token,
            &json!({"confirmUsername": target}),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NO_CONTENT);

    // The deleted user can no longer log in.
    let res = app
        .oneshot(json_req(
            Method::POST,
            "/api/users/login",
            &json!({"username": target, "password": "Password123!"}),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}
