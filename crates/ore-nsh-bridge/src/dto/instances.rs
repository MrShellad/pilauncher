//! Type-safe `JsObject` DTOs for `instances`.

use nsh_core::prelude::*;
use ore_app_core::{
    GameLogLine, InstanceReadinessReport, InstanceRuntimeSnapshot, LaunchSessionSummary,
    LogBundleExportOutcome,
};
use ore_domain::{EditionInstanceConfig, Instance};

use super::LocalizedTextDto;

/// Java Edition–specific instance runtime configuration isolated inside [`InstanceDto`].
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct JavaInstanceConfigDto {
    /// Optional per-instance `-Xmx` override in MiB (`None` inherits global launcher default).
    pub memory_max_mb: Option<u32>,
    /// Optional per-instance Java binary override (`None` auto-detects recommended JDK).
    pub java_override_path: Option<String>,
    /// Space-separated extra JVM arguments.
    pub extra_jvm_args: String,
    /// Optional launch window width override.
    pub window_width: Option<u32>,
    /// Optional launch window height override.
    pub window_height: Option<u32>,
    /// Optional fullscreen launch override (`None` inherits global launcher default).
    pub fullscreen: Option<bool>,
    /// Optional command wrapper (e.g. `gamemoderun`, `mangohud`).
    pub wrapper_command: Option<String>,
    /// Optional per-instance Android renderer override (`None` inherits global default).
    pub android_renderer_id: Option<String>,
    /// Optional per-instance Android resolution scale percentage (`50..=100`).
    pub android_resolution_scale_pct: Option<u32>,
    /// Optional per-instance Android touch control mode override.
    pub android_touch_control_mode: Option<String>,
    /// Optional per-instance Android physical gamepad mode override.
    pub android_gamepad_in_game_mode: Option<String>,
}

/// Compact edition-agnostic instance view model rendered on the Instances page.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InstanceDto {
    /// UUID string.
    pub id: String,
    /// Filesystem-safe directory slug.
    pub slug: String,
    /// Display name.
    pub name: String,
    /// Edition (`"java"` or `"bedrock"`).
    pub edition: String,
    /// Minecraft game version (e.g. `"1.21.4"`).
    pub game_version: String,
    /// Mod loader (`"vanilla"`, `"neoforge"`, `"fabric"`, `"forge"`, `"quilt"`).
    pub loader_kind: String,
    /// Optional mod loader version (e.g. `"0.16.10"` or `"21.4.123-beta"`).
    pub loader_version: Option<String>,
    /// Lifecycle status (`"draft"`, `"installing"`, `"ready"`, `"broken"`, `"running"`).
    pub status: String,
    /// Accumulated play time in seconds.
    pub total_play_secs: u64,
    /// UTC creation / install timestamp in milliseconds since Unix epoch.
    pub created_at_ms: u64,
    /// Optional UTC last-played timestamp in milliseconds since Unix epoch.
    pub last_played_at_ms: Option<u64>,
    /// Java Edition–specific runtime settings (`None` for Bedrock / non-JVM editions).
    pub java_config: Option<JavaInstanceConfigDto>,
}

/// Persisted play session history entry for calendar & playtime analytics on Overview.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct PlaySessionDto {
    /// Unique session UUID string.
    pub id: String,
    /// UTC session start timestamp in milliseconds since Unix epoch.
    pub started_at_ms: u64,
    /// Optional UTC session end timestamp in milliseconds since Unix epoch.
    pub ended_at_ms: Option<u64>,
    /// Session duration in seconds.
    pub duration_secs: u64,
    /// Process exit code if completed (`0` = normal exit).
    pub exit_code: Option<i32>,
    /// Optional sanitized crash summary when the game exited abnormally.
    pub crash_summary: Option<String>,
}

