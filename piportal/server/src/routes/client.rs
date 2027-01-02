use std::convert::Infallible;
use std::time::Duration;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    response::sse::{Event, KeepAlive, Sse},
    routing::{get, post},
};
use chrono::Utc;
use futures_util::stream::Stream;
use serde::{Deserialize, Serialize};
use tokio_stream::{StreamExt, wrappers::BroadcastStream};

use crate::{
    db::{load_push_messages, load_releases},
    domain::{
        ActivateRequest, ClientContext, ClientSyncResponse, HardwareSubmitRequest,
        HeartbeatRequest, ReleaseDto, SubmitFeedbackRequest, bucket_ram_mb, hits_sample,
        normalize_cpu_cores, normalize_gpu_vendor, normalize_resolution, redact_sensitive_text,
    },
    error::{AppError, AppResult},
    push::PushBroadcastEvent,
    routes::analytics::list_survey_campaigns,
    routes::webhooks::dispatch_webhook_event,
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/telemetry/activate", post(activate))
        .route("/api/v1/telemetry/heartbeat", post(heartbeat))
        .route("/api/v1/survey/submit", post(submit_hardware_survey))
        .route("/api/v1/feedback", post(submit_feedback))
        .route("/api/v1/releases/latest", get(latest_release))
        .route("/api/v1/client/sync", get(client_sync))
        .route("/api/v1/client/push/stream", get(push_stream))
        .route("/api/v1/client/messages/{id}/ack", post(ack_message))
}

#[derive(Serialize)]
struct OkAck {
    ok: bool,
    recorded_at: String,
}

async fn activate(
    State(state): State<AppState>,
    Json(req): Json<ActivateRequest>,
) -> AppResult<Json<OkAck>> {
    if req.install_id.trim().len() < 8 || req.install_id.len() > 128 {
        return Err(AppError::BadRequest("install_id 长度无效".to_owned()));
    }
    let now = Utc::now();
    let now_iso = now.to_rfc3339();
    let today = now.format("%Y-%m-%d").to_string();
    let form_factor = req
        .device_form_factor
        .unwrap_or_else(|| "desktop".to_owned());
    let is_deck = i64::from(form_factor.eq_ignore_ascii_case("steam_deck"));

    sqlx::query(
        r#"
        INSERT INTO client_installations
            (install_id, first_seen_at, first_seen_date, last_seen_at, app_version, channel, os, os_version, arch, device_form_factor, is_steam_deck, locale)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(install_id) DO UPDATE SET
            last_seen_at = excluded.last_seen_at,
            app_version = excluded.app_version,
            channel = excluded.channel,
            os_version = COALESCE(excluded.os_version, client_installations.os_version),
            device_form_factor = excluded.device_form_factor,
            is_steam_deck = excluded.is_steam_deck,
            locale = COALESCE(excluded.locale, client_installations.locale)
        "#,
    )
    .bind(req.install_id.trim())
    .bind(&now_iso)
    .bind(&today)
    .bind(&now_iso)
    .bind(&req.app_version)
    .bind(&req.channel)
    .bind(&req.os)
    .bind(&req.os_version)
    .bind(&req.arch)
    .bind(&form_factor)
    .bind(is_deck)
    .bind(&req.locale)
    .execute(&state.pool)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO daily_active_installs (day, install_id, app_version, os)
        VALUES (?, ?, ?, ?)
        ON CONFLICT(day, install_id) DO UPDATE SET app_version = excluded.app_version
        "#,
    )
    .bind(&today)
    .bind(req.install_id.trim())
    .bind(&req.app_version)
    .bind(&req.os)
    .execute(&state.pool)
    .await?;

    state.cache.invalidate_prefix("analytics:");
    state.cache.invalidate_prefix("public:");

    Ok(Json(OkAck {
        ok: true,
        recorded_at: now_iso,
    }))
}

