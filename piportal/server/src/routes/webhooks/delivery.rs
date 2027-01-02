use std::net::IpAddr;
use std::time::{Duration, Instant};

use chrono::Utc;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{
    domain::WebhookDeliveryDto,
    state::AppState,
};

/// Pure RFC 2104 HMAC-SHA256 hex digest using existing `sha2` crate (zero extra dependencies).
fn hmac_sha256_hex(secret: &str, message: &[u8]) -> String {
    const BLOCK_SIZE: usize = 64;
    let mut key_block = [0u8; BLOCK_SIZE];
    let key_bytes = secret.as_bytes();
    if key_bytes.len() > BLOCK_SIZE {
        let mut h = Sha256::new();
        h.update(key_bytes);
        let digest = h.finalize();
        key_block[..32].copy_from_slice(&digest);
    } else {
        key_block[..key_bytes.len()].copy_from_slice(key_bytes);
    }

    let mut ipad = [0x36u8; BLOCK_SIZE];
    let mut opad = [0x5cu8; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }

    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(message);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    hex::encode(outer.finalize())
}

fn build_provider_payload(
    provider: &str,
    event_type: &str,
    title: &str,
    summary: &str,
    data: &Value,
) -> Value {
    let ts = Utc::now().to_rfc3339();
    match provider {
        "discord" => json!({
            "content": format!("**[PiPortal · {event_type}] {title}**\n{summary}")
        }),
        "feishu" => json!({
            "msg_type": "text",
            "content": {
                "text": format!("[PiPortal · {event_type}] {title}\n{summary}")
            }
        }),
        "dingtalk" => json!({
            "msgtype": "text",
            "text": {
                "content": format!("[PiPortal · {event_type}] {title}\n{summary}")
            }
        }),
        "slack" => json!({
            "text": format!("*[PiPortal · {event_type}] {title}*\n{summary}")
        }),
        _ => json!({
            "source": "piportal",
            "event": event_type,
            "title": title,
            "summary": summary,
            "timestamp": ts,
            "data": data,
        }),
    }
}

fn is_disallowed_webhook_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_multicast()
                || v4.is_broadcast()
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

pub(super) async fn check_webhook_url_safe(url: &str) -> Result<(), String> {
    let parsed = reqwest::Url::parse(url).map_err(|_| "Webhook URL 格式无效".to_owned())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("Webhook URL 仅支持 http:// 或 https://".to_owned());
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| "Webhook URL 缺少主机名".to_owned())?;
    if host.eq_ignore_ascii_case("localhost") {
        return Err("禁止向 localhost/内网地址发送 Webhook".to_owned());
    }
    let port = parsed.port_or_known_default().unwrap_or(443);
    let addrs = tokio::time::timeout(
        Duration::from_secs(3),
        tokio::net::lookup_host((host, port)),
    )
    .await
    .map_err(|_| "DNS 解析超时".to_owned())?
    .map_err(|e| format!("DNS 解析失败: {e}"))?;

    let mut has_any = false;
    for addr in addrs {
        has_any = true;
        if is_disallowed_webhook_ip(addr.ip()) {
            return Err("已拦截内网或回环地址 Webhook 目标".to_owned());
        }
    }
    if !has_any {
        return Err("未解析到有效公网地址".to_owned());
    }
    Ok(())
}

pub(super) struct WebhookTarget<'a> {
    pub(super) id: &'a str,
    pub(super) name: &'a str,
    pub(super) provider: &'a str,
    pub(super) url: &'a str,
    pub(super) secret: Option<&'a str>,
}

pub(super) struct WebhookEventPayload<'a> {
    pub(super) event_type: &'a str,
    pub(super) title: &'a str,
    pub(super) summary: &'a str,
    pub(super) data: &'a Value,
}

