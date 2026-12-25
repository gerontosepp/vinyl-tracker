use axum::{
    Json, Router,
    body::Body,
    http::{HeaderMap, Method, Request, StatusCode, header},
    routing::get,
};
use backend_rs::{
    auth::jwt::generate_token,
    config::Config,
    db::{init_pool, migrations::run_migrations},
    routes::create_app,
    services::mcp_token_service::McpTokenService,
    state::AppState,
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use std::net::SocketAddr;
use tower::ServiceExt;

async fn setup_with(mut config: Config) -> (Router, AppState) {
    dotenvy::dotenv().ok();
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

async fn setup() -> (Router, AppState) {
    setup_with(Config::from_env()).await
}

fn uniq(prefix: &str) -> String {
    format!(
        "{prefix}_{}_{}",
        std::process::id(),
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
    )
}

struct TestUser {
    id: i64,
    username: String,
    password: String,
    token: String,
}

async fn insert_user(state: &AppState, prefix: &str, is_admin: bool) -> TestUser {
    let username = uniq(prefix);
    let password = "SecurePassword123!".to_string();
    let hash = bcrypt::hash(&password, 4).expect("bcrypt hash");
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO app_user (username, password, is_admin, is_active)
         VALUES ($1, $2, $3, TRUE) RETURNING id",
    )
    .bind(&username)
    .bind(hash)
    .bind(is_admin)
    .fetch_one(&state.pool)
    .await
    .expect("insert user");
    let token = generate_token(
        &username,
        &state.config.jwt_secret,
        state.config.jwt_expiration_secs,
    )
    .expect("generate token");
    TestUser {
        id,
        username,
        password,
        token,
    }
}

fn json_req(method: Method, uri: &str, token: &str, body: &Value) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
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

fn authed_delete(uri: &str, token: &str) -> Request<Body> {
    Request::builder()
        .method(Method::DELETE)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap()
}

async fn send(app: &Router, request: Request<Body>) -> (StatusCode, HeaderMap, Value) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, headers, body)
}

async fn create_token(app: &Router, user: &TestUser, name: &str) -> (StatusCode, Value) {
    let (status, _, body) = send(
        app,
        json_req(
            Method::POST,
            "/api/users/me/mcp-tokens",
            &user.token,
            &json!({ "name": name }),
        ),
    )
    .await;
    (status, body)
}

fn mcp_init_request(token: &str, host: &str) -> Request<Body> {
    Request::builder()
        .method(Method::POST)
        .uri("/api/mcp")
        .header(header::HOST, host)
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, text/event-stream")
        .body(Body::from(
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2025-03-26",
                    "capabilities": {},
                    "clientInfo": { "name": "test", "version": "1.0" }
                }
            })
            .to_string(),
        ))
        .unwrap()
}

