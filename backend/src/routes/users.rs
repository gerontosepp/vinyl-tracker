use crate::{
    auth::{AdminUser, CurrentUser, client_ip::resolve_client_ip},
    config::Config,
    error::AppError,
    models::{
        ai_connection::{
            AiConnectionDto, AiConnectionTestDto, AiModelsDto, AiPresetDto, SaveAiConnectionRequest,
        },
        label_photo::{OpenRouterSettingsDto, UpdateOpenRouterSettingsRequest},
        mcp_token::{CreateMcpTokenRequest, CreatedMcpTokenDto, McpTokenDto},
        passkey::{
            AdminResetPasskeysDto, DeletePasskeyRequest, PasskeyChallengeDto, PasskeyDto,
            PasskeyLoginFinishRequest, RegisterPasskeyFinishRequest, RegisterPasskeyStartRequest,
        },
        user::{
            AdminResetPasswordRequestDto, CreateUserRequestDto, DeleteUserRequestDto,
            LoginRequestDto, RegisterRequestDto, ResetPasswordRequestDto, SetupStatusDto,
            UpdateDiscogsRequestDto, UpdateUserRequestDto, UserAdminDto,
        },
    },
    services::{
        ai_connection_service::AiConnectionService, mcp_token_service::McpTokenService,
        passkey_service::PasskeyService, user_service::UserService,
    },
    state::AppState,
};
use axum::{
    Json, Router,
    extract::{ConnectInfo, Extension, Path, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post, put},
};
use std::net::{IpAddr, SocketAddr};

pub fn make_auth_cookie(config: &Config, token: &str) -> HeaderValue {
    let mut parts = vec![
        format!("{}={}", config.auth_cookie_name, token),
        format!("Path={}", config.auth_cookie_path),
        format!("Max-Age={}", config.auth_cookie_max_age_secs),
        "HttpOnly".to_string(),
        format!("SameSite={}", config.auth_cookie_same_site),
    ];
    if config.auth_cookie_secure {
        parts.push("Secure".to_string());
    }
    if let Some(domain) = &config.auth_cookie_domain {
        parts.push(format!("Domain={domain}"));
    }
    let cookie_str = parts.join("; ");
    HeaderValue::from_str(&cookie_str).unwrap_or_else(|_| {
        HeaderValue::from_str(&format!("{}=; Path=/; Max-Age=0", config.auth_cookie_name))
            .unwrap_or_else(|_| HeaderValue::from_static("token=; Path=/; Max-Age=0"))
    })
}

pub fn make_clearing_cookie(config: &Config) -> HeaderValue {
    let mut parts = vec![
        format!("{}=deleted", config.auth_cookie_name),
        format!("Path={}", config.auth_cookie_path),
        "Max-Age=0".to_string(),
        "HttpOnly".to_string(),
        format!("SameSite={}", config.auth_cookie_same_site),
    ];
    if config.auth_cookie_secure {
        parts.push("Secure".to_string());
    }
    if let Some(domain) = &config.auth_cookie_domain {
        parts.push(format!("Domain={domain}"));
    }
    let cookie_str = parts.join("; ");
    HeaderValue::from_str(&cookie_str).unwrap_or_else(|_| {
        HeaderValue::from_str(&format!("{}=; Path=/; Max-Age=0", config.auth_cookie_name))
            .unwrap_or_else(|_| HeaderValue::from_static("token=; Path=/; Max-Age=0"))
    })
}

/// Originating client IP, resolved by [`auth_rate_limit_middleware`] for the auth handlers' logs.
#[derive(Clone, Copy)]
pub struct ClientIp(pub IpAddr);

/// Warns about a rejected credential check (wrong credentials or unknown user); other errors log
/// themselves. The username is client-controlled and therefore logged Debug-escaped.
fn log_auth_failure(action: &str, username: &str, client_ip: IpAddr, err: &AppError) {
    if matches!(
        err,
        AppError::Unauthorized(_) | AppError::Forbidden(_) | AppError::NotFound(_)
    ) {
        tracing::warn!("Failed {action} for user {username:?} from {client_ip}");
    }
}

