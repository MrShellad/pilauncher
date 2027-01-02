use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;

use crate::{
    auth::{AdminIdentity, write_audit_log},
    db::load_releases,
    domain::{ReleaseDto, ReleaseLocaleTranslation},
    error::{AppError, AppResult},
    routes::webhooks::dispatch_webhook_event,
    state::AppState,
};

// ============================================================================
// Releases & Artifacts (Upload + External URL)
// ============================================================================

pub(super) async fn list_releases_admin(
    State(state): State<AppState>,
    admin: AdminIdentity,
) -> AppResult<Json<Vec<ReleaseDto>>> {
    admin.require_read("releases:read")?;
    Ok(Json(
        load_releases(&state.pool, &state.config.public_base_url, false).await?,
    ))
}

#[derive(Deserialize)]
pub(super) struct UpsertReleaseRequest {
    version: String,
    channel: String,
    status: String,
    title: String,
    changelog_md: String,
    min_supported_version: Option<String>,
    is_latest: bool,
    rollout_percent: Option<i64>,
    yank_reason: Option<String>,
    scheduled_publish_at: Option<DateTime<Utc>>,
    #[serde(default)]
    translations: std::collections::BTreeMap<String, ReleaseLocaleTranslation>,
}

pub(super) async fn create_release(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Json(req): Json<UpsertReleaseRequest>,
) -> AppResult<Json<ReleaseDto>> {
    admin.require_write("releases:write")?;
    if req.version.trim().is_empty() || req.title.trim().is_empty() {
        return Err(AppError::BadRequest("版本号与标题不能为空".to_owned()));
    }
    if !matches!(req.status.as_str(), "draft" | "scheduled" | "published" | "yanked") {
        return Err(AppError::BadRequest("发布状态无效".to_owned()));
    }
    if req.status == "published" && admin.is_api_key {
        admin.require_write("releases:publish")?;
    }
    let now = Utc::now();
    let now_iso = now.to_rfc3339();
    let rollout_percent = req.rollout_percent.unwrap_or(100).clamp(0, 100);

    let (effective_status, scheduled_iso, published_at) = match req.status.as_str() {
        "scheduled" => {
            let sched = req.scheduled_publish_at.ok_or_else(|| {
                AppError::BadRequest("定时发布必须指定 scheduled_publish_at 发布时间".to_owned())
            })?;
            if sched <= now {
                if admin.is_api_key {
                    admin.require_write("releases:publish")?;
                }
                ("published".to_owned(), None, Some(now_iso.clone()))
            } else {
                ("scheduled".to_owned(), Some(sched.to_rfc3339()), None)
            }
        }
        "published" => ("published".to_owned(), None, Some(now_iso.clone())),
        other => (other.to_owned(), None, None),
    };

    let id = uuid::Uuid::new_v4().to_string();

    if req.is_latest && effective_status == "published" {
        sqlx::query("UPDATE releases SET is_latest = 0 WHERE channel = ?")
            .bind(&req.channel)
            .execute(&state.pool)
            .await?;
    }

    let yank_reason = if effective_status == "yanked" {
        req.yank_reason
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
    } else {
        None
    };

    let translations_json =
        serde_json::to_string(&req.translations).unwrap_or_else(|_| "{}".to_owned());

    sqlx::query(
        r#"
        INSERT INTO releases (id, version, channel, status, title, changelog_md, min_supported_version, is_latest, rollout_percent, yank_reason, scheduled_publish_at, published_at, created_at, translations_json)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(&id)
    .bind(req.version.trim())
    .bind(&req.channel)
    .bind(&effective_status)
    .bind(req.title.trim())
    .bind(&req.changelog_md)
    .bind(&req.min_supported_version)
    .bind(i64::from(req.is_latest && effective_status != "yanked"))
    .bind(rollout_percent)
    .bind(&yank_reason)
    .bind(&scheduled_iso)
    .bind(&published_at)
    .bind(&now_iso)
    .bind(&translations_json)
    .execute(&state.pool)
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(db_err) if db_err.is_unique_violation() => {
            AppError::Conflict("该版本号已存在".to_owned())
        }
        other => AppError::Database(other),
    })?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "create_release",
        "release",
        &id,
        &format!(
            "创建发布版本 {} ({}, status={}, rollout={}%)",
            req.version, req.channel, effective_status, rollout_percent
        ),
    )
    .await;
    state.cache.invalidate_prefix("public:");
    state.cache.invalidate_prefix("analytics:");

    let all = load_releases(&state.pool, &state.config.public_base_url, false).await?;
    let created = all
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| AppError::Internal("release created but missing".to_owned()))?;
    Ok(Json(created))
}

