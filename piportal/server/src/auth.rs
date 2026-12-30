use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};
use axum::extract::FromRequestParts;
use axum::http::{header::AUTHORIZATION, request::Parts};
use axum_extra::extract::CookieJar;
use chrono::{Duration, Utc};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;

use crate::{
    error::{AppError, AppResult},
    state::AppState,
};

pub const SESSION_COOKIE_NAME: &str = "piportal_session";

#[derive(Debug, Clone)]
pub struct AdminIdentity {
    pub user_id: String,
    pub username: String,
    pub role: String,
    pub token_hash: String,
}

pub fn hash_password(plain: &str) -> AppResult<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(plain.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(format!("password hash failed: {e}")))
}

pub fn verify_password(plain: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(plain.as_bytes(), &parsed)
        .is_ok()
}

pub fn hash_session_token(raw_token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw_token.as_bytes());
    hex::encode(hasher.finalize())
}

pub async fn create_session(
    pool: &SqlitePool,
    user_id: &str,
    ttl_hours: i64,
) -> AppResult<String> {
    let raw_token = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
    let token_hash = hash_session_token(&raw_token);
    let now = Utc::now();
    let expires_at = now + Duration::hours(ttl_hours);

    sqlx::query(
        "INSERT INTO admin_sessions (id, user_id, token_hash, expires_at, created_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(user_id)
    .bind(&token_hash)
    .bind(expires_at.to_rfc3339())
    .bind(now.to_rfc3339())
    .execute(pool)
    .await?;

    Ok(raw_token)
}

pub async fn write_audit_log(
    pool: &SqlitePool,
    actor: &str,
    action: &str,
    target_type: &str,
    target_id: &str,
    detail: &str,
) {
    let res = sqlx::query(
        "INSERT INTO admin_audit_logs (id, actor_username, action, target_type, target_id, detail, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(actor)
    .bind(action)
    .bind(target_type)
    .bind(target_id)
    .bind(detail)
    .bind(Utc::now().to_rfc3339())
    .execute(pool)
    .await;

    if let Err(err) = res {
        tracing::warn!(error = %err, "failed to record admin audit log");
    }
}

impl FromRequestParts<AppState> for AdminIdentity {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let mut raw_token: Option<String> = None;

        if let Some(auth_val) = parts.headers.get(AUTHORIZATION).and_then(|v| v.to_str().ok())
            && let Some(stripped) = auth_val.strip_prefix("Bearer ")
        {
            let token = stripped.trim();
            if !token.is_empty() {
                raw_token = Some(token.to_owned());
            }
        }

        if raw_token.is_none() {
            let jar = CookieJar::from_headers(&parts.headers);
            if let Some(cookie) = jar.get(SESSION_COOKIE_NAME) {
                raw_token = Some(cookie.value().to_owned());
            }
        }

        let token = raw_token.ok_or(AppError::Unauthorized)?;
        let token_hash = hash_session_token(&token);
        let now_iso = Utc::now().to_rfc3339();

        let row: Option<(String, String, String)> = sqlx::query_as(
            r#"
            SELECT u.id, u.username, u.role
            FROM admin_sessions s
            INNER JOIN admin_users u ON u.id = s.user_id
            WHERE s.token_hash = ? AND s.expires_at > ?
            LIMIT 1
            "#,
        )
        .bind(&token_hash)
        .bind(&now_iso)
        .fetch_optional(&state.pool)
        .await?;

        let (user_id, username, role) = row.ok_or(AppError::Unauthorized)?;

        Ok(AdminIdentity {
            user_id,
            username,
            role,
            token_hash,
        })
    }
}
