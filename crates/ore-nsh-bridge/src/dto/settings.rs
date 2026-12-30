//! Type-safe `JsObject` DTOs for `settings`.

use nsh_core::prelude::*;
use ore_domain::{AppSettings, format_env_vars};
use ore_ports::AndroidRendererDescriptor;

/// Descriptor for an available Android OpenGL-to-GLES renderer (built-in or external plugin APK).
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct AndroidRendererDto {
    /// Stable renderer identifier (`"mobileglues"`, `"gl4es"`, or `"plugin:<pkg>"`).
    pub id: String,
    /// Human-readable renderer label shown in settings.
    pub display_name: String,
    /// Whether bundled inside OreLauncher (`true`) or discovered from an external plugin APK.
    pub is_builtin: bool,
    /// Minimum OpenGL ES major version required (`2` or `3`).
    pub min_gles_major: u32,
    /// Optional compatibility note.
    pub notes: Option<String>,
}

impl From<&AndroidRendererDescriptor> for AndroidRendererDto {
    fn from(value: &AndroidRendererDescriptor) -> Self {
        Self {
            id: value.id.clone(),
            display_name: value.display_name.clone(),
            is_builtin: value.is_builtin,
            min_gles_major: u32::from(value.min_gles_major),
            notes: value.notes.clone(),
        }
    }
}