async fn heartbeat(
    State(state): State<AppState>,
    Json(req): Json<HeartbeatRequest>,
) -> AppResult<Json<OkAck>> {
    if req.install_id.trim().len() < 8 {
        return Err(AppError::BadRequest("install_id 无效".to_owned()));
    }
    let now = Utc::now();
    let now_iso = now.to_rfc3339();
    let today = now.format("%Y-%m-%d").to_string();
    let is_deck = i64::from(req.is_steam_deck.unwrap_or(false));
    let form_factor = if is_deck == 1 { "steam_deck" } else { "desktop" };

    sqlx::query(
        r#"
        INSERT INTO client_installations
            (install_id, first_seen_at, first_seen_date, last_seen_at, app_version, channel, os, os_version, arch, device_form_factor, is_steam_deck, locale)
        VALUES (?, ?, ?, ?, ?, ?, ?, NULL, ?, ?, ?, NULL)
        ON CONFLICT(install_id) DO UPDATE SET
            last_seen_at = excluded.last_seen_at,
            app_version = excluded.app_version,
            channel = excluded.channel,
            is_steam_deck = CASE WHEN excluded.is_steam_deck = 1 THEN 1 ELSE client_installations.is_steam_deck END
        "#,
    )
    .bind(req.install_id.trim())
    .bind(&now_iso)
    .bind(&today)
    .bind(&now_iso)
    .bind(&req.app_version)
    .bind(&req.channel)
    .bind(&req.os)
    .bind(&req.arch)
    .bind(form_factor)
    .bind(is_deck)
    .execute(&state.pool)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO daily_active_installs (day, install_id, app_version, os)
        VALUES (?, ?, ?, ?)
        ON CONFLICT(day, install_id) DO UPDATE SET app_version = excluded.app_version
        "#,
    )
    .bind(&today)
    .bind(req.install_id.trim())
    .bind(&req.app_version)
    .bind(&req.os)
    .execute(&state.pool)
    .await?;

    state.cache.invalidate_prefix("analytics:");

    Ok(Json(OkAck {
        ok: true,
        recorded_at: now_iso,
    }))
}

