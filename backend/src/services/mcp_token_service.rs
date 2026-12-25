use crate::{
    error::AppError,
    models::{
        mcp_token::{CreateMcpTokenRequest, CreatedMcpTokenDto, McpTokenDto, McpTokenRecord},
        user::AppUser,
    },
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

/// Upper bound per account; enforced atomically in [`McpTokenService::create`].
pub const MAX_MCP_TOKENS_PER_USER: i64 = 10;
const MAX_TOKEN_NAME_CHARS: usize = 100;
const TOKEN_PREFIX: &str = "vtm_";
const TOKEN_RANDOM_BYTES: usize = 32;
/// `vtm_` plus eight base64url characters is enough to tell tokens apart in the UI.
const DISPLAY_PREFIX_CHARS: usize = 12;
/// Base for per-user advisory locks so concurrent creates cannot exceed the limit.
const TOKEN_LIMIT_LOCK_BASE: i64 = 0x4D43_5054_0000;
/// `last_used_at` is written at most once per this interval per token.
const LAST_USED_UPDATE_SECS: i64 = 300;

/// Result of authenticating a personal MCP token.
pub struct AuthenticatedMcpToken {
    pub token_id: i64,
    pub user: AppUser,
}

pub struct McpTokenService;

impl McpTokenService {
    /// Creates a token with 256 bits of entropy and returns its plaintext exactly once.
    pub fn generate_token() -> (String, String, String) {
        let mut bytes = [0u8; TOKEN_RANDOM_BYTES];
        rand::fill(&mut bytes);
        let token = format!("{TOKEN_PREFIX}{}", URL_SAFE_NO_PAD.encode(bytes));
        let hash = Self::hash_token(&token);
        let prefix: String = token.chars().take(DISPLAY_PREFIX_CHARS).collect();
        (token, hash, prefix)
    }

    /// 64 lowercase hex characters matching `mcp_token.token_hash`.
    pub fn hash_token(token: &str) -> String {
        hex::encode(Sha256::digest(token.as_bytes()))
    }

    fn normalize_name(name: &str) -> Result<String, AppError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(AppError::BadRequest(
                "Token name cannot be empty".to_string(),
            ));
        }
        if trimmed.chars().count() > MAX_TOKEN_NAME_CHARS {
            return Err(AppError::BadRequest(format!(
                "Token name must be at most {MAX_TOKEN_NAME_CHARS} characters long"
            )));
        }
        Ok(trimmed.to_string())
    }

    pub async fn list(pool: &PgPool, user_id: i64) -> Result<Vec<McpTokenDto>, AppError> {
        let rows = sqlx::query_as::<_, McpTokenRecord>(
            "SELECT id, user_id, name, token_hash, token_prefix, created_at, last_used_at
             FROM mcp_token WHERE user_id = $1
             ORDER BY created_at DESC, id DESC",
        )
        .bind(user_id)
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)?;
        Ok(rows.iter().map(McpTokenRecord::to_dto).collect())
    }

    pub async fn create(
        pool: &PgPool,
        user_id: i64,
        request: CreateMcpTokenRequest,
    ) -> Result<CreatedMcpTokenDto, AppError> {
        let name = Self::normalize_name(&request.name)?;
        let mut tx = pool.begin().await.map_err(AppError::Database)?;

        // Serialize token creation per user so the limit cannot be exceeded by parallel requests.
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(TOKEN_LIMIT_LOCK_BASE + user_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mcp_token WHERE user_id = $1")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(AppError::Database)?;
        if count >= MAX_MCP_TOKENS_PER_USER {
            return Err(AppError::Conflict(format!(
                "At most {MAX_MCP_TOKENS_PER_USER} MCP tokens are allowed per account"
            )));
        }

        let (token, hash, prefix) = Self::generate_token();
        let row = sqlx::query_as::<_, McpTokenRecord>(
            "INSERT INTO mcp_token (user_id, name, token_hash, token_prefix)
             VALUES ($1, $2, $3, $4)
             RETURNING id, user_id, name, token_hash, token_prefix, created_at, last_used_at",
        )
        .bind(user_id)
        .bind(&name)
        .bind(&hash)
        .bind(&prefix)
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)?;
        tx.commit().await.map_err(AppError::Database)?;

        let dto = row.to_dto();
        Ok(CreatedMcpTokenDto {
            id: dto.id,
            name: dto.name,
            prefix: dto.prefix,
            token,
            created_at: dto.created_at,
        })
    }

    pub async fn revoke(pool: &PgPool, user_id: i64, token_id: i64) -> Result<(), AppError> {
        let result = sqlx::query("DELETE FROM mcp_token WHERE id = $1 AND user_id = $2")
            .bind(token_id)
            .bind(user_id)
            .execute(pool)
            .await
            .map_err(AppError::Database)?;
        if result.rows_affected() == 0 {
            return Err(AppError::NotFound("MCP token not found".to_string()));
        }
        Ok(())
    }

    /// Resolves a bearer token to its owner. Missing, unknown, revoked and blocked accounts get
    /// `401` without revealing which case occurred.
    pub async fn authenticate(
        pool: &PgPool,
        token: &str,
    ) -> Result<AuthenticatedMcpToken, AppError> {
        if !token.starts_with(TOKEN_PREFIX) || token.len() > 128 {
            return Err(AppError::Unauthorized("Invalid MCP token".to_string()));
        }
        let hash = Self::hash_token(token);
        let record = sqlx::query_as::<_, McpTokenRecord>(
            "SELECT id, user_id, name, token_hash, token_prefix, created_at, last_used_at
             FROM mcp_token WHERE token_hash = $1",
        )
        .bind(hash)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| AppError::Unauthorized("Invalid MCP token".to_string()))?;

        let user = sqlx::query_as::<_, AppUser>(concat!(
            "SELECT ",
            crate::app_user_columns!(),
            " FROM app_user WHERE id = $1"
        ))
        .bind(record.user_id)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| AppError::Unauthorized("Invalid MCP token".to_string()))?;
        if !user.is_active {
            return Err(AppError::Unauthorized(
                "This account has been disabled".to_string(),
            ));
        }
        Ok(AuthenticatedMcpToken {
            token_id: record.id,
            user,
        })
    }

    /// Updates `last_used_at` at most once per [`LAST_USED_UPDATE_SECS`] per token.
    pub async fn touch_last_used(pool: &PgPool, token_id: i64) {
        let result = sqlx::query(
            "UPDATE mcp_token
             SET last_used_at = NOW() AT TIME ZONE 'UTC'
             WHERE id = $1
               AND (last_used_at IS NULL
                    OR last_used_at < (NOW() AT TIME ZONE 'UTC') - make_interval(secs => $2))",
        )
        .bind(token_id)
        .bind(LAST_USED_UPDATE_SECS as f64)
        .execute(pool)
        .await;
        if let Err(e) = result {
            tracing::warn!("Failed to update last_used_at for MCP token {token_id}: {e}");
        }
    }

    /// Removes all tokens of a user inside the password-reset transaction.
    pub async fn revoke_all_on(
        conn: &mut sqlx::PgConnection,
        user_id: i64,
    ) -> Result<u64, AppError> {
        let result = sqlx::query("DELETE FROM mcp_token WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *conn)
            .await
            .map_err(AppError::Database)?;
        Ok(result.rows_affected())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generated_tokens_have_expected_format_and_distinct_hashes() {
        let (token_a, hash_a, prefix_a) = McpTokenService::generate_token();
        let (token_b, hash_b, prefix_b) = McpTokenService::generate_token();

        assert!(token_a.starts_with("vtm_"));
        // vtm_ + 32 bytes base64url (no padding) = 4 + 43 characters.
        assert_eq!(token_a.len(), 47);
        assert_ne!(token_a, token_b);
        assert_eq!(hash_a.len(), 64);
        assert_eq!(hash_a, McpTokenService::hash_token(&token_a));
        assert_ne!(hash_a, hash_b);
        assert_ne!(prefix_a, prefix_b);
        assert_eq!(prefix_a.len(), 12);
        assert!(token_a.starts_with(&prefix_a));
        assert!(!hash_a.contains(&token_a));
    }

    #[test]
    fn test_token_name_validation() {
        assert_eq!(
            McpTokenService::normalize_name("  Claude Desktop  ").unwrap(),
            "Claude Desktop"
        );
        assert!(matches!(
            McpTokenService::normalize_name("   "),
            Err(AppError::BadRequest(_))
        ));
        assert!(matches!(
            McpTokenService::normalize_name(&"x".repeat(101)),
            Err(AppError::BadRequest(_))
        ));
        assert!(McpTokenService::normalize_name(&"x".repeat(100)).is_ok());
    }
}
