use crate::{
    auth::jwt::generate_token,
    config::Config,
    error::AppError,
    models::{
        passkey::{
            DeletePasskeyRequest, PasskeyChallengeDto, PasskeyDto, PasskeyLoginFinishRequest,
            PasskeyRecord, RegisterPasskeyFinishRequest,
        },
        user::{AppUser, UserResponseDto},
    },
};
use moka::future::Cache;
use sqlx::{PgPool, types::Json};
use std::time::Duration;
use webauthn_rs::prelude::*;
use webauthn_rs_proto::ResidentKeyRequirement;

/// Upper bound per account so challenge/browser limits stay sane.
const MAX_PASSKEYS_PER_USER: i64 = 20;
const MAX_PASSKEY_NAME_CHARS: usize = 100;
const DEFAULT_PASSKEY_NAME: &str = "Passkey";
/// Short-lived in-memory ceremony state. Challenges are single-use and removed on first use.
const CHALLENGE_TTL: Duration = Duration::from_secs(300);
const CHALLENGE_CAPACITY: u64 = 10_000;

/// In-flight registration or authentication ceremony, keyed by an opaque challenge id.
#[derive(Clone)]
pub enum PasskeyCeremony {
    Registration {
        user_id: i64,
        state: PasskeyRegistration,
    },
    Authentication(DiscoverableAuthentication),
}

/// Server-side store for WebAuthn ceremony state (never sent to the browser).
#[derive(Clone)]
pub struct PasskeyChallengeStore {
    cache: Cache<String, PasskeyCeremony>,
}

impl Default for PasskeyChallengeStore {
    fn default() -> Self {
        Self::new()
    }
}

impl PasskeyChallengeStore {
    pub fn new() -> Self {
        Self {
            cache: Cache::builder()
                .max_capacity(CHALLENGE_CAPACITY)
                .time_to_live(CHALLENGE_TTL)
                .build(),
        }
    }

    async fn store(&self, ceremony: PasskeyCeremony) -> String {
        let id = sqlx::types::Uuid::new_v4().to_string();
        self.cache.insert(id.clone(), ceremony).await;
        id
    }

    /// Returns and removes the state, so a challenge can only be completed once.
    async fn take(&self, challenge_id: &str) -> Option<PasskeyCeremony> {
        self.cache.remove(challenge_id).await
    }
}

/// Result of a successful passkey login; the handler sets the auth cookie from the token.
pub struct PasskeyLoginOutcome {
    pub dto: UserResponseDto,
    pub token: String,
    pub username: String,
}

/// Builds the WebAuthn relying party from the configured ID and origin allowlist.
pub fn build_webauthn(config: &Config) -> Result<Webauthn, String> {
    let primary = config
        .webauthn_rp_origins
        .first()
        .ok_or_else(|| "WEBAUTHN_RP_ORIGIN must contain at least one origin".to_string())?;
    let primary_url = Url::parse(primary)
        .map_err(|e| format!("WEBAUTHN_RP_ORIGIN '{primary}' is invalid: {e}"))?;
    let mut builder = WebauthnBuilder::new(&config.webauthn_rp_id, &primary_url)
        .map_err(|e| {
            format!(
                "RP ID '{}' does not match origin '{primary}': {e}",
                config.webauthn_rp_id
            )
        })?
        .rp_name(&config.webauthn_rp_name);
    for extra in &config.webauthn_rp_origins[1..] {
        let extra_url = Url::parse(extra)
            .map_err(|e| format!("WEBAUTHN_RP_ORIGIN '{extra}' is invalid: {e}"))?;
        builder = builder.append_allowed_origin(&extra_url);
    }
    builder
        .build()
        .map_err(|e| format!("Failed to initialize WebAuthn: {e}"))
}

pub struct PasskeyService;

impl PasskeyService {
    fn verify_password(user: &AppUser, password: &str) -> Result<(), AppError> {
        if password.is_empty() || !bcrypt::verify(password, &user.password).unwrap_or(false) {
            // 400 instead of 401: the session stays valid, only the re-authentication failed.
            return Err(AppError::BadRequest("Invalid password".to_string()));
        }
        Ok(())
    }

    fn normalize_name(name: Option<&str>) -> Result<String, AppError> {
        let trimmed = name.unwrap_or_default().trim();
        if trimmed.is_empty() {
            return Ok(DEFAULT_PASSKEY_NAME.to_string());
        }
        if trimmed.chars().count() > MAX_PASSKEY_NAME_CHARS {
            return Err(AppError::BadRequest(format!(
                "Passkey name must be at most {MAX_PASSKEY_NAME_CHARS} characters long"
            )));
        }
        Ok(trimmed.to_string())
    }

