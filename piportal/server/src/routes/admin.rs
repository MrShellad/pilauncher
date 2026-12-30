use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{
    auth::{
        AdminIdentity, SESSION_COOKIE_NAME, create_session, verify_password, write_audit_log,
    },
    db::{load_push_messages, load_releases, load_site_config},
    domain::{
        HardwareReportDto, PushMessageDto, PushTargetRules, ReleaseArtifactDto, ReleaseDto,
        SiteConfig, SurveyCampaignDto, TelemetryOverview,
    },
    error::{AppError, AppResult},
    push::PushBroadcastEvent,
    routes::analytics::{build_hardware_report, build_telemetry_overview, list_survey_campaigns},
    state::AppState,
};

pub fn router(max_upload_bytes: usize) -> Router<AppState> {
    let upload_router = Router::new()
        .route("/api/admin/releases/{id}/artifacts/upload", post(upload_artifact))
        .layer(DefaultBodyLimit::max(max_upload_bytes));

    Router::new()
        .route("/api/admin/auth/login", post(login))
        .route("/api/admin/auth/logout", post(logout))
        .route("/api/admin/auth/me", get(me))
        .route("/api/admin/dashboard", get(dashboard))
        .route("/api/admin/site", get(get_site_admin).put(update_site_admin))
        .route("/api/admin/releases", get(list_releases_admin).post(create_release))
        .route(
            "/api/admin/releases/{id}",
            put(update_release).delete(delete_release),
        )
        .route(
            "/api/admin/releases/{id}/artifacts/link",
            post(create_link_artifact),
        )
        .route("/api/admin/artifacts/{id}", delete(delete_artifact))
        .route("/api/admin/telemetry", get(get_telemetry_admin))
        .route("/api/admin/hardware/campaigns", get(get_campaigns).post(create_campaign))
        .route("/api/admin/hardware/campaigns/{id}", put(update_campaign))
        .route("/api/admin/hardware/report", get(get_hardware_report_admin))
        .route("/api/admin/hardware/export", get(export_hardware_csv))
        .route("/api/admin/push", get(list_push_admin).post(create_push))
        .route("/api/admin/push/{id}", put(update_push).delete(delete_push))
        .route("/api/admin/push/{id}/broadcast", post(broadcast_push_now))
        .route("/api/admin/push/{id}/revoke", post(revoke_push))
        .route("/api/admin/audit-logs", get(list_audit_logs))
        .merge(upload_router)
}

// ============================================================================
// Auth
// ============================================================================

#[derive(Deserialize)]
struct LoginRequest {
    username: String,
    password: String,
}

#[derive(Serialize)]
struct LoginResponse {
    token: String,
    username: String,
    role: String,
}

async fn login(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(req): Json<LoginRequest>,
) -> AppResult<(CookieJar, Json<LoginResponse>)> {
    let row: Option<(String, String, String, String)> = sqlx::query_as(
        "SELECT id, username, password_hash, role FROM admin_users WHERE username = ? LIMIT 1",
    )
    .bind(req.username.trim())
    .fetch_optional(&state.pool)
    .await?;

    let (user_id, username, hash, role) = row.ok_or(AppError::Unauthorized)?;
    if !verify_password(&req.password, &hash) {
        return Err(AppError::Unauthorized);
    }

    let token = create_session(&state.pool, &user_id, state.config.session_ttl_hours).await?;
    write_audit_log(&state.pool, &username, "login", "admin_user", &user_id, "管理员登录").await;

    let mut cookie = Cookie::new(SESSION_COOKIE_NAME, token.clone());
    cookie.set_path("/");
    cookie.set_http_only(true);
    cookie.set_same_site(SameSite::Lax);
    cookie.set_secure(state.config.cookie_secure);

    Ok((
        jar.add(cookie),
        Json(LoginResponse {
            token,
            username,
            role,
        }),
    ))
}