/// Flattened settings snapshot synchronized with `settings.json` (in-memory cached).
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct SettingsDto {
    /// UI language tag (e.g., `"system"`, `"zh-CN"`, `"en"`).
    pub locale: String,
    /// Default landing navigation tab opened at startup (`"home"` | `"instances"`).
    pub default_start_page: String,
    /// Desktop launcher window action after starting a game (`"keep_open"` | `"minimize"` | `"hide_until_exit"`).
    pub after_launch_action: String,
    /// Saved Instances page layout mode (`"cards"` | `"list"`).
    pub instances_view_mode: String,
    /// Saved Instances page sort mode (`"last_played"` | `"created_at"` | `"play_time"`).
    pub instances_sort_mode: String,
    /// Show Snapshot / Pre-release versions in the Create Instance picker by default.
    pub show_snapshots: bool,
    /// Show Old Beta / Old Alpha versions in the Create Instance picker by default.
    pub show_old_versions: bool,
    /// Automatically open the launched instance's live log console on launch.
    pub open_log_on_launch: bool,
    /// Automatically pop up the crash diagnostics dialog on abnormal game exit.
    pub open_crash_report_on_crash: bool,
    /// Accepted User Agreement & Privacy Policy version (`0` = not yet accepted).
    pub legal_accepted_version: u32,
    /// UTC timestamp in milliseconds when the user accepted the active legal agreement.
    pub legal_accepted_at_ms: Option<u64>,
    /// Whether the first-run onboarding flow has been completed.
    pub onboarding_completed: bool,
    /// Completed onboarding revision (`0` = not completed).
    pub onboarding_version: u32,
    /// Color theme preference (`"dark"` | `"light"` | `"system"`).
    pub theme: String,
    /// UI scale multiplier (`0.75..=2.0`).
    pub ui_scale: f64,
    /// Big-screen / handheld mode (`"auto"` | `"always_on"` | `"off"`).
    pub big_screen_mode: String,
    /// UI font preset (`"system"` | `"pixel"` | `"oppo"`).
    pub ui_font_preset: String,
    /// Whether to display the 3D player skin showcase on HomePage.
    pub show_home_skin_3d: bool,
    /// Whether `.pipack` instances may apply their bundled backdrop, HeroLogo, and HomePage layout.
    pub allow_instance_pack_theme: bool,
    /// Layered backdrop rendering mode (`"off"` | `"scenic"` | `"panorama"`).
    pub backdrop_mode: String,
    /// High-contrast accessibility flag.
    pub high_contrast: bool,
    /// Reduced-motion accessibility flag.
    pub reduced_motion: bool,
    /// Download mirror strategy (`"official"` | `"bmclapi"` | `"auto_fallback"` | `"custom"`).
    pub mirror_mode: String,
    /// Optional custom mirror root URL.
    pub custom_mirror_url: Option<String>,
    /// Max parallel downloads (`1..=16`).
    pub max_concurrency: u32,
    /// Max parallel disk writes (`1..=16`).
    pub max_concurrent_writes: u32,
    /// Automatic retry attempts per file (`1..=5`).
    pub max_retries: u32,
    /// Network proxy mode (`"system"` | `"direct"` | `"http"` | `"socks5"`).
    pub proxy_mode: String,
    /// Optional proxy host.
    pub proxy_host: Option<String>,
    /// Optional proxy port.
    pub proxy_port: Option<u16>,
    /// Optional proxy username.
    pub proxy_username: Option<String>,
    /// Whether an encrypted proxy password is saved in the SQLite secret vault.
    pub has_proxy_password: bool,
    /// Default minimum JVM heap (`-Xms`) in MiB.
    pub default_memory_min_mb: u32,
    /// Default maximum JVM heap (`-Xmx`) in MiB.
    pub default_memory_max_mb: u32,
    /// Automatically download missing managed JRE runtimes when needed.
    pub auto_download_jre: bool,
    /// Optional global Java binary override path.
    pub default_java_path: Option<String>,
    /// Bound Java 8 binary override path (`None` = auto-match).
    pub java_path_8: Option<String>,
    /// Bound Java 17 binary override path (`None` = auto-match).
    pub java_path_17: Option<String>,
    /// Bound Java 21 binary override path (`None` = auto-match).
    pub java_path_21: Option<String>,
    /// Bound Java 25 binary override path (`None` = auto-match).
    pub java_path_25: Option<String>,
    /// Default garbage collector preset (`"default"` | `"g1gc"` | `"zgc"`).
    pub default_gc_preset: String,
    /// Space-separated global extra JVM arguments.
    pub default_jvm_args: String,
    /// Newline-separated global `KEY=VALUE` environment variables.
    pub default_env_vars: String,
    /// Optional global pre-launch hook command.
    pub default_pre_launch_hook: Option<String>,
    /// Optional global launch wrapper command (e.g. `gamemoderun`).
    pub default_wrapper_command: Option<String>,
    /// Optional global post-exit hook command.
    pub default_post_exit_hook: Option<String>,
    /// Default fullscreen launch preference.
    pub default_fullscreen: bool,
    /// Optional global game window width (`None` = Minecraft default).
    pub default_window_width: Option<u32>,
    /// Optional global game window height (`None` = Minecraft default).
    pub default_window_height: Option<u32>,
    /// Enable Feral GameMode (`gamemoderun`) on Linux / Steam Deck.
    pub enable_gamemode: bool,
    /// Enable MangoHud (`mangohud`) performance overlay on Linux / Steam Deck.
    pub enable_mangohud: bool,
    /// Default Android OpenGL-to-GLES renderer (`"mobileglues"`, `"gl4es"`, or plugin ID).
    pub android_renderer_id: String,
    /// Default Android render surface resolution scale percentage (`50..=100`).
    pub android_resolution_scale_pct: u32,
    /// Default Android in-game touch control mode (`"auto"` | `"virtual_overlay"` | `"touch_controller"`).
    pub android_touch_control_mode: String,
    /// Default Android in-game physical gamepad mode (`"auto"` | `"keyboard_mouse_emulation"` | `"native_gamepad"`).
    pub android_gamepad_in_game_mode: String,
    /// Whether gamepad polling is enabled.
    pub enable_gamepad: bool,
    /// Input routing strategy (`"auto"` | `"gamepad_only"` | `"keyboard_steam_input"`).
    pub input_routing_mode: String,
    /// Confirm / Back face-button layout (`"standard"` | `"swapped"`).
    pub input_button_layout: String,
    /// Left analog stick entry deadzone percentage (`15..=60`).
    pub input_stick_deadzone_pct: u32,
    /// Directional hold-to-repeat cadence (`"slow"` | `"normal"` | `"fast"`).
    pub input_repeat_speed: String,
    /// Bottom `InputLegend` visibility policy (`"auto"` | `"always"` | `"hidden"`).
    pub input_legend_mode: String,
    /// Optional manual glyph family override (`"xbox"` | `"steam_deck"` | `"playstation"` | `"nintendo"`).
    pub input_glyph_override: Option<String>,
    /// Derived boolean (`input_legend_mode != "hidden"`) controlling whether `InputLegend` is permitted.
    pub show_input_legend: bool,
    /// Enable tactile haptic vibration feedback on mobile devices (Android / iOS).
    pub haptic_feedback_enabled: bool,
    /// Active structured launcher log level (`"info"` | `"debug"`).
    pub log_level: String,
    /// Historical log file retention period in days (`3` | `7` | `30`).
    pub log_retention_days: u32,
    /// Enables Alpha developer diagnostic and reset tools.
    pub developer_mode: bool,
}

