use std::time::Duration;

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::get,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tokio_util::io::ReaderStream;

use crate::{
    config::constant_time_eq,
    db::{default_site_translations, load_releases, load_site_config},
    domain::{
        ArtifactMirrorDto, HardwareReportDto, ReleaseDto, SiteConfig, TelemetryOverview,
        normalize_locale,
    },
    error::{AppError, AppResult},
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/public/site", get(get_site))
        .route("/api/public/releases", get(get_releases))
        .route("/api/public/stats", get(get_public_stats))
        .route("/api/internal/verify-entry", get(verify_admin_entry))
        .route("/dl/{artifact_id}", get(download_artifact))
}

#[derive(Deserialize)]
struct VerifyEntryQuery {
    code: Option<String>,
}

#[derive(Serialize)]
struct VerifyEntryResponse {
    valid: bool,
}

async fn verify_admin_entry(
    State(state): State<AppState>,
    Query(q): Query<VerifyEntryQuery>,
) -> Json<VerifyEntryResponse> {
    let active_code = state.current_entry_code();
    let valid = q
        .code
        .as_deref()
        .map(|c| constant_time_eq(c.trim(), &active_code))
        .unwrap_or(false);
    Json(VerifyEntryResponse { valid })
}

#[derive(Serialize, Deserialize)]
struct PublicSitePayload {
    site: SiteConfig,
    latest_release: Option<ReleaseDto>,
    summary: PublicSummaryNumbers,
}

#[derive(Serialize, Deserialize)]
struct PublicSummaryNumbers {
    total_activations: i64,
    total_downloads: i64,
    hardware_samples: i64,
}

#[derive(Deserialize)]
struct LangQuery {
    lang: Option<String>,
}

fn resolve_request_locale(query: &LangQuery, headers: &HeaderMap) -> &'static str {
    if query
        .lang
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_some()
    {
        return normalize_locale(query.lang.as_deref());
    }
    let accept_lang = headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|v| v.to_str().ok());
    normalize_locale(accept_lang)
}

async fn get_site(
    State(state): State<AppState>,
    Query(q): Query<LangQuery>,
    headers: HeaderMap,
) -> AppResult<Json<PublicSitePayload>> {
    let locale = resolve_request_locale(&q, &headers);
    let cache_key = format!("public:site:{locale}");
    if let Some(cached) = state.cache.get::<PublicSitePayload>(&cache_key) {
        return Ok(Json(cached));
    }

    let raw_site = load_site_config(&state.pool).await?;
    let site = raw_site.localized(locale, &default_site_translations());
    let releases = load_releases(&state.pool, &state.config.public_base_url, true).await?;
    let latest_release = releases.into_iter().next().map(|r| r.localized(locale));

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

    let payload = PublicSitePayload {
        site,
        latest_release,
        summary: PublicSummaryNumbers {
            total_activations,
            total_downloads,
            hardware_samples,
        },
    };
    state
        .cache
        .insert(&cache_key, &payload, Duration::from_secs(15));
    Ok(Json(payload))
}

async fn get_releases(
    State(state): State<AppState>,
    Query(q): Query<LangQuery>,
    headers: HeaderMap,
) -> AppResult<Json<Vec<ReleaseDto>>> {
    let locale = resolve_request_locale(&q, &headers);
    let cache_key = format!("public:releases:{locale}");
    if let Some(cached) = state.cache.get::<Vec<ReleaseDto>>(&cache_key) {
        return Ok(Json(cached));
    }
    let releases: Vec<ReleaseDto> = load_releases(&state.pool, &state.config.public_base_url, true)
        .await?
        .into_iter()
        .map(|r| r.localized(locale))
        .collect();
    state
        .cache
        .insert(&cache_key, &releases, Duration::from_secs(15));
    Ok(Json(releases))
}

#[derive(Serialize, Deserialize)]
struct PublicStatsPayload {
    public_enabled: bool,
    telemetry: Option<TelemetryOverview>,
    hardware: Option<HardwareReportDto>,
}

async fn get_public_stats() -> AppResult<Json<PublicStatsPayload>> {
    // Hardware survey and telemetry stats are restricted to the authenticated admin console.
    Ok(Json(PublicStatsPayload {
        public_enabled: false,
        telemetry: None,
        hardware: None,
    }))
}

#[derive(Deserialize)]
struct DownloadQuery {
    mirror: Option<String>,
}

async fn download_artifact(
    State(state): State<AppState>,
    Path(artifact_id): Path<String>,
    Query(q): Query<DownloadQuery>,
) -> AppResult<Response> {
    type ArtDlRow = (
        String,
        String,
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        String,
        String,
    );
    let row: Option<ArtDlRow> = sqlx::query_as(
        r#"
        SELECT a.release_id, a.os, a.arch, a.source_type, a.file_name,
               a.storage_key, a.external_url, a.mirrors_json, r.status
        FROM release_artifacts a
        INNER JOIN releases r ON r.id = a.release_id
        WHERE a.id = ?
        "#,
    )
    .bind(&artifact_id)
    .fetch_optional(&state.pool)
    .await?;

    let (
        release_id,
        os,
        arch,
        source_type,
        file_name,
        storage_key,
        external_url,
        mirrors_json,
        release_status,
    ) = row.ok_or_else(|| AppError::NotFound("下载包体不存在".to_owned()))?;

    if release_status == "yanked" {
        return Err(AppError::NotFound("该版本已紧急撤回，请下载最新安全版本".to_owned()));
    }

    let mut mirrors: Vec<ArtifactMirrorDto> =
        serde_json::from_str(&mirrors_json).unwrap_or_default();
    mirrors.sort_by_key(|m| m.priority);

    // If a specific mirror id is requested, verify it before counting download
    let selected_mirror_url = if let Some(ref req_mirror_id) = q.mirror {
        let trimmed = req_mirror_id.trim();
        let found = mirrors
            .iter()
            .find(|m| m.id == trimmed && m.enabled)
            .ok_or_else(|| AppError::NotFound("指定的下载镜像源不存在或已停用".to_owned()))?;
        if !found.url.starts_with("http://") && !found.url.starts_with("https://") {
            return Err(AppError::BadRequest("镜像下载链接无效".to_owned()));
        }
        Some(found.url.clone())
    } else {
        None
    };

    let today = Utc::now().format("%Y-%m-%d").to_string();

    sqlx::query("UPDATE release_artifacts SET download_count = download_count + 1 WHERE id = ?")
        .bind(&artifact_id)
        .execute(&state.pool)
        .await?;

    sqlx::query(
        r#"
        INSERT INTO download_daily_stats (day, os, arch, release_id, artifact_id, downloads)
        VALUES (?, ?, ?, ?, ?, 1)
        ON CONFLICT(day, artifact_id) DO UPDATE SET downloads = downloads + 1
        "#,
    )
    .bind(&today)
    .bind(&os)
    .bind(&arch)
    .bind(&release_id)
    .bind(&artifact_id)
    .execute(&state.pool)
    .await?;

    state.cache.invalidate_prefix("analytics:");
    state.cache.invalidate_prefix("public:");

    if let Some(mirror_url) = selected_mirror_url {
        return Ok(Redirect::temporary(&mirror_url).into_response());
    }

    if source_type == "external_url" {
        let url = external_url
            .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
            .or_else(|| {
                mirrors
                    .into_iter()
                    .find(|m| m.enabled && (m.url.starts_with("http://") || m.url.starts_with("https://")))
                    .map(|m| m.url)
            })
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