pub(super) async fn deliver_to_endpoint(
    state: &AppState,
    target: WebhookTarget<'_>,
    event: WebhookEventPayload<'_>,
) -> WebhookDeliveryDto {
    let delivery_id = uuid::Uuid::new_v4().to_string();
    let now = Utc::now();
    let now_iso = now.to_rfc3339();
    let started = Instant::now();

    let (success, http_status, error_message) = match check_webhook_url_safe(target.url).await {
        Err(reason) => (false, None, Some(reason)),
        Ok(()) => {
            let payload = build_provider_payload(
                target.provider,
                event.event_type,
                event.title,
                event.summary,
                event.data,
            );
            let body_bytes = serde_json::to_vec(&payload).unwrap_or_default();

            let mut req = state
                .http_client
                .post(target.url)
                .header("Content-Type", "application/json")
                .header("X-PiPortal-Event", event.event_type);
            if let Some(sec) = target.secret.filter(|s| !s.is_empty()) {
                let sig = hmac_sha256_hex(sec, &body_bytes);
                req = req.header("X-PiPortal-Signature", format!("sha256={sig}"));
            }

            match req.body(body_bytes).send().await {
                Ok(resp) => {
                    let code = i64::from(resp.status().as_u16());
                    if resp.status().is_success() {
                        (true, Some(code), None)
                    } else {
                        (false, Some(code), Some(format!("远端返回 HTTP {code}")))
                    }
                }
                Err(err) => (false, None, Some(format!("网络发送失败: {err}"))),
            }
        }
    };

    let latency_ms = started.elapsed().as_millis() as i64;
    let status_label = if success {
        format!("OK ({})", http_status.unwrap_or(200))
    } else {
        error_message
            .clone()
            .unwrap_or_else(|| "FAILED".to_owned())
            .chars()
            .take(80)
            .collect()
    };

    let _ = sqlx::query(
        r#"
        INSERT INTO webhook_deliveries
            (id, webhook_id, webhook_name, event_type, success, http_status, latency_ms, error_message, created_at)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(&delivery_id)
    .bind(target.id)
    .bind(target.name)
    .bind(event.event_type)
    .bind(i64::from(success))
    .bind(http_status)
    .bind(latency_ms)
    .bind(&error_message)
    .bind(&now_iso)
    .execute(&state.pool)
    .await;

    let _ = sqlx::query(
        "UPDATE webhook_endpoints SET last_status = ?, last_triggered_at = ? WHERE id = ?",
    )
    .bind(&status_label)
    .bind(&now_iso)
    .bind(target.id)
    .execute(&state.pool)
    .await;

    WebhookDeliveryDto {
        id: delivery_id,
        webhook_id: target.id.to_owned(),
        webhook_name: target.name.to_owned(),
        event_type: event.event_type.to_owned(),
        success,
        http_status,
        latency_ms: Some(latency_ms),
        error_message,
        created_at: now,
    }
}

/// Non-blocking fire-and-forget notification dispatcher for operational events.
pub fn dispatch_webhook_event(
    state: AppState,
    event_type: &'static str,
    title: String,
    summary: String,
    data: Value,
) {
    tokio::spawn(async move {
        type EpRow = (String, String, String, String, Option<String>, String);
        let rows: Vec<EpRow> = match sqlx::query_as(
            "SELECT id, name, provider, url, secret, events_json FROM webhook_endpoints WHERE enabled = 1",
        )
        .fetch_all(&state.pool)
        .await
        {
            Ok(r) => r,
            Err(err) => {
                tracing::warn!(error = %err, "failed to load webhooks for dispatch");
                return;
            }
        };

        for (id, name, provider, url, secret, events_json) in rows {
            let events: Vec<String> = serde_json::from_str(&events_json).unwrap_or_default();
            if !events.iter().any(|e| e == event_type || e == "*") {
                continue;
            }
            let _ = deliver_to_endpoint(
                &state,
                WebhookTarget {
                    id: &id,
                    name: &name,
                    provider: &provider,
                    url: &url,
                    secret: secret.as_deref(),
                },
                WebhookEventPayload {
                    event_type,
                    title: &title,
                    summary: &summary,
                    data: &data,
                },
            )
            .await;
        }
    });
}