impl From<&AppSettings> for SettingsDto {
    fn from(value: &AppSettings) -> Self {
        Self {
            locale: value.appearance.locale.clone(),
            default_start_page: value.general.default_start_page.as_str().to_owned(),
            after_launch_action: value.general.after_launch_action.as_str().to_owned(),
            instances_view_mode: value.general.instances_view_mode.as_str().to_owned(),
            instances_sort_mode: value.general.instances_sort_mode.as_str().to_owned(),
            show_snapshots: value.general.show_snapshots,
            show_old_versions: value.general.show_old_versions,
            open_log_on_launch: value.general.open_log_on_launch,
            open_crash_report_on_crash: value.general.open_crash_report_on_crash,
            legal_accepted_version: value.general.legal_accepted_version,
            legal_accepted_at_ms: value.general.legal_accepted_at_ms,
            onboarding_completed: value.general.onboarding_completed,
            onboarding_version: value.general.onboarding_version,
            theme: value.appearance.theme.as_str().to_owned(),
            ui_scale: f64::from(value.appearance.ui_scale),
            big_screen_mode: value.appearance.big_screen_mode.as_str().to_owned(),
            ui_font_preset: value.appearance.ui_font_preset.as_str().to_owned(),
            show_home_skin_3d: value.appearance.show_home_skin_3d,
            allow_instance_pack_theme: value.appearance.allow_instance_pack_theme,
            backdrop_mode: value.appearance.backdrop.mode.as_str().to_owned(),
            high_contrast: value.appearance.high_contrast,
            reduced_motion: value.appearance.reduced_motion,
            mirror_mode: value.download.mirror_mode.as_str().to_owned(),
            custom_mirror_url: value.download.custom_mirror_url.clone(),
            max_concurrency: value.download.max_concurrency,
            max_concurrent_writes: value.download.max_concurrent_writes,
            max_retries: value.download.max_retries,
            proxy_mode: value.download.proxy_mode.as_str().to_owned(),
            proxy_host: value.download.proxy_host.clone(),
            proxy_port: value.download.proxy_port,
            proxy_username: value.download.proxy_username.clone(),
            has_proxy_password: value.download.has_proxy_password,
            default_memory_min_mb: value.java.default_memory_min_mb,
            default_memory_max_mb: value.java.default_memory_max_mb,
            auto_download_jre: value.java.auto_download_jre,
            default_java_path: value
                .java
                .default_java_path
                .as_ref()
                .map(|p| p.display().to_string()),
            java_path_8: value
                .java
                .java_paths_by_major
                .get(&8)
                .map(|p| p.display().to_string()),
            java_path_17: value
                .java
                .java_paths_by_major
                .get(&17)
                .map(|p| p.display().to_string()),
            java_path_21: value
                .java
                .java_paths_by_major
                .get(&21)
                .map(|p| p.display().to_string()),
            java_path_25: value
                .java
                .java_paths_by_major
                .get(&25)
                .map(|p| p.display().to_string()),
            default_gc_preset: value.java.default_gc_preset.as_str().to_owned(),
            default_jvm_args: value.java.default_jvm_args.join(" "),
            default_env_vars: format_env_vars(&value.java.default_env_vars),
            default_pre_launch_hook: value.java.default_hooks.pre_launch.clone(),
            default_wrapper_command: value.java.default_hooks.wrapper.clone(),
            default_post_exit_hook: value.java.default_hooks.post_exit.clone(),
            default_fullscreen: value.java.default_fullscreen,
            default_window_width: value.java.default_window_width,
            default_window_height: value.java.default_window_height,
            enable_gamemode: value.java.enable_gamemode,
            enable_mangohud: value.java.enable_mangohud,
            android_renderer_id: value.java.android.renderer_id.as_str().to_owned(),
            android_resolution_scale_pct: u32::from(
                value.java.android.clamped_resolution_scale_pct(),
            ),
            android_touch_control_mode: value.java.android.touch_control_mode.as_str().to_owned(),
            android_gamepad_in_game_mode: value
                .java
                .android
                .gamepad_in_game_mode
                .as_str()
                .to_owned(),
            enable_gamepad: value.input.enable_gamepad,
            input_routing_mode: value.input.routing_mode.as_str().to_owned(),
            input_button_layout: value.input.button_layout.as_str().to_owned(),
            input_stick_deadzone_pct: u32::from(value.input.stick_deadzone_pct),
            input_repeat_speed: value.input.repeat_speed.as_str().to_owned(),
            input_legend_mode: value.input.legend_mode.as_str().to_owned(),
            input_glyph_override: value.input.glyph_override.map(|g| g.as_str().to_owned()),
            show_input_legend: value.input.show_input_legend(),
            haptic_feedback_enabled: value.input.haptic_feedback_enabled,
            log_level: value.diagnostics.log_level.as_str().to_owned(),
            log_retention_days: u32::from(value.diagnostics.log_retention_days),
            developer_mode: value.diagnostics.developer_mode,
        }
    }
}