impl From<&ore_ports::PlaySessionRecord> for PlaySessionDto {
    fn from(value: &ore_ports::PlaySessionRecord) -> Self {
        Self {
            id: value.id.to_string(),
            started_at_ms: value.started_at.timestamp_millis().max(0) as u64,
            ended_at_ms: value.ended_at.map(|dt| dt.timestamp_millis().max(0) as u64),
            duration_secs: value.duration_secs,
            exit_code: value.exit_code,
            crash_summary: value.crash_summary.clone(),
        }
    }
}

impl From<&Instance> for InstanceDto {
    fn from(value: &Instance) -> Self {
        let java_config = match &value.edition_config {
            EditionInstanceConfig::Java(cfg) => Some(JavaInstanceConfigDto {
                memory_max_mb: cfg.memory_max_mb,
                java_override_path: cfg
                    .java_override_path
                    .as_ref()
                    .map(|p| p.display().to_string()),
                extra_jvm_args: cfg.extra_jvm_args.join(" "),
                window_width: cfg.window_width,
                window_height: cfg.window_height,
                fullscreen: cfg.fullscreen,
                wrapper_command: cfg.wrapper_command.clone(),
                android_renderer_id: cfg
                    .android_override
                    .as_ref()
                    .and_then(|ov| ov.renderer_id.as_ref().map(|r| r.as_str().to_owned())),
                android_resolution_scale_pct: cfg
                    .android_override
                    .as_ref()
                    .and_then(|ov| ov.resolution_scale_pct.map(u32::from)),
                android_touch_control_mode: cfg
                    .android_override
                    .as_ref()
                    .and_then(|ov| ov.touch_control_mode.map(|m| m.as_str().to_owned())),
                android_gamepad_in_game_mode: cfg
                    .android_override
                    .as_ref()
                    .and_then(|ov| ov.gamepad_in_game_mode.map(|m| m.as_str().to_owned())),
            }),
            EditionInstanceConfig::Bedrock(_) => None,
        };
        Self {
            id: value.id.to_string(),
            slug: value.slug.clone(),
            name: value.name.clone(),
            edition: value.edition.as_str().to_owned(),
            game_version: value.game_version.clone(),
            loader_kind: value.loader_kind.as_str().to_owned(),
            loader_version: value.loader_version.clone(),
            status: value.status.as_str().to_owned(),
            total_play_secs: value.total_play_secs,
            created_at_ms: value.created_at.timestamp_millis().max(0) as u64,
            last_played_at_ms: value
                .last_played_at
                .map(|dt| dt.timestamp_millis().max(0) as u64),
            java_config,
        }
    }
}

/// Java Edition–specific patch fields inside [`UpdateInstanceInputDto`].
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct UpdateJavaInstanceConfigDto {
    /// When `true`, clears per-instance memory override so global launcher default applies.
    pub use_global_memory: Option<bool>,
    /// Explicit per-instance `-Xmx` in MiB (used when `use_global_memory` is `false`).
    pub memory_max_mb: Option<u32>,
    /// When `true`, clears custom Java path, JVM args, and wrapper command to inherit global defaults.
    pub use_global_java_env: Option<bool>,
    /// Custom Java path override (`""` clears override to auto-detect).
    pub java_override_path: Option<String>,
    /// Space-separated extra JVM arguments.
    pub extra_jvm_args: Option<String>,
    /// When `true`, clears window size & fullscreen overrides to inherit global defaults.
    pub use_global_window: Option<bool>,
    /// Optional launch window width (`0` resets to default).
    pub window_width: Option<u32>,
    /// Optional launch window height (`0` resets to default).
    pub window_height: Option<u32>,
    /// Optional fullscreen launch toggle.
    pub fullscreen: Option<bool>,
    /// Optional command wrapper (`""` clears wrapper).
    pub wrapper_command: Option<String>,
    /// When `true`, clears per-instance Android runtime overrides so global defaults apply.
    pub use_global_android_runtime: Option<bool>,
    /// Optional per-instance Android renderer override (`""` clears field).
    pub android_renderer_id: Option<String>,
    /// Optional per-instance Android resolution scale (`50..=100`; `0` clears field).
    pub android_resolution_scale_pct: Option<u32>,
    /// Optional per-instance Android touch control mode override (`""` clears field).
    pub android_touch_control_mode: Option<String>,
    /// Optional per-instance Android gamepad mode override (`""` clears field).
    pub android_gamepad_in_game_mode: Option<String>,
}