async fn logout(
    State(state): State<AppState>,
    admin: AdminIdentity,
    jar: CookieJar,
) -> AppResult<(CookieJar, StatusCode)> {
    sqlx::query("DELETE FROM admin_sessions WHERE token_hash = ?")
        .bind(&admin.token_hash)
        .execute(&state.pool)
        .await?;
    write_audit_log(
        &state.pool,
        &admin.username,
        "logout",
        "admin_user",
        &admin.user_id,
        "管理员登出",
    )
    .await;
    Ok((jar.remove(Cookie::from(SESSION_COOKIE_NAME)), StatusCode::NO_CONTENT))
}

#[derive(Serialize)]
struct MeResponse {
    id: String,
    username: String,
    role: String,
}

async fn me(admin: AdminIdentity) -> Json<MeResponse> {
    Json(MeResponse {
        id: admin.user_id,
        username: admin.username,
        role: admin.role,
    })
}

// ============================================================================
// Dashboard
// ============================================================================

#[derive(Serialize)]
struct DashboardResponse {
    telemetry: TelemetryOverview,
    active_campaigns: usize,
    total_hardware_submissions: i64,
    active_push_messages: usize,
    connected_sse_clients: usize,
    published_releases: usize,
}

async fn dashboard(
    State(state): State<AppState>,
    _admin: AdminIdentity,
) -> AppResult<Json<DashboardResponse>> {
    let telemetry = build_telemetry_overview(&state.pool).await?;
    let campaigns = list_survey_campaigns(&state.pool).await?;
    let active_campaigns = campaigns.iter().filter(|c| c.active).count();
    let total_hardware_submissions: i64 = campaigns.iter().map(|c| c.submission_count).sum();
    let push_msgs = load_push_messages(&state.pool).await?;
    let active_push_messages = push_msgs.iter().filter(|m| m.status == "active").count();
    let releases = load_releases(&state.pool, &state.config.public_base_url, true).await?;

    Ok(Json(DashboardResponse {
        telemetry,
        active_campaigns,
        total_hardware_submissions,
        active_push_messages,
        connected_sse_clients: state.push_hub.receiver_count(),
        published_releases: releases.len(),
    }))
}

// ============================================================================
// Site CMS
// ============================================================================

async fn get_site_admin(
    State(state): State<AppState>,
    _admin: AdminIdentity,
) -> AppResult<Json<SiteConfig>> {
    Ok(Json(load_site_config(&state.pool).await?))
}

async fn update_site_admin(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Json(cfg): Json<SiteConfig>,
) -> AppResult<Json<SiteConfig>> {
    if cfg.site_name.trim().is_empty() || cfg.seo_title.trim().is_empty() {
        return Err(AppError::BadRequest("网站名称与 SEO 标题不能为空".to_owned()));
    }
    let json = serde_json::to_string(&cfg).map_err(|e| AppError::Internal(e.to_string()))?;
    let now = Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO site_settings (key, value_json, updated_at) VALUES ('site_config', ?, ?) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
    )
    .bind(json)
    .bind(now)
    .execute(&state.pool)
    .await?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "update_site_config",
        "site_settings",
        "site_config",
        &format!("更新网站基础信息与 SEO（{}）", cfg.site_name),
    )
    .await;

    Ok(Json(cfg))
}

// ============================================================================
// Releases & Artifacts (Upload + External URL)
// ============================================================================

async fn list_releases_admin(
    State(state): State<AppState>,
    _admin: AdminIdentity,
) -> AppResult<Json<Vec<ReleaseDto>>> {
    Ok(Json(
        load_releases(&state.pool, &state.config.public_base_url, false).await?,
    ))
}

#[derive(Deserialize)]
struct UpsertReleaseRequest {
    version: String,
    channel: String,
    status: String,
    title: String,
    changelog_md: String,
    min_supported_version: Option<String>,
    is_latest: bool,
}