async fn submit_hardware_survey(
    State(state): State<AppState>,
    Json(req): Json<HardwareSubmitRequest>,
) -> AppResult<Json<OkAck>> {
    if req.install_id.trim().len() < 8 {
        return Err(AppError::BadRequest("install_id 无效".to_owned()));
    }

    let exists: Option<(i64,)> =
        sqlx::query_as("SELECT active FROM survey_campaigns WHERE id = ?")
            .bind(&req.campaign_id)
            .fetch_optional(&state.pool)
            .await?;

    let Some((active,)) = exists else {
        return Err(AppError::NotFound("硬件调查活动不存在".to_owned()));
    };
    if active == 0 {
        return Err(AppError::BadRequest("该硬件调查活动已结束".to_owned()));
    }

    let now_iso = Utc::now().to_rfc3339();
    let ram_bucket = bucket_ram_mb(req.ram_total_mb);
    let res_bucket = normalize_resolution(req.display_width, req.display_height);
    let gpu_vendor = normalize_gpu_vendor(&req.gpu_vendor, &req.gpu_model);
    let cores_bucket = normalize_cpu_cores(req.cpu_cores_logical);
    let gamepad = req
        .gamepad_type
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "None".to_owned());
    let java_major = req
        .java_major
        .map(|v| format!("Java {v}"))
        .unwrap_or_else(|| "Unknown".to_owned());
    let preferred_loader = req
        .preferred_loader
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Vanilla".to_owned());
    let raw_json = serde_json::to_string(&req).unwrap_or_else(|_| "{}".to_owned());

    sqlx::query(
        r#"
        INSERT INTO hardware_submissions (
            id, campaign_id, install_id, os, os_version, arch, device_form_factor, is_steam_deck,
            cpu_vendor, cpu_model, cpu_cores_logical, cpu_cores_bucket, ram_total_mb, ram_bucket,
            gpu_vendor, gpu_model, gpu_backend, resolution_bucket, ui_scale, gamepad_type,
            java_major, preferred_loader, jvm_max_mem_mb, locale, raw_json, submitted_at
        )
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(campaign_id, install_id) DO UPDATE SET
            os = excluded.os,
            os_version = excluded.os_version,
            arch = excluded.arch,
            device_form_factor = excluded.device_form_factor,
            is_steam_deck = excluded.is_steam_deck,
            cpu_vendor = excluded.cpu_vendor,
            cpu_model = excluded.cpu_model,
            cpu_cores_logical = excluded.cpu_cores_logical,
            cpu_cores_bucket = excluded.cpu_cores_bucket,
            ram_total_mb = excluded.ram_total_mb,
            ram_bucket = excluded.ram_bucket,
            gpu_vendor = excluded.gpu_vendor,
            gpu_model = excluded.gpu_model,
            gpu_backend = excluded.gpu_backend,
            resolution_bucket = excluded.resolution_bucket,
            ui_scale = excluded.ui_scale,
            gamepad_type = excluded.gamepad_type,
            java_major = excluded.java_major,
            preferred_loader = excluded.preferred_loader,
            jvm_max_mem_mb = excluded.jvm_max_mem_mb,
            locale = excluded.locale,
            raw_json = excluded.raw_json,
            submitted_at = excluded.submitted_at
        "#,
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(&req.campaign_id)
    .bind(req.install_id.trim())
    .bind(&req.os)
    .bind(&req.os_version)
    .bind(&req.arch)
    .bind(&req.device_form_factor)
    .bind(i64::from(req.is_steam_deck))
    .bind(&req.cpu_vendor)
    .bind(&req.cpu_model)
    .bind(req.cpu_cores_logical)
    .bind(&cores_bucket)
    .bind(req.ram_total_mb)
    .bind(&ram_bucket)
    .bind(&gpu_vendor)
    .bind(&req.gpu_model)
    .bind(&req.gpu_backend)
    .bind(&res_bucket)
    .bind(req.ui_scale)
    .bind(&gamepad)
    .bind(&java_major)
    .bind(&preferred_loader)
    .bind(req.jvm_max_mem_mb)
    .bind(&req.locale)
    .bind(&raw_json)
    .bind(&now_iso)
    .execute(&state.pool)
    .await?;

    state.cache.invalidate_prefix("analytics:");
    state.cache.invalidate_prefix("public:");

    Ok(Json(OkAck {
        ok: true,
        recorded_at: now_iso,
    }))
}

