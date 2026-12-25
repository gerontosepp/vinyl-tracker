use crate::{
    auth::jwt::generate_token,
    config::Config,
    error::AppError,
    models::user::{
        AppUser, CreateUserRequestDto, LoginRequestDto, RegisterRequestDto,
        ResetPasswordRequestDto, UpdateDiscogsRequestDto, UpdateUserRequestDto, UserAdminDto,
    },
    services::crypto_service::CryptoService,
};
use sqlx::PgPool;

pub struct UserService;

impl UserService {
    /// Fixed advisory-lock keys so admin mutations and first-run registrations serialize.
    const ADMIN_MUTATION_LOCK: i64 = 0x419_0420;
    const REGISTER_LOCK: i64 = 0x419_0421;

    /// Loads a user by id inside an open transaction; `NotFound` when it does not exist.
    async fn fetch_by_id_on(conn: &mut sqlx::PgConnection, id: i64) -> Result<AppUser, AppError> {
        sqlx::query_as::<_, AppUser>(concat!(
            "SELECT ",
            crate::app_user_columns!(),
            " FROM app_user WHERE id = $1"
        ))
        .bind(id)
        .fetch_optional(&mut *conn)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| AppError::NotFound("User not found".to_string()))
    }

    /// Serializes admin mutations and returns the current number of active admins.
    ///
    /// Call this at the start of a transaction that may remove/demote an admin, so two
    /// concurrent requests cannot both pass the "last admin" check.
    async fn lock_admins_and_count(conn: &mut sqlx::PgConnection) -> Result<i64, AppError> {
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(Self::ADMIN_MUTATION_LOCK)
            .execute(&mut *conn)
            .await
            .map_err(AppError::Database)?;
        sqlx::query_scalar(
            "SELECT COUNT(*) FROM app_user WHERE is_admin = TRUE AND is_active = TRUE",
        )
        .fetch_one(&mut *conn)
        .await
        .map_err(AppError::Database)
    }

    /// Rejects removing/demoting the last remaining active administrator.
    fn ensure_not_last_active_admin(
        target: &AppUser,
        active_admin_count: i64,
    ) -> Result<(), AppError> {
        if target.is_admin && target.is_active && active_admin_count <= 1 {
            return Err(AppError::Conflict(
                "The last administrator cannot be blocked, deleted or demoted".to_string(),
            ));
        }
        Ok(())
    }

    fn ensure_not_self(acting_admin_id: i64, target_id: i64, action: &str) -> Result<(), AppError> {
        if acting_admin_id == target_id {
            return Err(AppError::Conflict(format!(
                "You cannot {action} your own account"
            )));
        }
        Ok(())
    }

    /// Whether a first-run setup is still required (no users exist yet).
    pub async fn setup_needed(pool: &PgPool) -> Result<bool, AppError> {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM app_user")
            .fetch_one(pool)
            .await
            .map_err(AppError::Database)?;
        Ok(count == 0)
    }

    pub async fn register(
        pool: &PgPool,
        config: &Config,
        payload: RegisterRequestDto,
    ) -> Result<crate::models::user::UserResponseDto, AppError> {
        let username = payload.username.trim();
        let password = payload.password;

        if username.len() < 3 {
            return Err(AppError::BadRequest(
                "Username must be at least 3 characters long".to_string(),
            ));
        }
        if password.len() < 8 {
            return Err(AppError::BadRequest(
                "Password must be at least 8 characters long".to_string(),
            ));
        }

        let hashed_password = bcrypt::hash(&password, 10)
            .map_err(|e| AppError::Internal(format!("Failed to hash password: {e}")))?;

        // Serialize first-run registration so two concurrent requests cannot both become admin.
        let mut tx = pool.begin().await.map_err(AppError::Database)?;
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(Self::REGISTER_LOCK)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;

        // Public registration is first-run only unless explicitly enabled (tests/dev).
        let user_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM app_user")
            .fetch_one(&mut *tx)
            .await
            .map_err(AppError::Database)?;
        if user_count > 0 && !config.allow_public_registration {
            return Err(AppError::Forbidden(
                "Public registration is closed. An administrator must create your account."
                    .to_string(),
            ));
        }
        let is_first_admin = user_count == 0;

        // Check if user already exists
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM app_user WHERE username = $1)")
                .bind(username)
                .fetch_one(&mut *tx)
                .await
                .map_err(AppError::Database)?;

        if exists {
            return Err(AppError::Conflict("Username already taken".to_string()));
        }

        let user = sqlx::query_as::<_, AppUser>(concat!(
            "INSERT INTO app_user (username, password, is_admin, is_active)
             VALUES ($1, $2, $3, TRUE)
             RETURNING ",
            crate::app_user_columns!()
        ))
        .bind(username)
        .bind(hashed_password)
        .bind(is_first_admin)
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)?;

        tx.commit().await.map_err(AppError::Database)?;

        let token = generate_token(
            &user.username,
            &config.jwt_secret,
            config.jwt_expiration_secs,
        )?;
        Ok(user.to_dto(Some(token)))
    }

    pub async fn login(
        pool: &PgPool,
        config: &Config,
        payload: LoginRequestDto,
    ) -> Result<crate::models::user::UserResponseDto, AppError> {
        let user = sqlx::query_as::<_, AppUser>(concat!(
            "SELECT ",
            crate::app_user_columns!(),
            " FROM app_user WHERE username = $1"
        ))
        .bind(payload.username.trim())
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| AppError::Unauthorized("Invalid username or password".to_string()))?;

        let is_valid = bcrypt::verify(&payload.password, &user.password).unwrap_or(false);

        if !is_valid {
            return Err(AppError::Unauthorized(
                "Invalid username or password".to_string(),
            ));
        }

        // Only reveal the blocked state after a correct password check.
        if !user.is_active {
            return Err(AppError::Forbidden(
                "This account has been disabled by an administrator".to_string(),
            ));
        }

        let token = generate_token(
            &user.username,
            &config.jwt_secret,
            config.jwt_expiration_secs,
        )?;
        Ok(user.to_dto(Some(token)))
    }

    pub async fn get_user(
        pool: &PgPool,
        username: &str,
    ) -> Result<crate::models::user::UserResponseDto, AppError> {
        let user = sqlx::query_as::<_, AppUser>(concat!(
            "SELECT ",
            crate::app_user_columns!(),
            " FROM app_user WHERE username = $1"
        ))
        .bind(username)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;

        Ok(user.to_dto(None))
    }

    pub async fn update_discogs(
        pool: &PgPool,
        crypto: &CryptoService,
        username: &str,
        payload: UpdateDiscogsRequestDto,
    ) -> Result<crate::models::user::UserResponseDto, AppError> {
        let encrypted_token = crypto.encrypt(&payload.token);

        let user = sqlx::query_as::<_, AppUser>(concat!(
            "UPDATE app_user
             SET discogs_username = $1, discogs_token = $2
             WHERE username = $3
             RETURNING ",
            crate::app_user_columns!()
        ))
        .bind(payload.discogs_username)
        .bind(encrypted_token)
        .bind(username)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;

        Ok(user.to_dto(None))
    }

    pub async fn reset_password(
        pool: &PgPool,
        _config: &Config,
        crypto: &CryptoService,
        payload: ResetPasswordRequestDto,
    ) -> Result<crate::models::user::UserResponseDto, AppError> {
        let username = payload.username.trim();
        if username.is_empty() {
            return Err(AppError::BadRequest("Username cannot be empty".to_string()));
        }

        let new_password = payload.new_password;
        if new_password.len() < 8 {
            return Err(AppError::BadRequest(
                "Password must be at least 8 characters long".to_string(),
            ));
        }

        // 1. Fetch user to verify credentials
        let user = sqlx::query_as::<_, AppUser>(concat!(
            "SELECT ",
            crate::app_user_columns!(),
            " FROM app_user WHERE username = $1"
        ))
        .bind(username)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;

        // 2. Verify identity:
        // Must either provide correct current_password OR correct discogs_token matching the user's stored token
        let verified_by_password = payload
            .current_password
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .is_some_and(|pw| bcrypt::verify(pw, &user.password).unwrap_or(false));

        let verified_by_discogs = payload
            .discogs_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .is_some_and(|provided| {
                user.discogs_token
                    .as_deref()
                    .and_then(|enc| crypto.decrypt(enc))
                    .is_some_and(|decrypted| decrypted == provided)
            });

        if !verified_by_password && !verified_by_discogs {
            return Err(AppError::Unauthorized(
                "Invalid verification credentials for password reset. A valid current password or matching Discogs verification token is required.".to_string(),
            ));
        }

        // 3. Hash new password
        let hashed_password = bcrypt::hash(&new_password, 10)
            .map_err(|e| AppError::Internal(format!("Failed to hash password: {e}")))?;

        // 4. Update password and optionally re-encrypt Discogs token
        let encrypted_token = payload
            .discogs_token
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .and_then(|t| crypto.encrypt(t.trim()))
            .or_else(|| user.discogs_token.clone());

        // Password reset also revokes all personal MCP tokens (#441).
        let mut tx = pool.begin().await.map_err(AppError::Database)?;
        let updated_user = sqlx::query_as::<_, AppUser>(concat!(
            "UPDATE app_user
             SET password = $1, discogs_token = $2
             WHERE id = $3
             RETURNING ",
            crate::app_user_columns!()
        ))
        .bind(hashed_password)
        .bind(encrypted_token)
        .bind(user.id)
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)?;
        crate::services::mcp_token_service::McpTokenService::revoke_all_on(&mut tx, user.id)
            .await?;
        tx.commit().await.map_err(AppError::Database)?;

        // Return user DTO without auto-login token to require explicit login
        Ok(updated_user.to_dto(None))
    }

    // ---------------------------------------------------------------------
    // Admin user management
    // ---------------------------------------------------------------------

    pub async fn list_users(pool: &PgPool) -> Result<Vec<UserAdminDto>, AppError> {
        let users = sqlx::query_as::<_, AppUser>(concat!(
            "SELECT ",
            crate::app_user_columns!(),
            " FROM app_user ORDER BY id ASC"
        ))
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)?;
        Ok(users.iter().map(AppUser::to_admin_dto).collect())
    }

    pub async fn create_user(
        pool: &PgPool,
        payload: CreateUserRequestDto,
    ) -> Result<UserAdminDto, AppError> {
        let username = payload.username.trim();
        if username.len() < 3 {
            return Err(AppError::BadRequest(
                "Username must be at least 3 characters long".to_string(),
            ));
        }
        if payload.password.len() < 8 {
            return Err(AppError::BadRequest(
                "Password must be at least 8 characters long".to_string(),
            ));
        }

        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM app_user WHERE username = $1)")
                .bind(username)
                .fetch_one(pool)
                .await
                .map_err(AppError::Database)?;
        if exists {
            return Err(AppError::Conflict("Username already taken".to_string()));
        }

        let hashed_password = bcrypt::hash(&payload.password, 10)
            .map_err(|e| AppError::Internal(format!("Failed to hash password: {e}")))?;

        let user = sqlx::query_as::<_, AppUser>(concat!(
            "INSERT INTO app_user (username, password, is_admin, is_active)
             VALUES ($1, $2, $3, TRUE)
             RETURNING ",
            crate::app_user_columns!()
        ))
        .bind(username)
        .bind(hashed_password)
        .bind(payload.is_admin)
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)?;

        Ok(user.to_admin_dto())
    }

    pub async fn update_user(
        pool: &PgPool,
        acting_admin_id: i64,
        target_id: i64,
        payload: UpdateUserRequestDto,
    ) -> Result<UserAdminDto, AppError> {
        // Serialize with other admin mutations so the last-admin check cannot race.
        let mut tx = pool.begin().await.map_err(AppError::Database)?;
        let active_admin_count = Self::lock_admins_and_count(&mut tx).await?;
        let target = Self::fetch_by_id_on(&mut tx, target_id).await?;

        // Username change: validate and enforce uniqueness (excluding the target itself).
        let final_username = match payload.username.as_deref().map(str::trim) {
            Some(name) if !name.is_empty() => {
                if name.len() < 3 {
                    return Err(AppError::BadRequest(
                        "Username must be at least 3 characters long".to_string(),
                    ));
                }
                if name != target.username {
                    let taken: bool = sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM app_user WHERE username = $1 AND id <> $2)",
                    )
                    .bind(name)
                    .bind(target_id)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(AppError::Database)?;
                    if taken {
                        return Err(AppError::Conflict("Username already taken".to_string()));
                    }
                }
                name.to_string()
            }
            _ => target.username.clone(),
        };

        let final_is_admin = payload.is_admin.unwrap_or(target.is_admin);
        if final_username != target.username {
            // Renaming yourself would invalidate your own token (JWT subject) → force re-login.
            Self::ensure_not_self(acting_admin_id, target_id, "rename")?;
        }
        if target.is_admin && !final_is_admin {
            Self::ensure_not_self(
                acting_admin_id,
                target_id,
                "remove administrator rights from",
            )?;
            Self::ensure_not_last_active_admin(&target, active_admin_count)?;
        }

        let updated = sqlx::query_as::<_, AppUser>(concat!(
            "UPDATE app_user SET username = $1, is_admin = $2 WHERE id = $3 RETURNING ",
            crate::app_user_columns!()
        ))
        .bind(final_username)
        .bind(final_is_admin)
        .bind(target_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)?;

        tx.commit().await.map_err(AppError::Database)?;

        Ok(updated.to_admin_dto())
    }

    /// Block (`active = false`) or unblock (`active = true`) a user.
    pub async fn set_active(
        pool: &PgPool,
        acting_admin_id: i64,
        target_id: i64,
        active: bool,
    ) -> Result<(), AppError> {
        let mut tx = pool.begin().await.map_err(AppError::Database)?;
        let active_admin_count = Self::lock_admins_and_count(&mut tx).await?;
        let target = Self::fetch_by_id_on(&mut tx, target_id).await?;
        if !active {
            Self::ensure_not_self(acting_admin_id, target_id, "block")?;
            Self::ensure_not_last_active_admin(&target, active_admin_count)?;
        }

        sqlx::query("UPDATE app_user SET is_active = $1 WHERE id = $2")
            .bind(active)
            .bind(target_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;
        tx.commit().await.map_err(AppError::Database)?;
        Ok(())
    }

    /// Admin-side password reset: no old password required.
    pub async fn admin_reset_password(
        pool: &PgPool,
        target_id: i64,
        new_password: &str,
    ) -> Result<(), AppError> {
        if new_password.len() < 8 {
            return Err(AppError::BadRequest(
                "Password must be at least 8 characters long".to_string(),
            ));
        }
        let hashed_password = bcrypt::hash(new_password, 10)
            .map_err(|e| AppError::Internal(format!("Failed to hash password: {e}")))?;

        let mut tx = pool.begin().await.map_err(AppError::Database)?;
        let result = sqlx::query("UPDATE app_user SET password = $1 WHERE id = $2")
            .bind(hashed_password)
            .bind(target_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;
        if result.rows_affected() == 0 {
            return Err(AppError::NotFound("User not found".to_string()));
        }
        crate::services::mcp_token_service::McpTokenService::revoke_all_on(&mut tx, target_id)
            .await?;
        tx.commit().await.map_err(AppError::Database)?;
        Ok(())
    }

    /// Permanently deletes a user and all of their data.
    pub async fn delete_user(
        pool: &PgPool,
        acting_admin_id: i64,
        target_id: i64,
        confirm_username: &str,
    ) -> Result<(), AppError> {
        // Everything runs in one transaction; on any failure nothing is deleted.
        let mut tx = pool.begin().await.map_err(AppError::Database)?;
        let active_admin_count = Self::lock_admins_and_count(&mut tx).await?;
        let target = Self::fetch_by_id_on(&mut tx, target_id).await?;

        Self::ensure_not_self(acting_admin_id, target_id, "delete")?;
        Self::ensure_not_last_active_admin(&target, active_admin_count)?;

        if confirm_username.trim() != target.username {
            return Err(AppError::BadRequest(
                "Confirmation does not match the username".to_string(),
            ));
        }

        // The user's own collection and listening history (also cascade, but explicit here).
        sqlx::query("DELETE FROM collection_item WHERE user_id = $1")
            .bind(target_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;
        sqlx::query("DELETE FROM listen_event WHERE user_id = $1")
            .bind(target_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;

        // Manual records owned by the user live in the shared record_cache and may be
        // referenced from other users' tables. Remove those references, then the records.
        for statement in [
            "DELETE FROM want_to_have_item WHERE record_id IN (SELECT id FROM record_cache WHERE owner_id = $1)",
            "DELETE FROM collection_item WHERE record_id IN (SELECT id FROM record_cache WHERE owner_id = $1)",
            "DELETE FROM listen_event WHERE record_id IN (SELECT id FROM record_cache WHERE owner_id = $1)",
            "DELETE FROM record_genres WHERE record_id IN (SELECT id FROM record_cache WHERE owner_id = $1)",
            "DELETE FROM record_cache WHERE owner_id = $1",
        ] {
            sqlx::query(statement)
                .bind(target_id)
                .execute(&mut *tx)
                .await
                .map_err(AppError::Database)?;
        }

        // Remaining user-owned rows (storage, label photos, want-to-have, AI connections,
        // manual aliases) are removed by their own ON DELETE CASCADE constraints.
        let result = sqlx::query("DELETE FROM app_user WHERE id = $1")
            .bind(target_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;
        if result.rows_affected() == 0 {
            return Err(AppError::NotFound("User not found".to_string()));
        }

        tx.commit().await.map_err(AppError::Database)?;
        Ok(())
    }
}
