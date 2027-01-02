use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::DistributionItem;

/// Scrub local OS usernames embedded in stack traces or file paths.
pub fn redact_path_usernames(input: &str) -> String {
    let mut out = input.to_owned();
    for marker in ["C:\\Users\\", "c:\\users\\", "/Users/", "/home/"] {
        let sep = if marker.contains('\\') { '\\' } else { '/' };
        let mut cursor = 0usize;
        while let Some(rel) = out[cursor..].find(marker) {
            let start = cursor + rel + marker.len();
            let rest = &out[start..];
            let end_rel = rest
                .find(|c: char| c == sep || c.is_whitespace() || matches!(c, '"' | '\'' | ':' | ')' | ']'))
                .unwrap_or(rest.len());
            if end_rel > 0 && &rest[..end_rel] != "<REDACTED_USER>" {
                out.replace_range(start..start + end_rel, "<REDACTED_USER>");
                cursor = start + "<REDACTED_USER>".len();
            } else {
                cursor = start + end_rel;
            }
        }
    }
    out
}

/// Redact potential credential/JWT patterns and local OS path usernames from user-submitted text.
pub fn redact_sensitive_text(input: &str) -> String {
    let path_scrubbed = redact_path_usernames(input);
    let mut out = String::with_capacity(path_scrubbed.len());
    for token in path_scrubbed
        .split_inclusive(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '=' | '&'))
    {
        let lower = token.to_ascii_lowercase();
        let trimmed =
            token.trim_matches(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '=' | '&'));
        let lower_trimmed = trimmed.to_ascii_lowercase();
        let looks_like_jwt = lower_trimmed.starts_with("eyj")
            && trimmed.matches('.').count() >= 2
            && trimmed.len() > 24;
        let looks_like_bearer = lower.contains("accesstoken")
            || lower.contains("refresh_token")
            || lower.contains("xsts");
        if looks_like_jwt {
            out.push_str("***REDACTED_TOKEN*** ");
        } else if looks_like_bearer {
            out.push_str("***REDACTED_FIELD***=");
        } else {
            out.push_str(token);
        }
    }
    out
}

/// Compute a deterministic 16-char hex fingerprint for crash report deduplication.
pub fn compute_crash_fingerprint(
    crash_type: &str,
    exit_code: Option<i64>,
    exception_class: Option<&str>,
    stack_summary: &str,
) -> String {
    use sha2::{Digest, Sha256};
    let top_line = stack_summary
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .chars()
        .take(120)
        .collect::<String>();
    let mut h = Sha256::new();
    h.update(crash_type.to_ascii_lowercase().as_bytes());
    h.update(b"|");
    h.update(exit_code.map(|c| c.to_string()).unwrap_or_default().as_bytes());
    h.update(b"|");
    h.update(
        exception_class
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase()
            .as_bytes(),
    );
    h.update(b"|");
    h.update(top_line.to_ascii_lowercase().as_bytes());
    hex::encode(h.finalize())[..16].to_owned()
}