    fn serialize_options<T: serde::Serialize>(options: &T) -> Result<serde_json::Value, AppError> {
        serde_json::to_value(options)
            .map_err(|e| AppError::Internal(format!("Failed to serialize passkey options: {e}")))
    }

    /// Starts enrolling a new discoverable passkey for the authenticated user.
    pub async fn start_registration(
        pool: &PgPool,
        webauthn: &Webauthn,
        store: &PasskeyChallengeStore,
        user: &AppUser,
        password: &str,
    ) -> Result<PasskeyChallengeDto, AppError> {
        Self::verify_password(user, password)?;

        let existing_ids: Vec<Vec<u8>> =
            sqlx::query_scalar("SELECT credential_id FROM webauthn_credential WHERE user_id = $1")
                .bind(user.id)
                .fetch_all(pool)
                .await
                .map_err(AppError::Database)?;
        if existing_ids.len() as i64 >= MAX_PASSKEYS_PER_USER {
            return Err(AppError::BadRequest(format!(
                "At most {MAX_PASSKEYS_PER_USER} passkeys can be registered per account"
            )));
        }

        let (mut challenge, state) = webauthn
            .start_passkey_registration(
                user.webauthn_user_id,
                &user.username,
                &user.username,
                Some(existing_ids),
            )
            .map_err(|e| {
                tracing::error!("Failed to start passkey registration: {e}");
                AppError::Internal("Failed to start passkey registration".to_string())
            })?;

        // Discoverable credentials are required for the usernameless login flow.
        if let Some(selection) = challenge.public_key.authenticator_selection.as_mut() {
            selection.resident_key = Some(ResidentKeyRequirement::Required);
            selection.require_resident_key = true;
        }

        let challenge_id = store
            .store(PasskeyCeremony::Registration {
                user_id: user.id,
                state,
            })
            .await;
        Ok(PasskeyChallengeDto {
            challenge_id,
            options: Self::serialize_options(&challenge.public_key)?,
        })
    }

    /// Completes enrollment and stores the new credential for the user.
    pub async fn finish_registration(
        pool: &PgPool,
        webauthn: &Webauthn,
        store: &PasskeyChallengeStore,
        user_id: i64,
        request: RegisterPasskeyFinishRequest,
    ) -> Result<PasskeyDto, AppError> {
        let name = Self::normalize_name(request.name.as_deref())?;
        let ceremony = store
            .take(request.challenge_id.trim())
            .await
            .ok_or_else(|| {
                AppError::BadRequest("Passkey challenge not found or expired".to_string())
            })?;
        let PasskeyCeremony::Registration {
            user_id: owner,
            state,
        } = ceremony
        else {
            return Err(AppError::BadRequest(
                "Invalid passkey challenge".to_string(),
            ));
        };
        if owner != user_id {
            return Err(AppError::Unauthorized(
                "Passkey challenge belongs to another user".to_string(),
            ));
        }

        let passkey = webauthn
            .finish_passkey_registration(&request.credential, &state)
            .map_err(|e| {
                tracing::warn!("Passkey registration verification failed: {e}");
                AppError::BadRequest("Passkey verification failed".to_string())
            })?;

        let credential_id = passkey.cred_id().clone();
        let passkey_json = serde_json::to_value(&passkey)
            .map_err(|e| AppError::Internal(format!("Failed to store passkey: {e}")))?;

        let record = sqlx::query_as::<_, PasskeyRecord>(
            "INSERT INTO webauthn_credential (user_id, credential_id, passkey, name)
             VALUES ($1, $2, $3, $4)
             RETURNING id, user_id, credential_id, passkey, name, created_at, last_used_at",
        )
        .bind(user_id)
        .bind(&credential_id)
        .bind(&passkey_json)
        .bind(&name)
        .fetch_one(pool)
        .await
        .map_err(|e| match e {
            sqlx::Error::Database(db) if db.is_unique_violation() => {
                AppError::Conflict("This passkey is already registered".to_string())
            }
            other => AppError::Database(other),
        })?;

        Ok(record.to_dto())
    }