async fn create_release(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Json(req): Json<UpsertReleaseRequest>,
) -> AppResult<Json<ReleaseDto>> {
    if req.version.trim().is_empty() || req.title.trim().is_empty() {
        return Err(AppError::BadRequest("版本号与标题不能为空".to_owned()));
    }
    let id = uuid::Uuid::new_v4().to_string();
    let now = Utc::now();
    let now_iso = now.to_rfc3339();
    let published_at = if req.status == "published" {
        Some(now_iso.clone())
    } else {
        None
    };

    if req.is_latest {
        sqlx::query("UPDATE releases SET is_latest = 0 WHERE channel = ?")
            .bind(&req.channel)
            .execute(&state.pool)
            .await?;
    }

    sqlx::query(
        r#"
        INSERT INTO releases (id, version, channel, status, title, changelog_md, min_supported_version, is_latest, published_at, created_at)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(&id)
    .bind(req.version.trim())
    .bind(&req.channel)
    .bind(&req.status)
    .bind(req.title.trim())
    .bind(&req.changelog_md)
    .bind(&req.min_supported_version)
    .bind(i64::from(req.is_latest))
    .bind(&published_at)
    .bind(&now_iso)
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
        &format!("创建发布版本 {} ({})", req.version, req.channel),
    )
    .await;

    let all = load_releases(&state.pool, &state.config.public_base_url, false).await?;
    let created = all
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| AppError::Internal("release created but missing".to_owned()))?;
    Ok(Json(created))
}

async fn update_release(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
    Json(req): Json<UpsertReleaseRequest>,
) -> AppResult<Json<ReleaseDto>> {
    if req.is_latest {
        sqlx::query("UPDATE releases SET is_latest = 0 WHERE channel = ? AND id != ?")
            .bind(&req.channel)
            .bind(&id)
            .execute(&state.pool)
            .await?;
    }

    let now_iso = Utc::now().to_rfc3339();
    let res = sqlx::query(
        r#"
        UPDATE releases
        SET version = ?, channel = ?, status = ?, title = ?, changelog_md = ?,
            min_supported_version = ?, is_latest = ?,
            published_at = CASE WHEN ? = 'published' AND published_at IS NULL THEN ? ELSE published_at END
        WHERE id = ?
        "#,
    )
    .bind(req.version.trim())
    .bind(&req.channel)
    .bind(&req.status)
    .bind(req.title.trim())
    .bind(&req.changelog_md)
    .bind(&req.min_supported_version)
    .bind(i64::from(req.is_latest))
    .bind(&req.status)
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
        &format!("更新版本 {} 状态为 {}", req.version, req.status),
    )
    .await;

    let all = load_releases(&state.pool, &state.config.public_base_url, false).await?;
    let updated = all
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| AppError::NotFound("版本不存在".to_owned()))?;
    Ok(Json(updated))
}

async fn delete_release(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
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
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct CreateLinkArtifactRequest {
    os: String,
    arch: String,
    package_format: String,
    file_name: String,
    external_url: String,
    file_size: Option<i64>,
    sha256: Option<String>,
    is_recommended: Option<bool>,
}

async fn create_link_artifact(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(release_id): Path<String>,
    Json(req): Json<CreateLinkArtifactRequest>,
) -> AppResult<Json<ReleaseArtifactDto>> {
    if !req.external_url.starts_with("http://") && !req.external_url.starts_with("https://") {
        return Err(AppError::BadRequest("外部下载链接必须以 http:// 或 https:// 开头".to_owned()));
    }
    let art_id = uuid::Uuid::new_v4().to_string();
    let now = Utc::now();
    let now_iso = now.to_rfc3339();
    let file_size = req.file_size.unwrap_or(0);
    let sha256 = req.sha256.unwrap_or_default();
    let recommended = req.is_recommended.unwrap_or(false);

    sqlx::query(
        r#"
        INSERT INTO release_artifacts
            (id, release_id, os, arch, package_format, source_type, file_name, storage_key, external_url, file_size, sha256, download_count, is_recommended, created_at)
        VALUES (?, ?, ?, ?, ?, 'external_url', ?, NULL, ?, ?, ?, 0, ?, ?)
        "#,
    )
    .bind(&art_id)
    .bind(&release_id)
    .bind(&req.os)
    .bind(&req.arch)
    .bind(&req.package_format)
    .bind(&req.file_name)
    .bind(&req.external_url)
    .bind(file_size)
    .bind(&sha256)
    .bind(i64::from(recommended))
    .bind(&now_iso)
    .execute(&state.pool)
    .await?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "create_artifact_link",
        "release_artifact",
        &art_id,
        &format!("添加外链包体 {} ({}/{})", req.file_name, req.os, req.arch),
    )
    .await;

    let base = state.config.public_base_url.trim_end_matches('/');
    Ok(Json(ReleaseArtifactDto {
        id: art_id.clone(),
        release_id,
        os: req.os,
        arch: req.arch,
        package_format: req.package_format,
        source_type: "external_url".to_owned(),
        file_name: req.file_name,
        download_url: format!("{base}/dl/{art_id}"),
        external_url: Some(req.external_url),
        file_size,
        sha256,
        download_count: 0,
        is_recommended: recommended,
        created_at: now,
    }))
}

