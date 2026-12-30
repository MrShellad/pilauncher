//! Partial update patch payloads and input normalizers for [`SettingsService`](super::SettingsService).

use ore_domain::{
    AfterLaunchAction, AndroidGamepadInGameMode, AndroidRendererId, AndroidTouchControlMode,
    BackdropMode, BigScreenMode, DefaultStartPage, DirectionRepeatSpeed, GamepadButtonLayout,
    GamepadGlyphStyle, GcPreset, InputLegendMode, InputRoutingMode, InstancesSortMode,
    InstancesViewMode, LogLevel, MirrorSourceMode, OreError, OreResult, ProxyMode, Redacted,
    ThemeMode, UiFontPreset,
};

/// Partial update payload for general launcher behavior, locale, version filters, and crash feedback.
#[derive(Debug, Clone, Default)]
pub struct GeneralSettingsPatch {
    /// Updated UI locale preference (`"system"`, `"zh-CN"`, `"en"`, or valid BCP-47 tag).
    pub locale: Option<String>,
    /// Updated default landing page opened on launcher startup.
    pub default_start_page: Option<DefaultStartPage>,
    /// Updated desktop launcher window action after starting a game.
    pub after_launch_action: Option<AfterLaunchAction>,
    /// Updated saved layout mode on the Instances page (`cards` | `list`).
    pub instances_view_mode: Option<InstancesViewMode>,
    /// Updated saved sorting criterion on the Instances page (`last_played` | `created_at` | `play_time`).
    pub instances_sort_mode: Option<InstancesSortMode>,
    /// Updated default Snapshot visibility in the version picker.
    pub show_snapshots: Option<bool>,
    /// Updated default Old Beta / Old Alpha visibility in the version picker.
    pub show_old_versions: Option<bool>,
    /// Updated auto-open live log console on game launch flag.
    pub open_log_on_launch: Option<bool>,
    /// Updated auto-open crash diagnostics modal on abnormal game exit flag.
    pub open_crash_report_on_crash: Option<bool>,
    /// Updated accepted legal agreement version (`>= 1` once signed).
    pub legal_accepted_version: Option<u32>,
    /// Updated UTC timestamp in milliseconds when the legal agreement was accepted.
    pub legal_accepted_at_ms: Option<Option<u64>>,
    /// Updated first-run onboarding completion flag.
    pub onboarding_completed: Option<bool>,
    /// Updated completed onboarding revision number.
    pub onboarding_version: Option<u32>,
}

/// Partial update payload for global appearance, display, UI font, and accessibility preferences.
#[derive(Debug, Clone, Default)]
pub struct AppearanceSettingsPatch {
    /// Updated color theme preference (`dark` | `light` | `system`).
    pub theme: Option<ThemeMode>,
    /// Updated global OreUI scale multiplier (`0.75..=2.0`).
    pub ui_scale: Option<f32>,
    /// Updated big-screen / 10-foot UI mode (`auto` | `always_on` | `off`).
    pub big_screen_mode: Option<BigScreenMode>,
    /// Updated UI font preset (`system` | `pixel` | `oppo`).
    pub ui_font_preset: Option<UiFontPreset>,
    /// Updated Home 3D player skin showcase toggle.
    pub show_home_skin_3d: Option<bool>,
    /// Updated `.pipack` instance theme allowance toggle.
    pub allow_instance_pack_theme: Option<bool>,
    /// Updated layered backdrop mode (`off` | `scenic` | `panorama`).
    pub backdrop_mode: Option<BackdropMode>,
    /// Updated high-contrast accessibility toggle.
    pub high_contrast: Option<bool>,
    /// Updated reduced-motion accessibility toggle.
    pub reduced_motion: Option<bool>,
}

/// Partial update payload for controller polling, button layout, deadzone, repeat cadence,
/// input routing, and `InputLegend` preferences.
#[derive(Debug, Clone, Default)]
pub struct InputSettingsPatch {
    /// Updated native background gamepad polling flag.
    pub enable_gamepad: Option<bool>,
    /// Updated strategy coordinating native gamepad and keyboard/Steam Input layouts.
    pub routing_mode: Option<InputRoutingMode>,
    /// Updated Confirm / Back face-button layout (`standard` | `swapped`).
    pub button_layout: Option<GamepadButtonLayout>,
    /// Updated left analog stick entry deadzone percentage (`15..=60`).
    pub stick_deadzone_pct: Option<u8>,
    /// Updated D-Pad / stick hold-to-repeat cadence (`slow` | `normal` | `fast`).
    pub repeat_speed: Option<DirectionRepeatSpeed>,
    /// Updated bottom `InputLegend` visibility policy (`auto` | `always` | `hidden`).
    pub legend_mode: Option<InputLegendMode>,
    /// Updated manual glyph override (`Some(None)` restores auto-detection).
    pub glyph_override: Option<Option<GamepadGlyphStyle>>,
    /// Updated mobile haptic vibration feedback toggle (Android / iOS).
    pub haptic_feedback_enabled: Option<bool>,
}

