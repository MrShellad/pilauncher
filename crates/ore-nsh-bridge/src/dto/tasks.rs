//! Type-safe `JsObject` DTOs for `tasks`.

use nsh_core::prelude::*;
use ore_app_core::{ConnectivityProbeEntry, ConnectivityProbeReport};
use ore_domain::{TaskProgressSnapshot, TaskStepSnapshot};

use super::LocalizedTextDto;

/// Single step snapshot inside a multi-stage managed [`TaskDto`].
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct TaskStepDto {
    /// Stable step identifier (e.g., `"resolve"`, `"download"`, `"verify_extract"`, `"register"`).
    pub id: String,
    /// Compact human-readable step label (English fallback when `label_i18n` is set).
    pub label: String,
    /// Optional structured localization payload for [`Self::label`].
    pub label_i18n: Option<LocalizedTextDto>,
    /// Coarse phase tag (`"queued"` | `"preparing"` | `"downloading"` | `"verifying"` | `"extracting"` | `"installing"` | `"completed"` | `"cancelled"` | `"failed"`).
    pub phase: String,
    /// Step execution state (`"pending"` | `"running"` | `"completed"` | `"skipped"` | `"failed"`).
    pub state: String,
    /// Completed discrete units within this step (e.g., extracted entries or verified files).
    pub completed_units: u64,
    /// Total expected discrete units within this step (`0` when indeterminate or byte-driven).
    pub total_units: u64,
    /// Optional concise step detail (e.g., active archive entry or failure reason).
    pub detail: Option<String>,
    /// Optional structured localization payload for [`Self::detail`].
    pub detail_i18n: Option<LocalizedTextDto>,
}

impl From<&TaskStepSnapshot> for TaskStepDto {
    fn from(value: &TaskStepSnapshot) -> Self {
        Self {
            id: value.id.clone(),
            label: value.label.clone(),
            label_i18n: value.label_i18n.as_ref().map(LocalizedTextDto::from),
            phase: value.phase.as_str().to_owned(),
            state: value.state.as_str().to_owned(),
            completed_units: value.completed_units,
            total_units: value.total_units,
            detail: value.detail.clone(),
            detail_i18n: value.detail_i18n.as_ref().map(LocalizedTextDto::from),
        }
    }
}

/// Throttled background task snapshot exposed to the global Task Manager UI (`TaskDrawer`).
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct TaskDto {
    /// Task UUID string.
    pub task_id: String,
    /// Optional associated instance UUID string.
    pub instance_id: Option<String>,
    /// Human-readable task title (English fallback when `title_i18n` is set).
    pub title: String,
    /// Optional structured localization payload for [`Self::title`].
    pub title_i18n: Option<LocalizedTextDto>,
    /// Semantic task kind (`"install_instance"` | `"install_java"` | `"install_mod_loader"` | `"install_content"` | `"verify_integrity"` | `"extract_archive"` | `"download"`).
    pub task_kind: String,
    /// Primary resource kind (`"minecraft_client"`, `"minecraft_asset"`, `"mod_loader"`, `"mod"`, `"java_runtime"`, ...).
    pub resource_kind: String,
    /// Coarse lifecycle phase (`"queued"` | `"preparing"` | `"downloading"` | `"verifying"` | `"extracting"` | `"installing"` | `"completed"` | `"cancelled"` | `"failed"`).
    pub phase: String,
    /// Fine-grained pipeline stage (`"queued"`, `"fetching_metadata"`, `"downloading_java"`, `"extracting_archive"`, `"verifying_integrity"`, `"registering_runtime"`, ...).
    pub stage: String,
    /// Zero-based index of the active step inside [`Self::steps`].
    pub current_step_index: u32,
    /// Ordered step pipeline snapshots.
    pub steps: Vec<TaskStepDto>,
    /// Concise human-readable status message (especially for non-transfer phases such as verifying/extracting/registering).
    pub status_message: Option<String>,
    /// Optional structured localization payload for [`Self::status_message`].
    pub status_i18n: Option<LocalizedTextDto>,
    /// Number of completed items.
    pub completed_items: u64,
    /// Total discrete items.
    pub total_items: u64,
    /// Number of failed items eligible for targeted retry.
    pub failed_items: u64,
    /// Downloaded bytes so far.
    pub downloaded_bytes: u64,
    /// Total expected bytes (`0` when indeterminate).
    pub total_bytes: u64,
    /// Smoothed transfer throughput in bytes/second (only non-zero during `phase == "downloading"`).
    pub speed_bytes_per_sec: u64,
    /// Optional estimated remaining seconds.
    pub eta_secs: Option<u64>,
    /// Active filename currently being transferred, verified, or extracted.
    pub active_file: Option<String>,
    /// Whether this task can currently be cancelled.
    pub cancellable: bool,
    /// Lifecycle state tag (`"queued"` | `"running"` | `"paused"` | `"completed"` | `"cancelled"` | `"failed"`).
    pub state: String,
    /// Sanitized error summary when `state == "failed"`.
    pub error_message: Option<String>,
}