async fn upload_artifact(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(release_id): Path<String>,
    mut multipart: Multipart,
) -> AppResult<Json<ReleaseArtifactDto>> {
    let mut os = "windows".to_owned();
    let mut arch = "x64".to_owned();
    let mut package_format = "zip".to_owned();
    let mut is_recommended = false;
    let mut uploaded_file: Option<(String, Vec<u8>)> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("解析上传表单失败: {e}")))?
    {
        let name = field.name().unwrap_or_default().to_owned();
        match name.as_str() {
            "os" => {
                if let Ok(v) = field.text().await
                    && !v.trim().is_empty()
                {
                    os = v.trim().to_owned();
                }
            }
            "arch" => {
                if let Ok(v) = field.text().await
                    && !v.trim().is_empty()
                {
                    arch = v.trim().to_owned();
                }
            }
            "package_format" => {
                if let Ok(v) = field.text().await
                    && !v.trim().is_empty()
                {
                    package_format = v.trim().to_owned();
                }
            }
            "is_recommended" => {
                if let Ok(v) = field.text().await {
                    is_recommended = v == "true" || v == "1";
                }
            }
            "file" => {
                let file_name = field
                    .file_name()
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| "package.bin".to_owned());
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|e| AppError::BadRequest(format!("读取上传文件失败: {e}")))?;
                uploaded_file = Some((file_name, bytes.to_vec()));
            }
            _ => {}
        }
    }

    let (file_name, bytes) =
        uploaded_file.ok_or_else(|| AppError::BadRequest("未检测到 file 文件字段".to_owned()))?;
    if bytes.is_empty() {
        return Err(AppError::BadRequest("上传文件不能为空".to_owned()));
    }

    let stored = state.storage.put_bytes(&file_name, &bytes).await?;
    let art_id = uuid::Uuid::new_v4().to_string();
    let now = Utc::now();
    let now_iso = now.to_rfc3339();

    sqlx::query(
        r#"
        INSERT INTO release_artifacts
            (id, release_id, os, arch, package_format, source_type, file_name, storage_key, external_url, file_size, sha256, download_count, is_recommended, created_at)
        VALUES (?, ?, ?, ?, ?, 'upload', ?, ?, NULL, ?, ?, 0, ?, ?)
        "#,
    )
    .bind(&art_id)
    .bind(&release_id)
    .bind(&os)
    .bind(&arch)
    .bind(&package_format)
    .bind(&file_name)
    .bind(&stored.storage_key)
    .bind(stored.file_size)
    .bind(&stored.sha256)
    .bind(i64::from(is_recommended))
    .bind(&now_iso)
    .execute(&state.pool)
    .await?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "upload_artifact",
        "release_artifact",
        &art_id,
        &format!("上传包体 {} ({} bytes)", file_name, stored.file_size),
    )
    .await;

    let base = state.config.public_base_url.trim_end_matches('/');
    Ok(Json(ReleaseArtifactDto {
        id: art_id.clone(),
        release_id,
        os,
        arch,
        package_format,
        source_type: "upload".to_owned(),
        file_name,
        download_url: format!("{base}/dl/{art_id}"),
        external_url: None,
        file_size: stored.file_size,
        sha256: stored.sha256,
        download_count: 0,
        is_recommended,
        created_at: now,
    }))
}