/// Partial update payload for diagnostics log level, log retention days, and developer mode.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct UpdateDiagnosticsSettingsInputDto {
    /// Updated structured log verbosity (`"info"` | `"debug"`).
    pub log_level: Option<String>,
    /// Updated historical log retention period in days (`3` | `7` | `30`).
    pub log_retention_days: Option<u32>,
    /// Updated Alpha developer mode toggle.
    pub developer_mode: Option<bool>,
}

/// Single redacted launcher log entry displayed in the live launcher log viewer.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct LauncherLogEntryDto {
    /// Formatted local wall-clock timestamp (`HH:MM:SS`).
    pub timestamp: String,
    /// Severity level (`"ERROR"` | `"WARN"` | `"INFO"` | `"DEBUG"`).
    pub level: String,
    /// Subsystem / Rust module target.
    pub target: String,
    /// Guaranteed-redacted log message body.
    pub message: String,
}

impl From<&ore_diagnostics::LogEntry> for LauncherLogEntryDto {
    fn from(value: &ore_diagnostics::LogEntry) -> Self {
        Self {
            timestamp: value
                .timestamp
                .with_timezone(&chrono::Local)
                .format("%H:%M:%S")
                .to_string(),
            level: value.level.clone(),
            target: value.target.clone(),
            message: value.message.clone(),
        }
    }
}

/// Result returned after atomically exporting a sanitized diagnostic report `.txt` file.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct DiagnosticReportExportDto {
    /// Absolute path to the exported `.txt` file.
    pub file_path: String,
    /// Exported filename (e.g. `"orelauncher-diagnostics-20261227-195500.txt"`).
    pub file_name: String,
    /// File size in bytes.
    pub size_bytes: u64,
}

impl From<&ore_app_core::DiagnosticReportExportOutcome> for DiagnosticReportExportDto {
    fn from(value: &ore_app_core::DiagnosticReportExportOutcome) -> Self {
        Self {
            file_path: value.file_path.display().to_string(),
            file_name: value.file_name.clone(),
            size_bytes: value.size_bytes,
        }
    }
}