pub(super) async fn update_release(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
    Json(req): Json<UpsertReleaseRequest>,
) -> AppResult<Json<ReleaseDto>> {
    admin.require_write("releases:write")?;
    if !matches!(req.status.as_str(), "draft" | "scheduled" | "published" | "yanked") {
        return Err(AppError::BadRequest("发布状态无效".to_owned()));
    }
    if matches!(req.status.as_str(), "published" | "yanked") && admin.is_api_key {
        admin.require_write("releases:publish")?;
    }
    let now = Utc::now();
    let now_iso = now.to_rfc3339();
    let rollout_percent = req.rollout_percent.unwrap_or(100).clamp(0, 100);

    let (effective_status, scheduled_iso) = match req.status.as_str() {
        "scheduled" => {
            let sched = req.scheduled_publish_at.ok_or_else(|| {
                AppError::BadRequest("定时发布必须指定发布时间".to_owned())
            })?;
            if sched <= now {
                ("published".to_owned(), None)
            } else {
                ("scheduled".to_owned(), Some(sched.to_rfc3339()))
            }
        }
        other => (other.to_owned(), None),
    };

    if req.is_latest && effective_status == "published" {
        sqlx::query("UPDATE releases SET is_latest = 0 WHERE channel = ? AND id != ?")
            .bind(&req.channel)
            .bind(&id)
            .execute(&state.pool)
            .await?;
    }

    let yank_reason = if effective_status == "yanked" {
        req.yank_reason
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
    } else {
        None
    };

    let translations_json =
        serde_json::to_string(&req.translations).unwrap_or_else(|_| "{}".to_owned());

    let res = sqlx::query(
        r#"
        UPDATE releases
        SET version = ?, channel = ?, status = ?, title = ?, changelog_md = ?,
            min_supported_version = ?, is_latest = ?, rollout_percent = ?, yank_reason = ?,
            scheduled_publish_at = ?, translations_json = ?,
            published_at = CASE WHEN ? = 'published' AND published_at IS NULL THEN ? ELSE published_at END
        WHERE id = ?
        "#,
    )
    .bind(req.version.trim())
    .bind(&req.channel)
    .bind(&effective_status)
    .bind(req.title.trim())
    .bind(&req.changelog_md)
    .bind(&req.min_supported_version)
    .bind(i64::from(req.is_latest && effective_status != "yanked"))
    .bind(rollout_percent)
    .bind(&yank_reason)
    .bind(&scheduled_iso)
    .bind(&translations_json)
    .bind(&effective_status)
    .bind(&now_iso)
    .bind(&id)
    .execute(&state.pool)
    .await?;

    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("版本不存在".to_owned()));
    }

    write_audit_log(
        &state.pool,
        &admin.username,
        "update_release",
        "release",
        &id,
        &format!(
            "更新版本 {} 状态为 {}（灰度 {}%）",
            req.version, effective_status, rollout_percent
        ),
    )
    .await;
    state.cache.invalidate_prefix("public:");
    state.cache.invalidate_prefix("analytics:");

    let all = load_releases(&state.pool, &state.config.public_base_url, false).await?;
    let updated = all
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| AppError::NotFound("版本不存在".to_owned()))?;
    Ok(Json(updated))
}

pub(super) async fn publish_release_now(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
) -> AppResult<Json<ReleaseDto>> {
    admin.require_write("releases:publish")?;
    let row: Option<(String, String, i64)> =
        sqlx::query_as("SELECT version, channel, is_latest FROM releases WHERE id = ?")
            .bind(&id)
            .fetch_optional(&state.pool)
            .await?;
    let (version, channel, is_latest) =
        row.ok_or_else(|| AppError::NotFound("版本不存在".to_owned()))?;

    if is_latest != 0 {
        sqlx::query("UPDATE releases SET is_latest = 0 WHERE channel = ? AND id != ?")
            .bind(&channel)
            .bind(&id)
            .execute(&state.pool)
            .await?;
    }

    let now_iso = Utc::now().to_rfc3339();
    sqlx::query(
        "UPDATE releases SET status = 'published', yank_reason = NULL, scheduled_publish_at = NULL, published_at = COALESCE(published_at, ?) WHERE id = ?",
    )
    .bind(&now_iso)
    .bind(&id)
    .execute(&state.pool)
    .await?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "publish_release_now",
        "release",
        &id,
        &format!("立即发布/恢复版本 {version} ({channel})"),
    )
    .await;
    dispatch_webhook_event(
        state.clone(),
        "release.published",
        format!("版本 v{version} ({channel}) 已上线"),
        format!("操作人 @{} 已发布版本 v{version}，官网下载中心与自动更新源已同步更新。", admin.username),
        serde_json::json!({ "release_id": id, "version": version, "channel": channel }),
    );
    state.cache.invalidate_prefix("public:");
    state.cache.invalidate_prefix("analytics:");

    let all = load_releases(&state.pool, &state.config.public_base_url, false).await?;
    let published = all
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| AppError::NotFound("版本不存在".to_owned()))?;
    Ok(Json(published))
}

