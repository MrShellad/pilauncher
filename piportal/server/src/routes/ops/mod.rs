mod crashes;
mod media;
mod system;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{delete, get, post, put},
};

use crate::state::AppState;

use self::{
    crashes::{delete_crash_report, list_crash_reports, submit_crash_report, update_crash_report},
    media::{delete_media_asset, list_media_assets, serve_media_asset, upload_media_asset},
    system::{cleanup_orphan_files, clear_ops_cache, download_sqlite_backup, get_ops_status},
};

const MAX_IMAGE_BYTES: usize = 15 * 1024 * 1024;

pub fn router() -> Router<AppState> {
    let media_upload = Router::new()
        .route("/api/admin/media/upload", post(upload_media_asset))
        .layer(DefaultBodyLimit::max(MAX_IMAGE_BYTES + 1024 * 1024));

    Router::new()
        // Client crash reporting endpoint
        .route("/api/v1/crashes", post(submit_crash_report))
        // Admin crash reports management
        .route("/api/admin/crashes", get(list_crash_reports))
        .route(
            "/api/admin/crashes/{id}",
            put(update_crash_report).delete(delete_crash_report),
        )
        // Public media asset serving & admin media library
        .route("/media/{id}", get(serve_media_asset))
        .route("/api/admin/media", get(list_media_assets))
        .route("/api/admin/media/{id}", delete(delete_media_asset))
        // System Ops & SQLite Backup
        .route("/api/admin/ops/status", get(get_ops_status))
        .route("/api/admin/ops/cache/clear", post(clear_ops_cache))
        .route("/api/admin/ops/cleanup-orphans", post(cleanup_orphan_files))
        .route("/api/admin/ops/backup/sqlite", get(download_sqlite_backup))
        .merge(media_upload)
}