/// Partial update payload for controller, button layout, deadzone, repeat speed, routing,
/// and `InputLegend` preferences.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct UpdateInputSettingsInputDto {
    /// Enable native background gamepad polling (`gilrs`).
    pub enable_gamepad: Option<bool>,
    /// Input routing mode (`"auto"` | `"gamepad_only"` | `"keyboard_steam_input"`).
    pub routing_mode: Option<String>,
    /// Confirm / Back face-button layout (`"standard"` | `"swapped"`).
    pub button_layout: Option<String>,
    /// Left analog stick entry deadzone percentage (`15..=60`).
    pub stick_deadzone_pct: Option<u32>,
    /// Directional hold-to-repeat cadence (`"slow"` | `"normal"` | `"fast"`).
    pub repeat_speed: Option<String>,
    /// Bottom `InputLegend` display mode (`"auto"` | `"always"` | `"hidden"`).
    pub legend_mode: Option<String>,
    /// Manual glyph family override (`"auto"` clears override; or `"xbox"` / `"steam_deck"` / `"playstation"` / `"nintendo"`).
    pub glyph_override: Option<String>,
    /// Legacy boolean convenience toggle (mapped to `"auto"` / `"hidden"` when `legend_mode` is omitted).
    pub show_input_legend: Option<bool>,
    /// Enable tactile haptic vibration feedback on mobile devices (Android / iOS).
    pub haptic_feedback_enabled: Option<bool>,
}

/// Partial update payload for general launcher behavior, locale, version filters, and crash feedback.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct UpdateGeneralSettingsInputDto {
    /// UI language preference (`"system"` | `"zh-CN"` | `"en"`).
    pub locale: Option<String>,
    /// Default startup page (`"home"` | `"instances"`).
    pub default_start_page: Option<String>,
    /// Desktop launcher behavior after game start (`"keep_open"` | `"minimize"` | `"hide_until_exit"`).
    pub after_launch_action: Option<String>,
    /// Saved Instances page layout mode (`"cards"` | `"list"`).
    pub instances_view_mode: Option<String>,
    /// Saved Instances page sort mode (`"last_played"` | `"created_at"` | `"play_time"`).
    pub instances_sort_mode: Option<String>,
    /// Show Snapshot versions by default in the version picker.
    pub show_snapshots: Option<bool>,
    /// Show Old Beta / Old Alpha versions by default in the version picker.
    pub show_old_versions: Option<bool>,
    /// Automatically open the instance log console when launching a game.
    pub open_log_on_launch: Option<bool>,
    /// Automatically pop up the crash diagnostics dialog on abnormal game exit.
    pub open_crash_report_on_crash: Option<bool>,
    /// Accepted User Agreement & Privacy Policy version.
    pub legal_accepted_version: Option<u32>,
    /// UTC timestamp in milliseconds when the user accepted the active legal agreement (`0` clears).
    pub legal_accepted_at_ms: Option<u64>,
    /// Whether the first-run onboarding flow has been completed.
    pub onboarding_completed: Option<bool>,
    /// Completed onboarding revision.
    pub onboarding_version: Option<u32>,
}

/// Partial update payload for global appearance, UI font, home visuals, and accessibility settings.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct UpdateAppearanceInputDto {
    /// Color theme preference (`"dark"` | `"light"` | `"system"`).
    pub theme: Option<String>,
    /// Global UI scale multiplier (`0.75..=2.0`).
    pub ui_scale: Option<f64>,
    /// Big-screen / handheld mode (`"auto"` | `"always_on"` | `"off"`).
    pub big_screen_mode: Option<String>,
    /// UI font preset (`"system"` | `"pixel"` | `"oppo"`).
    pub ui_font_preset: Option<String>,
    /// Show HomePage 3D player skin showcase.
    pub show_home_skin_3d: Option<bool>,
    /// Allow `.pipack` instances to apply their bundled backdrop, HeroLogo, and HomePage layout.
    pub allow_instance_pack_theme: Option<bool>,
    /// Layered backdrop rendering mode (`"off"` | `"scenic"` | `"panorama"`).
    pub backdrop_mode: Option<String>,
    /// High-contrast accessibility toggle.
    pub high_contrast: Option<bool>,
    /// Reduced-motion accessibility toggle.
    pub reduced_motion: Option<bool>,
}