#[derive(Deserialize)]
pub(super) struct YankReleaseRequest {
    reason: Option<String>,
}

pub(super) async fn yank_release(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
    Json(req): Json<YankReleaseRequest>,
) -> AppResult<Json<ReleaseDto>> {
    admin.require_write("releases:publish")?;
    let row: Option<(String, String, i64)> =
        sqlx::query_as("SELECT version, channel, is_latest FROM releases WHERE id = ?")
            .bind(&id)
            .fetch_optional(&state.pool)
            .await?;
    let (version, channel, was_latest) =
        row.ok_or_else(|| AppError::NotFound("版本不存在".to_owned()))?;

    let reason = req
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("管理员执行紧急撤回")
        .to_owned();

    sqlx::query(
        "UPDATE releases SET status = 'yanked', is_latest = 0, scheduled_publish_at = NULL, yank_reason = ? WHERE id = ?",
    )
    .bind(&reason)
    .bind(&id)
    .execute(&state.pool)
    .await?;

    // If this was the LATEST release in its channel, promote the newest remaining published release
    if was_latest != 0 {
        let fallback: Option<(String,)> = sqlx::query_as(
            "SELECT id FROM releases WHERE channel = ? AND status = 'published' AND id != ? ORDER BY COALESCE(published_at, created_at) DESC LIMIT 1",
        )
        .bind(&channel)
        .bind(&id)
        .fetch_optional(&state.pool)
        .await?;
        if let Some((fallback_id,)) = fallback {
            sqlx::query("UPDATE releases SET is_latest = 1 WHERE id = ?")
                .bind(&fallback_id)
                .execute(&state.pool)
                .await?;
        }
    }

    write_audit_log(
        &state.pool,
        &admin.username,
        "yank_release",
        "release",
        &id,
        &format!("紧急撤回版本 {version} ({channel})，原因：{reason}"),
    )
    .await;
    dispatch_webhook_event(
        state.clone(),
        "release.yanked",
        format!("紧急撤回版本 v{version} ({channel})"),
        format!("操作人 @{} 已撤回版本 v{version} 并阻断下载。原因：{reason}", admin.username),
        serde_json::json!({ "release_id": id, "version": version, "channel": channel, "reason": reason }),
    );
    state.cache.invalidate_prefix("public:");
    state.cache.invalidate_prefix("analytics:");

    let all = load_releases(&state.pool, &state.config.public_base_url, false).await?;
    let yanked = all
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| AppError::NotFound("版本不存在".to_owned()))?;
    Ok(Json(yanked))
}

#[derive(Deserialize)]
pub(super) struct UpdateRolloutRequest {
    rollout_percent: i64,
}

pub(super) async fn update_release_rollout(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
    Json(req): Json<UpdateRolloutRequest>,
) -> AppResult<Json<ReleaseDto>> {
    admin.require_write("releases:publish")?;
    let pct = req.rollout_percent.clamp(0, 100);

    let row: Option<(String, String)> =
        sqlx::query_as("SELECT version, channel FROM releases WHERE id = ?")
            .bind(&id)
            .fetch_optional(&state.pool)
            .await?;
    let (version, channel) = row.ok_or_else(|| AppError::NotFound("版本不存在".to_owned()))?;

    sqlx::query("UPDATE releases SET rollout_percent = ? WHERE id = ?")
        .bind(pct)
        .bind(&id)
        .execute(&state.pool)
        .await?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "update_rollout",
        "release",
        &id,
        &format!("调整版本 {version} ({channel}) 自动更新灰度比例至 {pct}%"),
    )
    .await;
    state.cache.invalidate_prefix("public:");
    state.cache.invalidate_prefix("analytics:");

    let all = load_releases(&state.pool, &state.config.public_base_url, false).await?;
    let updated = all
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| AppError::NotFound("版本不存在".to_owned()))?;
    Ok(Json(updated))
}

pub(super) async fn delete_release(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    admin.require_write("releases:write")?;
    let keys: Vec<(Option<String>,)> =
        sqlx::query_as("SELECT storage_key FROM release_artifacts WHERE release_id = ?")
            .bind(&id)
            .fetch_all(&state.pool)
            .await?;

    for (key_opt,) in keys {
        if let Some(key) = key_opt {
            let _ = state.storage.delete(&key).await;
        }
    }

    sqlx::query("DELETE FROM releases WHERE id = ?")
        .bind(&id)
        .execute(&state.pool)
        .await?;

    write_audit_log(&state.pool, &admin.username, "delete_release", "release", &id, "删除版本").await;
    state.cache.invalidate_prefix("public:");
    state.cache.invalidate_prefix("analytics:");
    Ok(StatusCode::NO_CONTENT)
}