/// Input payload for updating an instance's shared metadata or edition-specific configuration.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct UpdateInstanceInputDto {
    /// Target instance UUID string.
    pub id: String,
    /// Optional updated display name.
    pub name: Option<String>,
    /// Optional Java Edition environment patch (`None` leaves edition config untouched).
    pub java_config: Option<UpdateJavaInstanceConfigDto>,
}

/// Input payload for creating a new Java Edition instance from TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct CreateInstanceInputDto {
    /// Display name (auto-prefilled in UI for zero-typing gamepad creation).
    pub name: String,
    /// Optional custom folder name under `instances/<folder_name>/`.
    pub folder_name: Option<String>,
    /// Minecraft Java version ID (e.g. `"1.21.4"`).
    pub game_version: String,
    /// Optional mod loader identifier (`"vanilla"` | `"neoforge"` | `"fabric"` | `"forge"` | `"quilt"`).
    pub loader_kind: Option<String>,
    /// Optional mod loader version string.
    pub loader_version: Option<String>,
}

/// Offline integrity and Java runtime readiness report for a single game instance.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InstanceReadinessDto {
    /// Target instance UUID string.
    pub instance_id: String,
    /// Target Minecraft version ID.
    pub version_id: String,
    /// `true` when version JSON, client JAR, libraries, assets, and natives are all intact.
    pub is_ready: bool,
    /// Required Java major version (`8`, `16`, `17`, `21`, `25`).
    pub required_java_major: u32,
    /// Whether a compatible Java runtime is currently available locally.
    pub java_ready: bool,
    /// Resolved local Java executable path if available.
    pub resolved_java_path: Option<String>,
    /// Resolved Java full version string if available.
    pub resolved_java_version: Option<String>,
    /// Whether `<versions_dir>/<id>/<id>.json` is present.
    pub version_json_ok: bool,
    /// Whether `<versions_dir>/<id>/<id>.jar` is present with expected size.
    pub client_jar_ok: bool,
    /// Whether `<assets_dir>/indexes/<idx>.json` is present.
    pub asset_index_ok: bool,
    /// Verified library + native archive count.
    pub libraries_ok: u64,
    /// Total required library + native archive count.
    pub libraries_total: u64,
    /// Verified shared asset object count.
    pub assets_ok: u64,
    /// Total required shared asset object count.
    pub assets_total: u64,
    /// Whether legacy extracted natives are ready (or not required by this version).
    pub natives_ready: bool,
    /// Sample list of missing or corrupted artifact labels.
    pub missing_files: Vec<String>,
    /// Total count of missing or corrupted artifacts.
    pub total_missing_files: u64,
}

impl From<&InstanceReadinessReport> for InstanceReadinessDto {
    fn from(value: &InstanceReadinessReport) -> Self {
        Self {
            instance_id: value.instance_id.to_string(),
            version_id: value.version_id.clone(),
            is_ready: value.is_ready,
            required_java_major: value.required_java_major,
            java_ready: value.java_ready,
            resolved_java_path: value
                .resolved_java_path
                .as_ref()
                .map(|p| p.display().to_string()),
            resolved_java_version: value.resolved_java_version.clone(),
            version_json_ok: value.version_json_ok,
            client_jar_ok: value.client_jar_ok,
            asset_index_ok: value.asset_index_ok,
            libraries_ok: value.libraries_ok,
            libraries_total: value.libraries_total,
            assets_ok: value.assets_ok,
            assets_total: value.assets_total,
            natives_ready: value.natives_ready,
            missing_files: value.missing_files.clone(),
            total_missing_files: value.total_missing_files,
        }
    }
}

