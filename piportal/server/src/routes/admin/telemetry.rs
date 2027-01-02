use std::time::Duration;

use axum::{
    Json,
    extract::{Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use serde::Deserialize;

use crate::{
    auth::{AdminIdentity, write_audit_log},
    db::parse_dt,
    domain::{
        ComprehensiveAnalyticsDto, FeedbackItemDto, FeedbackListResponse, HardwareReportDto,
        SurveyCampaignDto, TelemetryOverview,
    },
    error::{AppError, AppResult},
    routes::analytics::{
        build_comprehensive_analytics, build_hardware_report, build_telemetry_overview,
        list_survey_campaigns,
    },
    state::AppState,
};

// ============================================================================
// Telemetry & Hardware Survey Admin
// ============================================================================

pub(super) async fn get_telemetry_admin(
    State(state): State<AppState>,
    _admin: AdminIdentity,
) -> AppResult<Json<TelemetryOverview>> {
    Ok(Json(build_telemetry_overview(&state.pool).await?))
}

pub(super) async fn get_campaigns(
    State(state): State<AppState>,
    _admin: AdminIdentity,
) -> AppResult<Json<Vec<SurveyCampaignDto>>> {
    Ok(Json(list_survey_campaigns(&state.pool).await?))
}

#[derive(Deserialize)]
pub(super) struct UpsertCampaignRequest {
    slug: String,
    title: String,
    description: String,
    active: bool,
    sample_rate_percent: i64,
    cooldown_days: i64,
    ends_at: Option<DateTime<Utc>>,
}

pub(super) async fn create_campaign(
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

pub(super) async fn update_campaign(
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
pub(super) struct HardwareQuery {
    campaign_id: Option<String>,
    os: Option<String>,
}

pub(super) async fn get_hardware_report_admin(
    State(state): State<AppState>,
    _admin: AdminIdentity,
    Query(q): Query<HardwareQuery>,
) -> AppResult<Json<HardwareReportDto>> {
    Ok(Json(
        build_hardware_report(&state.pool, q.campaign_id.as_deref(), q.os.as_deref()).await?,
    ))
}

pub(super) async fn export_hardware_csv(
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
// Comprehensive Analytics & User Feedback Management
// ============================================================================

#[derive(Deserialize)]
pub(super) struct AnalyticsSummaryQuery {
    days: Option<i64>,
}

pub(super) async fn get_comprehensive_analytics(
    State(state): State<AppState>,
    _admin: AdminIdentity,
    Query(q): Query<AnalyticsSummaryQuery>,
) -> AppResult<Json<ComprehensiveAnalyticsDto>> {
    let days = q.days.unwrap_or(30).clamp(7, 90);
    let cache_key = format!("analytics:summary:{days}");
    if let Some(cached) = state.cache.get::<ComprehensiveAnalyticsDto>(&cache_key) {
        return Ok(Json(cached));
    }
    let summary = build_comprehensive_analytics(&state.pool, days).await?;
    state
        .cache
        .insert(cache_key, &summary, Duration::from_secs(15));
    Ok(Json(summary))
}

#[derive(Deserialize)]
pub(super) struct FeedbackListQuery {
    status: Option<String>,
    category: Option<String>,
    os: Option<String>,
    q: Option<String>,
    limit: Option<i64>,
}

pub(super) async fn list_feedback_admin(
    State(state): State<AppState>,
    _admin: AdminIdentity,
    Query(query): Query<FeedbackListQuery>,
) -> AppResult<Json<FeedbackListResponse>> {
    let limit = query.limit.unwrap_or(100).clamp(1, 500);
    let mut sql = String::from(
        r#"
        SELECT id, install_id, category, title, message, rating, status, admin_note,
               app_version, channel, os, arch, device_form_factor, is_steam_deck,
               locale, contact, diagnostics_summary, created_at, updated_at
        FROM user_feedback
        WHERE 1=1
        "#,
    );

    if query.status.as_deref().is_some_and(|s| !s.is_empty() && s != "all") {
        sql.push_str(" AND status = ?");
    }
    if query.category.as_deref().is_some_and(|s| !s.is_empty() && s != "all") {
        sql.push_str(" AND category = ?");
    }
    if query.os.as_deref().is_some_and(|s| !s.is_empty() && s != "all") {
        sql.push_str(" AND LOWER(COALESCE(os, '')) = LOWER(?)");
    }
    if query.q.as_deref().is_some_and(|s| !s.trim().is_empty()) {
        sql.push_str(" AND (title LIKE ? OR message LIKE ?)");
    }
    sql.push_str(" ORDER BY created_at DESC LIMIT ?");

    #[derive(sqlx::FromRow)]
    struct FeedbackRow {
        id: String,
        install_id: Option<String>,
        category: String,
        title: String,
        message: String,
        rating: Option<i64>,
        status: String,
        admin_note: Option<String>,
        app_version: Option<String>,
        channel: Option<String>,
        os: Option<String>,
        arch: Option<String>,
        device_form_factor: Option<String>,
        is_steam_deck: i64,
        locale: Option<String>,
        contact: Option<String>,
        diagnostics_summary: Option<String>,
        created_at: String,
        updated_at: String,
    }

    let mut q_builder = sqlx::query_as::<_, FeedbackRow>(&sql);
    if let Some(st) = query.status.as_deref().filter(|s| !s.is_empty() && *s != "all") {
        q_builder = q_builder.bind(st);
    }
    if let Some(cat) = query.category.as_deref().filter(|s| !s.is_empty() && *s != "all") {
        q_builder = q_builder.bind(cat);
    }
    if let Some(os) = query.os.as_deref().filter(|s| !s.is_empty() && *s != "all") {
        q_builder = q_builder.bind(os);
    }
    if let Some(keyword) = query.q.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let pattern = format!("%{keyword}%");
        q_builder = q_builder.bind(pattern.clone()).bind(pattern);
    }
    q_builder = q_builder.bind(limit);

    let rows = q_builder.fetch_all(&state.pool).await?;

    let (total,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM user_feedback")
        .fetch_one(&state.pool)
        .await?;
    let (open_count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM user_feedback WHERE status IN ('open', 'triaged')")
            .fetch_one(&state.pool)
            .await?;
    let (avg_rating,): (Option<f64>,) =
        sqlx::query_as("SELECT AVG(CAST(rating AS REAL)) FROM user_feedback WHERE rating IS NOT NULL")
            .fetch_one(&state.pool)
            .await?;

    let items = rows
        .into_iter()
        .map(|r| FeedbackItemDto {
            id: r.id,
            install_id: r.install_id,
            category: r.category,
            title: r.title,
            message: r.message,
            rating: r.rating,
            status: r.status,
            admin_note: r.admin_note,
            app_version: r.app_version,
            channel: r.channel,
            os: r.os,
            arch: r.arch,
            device_form_factor: r.device_form_factor,
            is_steam_deck: r.is_steam_deck != 0,
            locale: r.locale,
            contact: r.contact,
            diagnostics_summary: r.diagnostics_summary,
            created_at: parse_dt(&r.created_at),
            updated_at: parse_dt(&r.updated_at),
        })
        .collect();

    Ok(Json(FeedbackListResponse {
        total,
        open_count,
        average_rating: avg_rating.map(|v| (v * 100.0).round() / 100.0),
        items,
    }))
}

#[derive(Deserialize)]
pub(super) struct UpdateFeedbackRequest {
    status: String,
    admin_note: Option<String>,
}

pub(super) async fn update_feedback_admin(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
    Json(req): Json<UpdateFeedbackRequest>,
) -> AppResult<StatusCode> {
    if !matches!(
        req.status.as_str(),
        "open" | "triaged" | "resolved" | "closed"
    ) {
        return Err(AppError::BadRequest(
            "status 必须为 open / triaged / resolved / closed".to_owned(),
        ));
    }
    let now = Utc::now().to_rfc3339();
    let res = sqlx::query(
        "UPDATE user_feedback SET status = ?, admin_note = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&req.status)
    .bind(&req.admin_note)
    .bind(&now)
    .bind(&id)
    .execute(&state.pool)
    .await?;

    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("反馈记录不存在".to_owned()));
    }

    write_audit_log(
        &state.pool,
        &admin.username,
        "update_feedback",
        "user_feedback",
        &id,
        &format!("更新用户反馈状态为 {}", req.status),
    )
    .await;
    state.cache.invalidate_prefix("analytics:");
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn delete_feedback_admin(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    sqlx::query("DELETE FROM user_feedback WHERE id = ?")
        .bind(&id)
        .execute(&state.pool)
        .await?;
    write_audit_log(
        &state.pool,
        &admin.username,
        "delete_feedback",
        "user_feedback",
        &id,
        "删除用户反馈记录",
    )
    .await;
    state.cache.invalidate_prefix("analytics:");
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn export_feedback_csv(
    State(state): State<AppState>,
    _admin: AdminIdentity,
) -> AppResult<Response> {
    type Row = (
        String,
        String,
        String,
        String,
        Option<i64>,
        Option<String>,
        Option<String>,
        Option<String>,
        String,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT created_at, status, category, title, rating, os, arch, app_version, message FROM user_feedback ORDER BY created_at DESC LIMIT 2000",
    )
    .fetch_all(&state.pool)
    .await?;

    let mut csv = String::from("created_at,status,category,title,rating,os,arch,app_version,message\n");
    for r in rows {
        let esc = |s: &str| format!("\"{}\"", s.replace('"', "\"\"").replace('\n', " "));
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{},{}\n",
            esc(&r.0),
            esc(&r.1),
            esc(&r.2),
            esc(&r.3),
            r.4.map(|v| v.to_string()).unwrap_or_default(),
            esc(r.5.as_deref().unwrap_or("")),
            esc(r.6.as_deref().unwrap_or("")),
            esc(r.7.as_deref().unwrap_or("")),
            esc(&r.8),
        ));
    }

    let mut resp = csv.into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    resp.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"piportal-user-feedback.csv\""),
    );
    Ok(resp)
}
