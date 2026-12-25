use crate::auth::client_ip::parse_trusted_proxies;
use ipnet::IpNet;
use std::env;

/// Default PostgreSQL host when neither `DATABASE_URL` nor `POSTGRES_HOST` is set. An IPv4 literal
/// on purpose: `localhost` resolves to `::1` first, and on macOS with Docker Desktop an occasional
/// connect over `::1` hangs until the acquire timeout (`PoolTimedOut`, issue #340).
const DEFAULT_DB_HOST: &str = "127.0.0.1";

/// Builds the PostgreSQL URL: `DATABASE_URL` wins, otherwise it is assembled from the `POSTGRES_*`
/// variables with their defaults. `lookup` reads one variable, so tests do not touch the process
/// environment.
fn database_url_from(lookup: impl Fn(&str) -> Option<String>) -> String {
    if let Some(url) = lookup("DATABASE_URL") {
        return url;
    }
    let get = |key: &str, default: &str| lookup(key).unwrap_or_else(|| default.to_string());
    let user = get("POSTGRES_USER", "vinyl_user");
    let pass = get("POSTGRES_PASSWORD", "vinyl_password");
    let db = get("POSTGRES_DB", "vinyl_tracker");
    let host = get("POSTGRES_HOST", DEFAULT_DB_HOST);
    let port = get("POSTGRES_PORT", "5432");
    format!("postgres://{user}:{pass}@{host}:{port}/{db}")
}

#[derive(Debug, Clone)]
pub struct Config {
    pub host: String,
    pub port: u16,
    pub database_url: String,
    pub database_max_connections: u32,
    pub database_min_connections: u32,
    pub database_acquire_timeout_secs: u64,
    pub database_idle_timeout_secs: u64,
    pub jwt_secret: String,
    pub jwt_expiration_secs: u64,
    pub encryption_password: Option<String>,
    pub app_env: String,
    pub encryption_salt: Option<String>,
    pub discogs_user_agent: String,
    pub discogs_api_base_url: String,
    /// Hosts/domains allowed as `ai_connection.base_url` (`AI_BASE_URL_ALLOWED_HOSTS`); empty
    /// means all hosts except metadata/link-local targets.
    pub ai_base_url_allowed_hosts: Vec<String>,
    pub image_proxy_allowed_hosts: String,
    pub cors_allowed_origins: Vec<String>,
    pub cors_allow_credentials: bool,
    pub auth_cookie_name: String,
    pub auth_cookie_max_age_secs: u64,
    pub auth_cookie_secure: bool,
    pub auth_cookie_same_site: String,
    pub auth_cookie_path: String,
    pub auth_cookie_domain: Option<String>,
    pub auth_rate_limit_for_period: u32,
    /// Allow public self-registration even after the first user exists (`ALLOW_PUBLIC_REGISTRATION`).
    /// Off by default: registration is first-run-only unless explicitly enabled (tests/dev).
    pub allow_public_registration: bool,
    /// Proxies whose `X-Forwarded-For` / `X-Real-IP` headers are trusted (`TRUSTED_PROXIES`).
    pub trusted_proxies: Vec<IpNet>,
    pub request_timeout_secs: u64,
    pub long_request_timeout_secs: u64,
    /// WebAuthn relying party ID (`WEBAUTHN_RP_ID`), e.g. `vinyl.example.com` or `localhost`.
    pub webauthn_rp_id: String,
    /// Allowed WebAuthn origins (`WEBAUTHN_RP_ORIGIN`, comma-separated; the first is primary).
    pub webauthn_rp_origins: Vec<String>,
    /// Human-readable relying party name shown in the passkey prompt (`WEBAUTHN_RP_NAME`).
    pub webauthn_rp_name: String,
    /// Hostnames accepted in the `Host` header of `/api/mcp` (`MCP_ALLOWED_HOSTS`, comma-separated).
    pub mcp_allowed_hosts: Vec<String>,
    /// Per-user rate limit for `/api/mcp` requests per minute (`MCP_RATE_LIMIT_PER_MINUTE`).
    pub mcp_rate_limit_per_minute: u32,
    /// Pre-auth per-client-IP rate limit for `/api/mcp` attempts per minute
    /// (`MCP_AUTH_RATE_LIMIT_PER_MINUTE`).
    pub mcp_auth_rate_limit_per_minute: u32,
    /// Base URL the embedded MCP server uses for its internal REST calls
    /// (`INTERNAL_API_BASE_URL`; default `http://127.0.0.1:<PORT>`).
    pub internal_api_base_url: String,
}

