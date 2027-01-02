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
pub const CI_KEY_PREFIX: &str = "pip_ci_";

#[derive(Debug, Clone)]
pub struct AdminIdentity {
    pub user_id: String,
    pub username: String,
    pub role: String, // "owner" | "maintainer" | "viewer" | "ci_token"
    pub token_hash: String,
    pub is_api_key: bool,
    pub scopes: Vec<String>,
}

impl AdminIdentity {
    pub fn require_session_admin(&self) -> AppResult<()> {
        if self.is_api_key {
            return Err(AppError::Forbidden);
        }
        Ok(())
    }

    pub fn require_owner(&self) -> AppResult<()> {
        if self.is_api_key || self.role != "owner" {
            return Err(AppError::Forbidden);
        }
        Ok(())
    }

    pub fn require_write(&self, scope: &str) -> AppResult<()> {
        if self.is_api_key {
            if self.scopes.iter().any(|s| s == scope || s == "*") {
                return Ok(());
            }
            return Err(AppError::Forbidden);
        }
        if matches!(self.role.as_str(), "owner" | "maintainer") {
            return Ok(());
        }
        Err(AppError::Forbidden)
    }

    pub fn require_read(&self, scope: &str) -> AppResult<()> {
        if self.is_api_key {
            if self
                .scopes
                .iter()
                .any(|s| s == scope || s == "releases:write" || s == "*")
            {
                return Ok(());
            }
            return Err(AppError::Forbidden);
        }
        Ok(())
    }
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
    user_agent: Option<&str>,
) -> AppResult<String> {
    let raw_token = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
    let token_hash = hash_session_token(&raw_token);
    let now = Utc::now();
    let now_iso = now.to_rfc3339();
    let expires_at = now + Duration::hours(ttl_hours);
    let clean_ua = user_agent
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(240).collect::<String>());

    sqlx::query(
        "INSERT INTO admin_sessions (id, user_id, token_hash, user_agent, last_seen_at, expires_at, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(user_id)
    .bind(&token_hash)
    .bind(&clean_ua)
    .bind(&now_iso)
    .bind(expires_at.to_rfc3339())
    .bind(&now_iso)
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
        let now_iso = Utc::now().to_rfc3339();

        // 1. Check scoped CI/CD API Key via `X-Api-Key` or `Authorization: Bearer pip_ci_...`
        let mut api_key_candidate: Option<String> = parts
            .headers
            .get("x-api-key")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);

        let bearer_token: Option<String> = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);

        if api_key_candidate.is_none()
            && let Some(ref b) = bearer_token
            && b.starts_with(CI_KEY_PREFIX)
        {
            api_key_candidate = Some(b.clone());
        }

        if let Some(raw_key) = api_key_candidate {
            let key_hash = hash_session_token(&raw_key);
            let row: Option<(String, String, String, Option<String>)> = sqlx::query_as(
                r#"
                SELECT id, name, scopes_json, expires_at
                FROM admin_api_keys
                WHERE key_hash = ? AND revoked = 0
                LIMIT 1
                "#,
            )
            .bind(&key_hash)
            .fetch_optional(&state.pool)
            .await?;

            let (id, name, scopes_json, expires_at) = row.ok_or(AppError::Unauthorized)?;
            if let Some(exp) = expires_at
                && exp <= now_iso
            {
                return Err(AppError::Unauthorized);
            }

            let scopes: Vec<String> = serde_json::from_str(&scopes_json).unwrap_or_default();
            let _ = sqlx::query("UPDATE admin_api_keys SET last_used_at = ? WHERE id = ?")
                .bind(&now_iso)
                .bind(&id)
                .execute(&state.pool)
                .await;

            return Ok(AdminIdentity {
                user_id: id,
                username: format!("ci:{name}"),
                role: "ci_token".to_owned(),
                token_hash: key_hash,
                is_api_key: true,
                scopes,
            });
        }

        // 2. Standard admin session via Bearer token or HttpOnly cookie
        let mut raw_token = bearer_token;
        if raw_token.is_none() {
            let jar = CookieJar::from_headers(&parts.headers);
            if let Some(cookie) = jar.get(SESSION_COOKIE_NAME) {
                raw_token = Some(cookie.value().to_owned());
            }
        }

        let token = raw_token.ok_or(AppError::Unauthorized)?;
        let token_hash = hash_session_token(&token);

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
        let _ = sqlx::query("UPDATE admin_sessions SET last_seen_at = ? WHERE token_hash = ?")
            .bind(&now_iso)
            .bind(&token_hash)
            .execute(&state.pool)
            .await;

        Ok(AdminIdentity {
            user_id,
            username,
            role,
            token_hash,
            is_api_key: false,
            scopes: vec!["*".to_owned()],
        })
    }
}
