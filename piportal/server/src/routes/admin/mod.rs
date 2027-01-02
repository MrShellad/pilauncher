mod artifacts;
mod push;
mod releases;
mod telemetry;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode, header},
    routing::{delete, get, post, put},
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::{
    auth::{AdminIdentity, SESSION_COOKIE_NAME, create_session, verify_password, write_audit_log},
    db::{load_push_messages, load_releases, load_site_config},
    domain::{SiteConfig, TelemetryOverview},
    error::{AppError, AppResult},
    routes::analytics::{build_telemetry_overview, list_survey_campaigns},
    state::AppState,
};

use self::{
    artifacts::{create_link_artifact, delete_artifact, probe_artifact_mirrors, update_artifact_mirrors, upload_artifact},
    push::{broadcast_push_now, create_push, delete_push, list_push_admin, revoke_push, update_push},
    releases::{create_release, delete_release, list_releases_admin, publish_release_now, update_release, update_release_rollout, yank_release},
    telemetry::{create_campaign, delete_feedback_admin, export_feedback_csv, export_hardware_csv, get_campaigns, get_comprehensive_analytics, get_hardware_report_admin, get_telemetry_admin, list_feedback_admin, update_campaign, update_feedback_admin},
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
        .route("/api/admin/analytics/summary", get(get_comprehensive_analytics))
        .route("/api/admin/feedback", get(list_feedback_admin))
        .route("/api/admin/feedback/export", get(export_feedback_csv))
        .route(
            "/api/admin/feedback/{id}",
            put(update_feedback_admin).delete(delete_feedback_admin),
        )
        .route("/api/admin/site", get(get_site_admin).put(update_site_admin))
        .route("/api/admin/releases", get(list_releases_admin).post(create_release))
        .route(
            "/api/admin/releases/{id}",
            put(update_release).delete(delete_release),
        )
        .route(
            "/api/admin/releases/{id}/publish-now",
            post(publish_release_now),
        )
        .route("/api/admin/releases/{id}/yank", post(yank_release))
        .route("/api/admin/releases/{id}/rollout", put(update_release_rollout))
        .route(
            "/api/admin/releases/{id}/artifacts/link",
            post(create_link_artifact),
        )
        .route("/api/admin/artifacts/{id}", delete(delete_artifact))
        .route(
            "/api/admin/artifacts/{id}/mirrors",
            put(update_artifact_mirrors),
        )
        .route(
            "/api/admin/artifacts/{id}/mirrors/probe",
            post(probe_artifact_mirrors),
        )
        .route("/api/admin/telemetry", get(get_telemetry_admin))
        .route("/api/admin/hardware/campaigns", get(get_campaigns).post(create_campaign))
        .route("/api/admin/hardware/campaigns/{id}", put(update_campaign))
        .route("/api/admin/hardware/report", get(get_hardware_report_admin))
        .route("/api/admin/hardware/export", get(export_hardware_csv))
        .route("/api/admin/push", get(list_push_admin).post(create_push))
        .route("/api/admin/push/{id}", put(update_push).delete(delete_push))
        .route("/api/admin/push/{id}/broadcast", post(broadcast_push_now))
        .route("/api/admin/push/{id}/revoke", post(revoke_push))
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
    headers: HeaderMap,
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

    let ua = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok());
    let token = create_session(&state.pool, &user_id, state.config.session_ttl_hours, ua).await?;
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

    state.cache.invalidate_prefix("public:");
    Ok(Json(cfg))
}
