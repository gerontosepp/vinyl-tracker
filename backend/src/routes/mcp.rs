use crate::{
    auth::{client_ip::resolve_client_ip, jwt::generate_token},
    error::AppError,
    services::mcp_token_service::McpTokenService,
    state::AppState,
};
use axum::{
    Router,
    extract::{ConnectInfo, Request, State},
    http::header,
    middleware::{self, Next},
    response::Response,
};
use rmcp::transport::streamable_http_server::{
    StreamableHttpServerConfig, StreamableHttpService, session::never::NeverSessionManager,
};
use std::net::SocketAddr;
use std::sync::Arc;
use vinyl_mcp::{McpRequestContext, VinylApiClient, VinylMcpServer};

/// Lifetime of the short-lived internal JWT used for REST calls made by tool handlers. It
/// covers the configured long-request timeout with a margin (at least five minutes) so
/// multi-call tools do not hit an expired token mid-operation.
fn internal_jwt_ttl_secs(long_request_timeout_secs: u64) -> u64 {
    long_request_timeout_secs.saturating_add(60).max(300)
}

fn bearer_token(request: &Request) -> Option<&str> {
    let value = request
        .headers()
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?;
    let (scheme, token) = value.trim().split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let token = token.trim();
    (!token.is_empty()).then_some(token)
}

/// Authenticates personal MCP tokens, applies the pre-auth per-IP and post-auth per-user
/// rate limits and injects the per-request client context used by the shared tool handlers.
async fn mcp_auth_middleware(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Result<Response, AppError> {
    // Limit all attempts per client IP before touching the token table, so random tokens
    // cannot hammer the database or bypass the per-user limit.
    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0.ip());
    let client_ip = resolve_client_ip(peer, request.headers(), &state.config.trusted_proxies);
    if state.mcp_auth_rate_limiter.check_key(&client_ip).is_err() {
        tracing::warn!("MCP pre-auth rate limit exceeded for {client_ip}");
        return Err(AppError::TooManyRequests(
            "Rate limit exceeded for MCP requests. Please try again later.".to_string(),
        ));
    }

    let token = bearer_token(&request)
        .ok_or_else(|| AppError::Unauthorized("Missing MCP token".to_string()))?
        .to_string();
    let authenticated = McpTokenService::authenticate(&state.pool, &token).await?;

    if state
        .mcp_rate_limiter
        .check_key(&authenticated.user.id)
        .is_err()
    {
        tracing::warn!(
            "MCP rate limit exceeded for user id {}",
            authenticated.user.id
        );
        return Err(AppError::TooManyRequests(
            "Rate limit exceeded for MCP requests. Please try again later.".to_string(),
        ));
    }

    McpTokenService::touch_last_used(&state.pool, authenticated.token_id).await;

    let internal_jwt = generate_token(
        &authenticated.user.username,
        &state.config.jwt_secret,
        internal_jwt_ttl_secs(state.config.long_request_timeout_secs),
    )?;
    let client = Arc::new(VinylApiClient::with_http_client(
        state.config.internal_api_base_url.clone(),
        Some(internal_jwt),
        None,
        None,
        state.mcp_http_client.clone(),
    ));
    request.extensions_mut().insert(McpRequestContext {
        user_id: authenticated.user.id,
        username: authenticated.user.username,
        client,
    });

    Ok(next.run(request).await)
}

pub fn router(state: AppState) -> Router<AppState> {
    let service_config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_allowed_hosts(state.config.mcp_allowed_hosts.clone());
    let fallback_client = VinylApiClient::with_http_client(
        state.config.internal_api_base_url.clone(),
        None,
        None,
        None,
        state.mcp_http_client.clone(),
    );
    let template = VinylMcpServer::new(fallback_client);
    let service: StreamableHttpService<VinylMcpServer, NeverSessionManager> =
        StreamableHttpService::new(
            move || Ok(template.clone()),
            Arc::new(NeverSessionManager::default()),
            service_config,
        );

    Router::new()
        .route_service("/api/mcp", service)
        .layer(middleware::from_fn_with_state(state, mcp_auth_middleware))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;

    #[test]
    fn test_internal_jwt_ttl_follows_long_request_timeout() {
        assert_eq!(internal_jwt_ttl_secs(300), 360);
        assert_eq!(internal_jwt_ttl_secs(600), 660);
        assert_eq!(internal_jwt_ttl_secs(5), 300, "at least five minutes");
    }

    #[test]
    fn test_bearer_token_parsing() {
        let request = Request::builder()
            .header(header::AUTHORIZATION, "Bearer vtm_abc")
            .body(Body::empty())
            .unwrap();
        assert_eq!(bearer_token(&request), Some("vtm_abc"));

        let lower = Request::builder()
            .header(header::AUTHORIZATION, "bearer  vtm_xyz ")
            .body(Body::empty())
            .unwrap();
        assert_eq!(bearer_token(&lower), Some("vtm_xyz"));

        let missing = Request::builder().body(Body::empty()).unwrap();
        assert_eq!(bearer_token(&missing), None);

        let wrong_scheme = Request::builder()
            .header(header::AUTHORIZATION, "Basic abc")
            .body(Body::empty())
            .unwrap();
        assert_eq!(bearer_token(&wrong_scheme), None);
    }
}
