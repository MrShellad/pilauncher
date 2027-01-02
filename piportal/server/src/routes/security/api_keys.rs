use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::{Duration, Utc};
use serde::Deserialize;

use crate::{
    auth::{AdminIdentity, CI_KEY_PREFIX, hash_session_token, write_audit_log},
    config::generate_random_entry_code,
    db::parse_dt,
    domain::{ApiKeyDto, AuditLogItemDto, AuditLogListResponse, CreatedApiKeyResponse},
    error::{AppError, AppResult},
    routes::webhooks::dispatch_webhook_event,
    state::AppState,
};

const VALID_SCOPES: &[&str] = &[
    "releases:read",
    "releases:write",
    "releases:publish",
    "artifacts:upload",
];

// ============================================================================
// CI/CD Scoped Release API Keys
// ============================================================================

pub(super) async fn list_api_keys(
    State(state): State<AppState>,
    admin: AdminIdentity,
) -> AppResult<Json<Vec<ApiKeyDto>>> {
    admin.require_session_admin()?;

    type KeyRow = (
        String,
        String,
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        i64,
        String,
    );

    let rows: Vec<KeyRow> = sqlx::query_as(
        r#"
        SELECT id, name, key_prefix, scopes_json, created_by, last_used_at, expires_at, revoked, created_at
        FROM admin_api_keys
        ORDER BY revoked ASC, created_at DESC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    let items = rows
        .into_iter()
        .map(
            |(id, name, key_prefix, scopes_json, created_by, last_used_at, expires_at, revoked, created_at)| {
                ApiKeyDto {
                    id,
                    name,
                    key_prefix,
                    scopes: serde_json::from_str(&scopes_json).unwrap_or_default(),
                    created_by,
                    last_used_at: last_used_at.as_deref().map(parse_dt),
                    expires_at: expires_at.as_deref().map(parse_dt),
                    revoked: revoked != 0,
                    created_at: parse_dt(&created_at),
                }
            },
        )
        .collect();

    Ok(Json(items))
}

#[derive(Deserialize)]
pub(super) struct CreateApiKeyRequest {
    name: String,
    scopes: Vec<String>,
    expires_in_days: Option<i64>,
}

pub(super) async fn create_api_key(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Json(req): Json<CreateApiKeyRequest>,
) -> AppResult<Json<CreatedApiKeyResponse>> {
    admin.require_owner()?;

    let name = req.name.trim();
    if name.is_empty() || name.len() > 80 {
        return Err(AppError::BadRequest("Token 名称不能为空且不超过 80 字".to_owned()));
    }

    let mut clean_scopes: Vec<String> = req
        .scopes
        .into_iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| VALID_SCOPES.contains(&s.as_str()))
        .collect();
    clean_scopes.sort();
    clean_scopes.dedup();

    if clean_scopes.is_empty() {
        return Err(AppError::BadRequest(
            "至少选择一个有效权限作用域（releases:read / releases:write / artifacts:upload / releases:publish）".to_owned(),
        ));
    }

    let secret = generate_random_entry_code(32);
    let plaintext = format!("{CI_KEY_PREFIX}{secret}");
    let key_prefix = format!("{CI_KEY_PREFIX}{}...", &secret[..8]);
    let key_hash = hash_session_token(&plaintext);

    let now = Utc::now();
    let expires_at = req
        .expires_in_days
        .filter(|d| *d > 0)
        .map(|d| now + Duration::days(d.min(3650)));

    let id = uuid::Uuid::new_v4().to_string();
    let scopes_json =
        serde_json::to_string(&clean_scopes).map_err(|e| AppError::Internal(e.to_string()))?;

    sqlx::query(
        r#"
        INSERT INTO admin_api_keys
            (id, name, key_prefix, key_hash, scopes_json, created_by, last_used_at, expires_at, revoked, created_at)
        VALUES (?, ?, ?, ?, ?, ?, NULL, ?, 0, ?)
        "#,
    )
    .bind(&id)
    .bind(name)
    .bind(&key_prefix)
    .bind(&key_hash)
    .bind(&scopes_json)
    .bind(&admin.username)
    .bind(expires_at.map(|d| d.to_rfc3339()))
    .bind(now.to_rfc3339())
    .execute(&state.pool)
    .await?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "create_api_key",
        "api_key",
        &id,
        &format!("签发 CI/CD 发版 Token「{name}」({key_prefix}, scopes={})", clean_scopes.join(",")),
    )
    .await;
    dispatch_webhook_event(
        state.clone(),
        "security.alert",
        format!("新签发 CI/CD 发版 Token「{name}」"),
        format!("管理员 @{} 签发了前缀为 {key_prefix} 的发版 Token，作用域：{}", admin.username, clean_scopes.join(", ")),
        serde_json::json!({ "actor": admin.username, "key_prefix": key_prefix }),
    );

    Ok(Json(CreatedApiKeyResponse {
        key: ApiKeyDto {
            id,
            name: name.to_owned(),
            key_prefix,
            scopes: clean_scopes,
            created_by: admin.username,
            last_used_at: None,
            expires_at,
            revoked: false,
            created_at: now,
        },
        plaintext_token: plaintext,
    }))
}

