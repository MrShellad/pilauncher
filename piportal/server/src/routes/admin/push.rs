use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{
    auth::{AdminIdentity, write_audit_log},
    db::load_push_messages,
    domain::{PushMessageDto, PushTargetRules},
    error::{AppError, AppResult},
    push::PushBroadcastEvent,
    state::AppState,
};

// ============================================================================
// Client Push Management
// ============================================================================

pub(super) async fn list_push_admin(
    State(state): State<AppState>,
    _admin: AdminIdentity,
) -> AppResult<Json<Vec<PushMessageDto>>> {
    Ok(Json(load_push_messages(&state.pool).await?))
}

#[derive(Deserialize)]
pub(super) struct UpsertPushRequest {
    title: String,
    body: String,
    kind: String,
    priority: String,
    action_label: Option<String>,
    action_url: Option<String>,
    dismissible: bool,
    status: String,
    target_rules: PushTargetRules,
    starts_at: Option<DateTime<Utc>>,
    expires_at: Option<DateTime<Utc>>,
    broadcast_immediately: Option<bool>,
}

pub(super) async fn create_push(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Json(req): Json<UpsertPushRequest>,
) -> AppResult<Json<PushMessageDto>> {
    if req.title.trim().is_empty() || req.body.trim().is_empty() {
        return Err(AppError::BadRequest("推送标题与正文不能为空".to_owned()));
    }
    let id = uuid::Uuid::new_v4().to_string();
    let now = Utc::now();
    let starts_at = req.starts_at.unwrap_or(now);
    let rules_json =
        serde_json::to_string(&req.target_rules).map_err(|e| AppError::Internal(e.to_string()))?;

    sqlx::query(
        r#"
        INSERT INTO push_messages
            (id, title, body, kind, priority, action_label, action_url, dismissible, status, target_rules_json, starts_at, expires_at, created_at)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(&id)
    .bind(req.title.trim())
    .bind(req.body.trim())
    .bind(&req.kind)
    .bind(&req.priority)
    .bind(&req.action_label)
    .bind(&req.action_url)
    .bind(i64::from(req.dismissible))
    .bind(&req.status)
    .bind(&rules_json)
    .bind(starts_at.to_rfc3339())
    .bind(req.expires_at.map(|d| d.to_rfc3339()))
    .bind(now.to_rfc3339())
    .execute(&state.pool)
    .await?;

    let dto = PushMessageDto {
        id: id.clone(),
        title: req.title.trim().to_owned(),
        body: req.body.trim().to_owned(),
        kind: req.kind,
        priority: req.priority,
        action_label: req.action_label,
        action_url: req.action_url,
        dismissible: req.dismissible,
        status: req.status.clone(),
        target_rules: req.target_rules,
        starts_at,
        expires_at: req.expires_at,
        created_at: now,
        impressions: 0,
        clicks: 0,
        dismissals: 0,
    };

    if req.status == "active" && req.broadcast_immediately.unwrap_or(true) {
        let receivers = state
            .push_hub
            .publish(PushBroadcastEvent::MessagePublished(Box::new(dto.clone())));
        tracing::info!(message_id = %id, receivers, "broadcasted client push message");
    }

    write_audit_log(
        &state.pool,
        &admin.username,
        "create_push",
        "push_message",
        &id,
        &format!("创建推送消息「{}」", dto.title),
    )
    .await;

    Ok(Json(dto))
}

pub(super) async fn update_push(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
    Json(req): Json<UpsertPushRequest>,
) -> AppResult<StatusCode> {
    let rules_json =
        serde_json::to_string(&req.target_rules).map_err(|e| AppError::Internal(e.to_string()))?;
    let starts_at = req.starts_at.unwrap_or_else(Utc::now);

    sqlx::query(
        r#"
        UPDATE push_messages
        SET title = ?, body = ?, kind = ?, priority = ?, action_label = ?, action_url = ?,
            dismissible = ?, status = ?, target_rules_json = ?, starts_at = ?, expires_at = ?
        WHERE id = ?
        "#,
    )
    .bind(req.title.trim())
    .bind(req.body.trim())
    .bind(&req.kind)
    .bind(&req.priority)
    .bind(&req.action_label)
    .bind(&req.action_url)
    .bind(i64::from(req.dismissible))
    .bind(&req.status)
    .bind(&rules_json)
    .bind(starts_at.to_rfc3339())
    .bind(req.expires_at.map(|d| d.to_rfc3339()))
    .bind(&id)
    .execute(&state.pool)
    .await?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "update_push",
        "push_message",
        &id,
        &format!("更新推送消息「{}」", req.title),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub(super) struct BroadcastResult {
    delivered_to_live_streams: usize,
}

pub(super) async fn broadcast_push_now(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
) -> AppResult<Json<BroadcastResult>> {
    sqlx::query("UPDATE push_messages SET status = 'active' WHERE id = ?")
        .bind(&id)
        .execute(&state.pool)
        .await?;
    let all = load_push_messages(&state.pool).await?;
    let msg = all
        .into_iter()
        .find(|m| m.id == id)
        .ok_or_else(|| AppError::NotFound("推送消息不存在".to_owned()))?;
    let count = state
        .push_hub
        .publish(PushBroadcastEvent::MessagePublished(Box::new(msg.clone())));

    write_audit_log(
        &state.pool,
        &admin.username,
        "broadcast_push",
        "push_message",
        &id,
        &format!("实时广播推送「{}」给 {count} 个在线客户端", msg.title),
    )
    .await;

    Ok(Json(BroadcastResult {
        delivered_to_live_streams: count,
    }))
}

pub(super) async fn revoke_push(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    sqlx::query("UPDATE push_messages SET status = 'revoked' WHERE id = ?")
        .bind(&id)
        .execute(&state.pool)
        .await?;
    state
        .push_hub
        .publish(PushBroadcastEvent::MessageRevoked { id: id.clone() });

    write_audit_log(
        &state.pool,
        &admin.username,
        "revoke_push",
        "push_message",
        &id,
        "撤回客户端推送消息",
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn delete_push(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    sqlx::query("DELETE FROM push_messages WHERE id = ?")
        .bind(&id)
        .execute(&state.pool)
        .await?;
    state
        .push_hub
        .publish(PushBroadcastEvent::MessageRevoked { id: id.clone() });
    write_audit_log(
        &state.pool,
        &admin.username,
        "delete_push",
        "push_message",
        &id,
        "删除推送消息",
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

