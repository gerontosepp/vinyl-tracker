use chrono::{NaiveDateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use webauthn_rs::prelude::{Passkey, PublicKeyCredential, RegisterPublicKeyCredential};

/// Row of `webauthn_credential`; the serialized `Passkey` holds the public key and counter.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PasskeyRecord {
    pub id: i64,
    pub user_id: i64,
    pub credential_id: Vec<u8>,
    pub passkey: Json<Passkey>,
    pub name: String,
    pub created_at: NaiveDateTime,
    pub last_used_at: Option<NaiveDateTime>,
}

/// Passkey metadata for the settings screen – never contains key material.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PasskeyDto {
    pub id: i64,
    pub name: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
}

fn rfc3339(ts: NaiveDateTime) -> String {
    Utc.from_utc_datetime(&ts)
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

impl PasskeyRecord {
    pub fn to_dto(&self) -> PasskeyDto {
        PasskeyDto {
            id: self.id,
            name: self.name.clone(),
            created_at: rfc3339(self.created_at),
            last_used_at: self.last_used_at.map(rfc3339),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterPasskeyStartRequest {
    /// Current password, re-verified before a new passkey may be enrolled.
    pub password: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterPasskeyFinishRequest {
    pub challenge_id: String,
    pub name: Option<String>,
    pub credential: RegisterPublicKeyCredential,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PasskeyLoginFinishRequest {
    pub challenge_id: String,
    pub credential: PublicKeyCredential,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeletePasskeyRequest {
    /// Current password, re-verified before a passkey may be removed.
    pub password: String,
}

/// One-time challenge handle plus the WebAuthn options for the browser.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PasskeyChallengeDto {
    pub challenge_id: String,
    pub options: serde_json::Value,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminResetPasskeysDto {
    pub removed: u64,
}
