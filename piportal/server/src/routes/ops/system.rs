use std::collections::HashSet;
use std::path::Path;

use axum::{
    Json,
    body::Body,
    extract::{Query, State},
    http::{HeaderValue, StatusCode, header},
    response::Response,
};
use chrono::Utc;
use serde::Deserialize;

use crate::{
    auth::{AdminIdentity, write_audit_log},
    domain::{OpsStatusResponse, OpsTableCountsDto, OrphanCleanupResponse},
    error::{AppError, AppResult},
    state::AppState,
};

// ============================================================================
// 3. System Ops, Orphan File Cleanup & Consistent SQLite Backup
// ============================================================================

fn extract_sqlite_file_path(database_url: &str) -> Option<&str> {
    let part = database_url
        .strip_prefix("sqlite://")
        .map(|s| s.split('?').next().unwrap_or(s))?;
    if part.is_empty() || part == ":memory:" {
        None
    } else {
        Some(part)
    }
}

async fn referenced_storage_keys(pool: &sqlx::SqlitePool) -> AppResult<HashSet<String>> {
    let mut keys = HashSet::new();
    let art_keys: Vec<(Option<String>,)> =
        sqlx::query_as("SELECT storage_key FROM release_artifacts WHERE storage_key IS NOT NULL")
            .fetch_all(pool)
            .await?;
    for (k_opt,) in art_keys {
        if let Some(k) = k_opt {
            keys.insert(k);
        }
    }
    let media_keys: Vec<(String,)> = sqlx::query_as("SELECT storage_key FROM media_assets")
        .fetch_all(pool)
        .await?;
    for (k,) in media_keys {
        keys.insert(k);
    }
    Ok(keys)
}

fn scan_uploads_dir(upload_dir: &Path, referenced: &HashSet<String>) -> (usize, u64, Vec<(std::path::PathBuf, u64)>) {
    let mut total_files = 0usize;
    let mut total_bytes = 0u64;
    let mut orphans = Vec::new();

    if let Ok(entries) = std::fs::read_dir(upload_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            total_files += 1;
            total_bytes = total_bytes.saturating_add(size);

            if let Some(fname) = path.file_name().and_then(|s| s.to_str())
                && !referenced.contains(fname)
            {
                orphans.push((path, size));
            }
        }
    }

    (total_files, total_bytes, orphans)
}

async fn count_table(pool: &sqlx::SqlitePool, sql: &str) -> i64 {
    sqlx::query_as::<_, (i64,)>(sql)
        .fetch_one(pool)
        .await
        .map(|(n,)| n)
        .unwrap_or(0)
}