    pub async fn list(pool: &PgPool, user_id: i64) -> Result<Vec<PasskeyDto>, AppError> {
        let records = sqlx::query_as::<_, PasskeyRecord>(
            "SELECT id, user_id, credential_id, passkey, name, created_at, last_used_at
             FROM webauthn_credential WHERE user_id = $1 ORDER BY created_at, id",
        )
        .bind(user_id)
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)?;
        Ok(records.iter().map(PasskeyRecord::to_dto).collect())
    }

    /// Starts a usernameless (discoverable credential) login.
    pub async fn start_login(
        webauthn: &Webauthn,
        store: &PasskeyChallengeStore,
    ) -> Result<PasskeyChallengeDto, AppError> {
        let (challenge, state) = webauthn.start_discoverable_authentication().map_err(|e| {
            tracing::error!("Failed to start passkey login: {e}");
            AppError::Internal("Failed to start passkey login".to_string())
        })?;

        let challenge_id = store.store(PasskeyCeremony::Authentication(state)).await;
        Ok(PasskeyChallengeDto {
            challenge_id,
            options: Self::serialize_options(&challenge.public_key)?,
        })
    }

    /// Verifies the assertion, updates the credential counter and issues a session token.
    pub async fn finish_login(
        pool: &PgPool,
        config: &Config,
        webauthn: &Webauthn,
        store: &PasskeyChallengeStore,
        request: PasskeyLoginFinishRequest,
    ) -> Result<PasskeyLoginOutcome, AppError> {
        let invalid = || AppError::Unauthorized("Passkey login failed".to_string());
        let ceremony = store
            .take(request.challenge_id.trim())
            .await
            .ok_or_else(invalid)?;
        let PasskeyCeremony::Authentication(state) = ceremony else {
            return Err(invalid());
        };

        let (user_uuid, credential_id) = webauthn
            .identify_discoverable_authentication(&request.credential)
            .map_err(|e| {
                tracing::warn!("Passkey login identification failed: {e}");
                invalid()
            })?;
        let credential_id = credential_id.to_vec();

        let row: Option<(i64, Json<Passkey>)> = sqlx::query_as(
            "SELECT c.user_id, c.passkey
             FROM webauthn_credential c
             JOIN app_user u ON u.id = c.user_id
             WHERE u.webauthn_user_id = $1 AND c.credential_id = $2",
        )
        .bind(user_uuid)
        .bind(&credential_id)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?;
        let (user_id, Json(mut passkey)) = row.ok_or_else(invalid)?;

        let result = webauthn
            .finish_discoverable_authentication_v2(&request.credential, state, &passkey)
            .map_err(|e| {
                tracing::warn!("Passkey login verification failed: {e}");
                invalid()
            })?;

        let user = sqlx::query_as::<_, AppUser>(concat!(
            "SELECT ",
            crate::app_user_columns!(),
            " FROM app_user WHERE id = $1"
        ))
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(invalid)?;

        // Only reveal the blocked state after the authenticator proved possession.
        if !user.is_active {
            return Err(AppError::Forbidden(
                "This account has been disabled by an administrator".to_string(),
            ));
        }

        // Persist the updated signature counter/backup flags and last usage.
        passkey.update_credential(&result);
        let updated_passkey = serde_json::to_value(&passkey)
            .map_err(|e| AppError::Internal(format!("Failed to update passkey: {e}")))?;
        sqlx::query(
            "UPDATE webauthn_credential
             SET passkey = $1, last_used_at = (NOW() AT TIME ZONE 'UTC')
             WHERE user_id = $2 AND credential_id = $3",
        )
        .bind(&updated_passkey)
        .bind(user_id)
        .bind(&credential_id)
        .execute(pool)
        .await
        .map_err(AppError::Database)?;

        let token = generate_token(
            &user.username,
            &config.jwt_secret,
            config.jwt_expiration_secs,
        )?;
        let dto = user.to_dto(Some(token.clone()));
        Ok(PasskeyLoginOutcome {
            dto,
            token,
            username: user.username,
        })
    }

    /// Removes one of the user's own passkeys after re-verifying the password.
    pub async fn delete(
        pool: &PgPool,
        user: &AppUser,
        passkey_id: i64,
        request: DeletePasskeyRequest,
    ) -> Result<(), AppError> {
        Self::verify_password(user, &request.password)?;
        let result = sqlx::query("DELETE FROM webauthn_credential WHERE id = $1 AND user_id = $2")
            .bind(passkey_id)
            .bind(user.id)
            .execute(pool)
            .await
            .map_err(AppError::Database)?;
        if result.rows_affected() == 0 {
            return Err(AppError::NotFound("Passkey not found".to_string()));
        }
        Ok(())
    }

    /// Admin action for a lost device: removes all passkeys of a user.
    pub async fn admin_reset(pool: &PgPool, target_user_id: i64) -> Result<u64, AppError> {
        let result = sqlx::query("DELETE FROM webauthn_credential WHERE user_id = $1")
            .bind(target_user_id)
            .execute(pool)
            .await
            .map_err(AppError::Database)?;
        Ok(result.rows_affected())
    }
}