async fn delete_artifact(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    let row: Option<(Option<String>,)> =
        sqlx::query_as("SELECT storage_key FROM release_artifacts WHERE id = ?")
            .bind(&id)
            .fetch_optional(&state.pool)
            .await?;

    if let Some((Some(key),)) = row {
        let _ = state.storage.delete(&key).await;
    }

    sqlx::query("DELETE FROM release_artifacts WHERE id = ?")
        .bind(&id)
        .execute(&state.pool)
        .await?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "delete_artifact",
        "release_artifact",
        &id,
        "删除下载包体",
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

// ============================================================================
// Telemetry & Hardware Survey Admin
// ============================================================================

async fn get_telemetry_admin(
    State(state): State<AppState>,
    _admin: AdminIdentity,
) -> AppResult<Json<TelemetryOverview>> {
    Ok(Json(build_telemetry_overview(&state.pool).await?))
}

async fn get_campaigns(
    State(state): State<AppState>,
    _admin: AdminIdentity,
) -> AppResult<Json<Vec<SurveyCampaignDto>>> {
    Ok(Json(list_survey_campaigns(&state.pool).await?))
}

#[derive(Deserialize)]
struct UpsertCampaignRequest {
    slug: String,
    title: String,
    description: String,
    active: bool,
    sample_rate_percent: i64,
    cooldown_days: i64,
    ends_at: Option<DateTime<Utc>>,
}

async fn create_campaign(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Json(req): Json<UpsertCampaignRequest>,
) -> AppResult<Json<SurveyCampaignDto>> {
    let id = uuid::Uuid::new_v4().to_string();
    let now = Utc::now();
    let now_iso = now.to_rfc3339();
    let sample = req.sample_rate_percent.clamp(1, 100);
    let cooldown = req.cooldown_days.clamp(1, 365);

    sqlx::query(
        r#"
        INSERT INTO survey_campaigns (id, slug, title, description, active, sample_rate_percent, cooldown_days, starts_at, ends_at, created_at)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(&id)
    .bind(req.slug.trim())
    .bind(req.title.trim())
    .bind(&req.description)
    .bind(i64::from(req.active))
    .bind(sample)
    .bind(cooldown)
    .bind(&now_iso)
    .bind(req.ends_at.map(|d| d.to_rfc3339()))
    .bind(&now_iso)
    .execute(&state.pool)
    .await?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "create_survey_campaign",
        "survey_campaign",
        &id,
        &format!("创建硬件调查活动 {}", req.title),
    )
    .await;

    Ok(Json(SurveyCampaignDto {
        id,
        slug: req.slug,
        title: req.title,
        description: req.description,
        active: req.active,
        sample_rate_percent: sample,
        cooldown_days: cooldown,
        starts_at: now,
        ends_at: req.ends_at,
        submission_count: 0,
    }))
}

async fn update_campaign(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
    Json(req): Json<UpsertCampaignRequest>,
) -> AppResult<StatusCode> {
    let sample = req.sample_rate_percent.clamp(1, 100);
    let cooldown = req.cooldown_days.clamp(1, 365);
    sqlx::query(
        "UPDATE survey_campaigns SET title = ?, description = ?, active = ?, sample_rate_percent = ?, cooldown_days = ?, ends_at = ? WHERE id = ?",
    )
    .bind(req.title.trim())
    .bind(&req.description)
    .bind(i64::from(req.active))
    .bind(sample)
    .bind(cooldown)
    .bind(req.ends_at.map(|d| d.to_rfc3339()))
    .bind(&id)
    .execute(&state.pool)
    .await?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "update_survey_campaign",
        "survey_campaign",
        &id,
        &format!("更新硬件调查活动（active={}）", req.active),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct HardwareQuery {
    campaign_id: Option<String>,
    os: Option<String>,
}

async fn get_hardware_report_admin(
    State(state): State<AppState>,
    _admin: AdminIdentity,
    Query(q): Query<HardwareQuery>,
) -> AppResult<Json<HardwareReportDto>> {
    Ok(Json(
        build_hardware_report(&state.pool, q.campaign_id.as_deref(), q.os.as_deref()).await?,
    ))
}

async fn export_hardware_csv(
    State(state): State<AppState>,
    _admin: AdminIdentity,
    Query(q): Query<HardwareQuery>,
) -> AppResult<Response> {
    type Row = (
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
    );

    let rows: Vec<Row> = if let Some(cid) = &q.campaign_id {
        sqlx::query_as(
            "SELECT submitted_at, os, arch, device_form_factor, cpu_cores_bucket, ram_bucket, gpu_vendor, gpu_model, resolution_bucket, gamepad_type, java_major FROM hardware_submissions WHERE campaign_id = ? ORDER BY submitted_at DESC",
        )
        .bind(cid)
        .fetch_all(&state.pool)
        .await?
    } else {
        sqlx::query_as(
            "SELECT submitted_at, os, arch, device_form_factor, cpu_cores_bucket, ram_bucket, gpu_vendor, gpu_model, resolution_bucket, gamepad_type, java_major FROM hardware_submissions ORDER BY submitted_at DESC",
        )
        .fetch_all(&state.pool)
        .await?
    };

    let mut csv = String::from(
        "submitted_at,os,arch,form_factor,cpu_cores,ram,gpu_vendor,gpu_model,resolution,gamepad,java\n",
    );
    for r in rows {
        let esc = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{}\n",
            esc(&r.0),
            esc(&r.1),
            esc(&r.2),
            esc(&r.3),
            esc(&r.4),
            esc(&r.5),
            esc(&r.6),
            esc(&r.7),
            esc(&r.8),
            esc(&r.9),
            esc(&r.10)
        ));
    }

    let mut resp = csv.into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    resp.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"piportal-hardware-survey.csv\""),
    );
    Ok(resp)
}