pub(super) async fn get_ops_status(
    State(state): State<AppState>,
    admin: AdminIdentity,
) -> AppResult<Json<OpsStatusResponse>> {
    admin.require_session_admin()?;
    let now = Utc::now();
    let now_iso = now.to_rfc3339();
    let uptime_seconds = (now - state.started_at).num_seconds().max(0);

    let db_size_bytes = extract_sqlite_file_path(&state.config.database_url)
        .map(|p| {
            let main_sz = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
            let wal_sz = std::fs::metadata(format!("{p}-wal")).map(|m| m.len()).unwrap_or(0);
            main_sz.saturating_add(wal_sz)
        })
        .unwrap_or(0);

    let referenced = referenced_storage_keys(&state.pool).await?;
    let (uploads_file_count, uploads_size_bytes, orphans) =
        scan_uploads_dir(&state.config.upload_dir, &referenced);
    let orphan_file_count = orphans.len();
    let orphan_bytes: u64 = orphans.iter().map(|(_, s)| *s).sum();

    let (active_sessions,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM admin_sessions WHERE expires_at > ?")
            .bind(&now_iso)
            .fetch_one(&state.pool)
            .await?;

    let table_counts = OpsTableCountsDto {
        releases: count_table(&state.pool, "SELECT COUNT(*) FROM releases").await,
        artifacts: count_table(&state.pool, "SELECT COUNT(*) FROM release_artifacts").await,
        media_assets: count_table(&state.pool, "SELECT COUNT(*) FROM media_assets").await,
        installations: count_table(&state.pool, "SELECT COUNT(*) FROM client_installations").await,
        hardware_submissions: count_table(&state.pool, "SELECT COUNT(*) FROM hardware_submissions").await,
        feedbacks: count_table(&state.pool, "SELECT COUNT(*) FROM user_feedback").await,
        crash_reports: count_table(&state.pool, "SELECT COUNT(*) FROM crash_reports").await,
        push_messages: count_table(&state.pool, "SELECT COUNT(*) FROM push_messages").await,
        audit_logs: count_table(&state.pool, "SELECT COUNT(*) FROM admin_audit_logs").await,
        active_sessions,
        api_keys: count_table(&state.pool, "SELECT COUNT(*) FROM admin_api_keys WHERE revoked = 0").await,
        webhooks: count_table(&state.pool, "SELECT COUNT(*) FROM webhook_endpoints WHERE enabled = 1").await,
    };

    Ok(Json(OpsStatusResponse {
        server_version: env!("CARGO_PKG_VERSION").to_owned(),
        server_started_at: state.started_at,
        uptime_seconds,
        db_size_bytes,
        uploads_size_bytes,
        uploads_file_count,
        orphan_file_count,
        orphan_bytes,
        connected_sse_clients: state.push_hub.receiver_count(),
        table_counts,
    }))
}

pub(super) async fn clear_ops_cache(
    State(state): State<AppState>,
    admin: AdminIdentity,
) -> AppResult<StatusCode> {
    admin.require_write("releases:write")?;
    state.cache.clear();
    write_audit_log(
        &state.pool,
        &admin.username,
        "clear_cache",
        "ops",
        "ttl_cache",
        "手动清空全部内存 TTL 缓存",
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn cleanup_orphan_files(
    State(state): State<AppState>,
    admin: AdminIdentity,
) -> AppResult<Json<OrphanCleanupResponse>> {
    admin.require_owner()?;
    let referenced = referenced_storage_keys(&state.pool).await?;
    let (_, _, orphans) = scan_uploads_dir(&state.config.upload_dir, &referenced);

    let mut removed_files = 0usize;
    let mut freed_bytes = 0u64;

    for (path, sz) in orphans {
        if std::fs::remove_file(&path).is_ok() {
            removed_files += 1;
            freed_bytes = freed_bytes.saturating_add(sz);
        }
    }

    write_audit_log(
        &state.pool,
        &admin.username,
        "cleanup_orphans",
        "ops",
        "upload_dir",
        &format!("清理 {removed_files} 个孤儿上传文件，释放 {freed_bytes} bytes"),
    )
    .await;

    Ok(Json(OrphanCleanupResponse {
        removed_files,
        freed_bytes,
    }))
}

#[derive(Deserialize)]
pub(super) struct BackupQuery {
    sanitized: Option<bool>,
}

pub(super) async fn download_sqlite_backup(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Query(query): Query<BackupQuery>,
) -> AppResult<Response> {
    admin.require_owner()?;
    let sanitized = query.sanitized.unwrap_or(true);

    let tmp_name = format!("piportal-snapshot-{}.db", uuid::Uuid::new_v4().simple());
    let tmp_path = std::env::temp_dir().join(&tmp_name);
    let escaped_path = tmp_path.to_string_lossy().replace('\'', "''");

    // Atomic WAL-consistent SQLite snapshot via VACUUM INTO
    sqlx::query(&format!("VACUUM INTO '{escaped_path}'"))
        .execute(&state.pool)
        .await?;

    if sanitized {
        let snap_url = format!("sqlite://{}?mode=rw", tmp_path.display());
        if let Ok(snap_pool) = sqlx::SqlitePool::connect(&snap_url).await {
            let _ = sqlx::query("DELETE FROM admin_sessions")
                .execute(&snap_pool)
                .await;
            let _ = sqlx::query("UPDATE admin_api_keys SET key_hash = 'REDACTED'")
                .execute(&snap_pool)
                .await;
            snap_pool.close().await;
        }
    }

    let bytes = tokio::fs::read(&tmp_path)
        .await
        .map_err(|e| AppError::Storage(format!("读取数据库快照失败: {e}")))?;
    let _ = tokio::fs::remove_file(&tmp_path).await;

    write_audit_log(
        &state.pool,
        &admin.username,
        "download_backup",
        "ops",
        "sqlite",
        &format!(
            "导出 SQLite 数据库备份（sanitized={sanitized}, {} bytes）",
            bytes.len()
        ),
    )
    .await;

    let stamp = Utc::now().format("%Y%m%d-%H%M%S");
    let suffix = if sanitized { "sanitized" } else { "full" };
    let fname = format!("piportal-backup-{stamp}-{suffix}.db");

    let mut resp = Response::new(Body::from(bytes));
    *resp.status_mut() = StatusCode::OK;
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/x-sqlite3"),
    );
    if let Ok(val) = HeaderValue::from_str(&format!("attachment; filename=\"{fname}\"")) {
        resp.headers_mut().insert(header::CONTENT_DISPOSITION, val);
    }
    Ok(resp)
}