/// Partial update payload for launcher log verbosity, retention period, and Alpha developer mode.
#[derive(Debug, Clone, Default)]
pub struct DiagnosticsSettingsPatch {
    /// Updated runtime log verbosity (`info` | `debug`).
    pub log_level: Option<LogLevel>,
    /// Updated historical log file retention period in days (`3` | `7` | `30`).
    pub log_retention_days: Option<u16>,
    /// Updated Alpha developer mode toggle.
    pub developer_mode: Option<bool>,
}

/// Partial update payload for global default Java Edition game configuration.
#[derive(Debug, Clone, Default)]
pub struct GameDefaultsPatch {
    /// Updated default maximum JVM heap (`-Xmx`) in MiB.
    pub default_memory_max_mb: Option<u32>,
    /// Updated default minimum JVM heap (`-Xms`) in MiB.
    pub default_memory_min_mb: Option<u32>,
    /// Updated automatic managed JRE download preference.
    pub auto_download_jre: Option<bool>,
    /// Updated default fullscreen launch preference.
    pub default_fullscreen: Option<bool>,
    /// Updated default window width (`Some(None)` resets to Minecraft default).
    pub default_window_width: Option<Option<u32>>,
    /// Updated default window height (`Some(None)` resets to Minecraft default).
    pub default_window_height: Option<Option<u32>>,
    /// Updated Feral GameMode toggle (Linux / Steam Deck).
    pub enable_gamemode: Option<bool>,
    /// Updated MangoHud overlay toggle (Linux / Steam Deck).
    pub enable_mangohud: Option<bool>,
    /// Updated JVM garbage collector preset.
    pub default_gc_preset: Option<GcPreset>,
    /// Updated extra JVM arguments list.
    pub default_jvm_args: Option<Vec<String>>,
    /// Updated ordered `(KEY, VALUE)` environment variables.
    pub default_env_vars: Option<Vec<(String, String)>>,
    /// Updated pre-launch hook command (`Some(None)` clears).
    pub default_pre_launch_hook: Option<Option<String>>,
    /// Updated wrapper command (`Some(None)` clears).
    pub default_wrapper_command: Option<Option<String>>,
    /// Updated post-exit hook command (`Some(None)` clears).
    pub default_post_exit_hook: Option<Option<String>>,
    /// Updated default Android OpenGL-to-GLES renderer (`"mobileglues"`, `"gl4es"`, or plugin ID).
    pub android_renderer_id: Option<AndroidRendererId>,
    /// Updated default Android surface resolution scale percentage (`50..=100`).
    pub android_resolution_scale_pct: Option<u8>,
    /// Updated default Android in-game touch control mode.
    pub android_touch_control_mode: Option<AndroidTouchControlMode>,
    /// Updated default Android in-game physical gamepad routing mode.
    pub android_gamepad_in_game_mode: Option<AndroidGamepadInGameMode>,
}

/// Partial update payload for global download mirror, concurrency, retry, and proxy configuration.
#[derive(Debug, Clone, Default)]
pub struct DownloadSettingsPatch {
    /// Updated mirror routing mode.
    pub mirror_mode: Option<MirrorSourceMode>,
    /// Updated custom mirror root URL (`Some(None)` clears).
    pub custom_mirror_url: Option<Option<String>>,
    /// Updated max parallel HTTP downloads (`2..=32`).
    pub max_concurrency: Option<u32>,
    /// Updated max parallel disk writes (`2..=48`).
    pub max_concurrent_writes: Option<u32>,
    /// Updated max retry attempts per file (`1..=5`).
    pub max_retries: Option<u32>,
    /// Updated proxy mode (`system` | `direct` | `http` | `socks5`).
    pub proxy_mode: Option<ProxyMode>,
    /// Updated proxy host (`Some(None)` clears).
    pub proxy_host: Option<Option<String>>,
    /// Updated proxy port (`Some(None)` clears).
    pub proxy_port: Option<Option<u16>>,
    /// Updated proxy username (`Some(None)` clears).
    pub proxy_username: Option<Option<String>>,
    /// Optional proxy password mutation:
    /// - `None`: leave existing persisted password unchanged
    /// - `Some(None)`: delete persisted password from encrypted vault
    /// - `Some(Some(secret))`: encrypt and persist new password in vault
    pub proxy_password: Option<Option<Redacted<String>>>,
}

pub(super) fn normalize_optional_text(value: Option<String>) -> Option<String> {
    value.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

pub(super) fn normalize_locale_preference(raw: &str) -> OreResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 32 || trimmed.chars().any(char::is_whitespace) {
        return Err(OreError::Validation(format!(
            "invalid locale preference: `{raw}`"
        )));
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "system" => Ok("system".to_owned()),
        "zh-cn" | "zh_cn" | "zh" | "zh-hans" | "zh-hans-cn" => Ok("zh-CN".to_owned()),
        "en" | "en-us" | "en_us" => Ok("en".to_owned()),
        _ => {
            if trimmed
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                Ok(trimmed.replace('_', "-"))
            } else {
                Err(OreError::Validation(format!(
                    "unsupported locale tag: `{raw}`"
                )))
            }
        }
    }
}
