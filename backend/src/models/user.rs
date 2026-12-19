use serde::{Deserialize, Serialize};
pub use vinyl_api_types::user::{LoginRequestDto, UserResponseDto};

/// Column list for `AppUser`. Expand with `concat!` so every SQL statement stays a literal
/// (`sqlx` 0.9 rejects runtime-built SQL strings).
#[macro_export]
macro_rules! app_user_columns {
    () => {
        "id, username, password, discogs_username, discogs_token, roon_host, roon_port, roon_zone_id, roon_zone_name, roon_token, is_admin, is_active, webauthn_user_id"
    };
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AppUser {
    pub id: i64,
    pub username: String,
    pub password: String,
    pub discogs_username: Option<String>,
    pub discogs_token: Option<String>,
    pub roon_host: Option<String>,
    pub roon_port: Option<i32>,
    pub roon_zone_id: Option<String>,
    pub roon_zone_name: Option<String>,
    pub roon_token: Option<String>,
    pub is_admin: bool,
    pub is_active: bool,
    /// Immutable WebAuthn user handle (`user.id`); never contains personal data.
    pub webauthn_user_id: sqlx::types::Uuid,
}

#[derive(Debug, Deserialize)]
pub struct RegisterRequestDto {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateUserRequestDto {
    pub username: String,
    pub password: String,
    #[serde(default, alias = "isAdmin", alias = "is_admin")]
    pub is_admin: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateUserRequestDto {
    pub username: Option<String>,
    #[serde(default, alias = "isAdmin", alias = "is_admin")]
    pub is_admin: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct AdminResetPasswordRequestDto {
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct DeleteUserRequestDto {
    #[serde(alias = "confirmUsername", alias = "confirm_username")]
    pub confirm_username: String,
}

/// Admin view of a user – never contains password or token material.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserAdminDto {
    pub id: i64,
    pub username: String,
    pub is_admin: bool,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupStatusDto {
    pub needs_setup: bool,
}

#[derive(Debug, Deserialize)]
pub struct ResetPasswordRequestDto {
    pub username: String,
    #[serde(alias = "newPassword", alias = "new_password")]
    pub new_password: String,
    #[serde(alias = "discogsToken", alias = "discogs_token")]
    pub discogs_token: Option<String>,
    #[serde(alias = "currentPassword", alias = "current_password")]
    pub current_password: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateDiscogsRequestDto {
    pub token: String,
    #[serde(alias = "discogsUsername", alias = "discogs_username")]
    pub discogs_username: Option<String>,
    pub password: Option<String>,
}

impl AppUser {
    pub fn to_dto(&self, token: Option<String>) -> UserResponseDto {
        let roon_paired = self
            .roon_token
            .as_ref()
            .map(|t| !t.trim().is_empty())
            .unwrap_or(false);

        let has_discogs_token = self
            .discogs_token
            .as_ref()
            .map(|t| !t.trim().is_empty())
            .unwrap_or(false);

        UserResponseDto {
            id: self.id,
            username: self.username.clone(),
            is_admin: self.is_admin,
            is_active: self.is_active,
            discogs_username: self.discogs_username.clone(),
            token,
            roon_host: self.roon_host.clone(),
            roon_port: self.roon_port,
            roon_zone_id: self.roon_zone_id.clone(),
            roon_zone_name: self.roon_zone_name.clone(),
            roon_paired: Some(roon_paired),
            has_discogs_token: Some(has_discogs_token),
        }
    }

    pub fn to_admin_dto(&self) -> UserAdminDto {
        UserAdminDto {
            id: self.id,
            username: self.username.clone(),
            is_admin: self.is_admin,
            is_active: self.is_active,
        }
    }
}