// ============================================================================
// Client Push Management
// ============================================================================

async fn list_push_admin(
    State(state): State<AppState>,
    _admin: AdminIdentity,
) -> AppResult<Json<Vec<PushMessageDto>>> {
    Ok(Json(load_push_messages(&state.pool).await?))
}

#[derive(Deserialize)]
struct UpsertPushRequest {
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

async fn create_push(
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

async fn update_push(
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
struct BroadcastResult {
    delivered_to_live_streams: usize,
}

async fn broadcast_push_now(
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

async fn revoke_push(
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

async fn delete_push(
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

// ============================================================================
// Audit Logs
// ============================================================================

#[derive(Serialize)]
struct AuditLogItem {
    id: String,
    actor_username: String,
    action: String,
    target_type: String,
    target_id: String,
    detail: String,
    created_at: String,
}

async fn list_audit_logs(
    State(state): State<AppState>,
    _admin: AdminIdentity,
) -> AppResult<Json<Vec<AuditLogItem>>> {
    let rows: Vec<(String, String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT id, actor_username, action, target_type, target_id, detail, created_at FROM admin_audit_logs ORDER BY created_at DESC LIMIT 60",
    )
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(
        rows.into_iter()
            .map(
                |(id, actor_username, action, target_type, target_id, detail, created_at)| {
                    AuditLogItem {
                        id,
                        actor_username,
                        action,
                        target_type,
                        target_id,
                        detail,
                        created_at,
                    }
                },
            )
            .collect(),
    ))
}