impl Config {
    pub fn from_env() -> Self {
        let app_env = env::var("APP_ENV")
            .or_else(|_| env::var("ENVIRONMENT"))
            .unwrap_or_else(|_| "development".to_string());

        let host = env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
        let port = env::var("PORT")
            .ok()
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(8080);

        let database_url = database_url_from(|key| env::var(key).ok());

        let database_max_connections = env::var("DATABASE_MAX_CONNECTIONS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(20);

        let database_min_connections = env::var("DATABASE_MIN_CONNECTIONS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(5);

        let database_acquire_timeout_secs = env::var("DATABASE_ACQUIRE_TIMEOUT_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(5);

        let database_idle_timeout_secs = env::var("DATABASE_IDLE_TIMEOUT_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(600);

        let jwt_secret = env::var("JWT_SECRET")
            .unwrap_or_else(|_| "superSecretDevelopmentKeyDoNotUseInProduction123!".to_string());

        let jwt_expiration_secs = env::var("JWT_EXPIRATION_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(604800); // 7 days

        let encryption_password = env::var("VINYL_ENCRYPTION_PASSWORD").ok();
        let encryption_salt = env::var("VINYL_ENCRYPTION_SALT").ok();

        let discogs_user_agent = env::var("DISCOGS_USER_AGENT").unwrap_or_else(|_| {
            "VinylTracker/1.0 (+https://github.com/gerontosepp/vinyl-tracker)".to_string()
        });

        let discogs_api_base_url = env::var("DISCOGS_API_BASE_URL")
            .unwrap_or_else(|_| "https://api.discogs.com".to_string());

        let ai_base_url_allowed_hosts = env::var("AI_BASE_URL_ALLOWED_HOSTS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();

        let image_proxy_allowed_hosts = env::var("IMAGE_PROXY_ALLOWED_HOSTS")
            .unwrap_or_else(|_| "i.discogs.com,s.discogs.com,api.discogs.com".to_string());

        let cors_origins_raw = env::var("CORS_ALLOWED_ORIGINS").unwrap_or_else(|_| {
            "http://localhost:5173,https://localhost:5173,http://localhost:3000,http://127.0.0.1:5173".to_string()
        });

        let cors_allowed_origins: Vec<String> = cors_origins_raw
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let cors_allow_credentials = env::var("CORS_ALLOW_CREDENTIALS")
            .map(|v| v.eq_ignore_ascii_case("true") || v == "1")
            .unwrap_or(true);

        let auth_cookie_name =
            env::var("AUTH_COOKIE_NAME").unwrap_or_else(|_| "vinyl_token".to_string());

        let auth_cookie_max_age_secs = env::var("AUTH_COOKIE_MAX_AGE_SECONDS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(86400);

        let is_prod = app_env.eq_ignore_ascii_case("production");
        let auth_cookie_secure = env::var("AUTH_COOKIE_SECURE")
            .map(|v| v.eq_ignore_ascii_case("true") || v == "1")
            .unwrap_or(is_prod);

        let auth_cookie_same_site =
            env::var("AUTH_COOKIE_SAME_SITE").unwrap_or_else(|_| "Lax".to_string());

        let auth_cookie_path = env::var("AUTH_COOKIE_PATH").unwrap_or_else(|_| "/".to_string());

        let auth_cookie_domain = env::var("AUTH_COOKIE_DOMAIN")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let auth_rate_limit_for_period = env::var("AUTH_RATE_LIMIT_FOR_PERIOD")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(10);

        let allow_public_registration = match env::var("ALLOW_PUBLIC_REGISTRATION") {
            Ok(v) => matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            ),
            // First-run-only in production; open by default for development and tests, where
            // the integration suite relies on /register to create users.
            Err(_) => !app_env.eq_ignore_ascii_case("production"),
        };

        let trusted_proxies =
            parse_trusted_proxies(&env::var("TRUSTED_PROXIES").unwrap_or_default());

        let request_timeout_secs = env::var("REQUEST_TIMEOUT_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(30);

        // Discogs sync, price refresh and PDF/CSV exports; aligned with nginx proxy_read_timeout
        let long_request_timeout_secs = env::var("LONG_REQUEST_TIMEOUT_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(300);

        let webauthn_rp_id = env::var("WEBAUTHN_RP_ID")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "localhost".to_string());

        let explicit_origins: Vec<String> = env::var("WEBAUTHN_RP_ORIGIN")
            .ok()
            .map(|raw| {
                raw.split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        // Without an explicit origin, derive it from the RP ID (localhost uses the dev port).
        let webauthn_rp_origins: Vec<String> = if explicit_origins.is_empty() {
            if webauthn_rp_id == "localhost" {
                vec!["https://localhost:5173".to_string()]
            } else {
                vec![format!("https://{webauthn_rp_id}")]
            }
        } else {
            explicit_origins
        };

        let webauthn_rp_name = env::var("WEBAUTHN_RP_NAME")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Vinyl Tracker".to_string());

        // MCP host validation: explicit override wins, otherwise allow localhost plus the
        // passkey domain and CORS frontend hosts so existing deployments keep working.
        let explicit_mcp_hosts: Vec<String> = env::var("MCP_ALLOWED_HOSTS")
            .ok()
            .map(|raw| {
                raw.split(',')
                    .map(|s| s.trim().trim_end_matches('.').to_ascii_lowercase())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let mcp_allowed_hosts = if explicit_mcp_hosts.is_empty() {
            let mut hosts = vec![
                "localhost".to_string(),
                "127.0.0.1".to_string(),
                "::1".to_string(),
                // Docker/Vite dev proxy sets Host to the compose service name.
                "backend".to_string(),
            ];
            if webauthn_rp_id != "localhost" {
                hosts.push(webauthn_rp_id.to_ascii_lowercase());
            }
            for origin in &cors_allowed_origins {
                if let Ok(url) = url::Url::parse(origin.as_str())
                    && let Some(host) = url.host_str()
                {
                    hosts.push(host.to_ascii_lowercase());
                }
            }
            hosts.sort();
            hosts.dedup();
            hosts
        } else {
            explicit_mcp_hosts
        };

        let mcp_rate_limit_per_minute = env::var("MCP_RATE_LIMIT_PER_MINUTE")
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|n| *n > 0)
            .unwrap_or(60);

        let mcp_auth_rate_limit_per_minute = env::var("MCP_AUTH_RATE_LIMIT_PER_MINUTE")
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|n| *n > 0)
            .unwrap_or(120);

        let internal_api_base_url = env::var("INTERNAL_API_BASE_URL")
            .ok()
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("http://127.0.0.1:{port}"));

        Self {
            app_env,
            host,
            port,
            database_url,
            database_max_connections,
            database_min_connections,
            database_acquire_timeout_secs,
            database_idle_timeout_secs,
            jwt_secret,
            jwt_expiration_secs,
            encryption_password,
            encryption_salt,
            discogs_user_agent,
            discogs_api_base_url,
            ai_base_url_allowed_hosts,
            image_proxy_allowed_hosts,
            cors_allowed_origins,
            cors_allow_credentials,
            auth_cookie_name,
            auth_cookie_max_age_secs,
            auth_cookie_secure,
            auth_cookie_same_site,
            auth_cookie_path,
            auth_cookie_domain,
            auth_rate_limit_for_period,
            allow_public_registration,
            trusted_proxies,
            request_timeout_secs,
            long_request_timeout_secs,
            webauthn_rp_id,
            webauthn_rp_origins,
            webauthn_rp_name,
            mcp_allowed_hosts,
            mcp_rate_limit_per_minute,
            mcp_auth_rate_limit_per_minute,
            internal_api_base_url,
        }
    }

    /// Validates application configuration.
    /// - `JWT_SECRET` must be at least 32 characters long.
    /// - In production mode (`APP_ENV=production`), the insecure development default key is disallowed.
    pub fn validate(&self) -> Result<(), String> {
        if self.jwt_secret.trim().len() < 32 {
            return Err(format!(
                "JWT_SECRET is invalid: must be at least 32 characters long (current length: {}).",
                self.jwt_secret.trim().len()
            ));
        }

        if self.app_env.eq_ignore_ascii_case("production")
            && self.jwt_secret == "superSecretDevelopmentKeyDoNotUseInProduction123!"
        {
            return Err("JWT_SECRET is using the insecure default key in production mode. A secure, randomly generated key with at least 32 characters is required.".to_string());
        }

        crate::services::passkey_service::build_webauthn(self)
            .map_err(|e| format!("WebAuthn configuration is invalid: {e}"))?;

        let internal_url = url::Url::parse(&self.internal_api_base_url)
            .map_err(|e| format!("INTERNAL_API_BASE_URL is invalid: {e}"))?;
        if !matches!(internal_url.scheme(), "http" | "https") {
            return Err("INTERNAL_API_BASE_URL must use http or https".to_string());
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_config(secret: &str, app_env: &str) -> Config {
        let mut config = Config::from_env();
        config.jwt_secret = secret.to_string();
        config.app_env = app_env.to_string();
        config
    }

    #[test]
    fn test_database_url_defaults_to_the_ipv4_loopback() {
        let url = database_url_from(|_| None);
        assert_eq!(
            url,
            "postgres://vinyl_user:vinyl_password@127.0.0.1:5432/vinyl_tracker"
        );
    }

    #[test]
    fn test_database_url_uses_postgres_host_and_prefers_database_url() {
        let env = |key: &str| match key {
            "POSTGRES_HOST" => Some("db.internal".to_string()),
            "POSTGRES_PORT" => Some("6543".to_string()),
            _ => None,
        };
        assert!(database_url_from(env).contains("@db.internal:6543/"));

        let explicit = |key: &str| (key == "DATABASE_URL").then(|| "postgres://x@y/z".to_string());
        assert_eq!(database_url_from(explicit), "postgres://x@y/z");
    }

    #[test]
    fn test_valid_jwt_secret_passes() {
        let config = create_test_config(
            "a_valid_and_sufficiently_long_jwt_secret_32_chars!",
            "development",
        );
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_short_jwt_secret_fails_validation() {
        let config = create_test_config("too_short_secret", "development");
        let err = config.validate().unwrap_err();
        assert!(err.contains("at least 32 characters"));
    }

    #[test]
    fn test_default_jwt_secret_rejected_in_production() {
        let config = create_test_config(
            "superSecretDevelopmentKeyDoNotUseInProduction123!",
            "production",
        );
        let err = config.validate().unwrap_err();
        assert!(err.contains("insecure default key in production mode"));
    }

    #[test]
    fn test_custom_jwt_secret_accepted_in_production() {
        let config = create_test_config(
            "customProductionSecretWithAtLeast32CharactersHere!",
            "production",
        );
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_default_jwt_secret_accepted_in_development() {
        let config = create_test_config(
            "superSecretDevelopmentKeyDoNotUseInProduction123!",
            "development",
        );
        assert!(config.validate().is_ok());
    }
}