impl From<&TaskProgressSnapshot> for TaskDto {
    fn from(value: &TaskProgressSnapshot) -> Self {
        Self {
            task_id: value.task_id.to_string(),
            instance_id: value.instance_id.map(|id| id.to_string()),
            title: value.title.clone(),
            title_i18n: value.title_i18n.as_ref().map(LocalizedTextDto::from),
            task_kind: value.task_kind.as_str().to_owned(),
            resource_kind: value.resource_kind.as_str().to_owned(),
            phase: value.phase.as_str().to_owned(),
            stage: value.stage.as_str().to_owned(),
            current_step_index: value.current_step_index,
            steps: value.steps.iter().map(TaskStepDto::from).collect(),
            status_message: value.status_message.clone(),
            status_i18n: value.status_i18n.as_ref().map(LocalizedTextDto::from),
            completed_items: value.completed_items,
            total_items: value.total_items,
            failed_items: value.failed_items,
            downloaded_bytes: value.downloaded_bytes,
            total_bytes: value.total_bytes,
            speed_bytes_per_sec: value.speed_bytes_per_sec,
            eta_secs: value.eta_secs,
            active_file: value.active_file.clone(),
            cancellable: value.cancellable,
            state: value.state.kind_str().to_owned(),
            error_message: value.state.error_message().map(str::to_owned),
        }
    }
}

/// Single endpoint measurement inside [`ConnectivityProbeDto`].
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ConnectivityProbeEntryDto {
    /// Stable node identifier (e.g., `"dns_mojang"`, `"cdn_modrinth"`).
    pub id: String,
    /// Diagnostic category (`"dns"` | `"meta"` | `"cdn"` | `"proxy"`).
    pub category: String,
    /// Human-readable endpoint label.
    pub label: String,
    /// Optional structured localization payload for [`Self::label`].
    pub label_i18n: Option<LocalizedTextDto>,
    /// Probed hostname or proxy endpoint.
    pub host: String,
    /// Probed URL or protocol descriptor.
    pub url: String,
    /// Whether the endpoint responded cleanly.
    pub reachable: bool,
    /// Optional HTTP status code.
    pub status_code: Option<u32>,
    /// Optional measured DNS resolution latency in milliseconds.
    pub dns_ms: Option<u64>,
    /// Measured total round-trip latency in milliseconds.
    pub latency_ms: u64,
    /// Optional resolved IP address summary.
    pub resolved_ip: Option<String>,
    /// Optional detected CDN provider / edge POP / cache status.
    pub cdn_edge: Option<String>,
    /// Optional structured localization payload for [`Self::cdn_edge`].
    pub cdn_edge_i18n: Option<LocalizedTextDto>,
    /// Optional sanitized error string.
    pub error: Option<String>,
    /// Optional structured localization payload for [`Self::error`].
    pub error_i18n: Option<LocalizedTextDto>,
}

impl From<&ConnectivityProbeEntry> for ConnectivityProbeEntryDto {
    fn from(value: &ConnectivityProbeEntry) -> Self {
        Self {
            id: value.id.clone(),
            category: value.category.clone(),
            label: value.label.clone(),
            label_i18n: value.label_i18n.as_ref().map(LocalizedTextDto::from),
            host: value.host.clone(),
            url: value.url.clone(),
            reachable: value.reachable,
            status_code: value.status_code.map(u32::from),
            dns_ms: value.dns_ms,
            latency_ms: value.latency_ms,
            resolved_ip: value.resolved_ip.clone(),
            cdn_edge: value.cdn_edge.clone(),
            cdn_edge_i18n: value.cdn_edge_i18n.as_ref().map(LocalizedTextDto::from),
            error: value.error.clone(),
            error_i18n: value.error_i18n.as_ref().map(LocalizedTextDto::from),
        }
    }
}

/// Aggregated network connectivity probe report exposed to interactive Settings diagnostics UI.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ConnectivityProbeDto {
    /// Active mirror mode tested.
    pub mirror_mode: String,
    /// Active proxy mode tested.
    pub proxy_mode: String,
    /// Tested scope (`"all"` | `"dns"` | `"meta"` | `"cdn"` | `"proxy"`).
    pub tested_scope: String,
    /// Total elapsed wall-clock milliseconds.
    pub total_duration_ms: u64,
    /// Optional recommended mirror mode (`"official"` | `"bmclapi"` | `"auto_fallback"`).
    pub recommended_mirror: Option<String>,
    /// Concise human-readable diagnostic summary & suggestion.
    pub recommendation_reason: String,
    /// Optional structured localization payload for [`Self::recommendation_reason`].
    pub recommendation_reason_i18n: Option<LocalizedTextDto>,
    /// Per-endpoint measurements.
    pub entries: Vec<ConnectivityProbeEntryDto>,
}

impl From<&ConnectivityProbeReport> for ConnectivityProbeDto {
    fn from(value: &ConnectivityProbeReport) -> Self {
        Self {
            mirror_mode: value.mirror_mode.clone(),
            proxy_mode: value.proxy_mode.clone(),
            tested_scope: value.tested_scope.clone(),
            total_duration_ms: value.total_duration_ms,
            recommended_mirror: value.recommended_mirror.clone(),
            recommendation_reason: value.recommendation_reason.clone(),
            recommendation_reason_i18n: value
                .recommendation_reason_i18n
                .as_ref()
                .map(LocalizedTextDto::from),
            entries: value
                .entries
                .iter()
                .map(ConnectivityProbeEntryDto::from)
                .collect(),
        }
    }
}