/// Partial update payload for global default Java Edition game settings from TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct UpdateGameDefaultsInputDto {
    /// Default maximum JVM heap (`-Xmx`) in MiB.
    pub default_memory_max_mb: Option<u32>,
    /// Default minimum JVM heap (`-Xms`) in MiB.
    pub default_memory_min_mb: Option<u32>,
    /// Automatically download missing managed JRE runtimes when needed.
    pub auto_download_jre: Option<bool>,
    /// Default fullscreen launch preference.
    pub default_fullscreen: Option<bool>,
    /// Default window width in pixels (`0` resets to Minecraft default).
    pub default_window_width: Option<u32>,
    /// Default window height in pixels (`0` resets to Minecraft default).
    pub default_window_height: Option<u32>,
    /// Enable Feral GameMode on Linux / Steam Deck.
    pub enable_gamemode: Option<bool>,
    /// Enable MangoHud on Linux / Steam Deck.
    pub enable_mangohud: Option<bool>,
    /// Default GC preset (`"default"` | `"g1gc"` | `"zgc"`).
    pub default_gc_preset: Option<String>,
    /// Space-separated extra JVM arguments.
    pub default_jvm_args: Option<String>,
    /// Newline-separated `KEY=VALUE` environment variables.
    pub default_env_vars: Option<String>,
    /// Pre-launch hook command (`""` clears).
    pub default_pre_launch_hook: Option<String>,
    /// Wrapper hook command (`""` clears).
    pub default_wrapper_command: Option<String>,
    /// Post-exit hook command (`""` clears).
    pub default_post_exit_hook: Option<String>,
    /// Default Android OpenGL-to-GLES renderer (`"mobileglues"`, `"gl4es"`, or plugin ID).
    pub android_renderer_id: Option<String>,
    /// Default Android surface resolution scale percentage (`50..=100`).
    pub android_resolution_scale_pct: Option<u32>,
    /// Default Android in-game touch control mode (`"auto"` | `"virtual_overlay"` | `"touch_controller"`).
    pub android_touch_control_mode: Option<String>,
    /// Default Android in-game physical gamepad mode (`"auto"` | `"keyboard_mouse_emulation"` | `"native_gamepad"`).
    pub android_gamepad_in_game_mode: Option<String>,
}

/// Partial update payload for download mirror, concurrency, retries, and proxy settings.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct UpdateDownloadSettingsInputDto {
    /// Mirror mode (`"official"` | `"bmclapi"` | `"auto_fallback"` | `"custom"`).
    pub mirror_mode: Option<String>,
    /// Custom mirror root URL (`""` clears).
    pub custom_mirror_url: Option<String>,
    /// Max parallel HTTP downloads (`2..=32`).
    pub max_concurrency: Option<u32>,
    /// Max parallel disk writes (`2..=48`).
    pub max_concurrent_writes: Option<u32>,
    /// Automatic retry attempts per file (`1..=5`).
    pub max_retries: Option<u32>,
    /// Proxy mode (`"system"` | `"direct"` | `"http"` | `"socks5"`).
    pub proxy_mode: Option<String>,
    /// Proxy host (`""` clears).
    pub proxy_host: Option<String>,
    /// Proxy port (`0` clears).
    pub proxy_port: Option<u32>,
    /// Proxy username (`""` clears).
    pub proxy_username: Option<String>,
    /// New proxy password to encrypt and persist in the SQLite secret vault.
    pub proxy_password: Option<String>,
    /// When `true`, deletes the persisted proxy password from the encrypted vault.
    pub clear_proxy_password: Option<bool>,
}
