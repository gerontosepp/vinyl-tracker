use chrono::{NaiveDateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};

/// Row of `mcp_token`. The plaintext token is never stored, only its SHA-256 hash.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct McpTokenRecord {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    pub token_hash: String,
    pub token_prefix: String,
    pub created_at: NaiveDateTime,
    pub last_used_at: Option<NaiveDateTime>,
}

/// Token metadata for the settings screen – never contains the token or its hash.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct McpTokenDto {
    pub id: i64,
    pub name: String,
    pub prefix: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
}

/// Response of `POST /api/users/me/mcp-tokens`: the plaintext token is shown exactly once.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedMcpTokenDto {
    pub id: i64,
    pub name: String,
    pub prefix: String,
    pub token: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateMcpTokenRequest {
    pub name: String,
}

fn rfc3339(ts: NaiveDateTime) -> String {
    Utc.from_utc_datetime(&ts)
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

impl McpTokenRecord {
    pub fn to_dto(&self) -> McpTokenDto {
        McpTokenDto {
            id: self.id,
            name: self.name.clone(),
            prefix: self.token_prefix.clone(),
            created_at: rfc3339(self.created_at),
            last_used_at: self.last_used_at.map(rfc3339),
        }
    }
}