/// Summary returned immediately after spawning a game instance process.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct LaunchResultDto {
    /// Launched instance UUID string.
    pub instance_id: String,
    /// Play session UUID recorded in SQLite.
    pub session_id: String,
    /// OS process ID if available.
    pub pid: Option<u32>,
    /// Player username used for launch.
    pub username: String,
    /// Resolved Java full version string.
    pub java_version: String,
    /// Resolved Java executable path.
    pub java_path: String,
}

impl From<&LaunchSessionSummary> for LaunchResultDto {
    fn from(value: &LaunchSessionSummary) -> Self {
        Self {
            instance_id: value.instance_id.to_string(),
            session_id: value.session_id.to_string(),
            pid: value.pid,
            username: value.username.clone(),
            java_version: value.java_version.clone(),
            java_path: value.java_path.display().to_string(),
        }
    }
}

/// Single sanitized log line captured from a game session.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct GameLogLineDto {
    /// Local/UTC compact timestamp string (`HH:MM:SS`).
    pub timestamp: String,
    /// Source stream (`"stdout"` | `"stderr"` | `"launcher"`).
    pub stream: String,
    /// Sanitized log text line.
    pub line: String,
}

impl From<&GameLogLine> for GameLogLineDto {
    fn from(value: &GameLogLine) -> Self {
        Self {
            timestamp: value.timestamp.format("%H:%M:%S").to_string(),
            stream: value.stream.as_str().to_owned(),
            line: value.line.clone(),
        }
    }
}

/// Live runtime status, recent logs, and exit/crash diagnostics for an instance.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InstanceRuntimeStateDto {
    /// Target instance UUID string.
    pub instance_id: String,
    /// Current persisted lifecycle status (`"ready"`, `"running"`, etc.).
    pub status: String,
    /// OS process ID while running, or `None` when stopped.
    pub pid: Option<u32>,
    /// Recent sanitized log lines (oldest -> newest).
    pub logs: Vec<GameLogLineDto>,
    /// Exit code of the latest completed session, if any.
    pub last_exit_code: Option<i32>,
    /// Sanitized crash hint or abnormal exit summary, if any.
    pub last_crash_summary: Option<String>,
    /// Optional structured localization payload for [`Self::last_crash_summary`].
    pub last_crash_i18n: Option<LocalizedTextDto>,
}

impl From<&InstanceRuntimeSnapshot> for InstanceRuntimeStateDto {
    fn from(value: &InstanceRuntimeSnapshot) -> Self {
        Self {
            instance_id: value.instance_id.to_string(),
            status: value.status.as_str().to_owned(),
            pid: value.pid,
            logs: value.logs.iter().map(GameLogLineDto::from).collect(),
            last_exit_code: value.last_exit_code,
            last_crash_summary: value.last_crash_summary.clone(),
            last_crash_i18n: value.last_crash_i18n.as_ref().map(LocalizedTextDto::from),
        }
    }
}

/// Summary returned after exporting a redacted diagnostic log bundle `.zip` to Desktop.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct LogBundleExportDto {
    /// Absolute path to the exported `.zip` file.
    pub archive_path: String,
    /// Archive basename (e.g., `"orelauncher-logs-minecraft-26.4.1-20261226-021000.zip"`).
    pub file_name: String,
    /// Total number of files packed inside the ZIP.
    pub included_files: u32,
    /// Final archive size in bytes.
    pub size_bytes: u64,
}

impl From<&LogBundleExportOutcome> for LogBundleExportDto {
    fn from(value: &LogBundleExportOutcome) -> Self {
        Self {
            archive_path: value.archive_path.display().to_string(),
            file_name: value.file_name.clone(),
            included_files: value.included_files,
            size_bytes: value.size_bytes,
        }
    }
}
