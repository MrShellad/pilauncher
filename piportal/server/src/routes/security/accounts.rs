use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use chrono::Utc;
use serde::Deserialize;

use crate::{
    auth::{AdminIdentity, hash_password, verify_password, write_audit_log},
    db::parse_dt,
    domain::AdminUserDto,
    error::{AppError, AppResult},
    state::AppState,
};

// ============================================================================
// Password & Admin Account Management
// ============================================================================

#[derive(Deserialize)]
pub(super) struct ChangePasswordRequest {
    current_password: String,
    new_password: String,
    revoke_other_sessions: Option<bool>,
}

pub(super) async fn change_password(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Json(req): Json<ChangePasswordRequest>,
) -> AppResult<StatusCode> {
    admin.require_session_admin()?;
    if req.new_password.len() < 8 || req.new_password.len() > 128 {
        return Err(AppError::BadRequest("新密码长度需在 8 到 128 位之间".to_owned()));
    }

    let row: Option<(String,)> =
        sqlx::query_as("SELECT password_hash FROM admin_users WHERE id = ? LIMIT 1")
            .bind(&admin.user_id)
            .fetch_optional(&state.pool)
            .await?;
    let (current_hash,) = row.ok_or_else(|| AppError::NotFound("账号不存在".to_owned()))?;
    if !verify_password(&req.current_password, &current_hash) {
        return Err(AppError::BadRequest("当前密码不正确".to_owned()));
    }

    let next_hash = hash_password(&req.new_password)?;
    sqlx::query("UPDATE admin_users SET password_hash = ? WHERE id = ?")
        .bind(&next_hash)
        .bind(&admin.user_id)
        .execute(&state.pool)
        .await?;

    if req.revoke_other_sessions.unwrap_or(true) {
        sqlx::query("DELETE FROM admin_sessions WHERE user_id = ? AND token_hash != ?")
            .bind(&admin.user_id)
            .bind(&admin.token_hash)
            .execute(&state.pool)
            .await?;
    }

    write_audit_log(
        &state.pool,
        &admin.username,
        "change_password",
        "admin_user",
        &admin.user_id,
        "修改管理员登录密码",
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn list_admin_users(
    State(state): State<AppState>,
    admin: AdminIdentity,
) -> AppResult<Json<Vec<AdminUserDto>>> {
    admin.require_session_admin()?;
    let now_iso = Utc::now().to_rfc3339();

    let rows: Vec<(String, String, String, String, i64)> = sqlx::query_as(
        r#"
        SELECT u.id, u.username, u.role, u.created_at,
               (SELECT COUNT(*) FROM admin_sessions s WHERE s.user_id = u.id AND s.expires_at > ?)
        FROM admin_users u
        ORDER BY u.created_at ASC
        "#,
    )
    .bind(&now_iso)
    .fetch_all(&state.pool)
    .await?;

    let items = rows
        .into_iter()
        .map(|(id, username, role, created_at, active_sessions)| AdminUserDto {
            id,
            username,
            role,
            active_sessions,
            created_at: parse_dt(&created_at),
        })
        .collect();

    Ok(Json(items))
}

#[derive(Deserialize)]
pub(super) struct CreateAdminUserRequest {
    username: String,
    password: String,
    role: String,
}

pub(super) async fn create_admin_user(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Json(req): Json<CreateAdminUserRequest>,
) -> AppResult<Json<AdminUserDto>> {
    admin.require_owner()?;

    let username = req.username.trim();
    if username.len() < 3
        || username.len() > 32
        || !username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Err(AppError::BadRequest(
            "用户名需为 3~32 位字母、数字或 _ - .".to_owned(),
        ));
    }
    if req.password.len() < 8 || req.password.len() > 128 {
        return Err(AppError::BadRequest("初始密码长度需在 8 到 128 位之间".to_owned()));
    }
    let role = req.role.trim().to_ascii_lowercase();
    if !matches!(role.as_str(), "owner" | "maintainer" | "viewer") {
        return Err(AppError::BadRequest(
            "角色仅支持 owner / maintainer / viewer".to_owned(),
        ));
    }

    let id = uuid::Uuid::new_v4().to_string();
    let hash = hash_password(&req.password)?;
    let now = Utc::now();

    sqlx::query(
        "INSERT INTO admin_users (id, username, password_hash, role, created_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(username)
    .bind(&hash)
    .bind(&role)
    .bind(now.to_rfc3339())
    .execute(&state.pool)
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(db_err) if db_err.is_unique_violation() => {
            AppError::Conflict("该管理员用户名已存在".to_owned())
        }
        other => AppError::Database(other),
    })?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "create_admin_user",
        "admin_user",
        &id,
        &format!("新建管理员账号 {username} (role={role})"),
    )
    .await;

    Ok(Json(AdminUserDto {
        id,
        username: username.to_owned(),
        role,
        active_sessions: 0,
        created_at: now,
    }))
}

#[derive(Deserialize)]
pub(super) struct UpdateAdminRoleRequest {
    role: String,
}

pub(super) async fn update_admin_role(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
    Json(req): Json<UpdateAdminRoleRequest>,
) -> AppResult<StatusCode> {
    admin.require_owner()?;
    let next_role = req.role.trim().to_ascii_lowercase();
    if !matches!(next_role.as_str(), "owner" | "maintainer" | "viewer") {
        return Err(AppError::BadRequest(
            "角色仅支持 owner / maintainer / viewer".to_owned(),
        ));
    }

    let target: Option<(String, String)> =
        sqlx::query_as("SELECT username, role FROM admin_users WHERE id = ? LIMIT 1")
            .bind(&id)
            .fetch_optional(&state.pool)
            .await?;
    let (target_username, prev_role) =
        target.ok_or_else(|| AppError::NotFound("管理员账号不存在".to_owned()))?;

    if prev_role == "owner" && next_role != "owner" {
        let (owner_count,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM admin_users WHERE role = 'owner'")
                .fetch_one(&state.pool)
                .await?;
        if owner_count <= 1 {
            return Err(AppError::BadRequest("系统至少需要保留一位 owner 管理员".to_owned()));
        }
    }

    sqlx::query("UPDATE admin_users SET role = ? WHERE id = ?")
        .bind(&next_role)
        .bind(&id)
        .execute(&state.pool)
        .await?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "update_admin_role",
        "admin_user",
        &id,
        &format!("调整管理员 {target_username} 角色：{prev_role} -> {next_role}"),
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn delete_admin_user(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    admin.require_owner()?;
    if id == admin.user_id {
        return Err(AppError::BadRequest("不能删除当前正在登录的管理员账号".to_owned()));
    }

    let target: Option<(String, String)> =
        sqlx::query_as("SELECT username, role FROM admin_users WHERE id = ? LIMIT 1")
            .bind(&id)
            .fetch_optional(&state.pool)
            .await?;
    let (target_username, target_role) =
        target.ok_or_else(|| AppError::NotFound("管理员账号不存在".to_owned()))?;

    if target_role == "owner" {
        let (owner_count,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM admin_users WHERE role = 'owner'")
                .fetch_one(&state.pool)
                .await?;
        if owner_count <= 1 {
            return Err(AppError::BadRequest("不能删除最后一位 owner 管理员".to_owned()));
        }
    }

    sqlx::query("DELETE FROM admin_users WHERE id = ?")
        .bind(&id)
        .execute(&state.pool)
        .await?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "delete_admin_user",
        "admin_user",
        &id,
        &format!("删除管理员账号 {target_username}"),
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

