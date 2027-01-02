mod delivery;

pub use delivery::dispatch_webhook_event;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post, put},
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::json;

use crate::{
    auth::{AdminIdentity, write_audit_log},
    db::parse_dt,
    domain::{WebhookDeliveryDto, WebhookEndpointDto, WebhookOverviewResponse},
    error::{AppError, AppResult},
    state::AppState,
};

use self::delivery::{WebhookEventPayload, WebhookTarget, deliver_to_endpoint};


const VALID_PROVIDERS: &[&str] = &["discord", "feishu", "dingtalk", "slack", "generic"];
const VALID_EVENTS: &[&str] = &[
    "release.published",
    "release.yanked",
    "crash.new",
    "feedback.low_rating",
    "security.alert",
    "webhook.test",
];

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/admin/webhooks", get(list_webhooks).post(create_webhook))
        .route(
            "/api/admin/webhooks/{id}",
            put(update_webhook).delete(delete_webhook),
        )
        .route("/api/admin/webhooks/{id}/test", post(test_webhook))
}


// ============================================================================
// Admin Webhook Management Routes
// ============================================================================

async fn list_webhooks(
    State(state): State<AppState>,
    admin: AdminIdentity,
) -> AppResult<Json<WebhookOverviewResponse>> {
    admin.require_session_admin()?;

    type EpRow = (
        String,
        String,
        String,
        String,
        Option<String>,
        String,
        i64,
        Option<String>,
        Option<String>,
        String,
    );

    let ep_rows: Vec<EpRow> = sqlx::query_as(
        r#"
        SELECT id, name, provider, url, secret, events_json, enabled, last_status, last_triggered_at, created_at
        FROM webhook_endpoints
        ORDER BY created_at DESC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    let endpoints = ep_rows
        .into_iter()
        .map(
            |(id, name, provider, url, secret, events_json, enabled, last_status, last_triggered_at, created_at)| {
                WebhookEndpointDto {
                    id,
                    name,
                    provider,
                    url,
                    has_secret: secret.as_deref().is_some_and(|s| !s.is_empty()),
                    events: serde_json::from_str(&events_json).unwrap_or_default(),
                    enabled: enabled != 0,
                    last_status,
                    last_triggered_at: last_triggered_at.as_deref().map(parse_dt),
                    created_at: parse_dt(&created_at),
                }
            },
        )
        .collect();

    type DelRow = (
        String,
        String,
        String,
        String,
        i64,
        Option<i64>,
        Option<i64>,
        Option<String>,
        String,
    );

    let del_rows: Vec<DelRow> = sqlx::query_as(
        r#"
        SELECT id, webhook_id, webhook_name, event_type, success, http_status, latency_ms, error_message, created_at
        FROM webhook_deliveries
        ORDER BY created_at DESC
        LIMIT 50
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    let deliveries = del_rows
        .into_iter()
        .map(
            |(id, webhook_id, webhook_name, event_type, success, http_status, latency_ms, error_message, created_at)| {
                WebhookDeliveryDto {
                    id,
                    webhook_id,
                    webhook_name,
                    event_type,
                    success: success != 0,
                    http_status,
                    latency_ms,
                    error_message,
                    created_at: parse_dt(&created_at),
                }
            },
        )
        .collect();

    Ok(Json(WebhookOverviewResponse {
        endpoints,
        deliveries,
    }))
}

#[derive(Deserialize)]
struct UpsertWebhookRequest {
    name: String,
    provider: String,
    url: String,
    secret: Option<String>,
    events: Vec<String>,
    enabled: Option<bool>,
}

async fn create_webhook(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Json(req): Json<UpsertWebhookRequest>,
) -> AppResult<Json<WebhookEndpointDto>> {
    admin.require_write("releases:publish")?;
    let name = req.name.trim();
    let url = req.url.trim();
    if name.is_empty() || name.len() > 80 {
        return Err(AppError::BadRequest("Webhook 名称不能为空且不超过 80 字".to_owned()));
    }
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(AppError::BadRequest("Webhook URL 必须以 http:// 或 https:// 开头".to_owned()));
    }
    let provider = req.provider.trim().to_ascii_lowercase();
    if !VALID_PROVIDERS.contains(&provider.as_str()) {
        return Err(AppError::BadRequest(
            "不支持的 Webhook 平台类型".to_owned(),
        ));
    }

    let mut events: Vec<String> = req
        .events
        .into_iter()
        .map(|e| e.trim().to_ascii_lowercase())
        .filter(|e| VALID_EVENTS.contains(&e.as_str()))
        .collect();
    events.sort();
    events.dedup();
    if events.is_empty() {
        return Err(AppError::BadRequest("请至少订阅一个告警事件".to_owned()));
    }

    let id = uuid::Uuid::new_v4().to_string();
    let now = Utc::now();
    let enabled = req.enabled.unwrap_or(true);
    let clean_secret = req
        .secret
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let events_json =
        serde_json::to_string(&events).map_err(|e| AppError::Internal(e.to_string()))?;

    sqlx::query(
        r#"
        INSERT INTO webhook_endpoints
            (id, name, provider, url, secret, events_json, enabled, last_status, last_triggered_at, created_at)
        VALUES (?, ?, ?, ?, ?, ?, ?, NULL, NULL, ?)
        "#,
    )
    .bind(&id)
    .bind(name)
    .bind(&provider)
    .bind(url)
    .bind(&clean_secret)
    .bind(&events_json)
    .bind(i64::from(enabled))
    .bind(now.to_rfc3339())
    .execute(&state.pool)
    .await?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "create_webhook",
        "webhook",
        &id,
        &format!("新增 {provider} 告警通道「{name}」"),
    )
    .await;

    Ok(Json(WebhookEndpointDto {
        id,
        name: name.to_owned(),
        provider,
        url: url.to_owned(),
        has_secret: clean_secret.is_some(),
        events,
        enabled,
        last_status: None,
        last_triggered_at: None,
        created_at: now,
    }))
}

