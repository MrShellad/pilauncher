use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::get,
};
use serde::{Deserialize, Serialize};
use tokio_util::io::ReaderStream;

use crate::{
    db::{load_releases, load_site_config},
    domain::{HardwareReportDto, ReleaseDto, SiteConfig, TelemetryOverview},
    error::{AppError, AppResult},
    routes::analytics::{build_hardware_report, build_telemetry_overview},
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/public/site", get(get_site))
        .route("/api/public/releases", get(get_releases))
        .route("/api/public/stats", get(get_public_stats))
        .route("/dl/{artifact_id}", get(download_artifact))
}

#[derive(Serialize)]
struct PublicSitePayload {
    site: SiteConfig,
    latest_release: Option<ReleaseDto>,
    summary: PublicSummaryNumbers,
}

#[derive(Serialize)]
struct PublicSummaryNumbers {
    total_activations: i64,
    total_downloads: i64,
    hardware_samples: i64,
}

async fn get_site(State(state): State<AppState>) -> AppResult<Json<PublicSitePayload>> {
    let site = load_site_config(&state.pool).await?;
    let releases = load_releases(&state.pool, &state.config.public_base_url, true).await?;
    let latest_release = releases.into_iter().next();

    let (total_activations,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM client_installations")
        .fetch_one(&state.pool)
        .await?;
    let (total_downloads,): (i64,) =
        sqlx::query_as("SELECT COALESCE(SUM(download_count), 0) FROM release_artifacts")
            .fetch_one(&state.pool)
            .await?;
    let (hardware_samples,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM hardware_submissions")
        .fetch_one(&state.pool)
        .await?;

    Ok(Json(PublicSitePayload {
        site,
        latest_release,
        summary: PublicSummaryNumbers {
            total_activations,
            total_downloads,
            hardware_samples,
        },
    }))
}

async fn get_releases(State(state): State<AppState>) -> AppResult<Json<Vec<ReleaseDto>>> {
    let releases = load_releases(&state.pool, &state.config.public_base_url, true).await?;
    Ok(Json(releases))
}

#[derive(Deserialize)]
struct StatsQuery {
    os: Option<String>,
}

#[derive(Serialize)]
struct PublicStatsPayload {
    public_enabled: bool,
    telemetry: Option<TelemetryOverview>,
    hardware: Option<HardwareReportDto>,
}

async fn get_public_stats(
    State(state): State<AppState>,
    Query(query): Query<StatsQuery>,
) -> AppResult<Json<PublicStatsPayload>> {
    let site = load_site_config(&state.pool).await?;
    if !site.show_public_stats {
        return Ok(Json(PublicStatsPayload {
            public_enabled: false,
            telemetry: None,
            hardware: None,
        }));
    }

    let telemetry = build_telemetry_overview(&state.pool).await?;
    let hardware = build_hardware_report(&state.pool, None, query.os.as_deref()).await?;

    Ok(Json(PublicStatsPayload {
        public_enabled: true,
        telemetry: Some(telemetry),
        hardware: Some(hardware),
    }))
}

async fn download_artifact(
    State(state): State<AppState>,
    Path(artifact_id): Path<String>,
) -> AppResult<Response> {
    let row: Option<(String, String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT source_type, file_name, storage_key, external_url FROM release_artifacts WHERE id = ?",
    )
    .bind(&artifact_id)
    .fetch_optional(&state.pool)
    .await?;

    let (source_type, file_name, storage_key, external_url) =
        row.ok_or_else(|| AppError::NotFound("下载包体不存在".to_owned()))?;

    sqlx::query("UPDATE release_artifacts SET download_count = download_count + 1 WHERE id = ?")
        .bind(&artifact_id)
        .execute(&state.pool)
        .await?;

    if source_type == "external_url" {
        let url = external_url
            .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
            .ok_or_else(|| AppError::BadRequest("外部下载链接无效".to_owned()))?;
        return Ok(Redirect::temporary(&url).into_response());
    }

    let key = storage_key.ok_or_else(|| AppError::NotFound("包体文件未上传".to_owned()))?;
    let path = state.storage.resolve_local_path(&key).await?;
    let file = tokio::fs::File::open(&path)
        .await
        .map_err(|e| AppError::Storage(e.to_string()))?;
    let stream = ReaderStream::new(file);
    let body = Body::from_stream(stream);

    let mut resp = Response::new(body);
    *resp.status_mut() = StatusCode::OK;
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    let disposition = format!("attachment; filename=\"{}\"", file_name.replace('"', "_"));
    if let Ok(val) = HeaderValue::from_str(&disposition) {
        resp.headers_mut().insert(header::CONTENT_DISPOSITION, val);
    }

    Ok(resp)
}