pub async fn auth_rate_limit_middleware(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0.ip());
    let client_ip = resolve_client_ip(peer, request.headers(), &state.config.trusted_proxies);

    if state.auth_rate_limiter.check_key(&client_ip).is_err() {
        tracing::warn!(
            "Auth rate limit exceeded for {client_ip} on {}",
            request.uri().path()
        );
        return Err(AppError::TooManyRequests(
            "Rate limit exceeded for authentication attempts. Please try again later.".to_string(),
        ));
    }

    request.extensions_mut().insert(ClientIp(client_ip));
    Ok(next.run(request).await)
}

pub async fn register_handler(
    State(state): State<AppState>,
    Extension(ClientIp(client_ip)): Extension<ClientIp>,
    Json(payload): Json<RegisterRequestDto>,
) -> Result<impl IntoResponse, AppError> {
    let username = payload.username.trim().to_string();
    let dto = UserService::register(&state.pool, &state.config, payload).await?;
    tracing::info!("Registered user {username:?} from {client_ip}");

    let mut headers = HeaderMap::new();
    if let Some(token) = &dto.token {
        headers.insert(header::SET_COOKIE, make_auth_cookie(&state.config, token));
    }

    Ok((StatusCode::OK, headers, Json(dto)))
}

pub async fn login_handler(
    State(state): State<AppState>,
    Extension(ClientIp(client_ip)): Extension<ClientIp>,
    Json(payload): Json<LoginRequestDto>,
) -> Result<impl IntoResponse, AppError> {
    let username = payload.username.trim().to_string();
    let dto = UserService::login(&state.pool, &state.config, payload)
        .await
        .inspect_err(|e| log_auth_failure("login", &username, client_ip, e))?;
    tracing::info!("User {username:?} logged in from {client_ip}");

    let mut headers = HeaderMap::new();
    if let Some(token) = &dto.token {
        headers.insert(header::SET_COOKIE, make_auth_cookie(&state.config, token));
    }

    Ok((StatusCode::OK, headers, Json(dto)))
}