async fn submit_feedback(
    State(state): State<AppState>,
    Json(req): Json<SubmitFeedbackRequest>,
) -> AppResult<Json<OkAck>> {
    let title = req.title.trim();
    let message = req.message.trim();
    if title.is_empty() || title.len() > 160 {
        return Err(AppError::BadRequest("反馈标题不能为空且不超过 160 字".to_owned()));
    }
    if message.is_empty() || message.len() > 4000 {
        return Err(AppError::BadRequest("反馈正文不能为空且不超过 4000 字".to_owned()));
    }
    let category = match req.category.trim().to_ascii_lowercase().as_str() {
        "bug" | "feature" | "performance" | "handheld" | "other" => {
            req.category.trim().to_ascii_lowercase()
        }
        _ => "other".to_owned(),
    };
    let rating = req.rating.map(|r| r.clamp(1, 5));

    let now = Utc::now();
    let now_iso = now.to_rfc3339();
    let today = now.format("%Y-%m-%d").to_string();
    let safe_message = redact_sensitive_text(message);
    let safe_diag = req
        .diagnostics_summary
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| redact_sensitive_text(&s.chars().take(2000).collect::<String>()));

    sqlx::query(
        r#"
        INSERT INTO user_feedback (
            id, install_id, category, title, message, rating, status, admin_note,
            app_version, channel, os, arch, device_form_factor, is_steam_deck,
            locale, contact, diagnostics_summary, created_date, created_at, updated_at
        )
        VALUES (?, ?, ?, ?, ?, ?, 'open', NULL, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(req.install_id.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(&category)
    .bind(title)
    .bind(&safe_message)
    .bind(rating)
    .bind(&req.app_version)
    .bind(&req.channel)
    .bind(&req.os)
    .bind(&req.arch)
    .bind(&req.device_form_factor)
    .bind(i64::from(req.is_steam_deck.unwrap_or(false)))
    .bind(&req.locale)
    .bind(req.contact.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(&safe_diag)
    .bind(&today)
    .bind(&now_iso)
    .bind(&now_iso)
    .execute(&state.pool)
    .await?;

    state.cache.invalidate_prefix("analytics:");

    if category == "bug" || rating.is_some_and(|r| r <= 2) {
        dispatch_webhook_event(
            state.clone(),
            "feedback.low_rating",
            format!("收到新问题反馈：[{category}] {title}"),
            format!(
                "评分：{} | OS：{} | 版本：{}",
                rating.map(|r| format!("{r}/5")).unwrap_or_else(|| "未评分".to_owned()),
                req.os.as_deref().unwrap_or("unknown"),
                req.app_version.as_deref().unwrap_or("unknown"),
            ),
            serde_json::json!({ "category": category, "rating": rating }),
        );
    }

    Ok(Json(OkAck {
        ok: true,
        recorded_at: now_iso,
    }))
}

#[derive(Deserialize)]
struct LatestReleaseQuery {
    channel: Option<String>,
    os: Option<String>,
    arch: Option<String>,
    install_id: Option<String>,
    include_staged: Option<bool>,
}

async fn latest_release(
    State(state): State<AppState>,
    Query(q): Query<LatestReleaseQuery>,
) -> AppResult<Json<Option<ReleaseDto>>> {
    let releases = load_releases(&state.pool, &state.config.public_base_url, true).await?;
    let include_staged = q.include_staged.unwrap_or(false);
    let install_id = q
        .install_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let mut picked = releases.into_iter().find(|r| {
        if let Some(ch) = &q.channel
            && !r.channel.eq_ignore_ascii_case(ch)
        {
            return false;
        }
        if r.rollout_percent >= 100 || include_staged {
            return true;
        }
        if r.rollout_percent <= 0 {
            return false;
        }
        if let Some(iid) = install_id {
            hits_sample(&format!("rollout:{}", r.id), iid, r.rollout_percent)
        } else {
            false
        }
    });

    if let Some(rel) = picked.as_mut() {
        if let Some(os) = &q.os {
            rel.artifacts.retain(|a| a.os.eq_ignore_ascii_case(os));
        }
        if let Some(arch) = &q.arch {
            rel.artifacts.retain(|a| a.arch.eq_ignore_ascii_case(arch));
        }
    }

    Ok(Json(picked))
}

#[derive(Deserialize)]
struct ClientSyncQuery {
    install_id: Option<String>,
    app_version: Option<String>,
    channel: Option<String>,
    os: Option<String>,
    arch: Option<String>,
    locale: Option<String>,
    is_steam_deck: Option<bool>,
}

impl From<ClientSyncQuery> for ClientContext {
    fn from(q: ClientSyncQuery) -> Self {
        Self {
            install_id: q.install_id,
            app_version: q.app_version.unwrap_or_else(|| "0.1.0-alpha.1".to_owned()),
            channel: q.channel.unwrap_or_else(|| "alpha".to_owned()),
            os: q.os.unwrap_or_else(|| "windows".to_owned()),
            arch: q.arch.unwrap_or_else(|| "x64".to_owned()),
            locale: q.locale.unwrap_or_else(|| "zh-CN".to_owned()),
            is_steam_deck: q.is_steam_deck.unwrap_or(false),
        }
    }
}

async fn client_sync(
    State(state): State<AppState>,
    Query(query): Query<ClientSyncQuery>,
) -> AppResult<Json<ClientSyncResponse>> {
    let ctx: ClientContext = query.into();
    let now = Utc::now();

    let releases = load_releases(&state.pool, &state.config.public_base_url, true).await?;
    let latest_release = releases
        .iter()
        .find(|r| r.channel.eq_ignore_ascii_case(&ctx.channel))
        .cloned()
        .or_else(|| releases.into_iter().next());

    let all_msgs = load_push_messages(&state.pool).await?;
    let messages = all_msgs
        .into_iter()
        .filter(|m| {
            m.status == "active"
                && m.starts_at <= now
                && m.expires_at.map(|e| e > now).unwrap_or(true)
                && m.target_rules.matches(&ctx)
        })
        .collect();

    let campaigns = list_survey_campaigns(&state.pool).await?;
    let mut survey_invitation = None;
    for c in campaigns {
        if !c.active || c.starts_at > now || c.ends_at.map(|e| e <= now).unwrap_or(false) {
            continue;
        }
        if let Some(iid) = &ctx.install_id {
            if !hits_sample(&c.id, iid, c.sample_rate_percent) {
                continue;
            }
            let already: (i64,) = sqlx::query_as(
                "SELECT COUNT(*) FROM hardware_submissions WHERE campaign_id = ? AND install_id = ?",
            )
            .bind(&c.id)
            .bind(iid)
            .fetch_one(&state.pool)
            .await?;
            if already.0 > 0 {
                continue;
            }
        }
        survey_invitation = Some(c);
        break;
    }

    Ok(Json(ClientSyncResponse {
        server_time: now,
        latest_release,
        messages,
        survey_invitation,
    }))
}

async fn push_stream(
    State(state): State<AppState>,
    Query(query): Query<ClientSyncQuery>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let ctx: ClientContext = query.into();
    let rx = state.push_hub.subscribe();

    let initial = tokio_stream::once(Ok(Event::default().event("connected").data(
        serde_json::json!({
            "connected_at": Utc::now().to_rfc3339(),
            "os": ctx.os,
            "channel": ctx.channel,
        })
        .to_string(),
    )));

    let updates = BroadcastStream::new(rx).filter_map(move |item| {
        let Ok(ev) = item else {
            return None;
        };
        match ev {
            PushBroadcastEvent::MessagePublished(msg) => {
                if !msg.target_rules.matches(&ctx) {
                    return None;
                }
                let data = serde_json::to_string(&msg).ok()?;
                Some(Ok(Event::default().event("push_message").data(data)))
            }
            PushBroadcastEvent::MessageRevoked { id } => {
                let data = serde_json::json!({ "id": id }).to_string();
                Some(Ok(Event::default().event("push_revoked").data(data)))
            }
        }
    });

    let stream = initial.chain(updates);
    Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(20))
            .text("ping"),
    )
}

#[derive(Deserialize)]
struct AckMessageRequest {
    install_id: String,
    event_type: String, // impression | click | dismiss
}

async fn ack_message(
    State(state): State<AppState>,
    Path(message_id): Path<String>,
    Json(req): Json<AckMessageRequest>,
) -> AppResult<Json<OkAck>> {
    if !matches!(
        req.event_type.as_str(),
        "impression" | "click" | "dismiss"
    ) {
        return Err(AppError::BadRequest("event_type 必须为 impression/click/dismiss".to_owned()));
    }
    if req.install_id.trim().len() < 4 {
        return Err(AppError::BadRequest("install_id 无效".to_owned()));
    }

    let now_iso = Utc::now().to_rfc3339();
    sqlx::query(
        r#"
        INSERT INTO push_message_events (message_id, install_id, event_type, created_at)
        VALUES (?, ?, ?, ?)
        ON CONFLICT(message_id, install_id, event_type) DO NOTHING
        "#,
    )
    .bind(&message_id)
    .bind(req.install_id.trim())
    .bind(&req.event_type)
    .bind(&now_iso)
    .execute(&state.pool)
    .await?;

    Ok(Json(OkAck {
        ok: true,
        recorded_at: now_iso,
    }))
}