// ============================================================================
// Security, Sessions, CI/CD API Keys & Audit Models
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminUserDto {
    pub id: String,
    pub username: String,
    pub role: String,
    pub active_sessions: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminSessionDto {
    pub id: String,
    pub user_id: String,
    pub username: String,
    pub role: String,
    pub user_agent: Option<String>,
    pub is_current: bool,
    pub created_at: DateTime<Utc>,
    pub last_seen_at: Option<DateTime<Utc>>,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiKeyDto {
    pub id: String,
    pub name: String,
    pub key_prefix: String,
    pub scopes: Vec<String>,
    pub created_by: String,
    pub last_used_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
    pub revoked: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatedApiKeyResponse {
    pub key: ApiKeyDto,
    pub plaintext_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogItemDto {
    pub id: String,
    pub actor_username: String,
    pub action: String,
    pub target_type: String,
    pub target_id: String,
    pub detail: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogListResponse {
    pub total: i64,
    pub items: Vec<AuditLogItemDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MirrorProbeResultDto {
    pub id: String,
    pub label: String,
    pub url: String,
    pub reachable: bool,
    pub latency_ms: Option<u64>,
    pub message: String,
}

// ============================================================================
// Crash Reports Models
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmitCrashRequest {
    pub fingerprint: Option<String>,
    pub crash_type: String,
    pub title: String,
    pub exception_class: Option<String>,
    pub exit_code: Option<i64>,
    pub stack_summary: String,
    pub install_id: Option<String>,
    pub app_version: Option<String>,
    pub channel: Option<String>,
    pub os: Option<String>,
    pub arch: Option<String>,
    pub gpu_vendor: Option<String>,
    pub gpu_driver: Option<String>,
    pub java_major: Option<String>,
    pub loader_type: Option<String>,
    pub mc_version: Option<String>,
    pub is_steam_deck: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrashReportDto {
    pub id: String,
    pub fingerprint: String,
    pub crash_type: String,
    pub title: String,
    pub exception_class: Option<String>,
    pub exit_code: Option<i64>,
    pub stack_summary: String,
    pub status: String,
    pub admin_note: Option<String>,
    pub install_id: Option<String>,
    pub app_version: Option<String>,
    pub channel: Option<String>,
    pub os: Option<String>,
    pub arch: Option<String>,
    pub gpu_vendor: Option<String>,
    pub gpu_driver: Option<String>,
    pub java_major: Option<String>,
    pub loader_type: Option<String>,
    pub mc_version: Option<String>,
    pub is_steam_deck: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrashGroupSummaryDto {
    pub fingerprint: String,
    pub crash_type: String,
    pub title: String,
    pub exception_class: Option<String>,
    pub exit_code: Option<i64>,
    pub status: String,
    pub occurrences: i64,
    pub affected_installs: i64,
    pub latest_seen_at: DateTime<Utc>,
    pub top_os: String,
    pub top_loader: String,
    pub sample_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrashListResponse {
    pub total_reports: i64,
    pub unique_fingerprints: i64,
    pub open_count: i64,
    pub steam_deck_count: i64,
    pub by_type: Vec<DistributionItem>,
    pub by_os: Vec<DistributionItem>,
    pub by_loader: Vec<DistributionItem>,
    pub top_groups: Vec<CrashGroupSummaryDto>,
    pub items: Vec<CrashReportDto>,
}

// ============================================================================
// Webhooks, Media Library & System Ops Models
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookEndpointDto {
    pub id: String,
    pub name: String,
    pub provider: String, // "discord" | "feishu" | "dingtalk" | "slack" | "generic"
    pub url: String,
    pub has_secret: bool,
    pub events: Vec<String>,
    pub enabled: bool,
    pub last_status: Option<String>,
    pub last_triggered_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookDeliveryDto {
    pub id: String,
    pub webhook_id: String,
    pub webhook_name: String,
    pub event_type: String,
    pub success: bool,
    pub http_status: Option<i64>,
    pub latency_ms: Option<i64>,
    pub error_message: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookOverviewResponse {
    pub endpoints: Vec<WebhookEndpointDto>,
    pub deliveries: Vec<WebhookDeliveryDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaAssetDto {
    pub id: String,
    pub title: String,
    pub category: String,
    pub file_name: String,
    pub content_type: String,
    pub public_url: String,
    pub file_size: i64,
    pub sha256: String,
    pub uploaded_by: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpsTableCountsDto {
    pub releases: i64,
    pub artifacts: i64,
    pub media_assets: i64,
    pub installations: i64,
    pub hardware_submissions: i64,
    pub feedbacks: i64,
    pub crash_reports: i64,
    pub push_messages: i64,
    pub audit_logs: i64,
    pub active_sessions: i64,
    pub api_keys: i64,
    pub webhooks: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpsStatusResponse {
    pub server_version: String,
    pub server_started_at: DateTime<Utc>,
    pub uptime_seconds: i64,
    pub db_size_bytes: u64,
    pub uploads_size_bytes: u64,
    pub uploads_file_count: usize,
    pub orphan_file_count: usize,
    pub orphan_bytes: u64,
    pub connected_sse_clients: usize,
    pub table_counts: OpsTableCountsDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrphanCleanupResponse {
    pub removed_files: usize,
    pub freed_bytes: u64,
}