pub async fn get_me_handler(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<impl IntoResponse, AppError> {
    let dto = UserService::get_user(&state.pool, &user.username).await?;
    Ok((StatusCode::OK, Json(dto)))
}

pub async fn update_discogs_handler(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(payload): Json<UpdateDiscogsRequestDto>,
) -> Result<impl IntoResponse, AppError> {
    let dto =
        UserService::update_discogs(&state.pool, &state.crypto, &user.username, payload).await?;
    Ok((StatusCode::OK, Json(dto)))
}

pub async fn get_openrouter_handler(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<OpenRouterSettingsDto>, AppError> {
    Ok(Json(
        AiConnectionService::openrouter_settings(&state.pool, &state.crypto, user.id).await?,
    ))
}

pub async fn update_openrouter_handler(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(payload): Json<UpdateOpenRouterSettingsRequest>,
) -> Result<Json<OpenRouterSettingsDto>, AppError> {
    Ok(Json(
        AiConnectionService::update_openrouter_settings(
            &state.pool,
            &state.crypto,
            user.id,
            payload,
        )
        .await?,
    ))
}

pub async fn list_ai_presets_handler(CurrentUser(_user): CurrentUser) -> Json<Vec<AiPresetDto>> {
    Json(AiConnectionService::presets())
}

pub async fn list_ai_connections_handler(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<Vec<AiConnectionDto>>, AppError> {
    Ok(Json(
        AiConnectionService::list(&state.pool, &state.crypto, user.id).await?,
    ))
}

pub async fn get_ai_connection_handler(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> Result<Json<AiConnectionDto>, AppError> {
    Ok(Json(
        AiConnectionService::get(&state.pool, &state.crypto, user.id, id).await?,
    ))
}

pub async fn create_ai_connection_handler(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(payload): Json<SaveAiConnectionRequest>,
) -> Result<(StatusCode, Json<AiConnectionDto>), AppError> {
    let dto =
        AiConnectionService::create(&state.pool, &state.crypto, &state.config, user.id, payload)
            .await?;
    Ok((StatusCode::CREATED, Json(dto)))
}

pub async fn update_ai_connection_handler(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
    Json(payload): Json<SaveAiConnectionRequest>,
) -> Result<Json<AiConnectionDto>, AppError> {
    Ok(Json(
        AiConnectionService::update(
            &state.pool,
            &state.crypto,
            &state.config,
            user.id,
            id,
            payload,
        )
        .await?,
    ))
}

pub async fn delete_ai_connection_handler(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    AiConnectionService::delete(&state.pool, user.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn set_default_ai_connection_handler(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> Result<Json<AiConnectionDto>, AppError> {
    Ok(Json(
        AiConnectionService::set_default(&state.pool, &state.crypto, user.id, id).await?,
    ))
}

pub async fn test_ai_connection_handler(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> Result<Json<AiConnectionTestDto>, AppError> {
    Ok(Json(AiConnectionService::test(&state, user.id, id).await?))
}

pub async fn ai_connection_models_handler(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> Result<Json<AiModelsDto>, AppError> {
    Ok(Json(
        AiConnectionService::models(&state, user.id, id).await?,
    ))
}

pub async fn reset_password_handler(
    State(state): State<AppState>,
    Extension(ClientIp(client_ip)): Extension<ClientIp>,
    Json(payload): Json<ResetPasswordRequestDto>,
) -> Result<impl IntoResponse, AppError> {
    let username = payload.username.trim().to_string();
    let dto = UserService::reset_password(&state.pool, &state.config, &state.crypto, payload)
        .await
        .inspect_err(|e| log_auth_failure("password reset", &username, client_ip, e))?;
    tracing::info!("Password of user {username:?} reset from {client_ip}");

    let mut headers = HeaderMap::new();
    if let Some(token) = &dto.token {
        headers.insert(header::SET_COOKIE, make_auth_cookie(&state.config, token));
    }

    Ok((StatusCode::OK, headers, Json(dto)))
}

// -- Admin user management -------------------------------------------------

pub async fn setup_status_handler(
    State(state): State<AppState>,
) -> Result<Json<SetupStatusDto>, AppError> {
    Ok(Json(SetupStatusDto {
        needs_setup: UserService::setup_needed(&state.pool).await?,
    }))
}

pub async fn list_users_handler(
    State(state): State<AppState>,
    AdminUser(_admin): AdminUser,
) -> Result<Json<Vec<UserAdminDto>>, AppError> {
    Ok(Json(UserService::list_users(&state.pool).await?))
}

pub async fn create_user_handler(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    Json(payload): Json<CreateUserRequestDto>,
) -> Result<(StatusCode, Json<UserAdminDto>), AppError> {
    let dto = UserService::create_user(&state.pool, payload).await?;
    tracing::info!("Admin {:?} created user {:?}", admin.username, dto.username);
    Ok((StatusCode::CREATED, Json(dto)))
}

pub async fn update_user_handler(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    Path(id): Path<i64>,
    Json(payload): Json<UpdateUserRequestDto>,
) -> Result<Json<UserAdminDto>, AppError> {
    Ok(Json(
        UserService::update_user(&state.pool, admin.id, id, payload).await?,
    ))
}

pub async fn block_user_handler(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    UserService::set_active(&state.pool, admin.id, id, false).await?;
    tracing::info!("Admin {:?} blocked user id {id}", admin.username);
    Ok(StatusCode::NO_CONTENT)
}

pub async fn unblock_user_handler(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    UserService::set_active(&state.pool, admin.id, id, true).await?;
    tracing::info!("Admin {:?} unblocked user id {id}", admin.username);
    Ok(StatusCode::NO_CONTENT)
}

pub async fn admin_reset_password_handler(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    Path(id): Path<i64>,
    Json(payload): Json<AdminResetPasswordRequestDto>,
) -> Result<StatusCode, AppError> {
    UserService::admin_reset_password(&state.pool, id, &payload.password).await?;
    tracing::info!("Admin {:?} reset password for user id {id}", admin.username);
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete_user_handler(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    Path(id): Path<i64>,
    Json(payload): Json<DeleteUserRequestDto>,
) -> Result<StatusCode, AppError> {
    UserService::delete_user(&state.pool, admin.id, id, &payload.confirm_username).await?;
    tracing::info!("Admin {:?} deleted user id {id}", admin.username);
    Ok(StatusCode::NO_CONTENT)
}

// -- Passkeys (WebAuthn) ---------------------------------------------------

pub async fn passkey_login_start_handler(
    State(state): State<AppState>,
) -> Result<Json<PasskeyChallengeDto>, AppError> {
    Ok(Json(
        PasskeyService::start_login(&state.webauthn, &state.passkey_challenges).await?,
    ))
}

pub async fn passkey_login_finish_handler(
    State(state): State<AppState>,
    Extension(ClientIp(client_ip)): Extension<ClientIp>,
    Json(payload): Json<PasskeyLoginFinishRequest>,
) -> Result<impl IntoResponse, AppError> {
    let outcome = PasskeyService::finish_login(
        &state.pool,
        &state.config,
        &state.webauthn,
        &state.passkey_challenges,
        payload,
    )
    .await
    .inspect_err(|e| log_auth_failure("passkey login", "", client_ip, e))?;
    tracing::info!(
        "User {:?} logged in with a passkey from {client_ip}",
        outcome.username
    );

    let mut headers = HeaderMap::new();
    headers.insert(
        header::SET_COOKIE,
        make_auth_cookie(&state.config, &outcome.token),
    );
    Ok((StatusCode::OK, headers, Json(outcome.dto)))
}

pub async fn passkey_register_start_handler(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(payload): Json<RegisterPasskeyStartRequest>,
) -> Result<Json<PasskeyChallengeDto>, AppError> {
    Ok(Json(
        PasskeyService::start_registration(
            &state.pool,
            &state.webauthn,
            &state.passkey_challenges,
            &user,
            &payload.password,
        )
        .await?,
    ))
}

pub async fn passkey_register_finish_handler(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(payload): Json<RegisterPasskeyFinishRequest>,
) -> Result<(StatusCode, Json<PasskeyDto>), AppError> {
    let dto = PasskeyService::finish_registration(
        &state.pool,
        &state.webauthn,
        &state.passkey_challenges,
        user.id,
        payload,
    )
    .await?;
    tracing::info!(
        "User {:?} registered passkey {:?} (id {})",
        user.username,
        dto.name,
        dto.id
    );
    Ok((StatusCode::CREATED, Json(dto)))
}

pub async fn list_passkeys_handler(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<Vec<PasskeyDto>>, AppError> {
    Ok(Json(PasskeyService::list(&state.pool, user.id).await?))
}

pub async fn delete_passkey_handler(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
    Json(payload): Json<DeletePasskeyRequest>,
) -> Result<StatusCode, AppError> {
    PasskeyService::delete(&state.pool, &user, id, payload).await?;
    tracing::info!("User {:?} removed passkey id {id}", user.username);
    Ok(StatusCode::NO_CONTENT)
}

pub async fn admin_reset_passkeys_handler(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    Path(id): Path<i64>,
) -> Result<Json<AdminResetPasskeysDto>, AppError> {
    // Self-service requires the password re-auth flow in the settings; admins must not bypass it.
    if id == admin.id {
        return Err(AppError::BadRequest(
            "Remove your own passkeys in the settings with password confirmation".to_string(),
        ));
    }
    let removed = PasskeyService::admin_reset(&state.pool, id).await?;
    tracing::info!(
        "Admin {:?} reset {removed} passkey(s) of user id {id}",
        admin.username
    );
    Ok(Json(AdminResetPasskeysDto { removed }))
}

pub async fn list_mcp_tokens_handler(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<Vec<McpTokenDto>>, AppError> {
    Ok(Json(McpTokenService::list(&state.pool, user.id).await?))
}

pub async fn create_mcp_token_handler(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(payload): Json<CreateMcpTokenRequest>,
) -> Result<(StatusCode, Json<CreatedMcpTokenDto>), AppError> {
    let dto = McpTokenService::create(&state.pool, user.id, payload).await?;
    tracing::info!(
        "User {:?} created MCP token {:?} (id {}, prefix {})",
        user.username,
        dto.name,
        dto.id,
        dto.prefix
    );
    Ok((StatusCode::CREATED, Json(dto)))
}

pub async fn revoke_mcp_token_handler(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    McpTokenService::revoke(&state.pool, user.id, id).await?;
    tracing::info!("User {:?} revoked MCP token id {id}", user.username);
    Ok(StatusCode::NO_CONTENT)
}

pub async fn logout_handler(State(state): State<AppState>) -> impl IntoResponse {
    let mut headers = HeaderMap::new();
    headers.insert(header::SET_COOKIE, make_clearing_cookie(&state.config));
    (
        StatusCode::OK,
        headers,
        Json(serde_json::json!({"status": "SUCCESS"})),
    )
}

pub fn router(state: &AppState) -> Router<AppState> {
    let rate_limited_routes = Router::new()
        .route("/register", post(register_handler))
        .route("/login", post(login_handler))
        .route("/reset-password", post(reset_password_handler))
        .route("/passkeys/login/start", post(passkey_login_start_handler))
        .route("/passkeys/login/finish", post(passkey_login_finish_handler))
        .route(
            "/passkeys/register/start",
            post(passkey_register_start_handler),
        )
        .route(
            "/passkeys/register/finish",
            post(passkey_register_finish_handler),
        )
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            auth_rate_limit_middleware,
        ));

    Router::new()
        .merge(rate_limited_routes)
        .route("/setup-status", get(setup_status_handler))
        .route("/", get(list_users_handler).post(create_user_handler))
        .route(
            "/{id}",
            patch(update_user_handler).delete(delete_user_handler),
        )
        .route("/{id}/block", post(block_user_handler))
        .route("/{id}/unblock", post(unblock_user_handler))
        .route("/{id}/reset-password", post(admin_reset_password_handler))
        .route("/{id}/passkeys", delete(admin_reset_passkeys_handler))
        .route("/passkeys", get(list_passkeys_handler))
        .route("/passkeys/{id}", delete(delete_passkey_handler))
        .route("/me", get(get_me_handler))
        .route(
            "/me/mcp-tokens",
            get(list_mcp_tokens_handler).post(create_mcp_token_handler),
        )
        .route("/me/mcp-tokens/{id}", delete(revoke_mcp_token_handler))
        .route("/me/discogs", put(update_discogs_handler))
        .route(
            "/me/openrouter",
            get(get_openrouter_handler).put(update_openrouter_handler),
        )
        .route("/me/ai/presets", get(list_ai_presets_handler))
        .route(
            "/me/ai/connections",
            get(list_ai_connections_handler).post(create_ai_connection_handler),
        )
        .route(
            "/me/ai/connections/{id}",
            get(get_ai_connection_handler)
                .put(update_ai_connection_handler)
                .delete(delete_ai_connection_handler),
        )
        .route(
            "/me/ai/connections/{id}/default",
            put(set_default_ai_connection_handler),
        )
        .route(
            "/me/ai/connections/{id}/test",
            post(test_ai_connection_handler),
        )
        .route(
            "/me/ai/connections/{id}/models",
            get(ai_connection_models_handler),
        )
        .route("/logout", post(logout_handler))
}
