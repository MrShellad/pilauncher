use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use chrono::Utc;
use serde::Serialize;

use crate::{
    auth::{AdminIdentity, write_audit_log},
    config::{generate_random_entry_code, persist_entry_code},
    db::parse_dt,
    domain::AdminSessionDto,
    error::{AppError, AppResult},
    routes::webhooks::dispatch_webhook_event,
    state::AppState,
};

// ============================================================================
// Active Sessions & Entry Code Rotation
// ============================================================================

pub(super) async fn list_sessions(
    State(state): State<AppState>,
    admin: AdminIdentity,
) -> AppResult<Json<Vec<AdminSessionDto>>> {
    admin.require_session_admin()?;
    let now_iso = Utc::now().to_rfc3339();

    type SessRow = (
        String,
        String,
        String,
        String,
        String,
        Option<String>,
        String,
        Option<String>,
        String,
    );

    let rows: Vec<SessRow> = if admin.role == "owner" {
        sqlx::query_as(
            r#"
            SELECT s.id, s.user_id, u.username, u.role, s.token_hash, s.user_agent,
                   s.created_at, s.last_seen_at, s.expires_at
            FROM admin_sessions s
            INNER JOIN admin_users u ON u.id = s.user_id
            WHERE s.expires_at > ?
            ORDER BY COALESCE(s.last_seen_at, s.created_at) DESC
            "#,
        )
        .bind(&now_iso)
        .fetch_all(&state.pool)
        .await?
    } else {
        sqlx::query_as(
            r#"
            SELECT s.id, s.user_id, u.username, u.role, s.token_hash, s.user_agent,
                   s.created_at, s.last_seen_at, s.expires_at
            FROM admin_sessions s
            INNER JOIN admin_users u ON u.id = s.user_id
            WHERE s.user_id = ? AND s.expires_at > ?
            ORDER BY COALESCE(s.last_seen_at, s.created_at) DESC
            "#,
        )
        .bind(&admin.user_id)
        .bind(&now_iso)
        .fetch_all(&state.pool)
        .await?
    };

    let items = rows
        .into_iter()
        .map(
            |(id, user_id, username, role, tok_hash, user_agent, created_at, last_seen_at, expires_at)| {
                AdminSessionDto {
                    id,
                    user_id,
                    username,
                    role,
                    user_agent,
                    is_current: tok_hash == admin.token_hash,
                    created_at: parse_dt(&created_at),
                    last_seen_at: last_seen_at.as_deref().map(parse_dt),
                    expires_at: parse_dt(&expires_at),
                }
            },
        )
        .collect();

    Ok(Json(items))
}

pub(super) async fn revoke_session(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    admin.require_session_admin()?;

    let row: Option<(String, String)> =
        sqlx::query_as("SELECT user_id, token_hash FROM admin_sessions WHERE id = ? LIMIT 1")
            .bind(&id)
            .fetch_optional(&state.pool)
            .await?;
    let (owner_user_id, tok_hash) =
        row.ok_or_else(|| AppError::NotFound("会话不存在或已过期".to_owned()))?;

    if owner_user_id != admin.user_id && admin.role != "owner" {
        return Err(AppError::Forbidden);
    }
    if tok_hash == admin.token_hash {
        return Err(AppError::BadRequest("不能通过此接口注销当前会话，请点击右上角退出".to_owned()));
    }

    sqlx::query("DELETE FROM admin_sessions WHERE id = ?")
        .bind(&id)
        .execute(&state.pool)
        .await?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "revoke_session",
        "admin_session",
        &id,
        "强制下线管理员登录会话",
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub(super) struct RevokeOthersResponse {
    revoked_count: u64,
}

pub(super) async fn revoke_other_sessions(
    State(state): State<AppState>,
    admin: AdminIdentity,
) -> AppResult<Json<RevokeOthersResponse>> {
    admin.require_session_admin()?;

    let res = if admin.role == "owner" {
        sqlx::query("DELETE FROM admin_sessions WHERE token_hash != ?")
            .bind(&admin.token_hash)
            .execute(&state.pool)
            .await?
    } else {
        sqlx::query("DELETE FROM admin_sessions WHERE user_id = ? AND token_hash != ?")
            .bind(&admin.user_id)
            .bind(&admin.token_hash)
            .execute(&state.pool)
            .await?
    };

    write_audit_log(
        &state.pool,
        &admin.username,
        "revoke_other_sessions",
        "admin_session",
        &admin.user_id,
        &format!("一键注销其余 {} 个活跃会话", res.rows_affected()),
    )
    .await;

    Ok(Json(RevokeOthersResponse {
        revoked_count: res.rows_affected(),
    }))
}

#[derive(Serialize)]
pub(super) struct EntryCodeInfoResponse {
    code_preview: String,
    entry_path: String,
    full_url: String,
    env_locked: bool,
}

pub(super) async fn get_entry_code_info(
    State(state): State<AppState>,
    admin: AdminIdentity,
) -> AppResult<Json<EntryCodeInfoResponse>> {
    admin.require_owner()?;
    let code = state.current_entry_code();
    let preview = if code.len() > 8 {
        format!("{}••••{}", &code[..4], &code[code.len() - 4..])
    } else {
        "••••••••".to_owned()
    };
    let web_url = state.config.web_public_url.trim_end_matches('/');
    Ok(Json(EntryCodeInfoResponse {
        code_preview: preview,
        entry_path: format!("/m/{code}"),
        full_url: format!("{web_url}/m/{code}"),
        env_locked: state.config.admin_entry_env_locked,
    }))
}

#[derive(Serialize)]
pub(super) struct RotateEntryCodeResponse {
    code: String,
    entry_path: String,
    full_url: String,
}

pub(super) async fn rotate_entry_code(
    State(state): State<AppState>,
    admin: AdminIdentity,
) -> AppResult<Json<RotateEntryCodeResponse>> {
    admin.require_owner()?;
    if state.config.admin_entry_env_locked {
        return Err(AppError::BadRequest(
            "当前通过环境变量 PIPORTAL_ADMIN_ENTRY_CODE 锁定了入口码，请修改环境变量后重启轮换".to_owned(),
        ));
    }

    let next_code = generate_random_entry_code(24);
    persist_entry_code(&state.config.admin_entry_file, &next_code);
    state.set_entry_code(next_code.clone());

    write_audit_log(
        &state.pool,
        &admin.username,
        "rotate_entry_code",
        "security",
        "admin_entry_code",
        "轮换隐藏管理后台随机入口码",
    )
    .await;
    dispatch_webhook_event(
        state.clone(),
        "security.alert",
        "管理后台随机入口码已轮换".to_owned(),
        format!("管理员 @{} 已在线轮换隐藏后台入口码，旧地址已失效。", admin.username),
        serde_json::json!({ "actor": admin.username, "action": "rotate_entry_code" }),
    );

    let web_url = state.config.web_public_url.trim_end_matches('/');
    Ok(Json(RotateEntryCodeResponse {
        entry_path: format!("/m/{next_code}"),
        full_url: format!("{web_url}/m/{next_code}"),
        code: next_code,
    }))
}