#[tokio::test]
async fn test_mcp_token_lifecycle_listing_and_validation() {
    let (app, state) = setup().await;
    let user = insert_user(&state, "mcp_owner", false).await;
    let other = insert_user(&state, "mcp_other", false).await;

    let (status, _, list) = send(&app, authed_get("/api/users/me/mcp-tokens", &user.token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list, json!([]));

    let (status, created) = create_token(&app, &user, "  Claude Desktop  ").await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let token = created["token"]
        .as_str()
        .expect("plaintext token")
        .to_string();
    assert!(token.starts_with("vtm_"));
    assert_eq!(token.len(), 47);
    let id = created["id"].as_i64().expect("token id");
    assert_eq!(created["name"], "Claude Desktop");
    assert_eq!(created["prefix"], token[..12]);
    assert!(created["createdAt"].is_string());

    // Only the hash is stored, never the plaintext token.
    let stored_hash: String = sqlx::query_scalar("SELECT token_hash FROM mcp_token WHERE id = $1")
        .bind(id)
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!(stored_hash, McpTokenService::hash_token(&token));
    assert_ne!(stored_hash, token);
    let raw_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM mcp_token WHERE token_hash = $1 OR name = $1")
            .bind(&token)
            .fetch_one(&state.pool)
            .await
            .unwrap();
    assert_eq!(raw_count, 0);

    // The list exposes metadata only.
    let (status, _, list) = send(&app, authed_get("/api/users/me/mcp-tokens", &user.token)).await;
    assert_eq!(status, StatusCode::OK);
    let item = &list.as_array().unwrap()[0];
    assert_eq!(item["id"], id);
    assert_eq!(item["name"], "Claude Desktop");
    assert_eq!(item["prefix"], token[..12]);
    assert!(item.get("token").is_none());
    assert!(item.get("tokenHash").is_none());
    assert!(item["lastUsedAt"].is_null());

    // Validation: empty and too-long names are rejected without creating a token.
    let (status, _) = create_token(&app, &user, "   ").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = create_token(&app, &user, &"x".repeat(101)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = create_token(&app, &user, &"x".repeat(100)).await;
    assert_eq!(status, StatusCode::CREATED);

    // Another user cannot revoke a foreign token (404) and it stays valid.
    let (status, _, _) = send(
        &app,
        authed_delete(&format!("/api/users/me/mcp-tokens/{id}"), &other.token),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mcp_token WHERE id = $1")
        .bind(id)
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!(count, 1);

    // The owner revokes it; it disappears and no longer authenticates.
    let (status, _, _) = send(
        &app,
        authed_delete(&format!("/api/users/me/mcp-tokens/{id}"), &user.token),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, _) = send(
        &app,
        authed_delete(&format!("/api/users/me/mcp-tokens/{id}"), &user.token),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _, body) = send(&app, mcp_init_request(&token, "localhost")).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(!body.to_string().contains(&token));
}

#[tokio::test]
async fn test_mcp_token_limit_is_enforced_atomically() {
    let (app, state) = setup().await;
    let user = insert_user(&state, "mcp_limit", false).await;

    for i in 0..10 {
        let (status, body) = create_token(&app, &user, &format!("token {i}")).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
    }
    let (status, _) = create_token(&app, &user, "overflow").await;
    assert_eq!(status, StatusCode::CONFLICT);

    // 9 tokens + two parallel creates: exactly one succeeds and the limit holds.
    let parallel_user = insert_user(&state, "mcp_parallel", false).await;
    for i in 0..9 {
        let (status, _) = create_token(&app, &parallel_user, &format!("p{i}")).await;
        assert_eq!(status, StatusCode::CREATED);
    }
    let request_a = json_req(
        Method::POST,
        "/api/users/me/mcp-tokens",
        &parallel_user.token,
        &json!({ "name": "a" }),
    );
    let request_b = json_req(
        Method::POST,
        "/api/users/me/mcp-tokens",
        &parallel_user.token,
        &json!({ "name": "b" }),
    );
    let (result_a, result_b) = tokio::join!(
        app.clone().oneshot(request_a),
        app.clone().oneshot(request_b)
    );
    let mut statuses = vec![result_a.unwrap().status(), result_b.unwrap().status()];
    statuses.sort();
    assert_eq!(statuses, vec![StatusCode::CREATED, StatusCode::CONFLICT]);
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mcp_token WHERE user_id = $1")
        .bind(parallel_user.id)
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!(count, 10);
}

#[tokio::test]
async fn test_mcp_auth_failures_blocked_accounts_and_rate_limit() {
    let mut config = Config::from_env();
    config.mcp_rate_limit_per_minute = 2;
    let (app, state) = setup_with(config).await;
    let user = insert_user(&state, "mcp_auth", false).await;
    let (status, created) = create_token(&app, &user, "client").await;
    assert_eq!(status, StatusCode::CREATED);
    let token = created["token"].as_str().unwrap().to_string();

    // Missing and invalid tokens are rejected and never echo the token.
    let missing = Request::builder()
        .method(Method::POST)
        .uri("/api/mcp")
        .header(header::HOST, "localhost")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{}"))
        .unwrap();
    let (status, _, body) = send(&app, missing).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(!body.to_string().contains(&token));

    let invalid_token = "vtm_definitely-invalid-token";
    let (status, _, body) = send(&app, mcp_init_request(invalid_token, "localhost")).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(!body.to_string().contains(invalid_token));

    // A blocked account loses access immediately without revoking the token.
    sqlx::query("UPDATE app_user SET is_active = FALSE WHERE id = $1")
        .bind(user.id)
        .execute(&state.pool)
        .await
        .unwrap();
    let (status, _, _) = send(&app, mcp_init_request(&token, "localhost")).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    sqlx::query("UPDATE app_user SET is_active = TRUE WHERE id = $1")
        .bind(user.id)
        .execute(&state.pool)
        .await
        .unwrap();

    // Two requests pass the limiter, the third is rejected with 429.
    let (status_a, _, _) = send(&app, mcp_init_request(&token, "localhost")).await;
    let (status_b, _, _) = send(&app, mcp_init_request(&token, "localhost")).await;
    let (status_c, _, body_c) = send(&app, mcp_init_request(&token, "localhost")).await;
    assert_ne!(status_a, StatusCode::TOO_MANY_REQUESTS);
    assert_ne!(status_b, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(status_c, StatusCode::TOO_MANY_REQUESTS, "{body_c}");
    assert!(!body_c.to_string().contains(&token));

    // last_used_at was touched by the authenticated requests.
    let last_used: Option<chrono::NaiveDateTime> =
        sqlx::query_scalar("SELECT last_used_at FROM mcp_token WHERE id = $1")
            .bind(created["id"].as_i64().unwrap())
            .fetch_one(&state.pool)
            .await
            .unwrap();
    assert!(last_used.is_some());
}

#[tokio::test]
async fn test_password_resets_revoke_all_mcp_tokens() {
    let (app, state) = setup().await;
    let user = insert_user(&state, "mcp_reset_self", false).await;
    let admin = insert_user(&state, "mcp_reset_admin", true).await;

    let (status, created) = create_token(&app, &user, "self reset").await;
    assert_eq!(status, StatusCode::CREATED);
    let self_token = created["token"].as_str().unwrap().to_string();

    // Self-service password reset with current password.
    let (status, _, _) = send(
        &app,
        Request::builder()
            .method(Method::POST)
            .uri("/api/users/reset-password")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                json!({
                    "username": user.username,
                    "newPassword": "NewSecurePassword123!",
                    "currentPassword": user.password
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _, _) = send(&app, mcp_init_request(&self_token, "localhost")).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mcp_token WHERE user_id = $1")
        .bind(user.id)
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);

    // Admin reset of the user's password revokes the user's remaining tokens.
    let (status, created) = create_token(&app, &user, "admin reset").await;
    assert_eq!(status, StatusCode::CREATED);
    let admin_token = created["token"].as_str().unwrap().to_string();
    let (status, _, _) = send(
        &app,
        json_req(
            Method::POST,
            &format!("/api/users/{}/reset-password", user.id),
            &admin.token,
            &json!({ "password": "AdminResetPassword123!" }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, _) = send(&app, mcp_init_request(&admin_token, "localhost")).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

async fn spawn_server(config: Config) -> (String, AppState, Router) {
    spawn_server_with_internal(config, None).await
}

async fn spawn_server_with_internal(
    mut config: Config,
    internal_api_base_url: Option<String>,
) -> (String, AppState, Router) {
    dotenvy::dotenv().ok();
    config.auth_rate_limit_for_period = 1_000;
    config.mcp_rate_limit_per_minute = 1_000;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind test listener");
    let addr = listener.local_addr().unwrap();
    config.internal_api_base_url =
        internal_api_base_url.unwrap_or_else(|| format!("http://{addr}"));
    config.mcp_allowed_hosts = vec!["127.0.0.1".to_string(), "localhost".to_string()];
    let pool = init_pool(&config)
        .await
        .expect("PostgreSQL must be accessible for integration tests");
    run_migrations(&pool).await.expect("migrations");
    let state = AppState::new(pool, config);
    let app = create_app(state.clone());
    let serve_app = app.clone();
    tokio::spawn(async move {
        axum::serve(
            listener,
            serve_app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .expect("test server");
    });
    (format!("http://{addr}"), state, app)
}

async fn create_token_direct(state: &AppState, user_id: i64, name: &str) -> String {
    let created = McpTokenService::create(
        &state.pool,
        user_id,
        backend_rs::models::mcp_token::CreateMcpTokenRequest {
            name: name.to_string(),
        },
    )
    .await
    .expect("create token");
    created.token
}

async fn mcp_post(
    client: &reqwest::Client,
    url: &str,
    token: &str,
    body: Value,
) -> (reqwest::StatusCode, reqwest::header::HeaderMap, String) {
    let response = client
        .post(url)
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, text/event-stream")
        .body(body.to_string())
        .send()
        .await
        .expect("MCP request");
    let status = response.status();
    let headers = response.headers().clone();
    let text = response.text().await.unwrap_or_default();
    (status, headers, text)
}

fn init_body() -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-03-26",
            "capabilities": {},
            "clientInfo": { "name": "integration-test", "version": "1.0" }
        }
    })
}

fn tool_call_body(name: &str, arguments: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": { "name": name, "arguments": arguments }
    })
}

#[tokio::test]
async fn test_embedded_mcp_endpoint_initialize_tools_parity_and_ownership() {
    let (base_url, state, _app) = spawn_server(Config::from_env()).await;
    backend_rs::tls::ensure_crypto_provider();
    let http = reqwest::Client::new();
    let url = format!("{base_url}/api/mcp");

    let user_a = insert_user(&state, "mcp_http_a", false).await;
    let user_b = insert_user(&state, "mcp_http_b", false).await;
    let token_a = create_token_direct(&state, user_a.id, "client a").await;
    let token_b = create_token_direct(&state, user_b.id, "client b").await;

    // initialize over Streamable HTTP (JSON response via stateless mode).
    let (status, headers, text) = mcp_post(&http, &url, &token_a, init_body()).await;
    assert_eq!(status, reqwest::StatusCode::OK, "{text}");
    assert!(
        headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.contains("application/json")),
        "expected JSON response, got {headers:?}"
    );
    let init: Value = serde_json::from_str(&text).expect("initialize JSON");
    assert_eq!(init["result"]["serverInfo"]["name"], "vinyl-mcp-server");
    assert_eq!(
        init["result"]["serverInfo"]["version"],
        env!("CARGO_PKG_VERSION")
    );

    // tools/list exposes exactly the tools registered in the shared MCP server.
    let expected_template = vinyl_mcp::VinylMcpServer::new(vinyl_mcp::VinylApiClient::new(
        base_url.clone(),
        None,
        None,
        None,
    ));
    let mut expected_tools = expected_template.tool_names();
    expected_tools.sort();
    let (status, _, text) = mcp_post(
        &http,
        &url,
        &token_a,
        json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list", "params": {} }),
    )
    .await;
    assert_eq!(status, reqwest::StatusCode::OK, "{text}");
    let listed: Value = serde_json::from_str(&text).expect("tools/list JSON");
    let mut actual_tools: Vec<String> = listed["result"]["tools"]
        .as_array()
        .expect("tools array")
        .iter()
        .map(|tool| tool["name"].as_str().unwrap_or_default().to_string())
        .collect();
    actual_tools.sort();
    assert_eq!(actual_tools, expected_tools);

    // resources/list and prompts/list are available too.
    let (status, _, text) = mcp_post(
        &http,
        &url,
        &token_a,
        json!({ "jsonrpc": "2.0", "id": 4, "method": "resources/list", "params": {} }),
    )
    .await;
    assert_eq!(status, reqwest::StatusCode::OK, "{text}");
    let resources: Value = serde_json::from_str(&text).expect("resources/list JSON");
    let uris: Vec<String> = resources["result"]["resources"]
        .as_array()
        .expect("resources array")
        .iter()
        .map(|resource| resource["uri"].as_str().unwrap_or_default().to_string())
        .collect();
    for uri in [
        "vinyl://collection/summary",
        "vinyl://collection/value",
        "vinyl://stats/overview",
    ] {
        assert!(uris.iter().any(|u| u == uri), "missing resource {uri}");
    }
    let (status, _, text) = mcp_post(
        &http,
        &url,
        &token_a,
        json!({ "jsonrpc": "2.0", "id": 5, "method": "prompts/list", "params": {} }),
    )
    .await;
    assert_eq!(status, reqwest::StatusCode::OK, "{text}");
    let prompts: Value = serde_json::from_str(&text).expect("prompts/list JSON");
    assert_eq!(
        prompts["result"]["prompts"].as_array().map(Vec::len),
        Some(4)
    );

    // Tool call executes through the internal REST loopback with the token's owner.
    let (status, _, text) = mcp_post(
        &http,
        &url,
        &token_a,
        tool_call_body("get_current_user", json!({})),
    )
    .await;
    assert_eq!(status, reqwest::StatusCode::OK, "{text}");
    let result: Value = serde_json::from_str(&text).expect("tool call JSON");
    let content = result["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(content.contains(&user_a.username), "{content}");
    assert!(!content.contains(&user_b.username), "{content}");
    assert!(!content.contains(&token_a), "token leaked into tool result");

    // User B gets only their own user data as well.
    let (status, _, text) = mcp_post(
        &http,
        &url,
        &token_b,
        tool_call_body("get_current_user", json!({})),
    )
    .await;
    assert_eq!(status, reqwest::StatusCode::OK, "{text}");
    let result: Value = serde_json::from_str(&text).unwrap();
    let content = result["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(content.contains(&user_b.username), "{content}");
    assert!(!content.contains(&user_a.username), "{content}");

    // Missing and invalid tokens are rejected before the MCP service runs.
    let no_auth = http.post(&url).json(&init_body()).send().await.unwrap();
    assert_eq!(no_auth.status(), reqwest::StatusCode::UNAUTHORIZED);
    let bad = mcp_post(&http, &url, "vtm_invalid", init_body()).await;
    assert_eq!(bad.0, reqwest::StatusCode::UNAUTHORIZED);
    assert!(!bad.2.contains("vtm_invalid"));
}

#[tokio::test]
async fn test_mcp_host_header_validation_and_override() {
    let (base_url, state, app) = spawn_server(Config::from_env()).await;
    backend_rs::tls::ensure_crypto_provider();
    let http = reqwest::Client::new();
    let user = insert_user(&state, "mcp_host", false).await;
    let token = create_token_direct(&state, user.id, "host test").await;
    let url = format!("{base_url}/api/mcp");

    // Default allowed hosts from the test config include localhost, 127.0.0.1, ::1.
    let ok = mcp_post(&http, &url, &token, init_body()).await;
    assert_eq!(ok.0, reqwest::StatusCode::OK, "{}", ok.2);

    // A foreign Host header is rejected by the MCP transport.
    let (status, _, _) = send(&app, mcp_init_request(&token, "evil.example")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // MCP_ALLOWED_HOSTS overrides the defaults (e.g. a public production domain).
    let mut config = Config::from_env();
    config.mcp_allowed_hosts = vec!["vinyl.example.test".to_string()];
    let (override_app, override_state) = setup_with(config).await;
    let user = insert_user(&override_state, "mcp_host_override", false).await;
    let token = create_token_direct(&override_state, user.id, "override").await;
    let (status, _, body) = send(
        &override_app,
        mcp_init_request(&token, "vinyl.example.test"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, _, _) = send(
        &override_app,
        mcp_init_request(&token, "other.example.test"),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn test_mcp_tool_call_outlives_the_standard_request_timeout() {
    let mock_listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock listener");
    let mock_addr = mock_listener.local_addr().unwrap();
    let mock_app = Router::new().route(
        "/api/users/me",
        get(|| async {
            tokio::time::sleep(std::time::Duration::from_millis(1_200)).await;
            Json(json!({
                "id": 7,
                "username": "slow_user",
                "isAdmin": false,
                "isActive": true
            }))
        }),
    );
    tokio::spawn(async move {
        axum::serve(mock_listener, mock_app).await.unwrap();
    });

    let mut config = Config::from_env();
    config.request_timeout_secs = 1;
    config.long_request_timeout_secs = 5;
    let (base_url, state, _app) =
        spawn_server_with_internal(config, Some(format!("http://{mock_addr}"))).await;
    backend_rs::tls::ensure_crypto_provider();
    let http = reqwest::Client::new();
    let url = format!("{base_url}/api/mcp");

    let user = insert_user(&state, "mcp_slow", false).await;
    let token = create_token_direct(&state, user.id, "slow test").await;

    let started = std::time::Instant::now();
    let (status, _, text) = mcp_post(
        &http,
        &url,
        &token,
        tool_call_body("get_current_user", json!({})),
    )
    .await;
    let elapsed = started.elapsed();

    assert_eq!(status, reqwest::StatusCode::OK, "{text}");
    assert!(
        elapsed >= std::time::Duration::from_secs(1),
        "the slow internal call must actually have been awaited: {elapsed:?}"
    );
    let result: Value = serde_json::from_str(&text).expect("tool call JSON");
    let content = result["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(content.contains("slow_user"), "{content}");
}

#[tokio::test]
async fn test_mcp_pre_auth_rate_limit_blocks_invalid_tokens_per_client_ip() {
    let mut config = Config::from_env();
    config.mcp_auth_rate_limit_per_minute = 2;
    config.mcp_rate_limit_per_minute = 1_000;
    let (app, state) = setup_with(config).await;
    let user = insert_user(&state, "mcp_preauth", false).await;
    let valid_token = create_token_direct(&state, user.id, "preauth").await;

    // Two invalid-token attempts pass the pre-auth limit and fail authentication.
    for _ in 0..2 {
        let (status, _, body) = send(&app, mcp_init_request("vtm_invalid", "localhost")).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert!(!body.to_string().contains("vtm_invalid"));
    }

    // The third attempt is stopped before the token lookup, even with a valid token.
    let (status, _, _) = send(&app, mcp_init_request(&valid_token, "localhost")).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
}