pub(super) async fn revoke_api_key(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    admin.require_owner()?;

    let res = sqlx::query("UPDATE admin_api_keys SET revoked = 1 WHERE id = ?")
        .bind(&id)
        .execute(&state.pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("API Key 不存在".to_owned()));
    }

    write_audit_log(
        &state.pool,
        &admin.username,
        "revoke_api_key",
        "api_key",
        &id,
        "吊销 CI/CD 发版 Token",
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn delete_api_key(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    admin.require_owner()?;

    sqlx::query("DELETE FROM admin_api_keys WHERE id = ?")
        .bind(&id)
        .execute(&state.pool)
        .await?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "delete_api_key",
        "api_key",
        &id,
        "删除 CI/CD 发版 Token 记录",
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

// ============================================================================
// Filterable Audit Logs
// ============================================================================

#[derive(Deserialize)]
pub(super) struct AuditLogQuery {
    action: Option<String>,
    target_type: Option<String>,
    actor: Option<String>,
    q: Option<String>,
    limit: Option<i64>,
}

pub(super) async fn list_audit_logs(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Query(query): Query<AuditLogQuery>,
) -> AppResult<Json<AuditLogListResponse>> {
    admin.require_session_admin()?;
    let limit = query.limit.unwrap_or(150).clamp(1, 500);

    let rows: Vec<(String, String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT id, actor_username, action, target_type, target_id, detail, created_at FROM admin_audit_logs ORDER BY created_at DESC LIMIT 1000",
    )
    .fetch_all(&state.pool)
    .await?;

    let action_f = query.action.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let target_f = query
        .target_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let actor_f = query
        .actor
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let q_f = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);

    let filtered: Vec<AuditLogItemDto> = rows
        .into_iter()
        .filter(|r| {
            if let Some(a) = action_f
                && !r.2.eq_ignore_ascii_case(a)
            {
                return false;
            }
            if let Some(t) = target_f
                && !r.3.eq_ignore_ascii_case(t)
            {
                return false;
            }
            if let Some(ref ac) = actor_f
                && !r.1.to_ascii_lowercase().contains(ac)
            {
                return false;
            }
            if let Some(ref kw) = q_f {
                let hay = format!("{} {} {} {} {}", r.1, r.2, r.3, r.4, r.5).to_ascii_lowercase();
                if !hay.contains(kw) {
                    return false;
                }
            }
            true
        })
        .map(|r| AuditLogItemDto {
            id: r.0,
            actor_username: r.1,
            action: r.2,
            target_type: r.3,
            target_id: r.4,
            detail: r.5,
            created_at: parse_dt(&r.6),
        })
        .collect();

    let total = filtered.len() as i64;
    let items = filtered.into_iter().take(limit as usize).collect();

    Ok(Json(AuditLogListResponse { total, items }))
}