async fn update_webhook(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
    Json(req): Json<UpsertWebhookRequest>,
) -> AppResult<StatusCode> {
    admin.require_write("releases:publish")?;
    let name = req.name.trim();
    let url = req.url.trim();
    if name.is_empty() || (!url.starts_with("http://") && !url.starts_with("https://")) {
        return Err(AppError::BadRequest("名称与有效 URL 不能为空".to_owned()));
    }
    let provider = req.provider.trim().to_ascii_lowercase();
    if !VALID_PROVIDERS.contains(&provider.as_str()) {
        return Err(AppError::BadRequest("不支持的 Webhook 平台类型".to_owned()));
    }
    let mut events: Vec<String> = req
        .events
        .into_iter()
        .map(|e| e.trim().to_ascii_lowercase())
        .filter(|e| VALID_EVENTS.contains(&e.as_str()))
        .collect();
    events.sort();
    events.dedup();
    if events.is_empty() {
        return Err(AppError::BadRequest("请至少订阅一个告警事件".to_owned()));
    }
    let events_json =
        serde_json::to_string(&events).map_err(|e| AppError::Internal(e.to_string()))?;
    let enabled = req.enabled.unwrap_or(true);

    let res = if let Some(sec) = req.secret {
        let clean_sec = sec.trim().to_owned();
        let opt_sec = if clean_sec.is_empty() {
            None
        } else {
            Some(clean_sec)
        };
        sqlx::query(
            "UPDATE webhook_endpoints SET name = ?, provider = ?, url = ?, secret = ?, events_json = ?, enabled = ? WHERE id = ?",
        )
        .bind(name)
        .bind(&provider)
        .bind(url)
        .bind(&opt_sec)
        .bind(&events_json)
        .bind(i64::from(enabled))
        .bind(&id)
        .execute(&state.pool)
        .await?
    } else {
        sqlx::query(
            "UPDATE webhook_endpoints SET name = ?, provider = ?, url = ?, events_json = ?, enabled = ? WHERE id = ?",
        )
        .bind(name)
        .bind(&provider)
        .bind(url)
        .bind(&events_json)
        .bind(i64::from(enabled))
        .bind(&id)
        .execute(&state.pool)
        .await?
    };

    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Webhook 通道不存在".to_owned()));
    }

    write_audit_log(
        &state.pool,
        &admin.username,
        "update_webhook",
        "webhook",
        &id,
        &format!("更新告警通道「{name}」(enabled={enabled})"),
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

async fn delete_webhook(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    admin.require_write("releases:publish")?;
    sqlx::query("DELETE FROM webhook_endpoints WHERE id = ?")
        .bind(&id)
        .execute(&state.pool)
        .await?;
    write_audit_log(
        &state.pool,
        &admin.username,
        "delete_webhook",
        "webhook",
        &id,
        "删除 Webhook 告警通道",
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

async fn test_webhook(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
) -> AppResult<Json<WebhookDeliveryDto>> {
    admin.require_write("releases:publish")?;
    type EpRow = (String, String, String, Option<String>);
    let row: Option<EpRow> = sqlx::query_as(
        "SELECT name, provider, url, secret FROM webhook_endpoints WHERE id = ? LIMIT 1",
    )
    .bind(&id)
    .fetch_optional(&state.pool)
    .await?;
    let (name, provider, url, secret) =
        row.ok_or_else(|| AppError::NotFound("Webhook 通道不存在".to_owned()))?;

    let summary = format!("由管理员 @{} 发起连通性测试，通道配置正常。", admin.username);
    let data = json!({ "actor": admin.username });
    let delivery = deliver_to_endpoint(
        &state,
        WebhookTarget {
            id: &id,
            name: &name,
            provider: &provider,
            url: &url,
            secret: secret.as_deref(),
        },
        WebhookEventPayload {
            event_type: "webhook.test",
            title: "PiPortal 运维告警通道测试通知",
            summary: &summary,
            data: &data,
        },
    )
    .await;

    Ok(Json(delivery))
}
