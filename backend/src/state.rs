use crate::{
    clients::{ai::AiClient, discogs::DiscogsClient},
    config::Config,
    services::{
        crypto_service::CryptoService, image_proxy::ImageProxyService,
        passkey_service::PasskeyChallengeStore, roon::RoonService,
    },
};
use governor::{
    Quota, RateLimiter, clock::DefaultClock, middleware::NoOpMiddleware,
    state::keyed::DefaultKeyedStateStore,
};
use sqlx::PgPool;
use std::{net::IpAddr, num::NonZeroU32, sync::Arc};
use tokio::sync::Semaphore;
use webauthn_rs::prelude::Webauthn;

/// Label identifications running at the same time; each one holds a vision model request and
/// several Discogs calls, which share the 60 requests per minute.
const MAX_PARALLEL_IDENTIFICATIONS: usize = 2;

pub type AuthRateLimiter =
    RateLimiter<IpAddr, DefaultKeyedStateStore<IpAddr>, DefaultClock, NoOpMiddleware>;

/// Per-user rate limiter for the embedded MCP endpoint.
pub type McpRateLimiter =
    RateLimiter<i64, DefaultKeyedStateStore<i64>, DefaultClock, NoOpMiddleware>;

/// Pre-auth per-client-IP rate limiter for the embedded MCP endpoint.
pub type McpAuthRateLimiter =
    RateLimiter<IpAddr, DefaultKeyedStateStore<IpAddr>, DefaultClock, NoOpMiddleware>;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Arc<Config>,
    pub crypto: Arc<CryptoService>,
    pub discogs_client: Arc<DiscogsClient>,
    pub image_proxy: Arc<ImageProxyService>,
    pub roon: Arc<RoonService>,
    pub auth_rate_limiter: Arc<AuthRateLimiter>,
    pub mcp_rate_limiter: Arc<McpRateLimiter>,
    pub mcp_auth_rate_limiter: Arc<McpAuthRateLimiter>,
    /// Shared HTTP client for the embedded MCP server's internal REST calls.
    pub mcp_http_client: reqwest::Client,
    pub ai: Arc<AiClient>,
    pub identify_slots: Arc<Semaphore>,
    pub webauthn: Webauthn,
    pub passkey_challenges: Arc<PasskeyChallengeStore>,
}

impl AppState {
    pub fn new(pool: PgPool, config: Config) -> Self {
        let password = config
            .encryption_password
            .clone()
            .unwrap_or_else(|| "changeit-for-production-use-23948239048".to_string());
        let salt = config
            .encryption_salt
            .clone()
            .unwrap_or_else(|| "5c074494c45680a7".to_string());

        let crypto = CryptoService::new(&password, &salt)
            .expect("Failed to initialize CryptoService with configured password and salt");

        let discogs_client = DiscogsClient::with_base_url(
            config.discogs_api_base_url.clone(),
            config.discogs_user_agent.clone(),
        );

        let image_proxy = ImageProxyService::new(
            &config.image_proxy_allowed_hosts,
            config.discogs_user_agent.clone(),
        );

        let roon = RoonService::new();
        let ai = AiClient::new();

        let limit = NonZeroU32::new(config.auth_rate_limit_for_period)
            .unwrap_or_else(|| NonZeroU32::new(10).unwrap());
        let auth_rate_limiter = Arc::new(RateLimiter::keyed(Quota::per_minute(limit)));
        let mcp_limit = NonZeroU32::new(config.mcp_rate_limit_per_minute)
            .unwrap_or_else(|| NonZeroU32::new(60).unwrap());
        let mcp_rate_limiter = Arc::new(RateLimiter::keyed(Quota::per_minute(mcp_limit)));
        let mcp_auth_limit = NonZeroU32::new(config.mcp_auth_rate_limit_per_minute)
            .unwrap_or_else(|| NonZeroU32::new(120).unwrap());
        let mcp_auth_rate_limiter = Arc::new(RateLimiter::keyed(Quota::per_minute(mcp_auth_limit)));
        // Long tools (sync, price refresh, exports) may use the backend's long timeout; keep a
        // margin so the backend's own timeout response arrives before the client aborts.
        let mcp_http_client = crate::tls::http_client_builder()
            .timeout(std::time::Duration::from_secs(
                config.long_request_timeout_secs.saturating_add(10),
            ))
            .build()
            .expect("Failed to build MCP HTTP client");

        let webauthn = crate::services::passkey_service::build_webauthn(&config)
            .unwrap_or_else(|e| panic!("Failed to initialize WebAuthn: {e}"));

        Self {
            pool,
            config: Arc::new(config),
            crypto: Arc::new(crypto),
            discogs_client: Arc::new(discogs_client),
            image_proxy: Arc::new(image_proxy),
            roon: Arc::new(roon),
            auth_rate_limiter,
            mcp_rate_limiter,
            mcp_auth_rate_limiter,
            mcp_http_client,
            ai: Arc::new(ai),
            identify_slots: Arc::new(Semaphore::new(MAX_PARALLEL_IDENTIFICATIONS)),
            webauthn,
            passkey_challenges: Arc::new(PasskeyChallengeStore::new()),
        }
    }
}
