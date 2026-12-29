//! Global settings validation, encrypted proxy secret hydration, and persistence orchestration.

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use ore_domain::{
    AfterLaunchAction, AppSettings, BackdropMode, BigScreenMode, DefaultStartPage,
    DiagnosticsSettings, DirectionRepeatSpeed, GamepadButtonLayout, GamepadGlyphStyle, GcPreset,
    InputLegendMode, InputRoutingMode, InstancesSortMode, InstancesViewMode, LogLevel,
    MAX_CONCURRENT_WRITES, MAX_DOWNLOAD_CONCURRENCY, MAX_PANORAMA_ROTATION_SPEED,
    MAX_STICK_DEADZONE_PCT, MIN_CONCURRENT_WRITES, MIN_DOWNLOAD_CONCURRENCY,
    MIN_PANORAMA_ROTATION_SPEED, MIN_STICK_DEADZONE_PCT, MirrorSourceMode, OreError, OreResult,
    ProxyMode, Redacted, ThemeMode, UiFontPreset,
};
use ore_event::{EventBus, OreEvent};
use ore_ports::{AppSecretStore, SettingsRepository};
use parking_lot::RwLock;

/// Encrypted secret vault key for the optional HTTP/SOCKS5 proxy password.
pub const SECRET_KEY_PROXY_PASSWORD: &str = "download.proxy_password";

/// Pure in-memory [`AppSecretStore`] used for isolated unit tests.
#[derive(Default)]
pub struct InMemoryAppSecretStore {
    values: RwLock<HashMap<String, Redacted<String>>>,
}

#[async_trait]
impl AppSecretStore for InMemoryAppSecretStore {
    async fn set_secret(&self, key: &str, value: &Redacted<String>) -> OreResult<()> {
        self.values.write().insert(key.to_owned(), value.clone());
        Ok(())
    }

    async fn get_secret(&self, key: &str) -> OreResult<Option<Redacted<String>>> {
        Ok(self.values.read().get(key).cloned())
    }

    async fn delete_secret(&self, key: &str) -> OreResult<bool> {
        Ok(self.values.write().remove(key).is_some())
    }
}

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

fn normalize_optional_text(value: Option<String>) -> Option<String> {
    value.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

fn normalize_locale_preference(raw: &str) -> OreResult<String> {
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

/// Manages loading, validating, secret-hydrating, and persisting [`AppSettings`].
pub struct SettingsService {
    repo: Arc<dyn SettingsRepository>,
    secrets: Arc<dyn AppSecretStore>,
    events: EventBus,
}

impl SettingsService {
    /// Creates a new [`SettingsService`] backed by `repo` and encrypted `secrets`.
    pub fn new(
        repo: Arc<dyn SettingsRepository>,
        secrets: Arc<dyn AppSecretStore>,
        events: EventBus,
    ) -> Self {
        Self {
            repo,
            secrets,
            events,
        }
    }

    /// Loads current launcher settings and hydrates runtime-only encrypted secrets
    /// (such as the optional proxy password) without ever exposing them in `settings.json`.
    pub async fn load(&self) -> OreResult<AppSettings> {
        let mut settings = self.repo.load().await?;
        settings.download.max_concurrency = settings
            .download
            .max_concurrency
            .clamp(MIN_DOWNLOAD_CONCURRENCY, MAX_DOWNLOAD_CONCURRENCY);
        settings.download.max_concurrent_writes = settings
            .download
            .max_concurrent_writes
            .clamp(MIN_CONCURRENT_WRITES, MAX_CONCURRENT_WRITES);
        settings.input.stick_deadzone_pct = settings
            .input
            .stick_deadzone_pct
            .clamp(MIN_STICK_DEADZONE_PCT, MAX_STICK_DEADZONE_PCT);
        let secret = self.secrets.get_secret(SECRET_KEY_PROXY_PASSWORD).await?;
        settings.download.has_proxy_password = secret.is_some();
        settings.download.proxy_password = secret;
        Ok(settings)
    }

    /// Applies an atomic partial patch to general launcher behavior, locale, version filters,
    /// and runtime/crash feedback preferences, persisting immediately to `settings.json`.
    pub async fn update_general_settings(
        &self,
        patch: GeneralSettingsPatch,
    ) -> OreResult<AppSettings> {
        let mut settings = self.load().await?;

        if let Some(raw_locale) = patch.locale {
            settings.appearance.locale = normalize_locale_preference(&raw_locale)?;
        }
        if let Some(start_page) = patch.default_start_page {
            settings.general.default_start_page = start_page;
        }
        if let Some(action) = patch.after_launch_action {
            settings.general.after_launch_action = action;
        }
        if let Some(view_mode) = patch.instances_view_mode {
            settings.general.instances_view_mode = view_mode;
        }
        if let Some(sort_mode) = patch.instances_sort_mode {
            settings.general.instances_sort_mode = sort_mode;
        }
        if let Some(show_snapshots) = patch.show_snapshots {
            settings.general.show_snapshots = show_snapshots;
        }
        if let Some(show_old_versions) = patch.show_old_versions {
            settings.general.show_old_versions = show_old_versions;
        }
        if let Some(open_log) = patch.open_log_on_launch {
            settings.general.open_log_on_launch = open_log;
        }
        if let Some(open_crash) = patch.open_crash_report_on_crash {
            settings.general.open_crash_report_on_crash = open_crash;
        }
        if let Some(legal_ver) = patch.legal_accepted_version {
            settings.general.legal_accepted_version = legal_ver;
        }
        if let Some(legal_ts) = patch.legal_accepted_at_ms {
            settings.general.legal_accepted_at_ms = legal_ts;
        }
        if let Some(done) = patch.onboarding_completed {
            settings.general.onboarding_completed = done;
        }
        if let Some(ob_ver) = patch.onboarding_version {
            settings.general.onboarding_version = ob_ver;
        }

        self.save(&settings).await?;
        Ok(settings)
    }

    /// Applies an atomic partial patch to appearance, UI font, home visual, and accessibility
    /// settings and persists them immediately to `settings.json`.
    pub async fn update_appearance_settings(
        &self,
        patch: AppearanceSettingsPatch,
    ) -> OreResult<AppSettings> {
        let mut settings = self.load().await?;
        let app = &mut settings.appearance;

        if let Some(theme) = patch.theme {
            app.theme = theme;
        }
        if let Some(scale) = patch.ui_scale {
            app.ui_scale = scale;
        }
        if let Some(big_screen) = patch.big_screen_mode {
            app.big_screen_mode = big_screen;
        }
        if let Some(preset) = patch.ui_font_preset {
            app.ui_font_preset = preset;
        }
        if let Some(show_skin) = patch.show_home_skin_3d {
            app.show_home_skin_3d = show_skin;
        }
        if let Some(mode) = patch.backdrop_mode {
            app.backdrop.mode = mode;
        }
        if let Some(high_contrast) = patch.high_contrast {
            app.high_contrast = high_contrast;
        }
        if let Some(reduced_motion) = patch.reduced_motion {
            app.reduced_motion = reduced_motion;
        }

        self.save(&settings).await?;
        Ok(settings)
    }

    /// Applies an atomic partial patch to controller, routing mode, ergonomics tuning, and
    /// `InputLegend` settings and persists them immediately to `settings.json`.
    pub async fn update_input_settings(&self, patch: InputSettingsPatch) -> OreResult<AppSettings> {
        let mut settings = self.load().await?;
        let input = &mut settings.input;

        if let Some(enable_gamepad) = patch.enable_gamepad {
            input.enable_gamepad = enable_gamepad;
        }
        if let Some(routing_mode) = patch.routing_mode {
            input.routing_mode = routing_mode;
        }
        if let Some(button_layout) = patch.button_layout {
            input.button_layout = button_layout;
        }
        if let Some(stick_deadzone_pct) = patch.stick_deadzone_pct {
            input.stick_deadzone_pct = stick_deadzone_pct;
        }
        if let Some(repeat_speed) = patch.repeat_speed {
            input.repeat_speed = repeat_speed;
        }
        if let Some(legend_mode) = patch.legend_mode {
            input.legend_mode = legend_mode;
        }
        if let Some(glyph_override) = patch.glyph_override {
            input.glyph_override = glyph_override;
        }

        self.save(&settings).await?;
        Ok(settings)
    }

    /// Applies an atomic partial patch to download/network configuration, updates the encrypted
    /// proxy password vault if requested, and persists non-sensitive preferences to `settings.json`.
    pub async fn update_download_settings(
        &self,
        patch: DownloadSettingsPatch,
    ) -> OreResult<AppSettings> {
        let mut settings = self.load().await?;
        {
            let dl = &mut settings.download;

            if let Some(mode) = patch.mirror_mode {
                dl.mirror_mode = mode;
            }
            if let Some(custom_url) = patch.custom_mirror_url {
                dl.custom_mirror_url = normalize_optional_text(custom_url);
            }
            if let Some(conc) = patch.max_concurrency {
                dl.max_concurrency = conc;
            }
            if let Some(writes) = patch.max_concurrent_writes {
                dl.max_concurrent_writes = writes;
            }
            if let Some(retries) = patch.max_retries {
                dl.max_retries = retries;
            }
            if let Some(proxy_mode) = patch.proxy_mode {
                dl.proxy_mode = proxy_mode;
            }
            if let Some(host) = patch.proxy_host {
                dl.proxy_host = normalize_optional_text(host);
            }
            if let Some(port) = patch.proxy_port {
                dl.proxy_port = port;
            }
            if let Some(username) = patch.proxy_username {
                dl.proxy_username = normalize_optional_text(username);
            }
        }

        // Validate bounds before mutating secret vault or writing settings.json.
        validate_settings(&settings)?;

        if let Some(pw_change) = patch.proxy_password {
            match pw_change {
                Some(secret) if !secret.expose().is_empty() => {
                    self.secrets
                        .set_secret(SECRET_KEY_PROXY_PASSWORD, &secret)
                        .await?;
                    settings.download.has_proxy_password = true;
                    settings.download.proxy_password = Some(secret);
                }
                _ => {
                    self.secrets
                        .delete_secret(SECRET_KEY_PROXY_PASSWORD)
                        .await?;
                    settings.download.has_proxy_password = false;
                    settings.download.proxy_password = None;
                }
            }
        }

        self.save(&settings).await?;
        Ok(settings)
    }

    /// Applies an atomic partial patch to default game configuration and persists to `settings.json`.
    pub async fn update_game_defaults(&self, patch: GameDefaultsPatch) -> OreResult<AppSettings> {
        let mut settings = self.load().await?;
        let java = &mut settings.java;

        if let Some(max_mb) = patch.default_memory_max_mb {
            java.default_memory_max_mb = max_mb;
            if java.default_memory_min_mb > max_mb {
                java.default_memory_min_mb = max_mb;
            }
        }
        if let Some(min_mb) = patch.default_memory_min_mb {
            java.default_memory_min_mb = min_mb.min(java.default_memory_max_mb);
        }
        if let Some(auto_jre) = patch.auto_download_jre {
            java.auto_download_jre = auto_jre;
        }
        if let Some(fullscreen) = patch.default_fullscreen {
            java.default_fullscreen = fullscreen;
        }
        if let Some(width) = patch.default_window_width {
            java.default_window_width = width;
        }
        if let Some(height) = patch.default_window_height {
            java.default_window_height = height;
        }
        if let Some(gamemode) = patch.enable_gamemode {
            java.enable_gamemode = gamemode;
        }
        if let Some(mangohud) = patch.enable_mangohud {
            java.enable_mangohud = mangohud;
        }
        if let Some(gc_preset) = patch.default_gc_preset {
            java.default_gc_preset = gc_preset;
        }
        if let Some(jvm_args) = patch.default_jvm_args {
            java.default_jvm_args = jvm_args;
        }
        if let Some(env_vars) = patch.default_env_vars {
            java.default_env_vars = env_vars;
        }
        if let Some(pre_launch) = patch.default_pre_launch_hook {
            java.default_hooks.pre_launch = normalize_optional_text(pre_launch);
        }
        if let Some(wrapper) = patch.default_wrapper_command {
            java.default_hooks.wrapper = normalize_optional_text(wrapper);
        }
        if let Some(post_exit) = patch.default_post_exit_hook {
            java.default_hooks.post_exit = normalize_optional_text(post_exit);
        }

        self.save(&settings).await?;
        Ok(settings)
    }

    /// Resets default game configuration back to recommended defaults while preserving Java paths.
    pub async fn reset_game_defaults(&self) -> OreResult<AppSettings> {
        let mut settings = self.load().await?;
        settings.java.reset_game_defaults();
        self.save(&settings).await?;
        Ok(settings)
    }

    /// Atomically updates diagnostics log level, log retention days, and Alpha developer mode.
    pub async fn update_diagnostics_settings(
        &self,
        patch: DiagnosticsSettingsPatch,
    ) -> OreResult<AppSettings> {
        let mut settings = self.load().await?;
        if let Some(level) = patch.log_level {
            settings.diagnostics.log_level = level;
        }
        if let Some(days) = patch.log_retention_days {
            settings.diagnostics.log_retention_days = days;
        }
        if let Some(dev_mode) = patch.developer_mode {
            settings.diagnostics.developer_mode = dev_mode;
        }
        self.save(&settings).await?;
        Ok(settings)
    }

    /// Resets the entire `settings.json` back to clean factory defaults and deletes any
    /// encrypted proxy password stored in the secret vault.
    pub async fn reset_all_settings(&self) -> OreResult<AppSettings> {
        let _ = self.secrets.delete_secret(SECRET_KEY_PROXY_PASSWORD).await;
        let defaults = AppSettings::default();
        self.save(&defaults).await?;
        Ok(defaults)
    }

    /// Validates bounds before saving `settings` and broadcasting [`OreEvent::SettingsChanged`].
    pub async fn save(&self, settings: &AppSettings) -> OreResult<()> {
        validate_settings(settings)?;
        self.repo.save(settings).await?;
        self.events.publish(OreEvent::SettingsChanged);
        Ok(())
    }
}

fn validate_settings(settings: &AppSettings) -> OreResult<()> {
    if !DiagnosticsSettings::is_valid_retention_days(settings.diagnostics.log_retention_days) {
        return Err(OreError::Validation(format!(
            "log_retention_days must be one of 3, 7, or 30: {}",
            settings.diagnostics.log_retention_days
        )));
    }
    if !(MIN_STICK_DEADZONE_PCT..=MAX_STICK_DEADZONE_PCT)
        .contains(&settings.input.stick_deadzone_pct)
    {
        return Err(OreError::Validation(format!(
            "stick_deadzone_pct must be within {MIN_STICK_DEADZONE_PCT}..={MAX_STICK_DEADZONE_PCT}: {}",
            settings.input.stick_deadzone_pct
        )));
    }
    if !(0.5..=4.0).contains(&settings.appearance.ui_scale) {
        return Err(OreError::Validation(format!(
            "ui_scale out of allowed range 0.5..=4.0: {}",
            settings.appearance.ui_scale
        )));
    }
    let bd = &settings.appearance.backdrop;
    if !bd.panorama_rotation_speed.is_finite()
        || !(MIN_PANORAMA_ROTATION_SPEED..=MAX_PANORAMA_ROTATION_SPEED)
            .contains(&bd.panorama_rotation_speed)
    {
        return Err(OreError::Validation(format!(
            "panorama_rotation_speed out of allowed range {MIN_PANORAMA_ROTATION_SPEED}..={MAX_PANORAMA_ROTATION_SPEED}: {}",
            bd.panorama_rotation_speed
        )));
    }
    if !bd.panorama_blur.is_finite() || !(0.0..=1.0).contains(&bd.panorama_blur) {
        return Err(OreError::Validation(format!(
            "panorama_blur out of allowed range 0.0..=1.0: {}",
            bd.panorama_blur
        )));
    }
    if !bd.parallax_strength.is_finite() || !(0.0..=1.0).contains(&bd.parallax_strength) {
        return Err(OreError::Validation(format!(
            "parallax_strength out of allowed range 0.0..=1.0: {}",
            bd.parallax_strength
        )));
    }
    if !(MIN_DOWNLOAD_CONCURRENCY..=MAX_DOWNLOAD_CONCURRENCY)
        .contains(&settings.download.max_concurrency)
    {
        return Err(OreError::Validation(format!(
            "max_concurrency must be within {MIN_DOWNLOAD_CONCURRENCY}..={MAX_DOWNLOAD_CONCURRENCY}: {}",
            settings.download.max_concurrency
        )));
    }
    if !(MIN_CONCURRENT_WRITES..=MAX_CONCURRENT_WRITES)
        .contains(&settings.download.max_concurrent_writes)
    {
        return Err(OreError::Validation(format!(
            "max_concurrent_writes must be within {MIN_CONCURRENT_WRITES}..={MAX_CONCURRENT_WRITES}: {}",
            settings.download.max_concurrent_writes
        )));
    }
    if settings.download.max_retries == 0 || settings.download.max_retries > 10 {
        return Err(OreError::Validation(format!(
            "max_retries must be within 1..=10: {}",
            settings.download.max_retries
        )));
    }
    if let Some(ref custom_url) = settings.download.custom_mirror_url
        && !custom_url.starts_with("http://")
        && !custom_url.starts_with("https://")
    {
        return Err(OreError::Validation(format!(
            "custom_mirror_url must start with http:// or https://: {custom_url}"
        )));
    }
    if let Some(port) = settings.download.proxy_port
        && port == 0
    {
        return Err(OreError::Validation(
            "proxy_port must be within 1..=65535".to_owned(),
        ));
    }
    if !(512..=65536).contains(&settings.java.default_memory_max_mb) {
        return Err(OreError::Validation(format!(
            "default_memory_max_mb must be within 512..=65536: {}",
            settings.java.default_memory_max_mb
        )));
    }
    if settings.java.default_memory_min_mb < 128
        || settings.java.default_memory_min_mb > settings.java.default_memory_max_mb
    {
        return Err(OreError::Validation(format!(
            "default_memory_min_mb ({}) must be within 128..={}",
            settings.java.default_memory_min_mb, settings.java.default_memory_max_mb
        )));
    }
    if let Some(width) = settings.java.default_window_width
        && !(320..=7680).contains(&width)
    {
        return Err(OreError::Validation(format!(
            "default_window_width must be within 320..=7680: {width}"
        )));
    }
    if let Some(height) = settings.java.default_window_height
        && !(240..=4320).contains(&height)
    {
        return Err(OreError::Validation(format!(
            "default_window_height must be within 240..=4320: {height}"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::settings_store::{InMemorySettingsRepository, JsonFileSettingsRepository};
    use uuid::Uuid;

    #[tokio::test]
    async fn update_and_reset_game_defaults_persists_cleanly()
    -> Result<(), Box<dyn std::error::Error>> {
        let repo = Arc::new(InMemorySettingsRepository::default());
        let secrets = Arc::new(InMemoryAppSecretStore::default());
        let service = SettingsService::new(repo, secrets, EventBus::default());

        let mut initial = service.load().await?;
        initial
            .java
            .java_paths_by_major
            .insert(21, PathBuf::from("C:/jdk21/bin/javaw.exe"));
        service.save(&initial).await?;

        let updated = service
            .update_game_defaults(GameDefaultsPatch {
                default_memory_max_mb: Some(8192),
                default_memory_min_mb: Some(1024),
                auto_download_jre: Some(false),
                default_fullscreen: Some(true),
                default_window_width: Some(Some(1280)),
                default_window_height: Some(Some(800)),
                enable_gamemode: Some(true),
                enable_mangohud: Some(true),
                default_gc_preset: Some(GcPreset::G1gc),
                default_jvm_args: Some(vec!["-XX:+UnlockExperimentalVMOptions".to_owned()]),
                default_env_vars: Some(vec![("DRI_PRIME".to_owned(), "1".to_owned())]),
                default_pre_launch_hook: Some(Some("  echo pre  ".to_owned())),
                default_wrapper_command: Some(Some("gamemoderun".to_owned())),
                default_post_exit_hook: Some(Some("   ".to_owned())),
            })
            .await?;

        assert_eq!(updated.java.default_memory_max_mb, 8192);
        assert_eq!(updated.java.default_memory_min_mb, 1024);
        assert!(!updated.java.auto_download_jre);
        assert!(updated.java.default_fullscreen);
        assert_eq!(updated.java.default_window_width, Some(1280));
        assert_eq!(updated.java.default_window_height, Some(800));
        assert!(updated.java.enable_gamemode);
        assert!(updated.java.enable_mangohud);
        assert_eq!(updated.java.default_gc_preset, GcPreset::G1gc);
        assert_eq!(
            updated.java.default_hooks.pre_launch.as_deref(),
            Some("echo pre")
        );
        assert_eq!(
            updated.java.default_hooks.wrapper.as_deref(),
            Some("gamemoderun")
        );
        assert!(updated.java.default_hooks.post_exit.is_none());

        let invalid = service
            .update_game_defaults(GameDefaultsPatch {
                default_window_width: Some(Some(100)),
                ..GameDefaultsPatch::default()
            })
            .await;
        assert!(invalid.is_err());

        let reset = service.reset_game_defaults().await?;
        assert_eq!(reset.java.default_memory_max_mb, 4096);
        assert_eq!(reset.java.default_memory_min_mb, 512);
        assert!(!reset.java.default_fullscreen);
        assert!(reset.java.default_window_width.is_none());
        assert_eq!(reset.java.default_gc_preset, GcPreset::Default);
        assert!(reset.java.default_hooks.wrapper.is_none());
        assert_eq!(
            reset.java.java_paths_by_major.get(&21),
            Some(&PathBuf::from("C:/jdk21/bin/javaw.exe"))
        );
        Ok(())
    }

    #[tokio::test]
    async fn proxy_password_persists_in_vault_and_never_leaks_to_settings_json()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("ore-proxy-secret-{}", Uuid::new_v4()));
        let settings_path = dir.join("settings.json");
        let repo = Arc::new(JsonFileSettingsRepository::open(&settings_path).await?);
        let secrets = Arc::new(InMemoryAppSecretStore::default());
        let service = SettingsService::new(repo, secrets, EventBus::default());

        let updated = service
            .update_download_settings(DownloadSettingsPatch {
                mirror_mode: Some(MirrorSourceMode::AutoFallback),
                max_concurrency: Some(12),
                max_concurrent_writes: Some(16),
                max_retries: Some(5),
                proxy_mode: Some(ProxyMode::Socks5),
                proxy_host: Some(Some("127.0.0.1".to_owned())),
                proxy_port: Some(Some(1080)),
                proxy_username: Some(Some("alice".to_owned())),
                proxy_password: Some(Some(Redacted::new("top-secret-pw-99".to_owned()))),
                ..DownloadSettingsPatch::default()
            })
            .await?;

        assert!(updated.download.has_proxy_password);
        assert_eq!(
            updated
                .download
                .proxy_password
                .as_ref()
                .map(|p| p.expose().as_str()),
            Some("top-secret-pw-99")
        );

        let raw_json = std::fs::read_to_string(&settings_path)?;
        assert!(
            !raw_json.contains("top-secret-pw-99"),
            "plaintext proxy password must NEVER appear in settings.json"
        );

        // Reload hydrates password transparently from secret vault.
        let reloaded = service.load().await?;
        assert!(reloaded.download.has_proxy_password);
        assert_eq!(
            reloaded
                .download
                .proxy_password
                .as_ref()
                .map(|p| p.expose().as_str()),
            Some("top-secret-pw-99")
        );

        // Clearing password removes it from the vault.
        let cleared = service
            .update_download_settings(DownloadSettingsPatch {
                proxy_password: Some(None),
                ..DownloadSettingsPatch::default()
            })
            .await?;
        assert!(!cleared.download.has_proxy_password);
        assert!(cleared.download.proxy_password.is_none());

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[tokio::test]
    async fn update_input_settings_persists_all_controller_and_legend_prefs()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("ore-input-prefs-{}", Uuid::new_v4()));
        let settings_path = dir.join("settings.json");
        let repo = Arc::new(JsonFileSettingsRepository::open(&settings_path).await?);
        let secrets = Arc::new(InMemoryAppSecretStore::default());
        let service = SettingsService::new(repo, secrets, EventBus::default());

        let updated = service
            .update_input_settings(InputSettingsPatch {
                enable_gamepad: Some(false),
                routing_mode: Some(InputRoutingMode::GamepadOnly),
                button_layout: Some(GamepadButtonLayout::Swapped),
                stick_deadzone_pct: Some(48),
                repeat_speed: Some(DirectionRepeatSpeed::Fast),
                legend_mode: Some(InputLegendMode::Always),
                glyph_override: Some(Some(GamepadGlyphStyle::PlayStation)),
            })
            .await?;

        assert!(!updated.input.enable_gamepad);
        assert_eq!(updated.input.routing_mode, InputRoutingMode::GamepadOnly);
        assert_eq!(updated.input.button_layout, GamepadButtonLayout::Swapped);
        assert_eq!(updated.input.stick_deadzone_pct, 48);
        assert_eq!(updated.input.repeat_speed, DirectionRepeatSpeed::Fast);
        assert_eq!(updated.input.legend_mode, InputLegendMode::Always);
        assert!(updated.input.show_input_legend());
        assert_eq!(
            updated.input.glyph_override,
            Some(GamepadGlyphStyle::PlayStation)
        );

        let reloaded_repo = Arc::new(JsonFileSettingsRepository::open(&settings_path).await?);
        let reloaded_service = SettingsService::new(
            reloaded_repo,
            Arc::new(InMemoryAppSecretStore::default()),
            EventBus::default(),
        );
        let reloaded = reloaded_service.load().await?;
        assert_eq!(reloaded.input, updated.input);

        // Out-of-bounds deadzone must be rejected cleanly.
        assert!(
            service
                .update_input_settings(InputSettingsPatch {
                    stick_deadzone_pct: Some(95),
                    ..InputSettingsPatch::default()
                })
                .await
                .is_err()
        );

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[tokio::test]
    async fn update_general_settings_persists_all_behavior_flags()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("ore-general-{}", Uuid::new_v4()));
        let settings_path = dir.join("settings.json");
        let repo = Arc::new(JsonFileSettingsRepository::open(&settings_path).await?);
        let secrets = Arc::new(InMemoryAppSecretStore::default());
        let service = SettingsService::new(repo, secrets, EventBus::default());

        let updated = service
            .update_general_settings(GeneralSettingsPatch {
                locale: Some("en".to_owned()),
                default_start_page: Some(DefaultStartPage::Instances),
                after_launch_action: Some(AfterLaunchAction::HideUntilExit),
                instances_view_mode: Some(InstancesViewMode::List),
                instances_sort_mode: Some(InstancesSortMode::PlayTime),
                show_snapshots: Some(true),
                show_old_versions: Some(true),
                open_log_on_launch: Some(true),
                open_crash_report_on_crash: Some(false),
                legal_accepted_version: Some(1),
                legal_accepted_at_ms: Some(Some(1_767_000_000_000)),
                onboarding_completed: Some(true),
                onboarding_version: Some(1),
            })
            .await?;

        assert_eq!(updated.appearance.locale, "en");
        assert_eq!(
            updated.general.default_start_page,
            DefaultStartPage::Instances
        );
        assert_eq!(
            updated.general.after_launch_action,
            AfterLaunchAction::HideUntilExit
        );
        assert_eq!(updated.general.instances_view_mode, InstancesViewMode::List);
        assert_eq!(
            updated.general.instances_sort_mode,
            InstancesSortMode::PlayTime
        );
        assert!(updated.general.show_snapshots);
        assert!(updated.general.show_old_versions);
        assert!(updated.general.open_log_on_launch);
        assert!(!updated.general.open_crash_report_on_crash);
        assert_eq!(updated.general.legal_accepted_version, 1);
        assert_eq!(
            updated.general.legal_accepted_at_ms,
            Some(1_767_000_000_000)
        );
        assert!(updated.general.onboarding_completed);
        assert_eq!(updated.general.onboarding_version, 1);

        let reloaded_repo = Arc::new(JsonFileSettingsRepository::open(&settings_path).await?);
        let reloaded_service = SettingsService::new(
            reloaded_repo,
            Arc::new(InMemoryAppSecretStore::default()),
            EventBus::default(),
        );
        let reloaded = reloaded_service.load().await?;
        assert_eq!(reloaded.appearance.locale, "en");
        assert_eq!(reloaded.general, updated.general);

        let system_locale = service
            .update_general_settings(GeneralSettingsPatch {
                locale: Some("system".to_owned()),
                ..GeneralSettingsPatch::default()
            })
            .await?;
        assert_eq!(system_locale.appearance.locale, "system");

        assert!(
            service
                .update_general_settings(GeneralSettingsPatch {
                    locale: Some("bad locale with spaces".to_owned()),
                    ..GeneralSettingsPatch::default()
                })
                .await
                .is_err()
        );

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[tokio::test]
    async fn update_appearance_settings_persists_font_and_visual_flags()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("ore-appearance-{}", Uuid::new_v4()));
        let settings_path = dir.join("settings.json");
        let repo = Arc::new(JsonFileSettingsRepository::open(&settings_path).await?);
        let secrets = Arc::new(InMemoryAppSecretStore::default());
        let service = SettingsService::new(repo, secrets, EventBus::default());

        let updated = service
            .update_appearance_settings(AppearanceSettingsPatch {
                theme: Some(ThemeMode::Light),
                ui_scale: Some(1.25),
                big_screen_mode: Some(BigScreenMode::AlwaysOn),
                ui_font_preset: Some(UiFontPreset::Oppo),
                show_home_skin_3d: Some(false),
                backdrop_mode: Some(BackdropMode::Off),
                high_contrast: Some(true),
                reduced_motion: Some(true),
            })
            .await?;

        assert_eq!(updated.appearance.theme, ThemeMode::Light);
        assert!((updated.appearance.ui_scale - 1.25).abs() < f32::EPSILON);
        assert_eq!(updated.appearance.big_screen_mode, BigScreenMode::AlwaysOn);
        assert_eq!(updated.appearance.ui_font_preset, UiFontPreset::Oppo);
        assert!(!updated.appearance.show_home_skin_3d);
        assert_eq!(updated.appearance.backdrop.mode, BackdropMode::Off);
        assert!(!updated.appearance.backdrop.is_visual_backdrop_enabled());
        assert!(updated.appearance.high_contrast);
        assert!(updated.appearance.reduced_motion);

        // Reload from disk to verify full JSON persistence.
        let reloaded_repo = Arc::new(JsonFileSettingsRepository::open(&settings_path).await?);
        let reloaded_service = SettingsService::new(
            reloaded_repo,
            Arc::new(InMemoryAppSecretStore::default()),
            EventBus::default(),
        );
        let reloaded = reloaded_service.load().await?;
        assert_eq!(reloaded.appearance, updated.appearance);

        // Invalid UI scale must be rejected.
        assert!(
            service
                .update_appearance_settings(AppearanceSettingsPatch {
                    ui_scale: Some(9.5),
                    ..AppearanceSettingsPatch::default()
                })
                .await
                .is_err()
        );

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[tokio::test]
    async fn update_diagnostics_and_reset_all_settings_round_trip()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("ore-diag-settings-{}", Uuid::new_v4()));
        let settings_path = dir.join("settings.json");
        let repo = Arc::new(JsonFileSettingsRepository::open(&settings_path).await?);
        let secrets = Arc::new(InMemoryAppSecretStore::default());
        let service = SettingsService::new(repo, secrets, EventBus::default());

        let updated = service
            .update_diagnostics_settings(DiagnosticsSettingsPatch {
                log_level: Some(LogLevel::Debug),
                log_retention_days: Some(30),
                developer_mode: Some(true),
            })
            .await?;
        assert_eq!(updated.diagnostics.log_level, LogLevel::Debug);
        assert_eq!(updated.diagnostics.log_retention_days, 30);
        assert!(updated.diagnostics.developer_mode);

        // Unsupported retention day counts must be rejected cleanly.
        assert!(
            service
                .update_diagnostics_settings(DiagnosticsSettingsPatch {
                    log_retention_days: Some(99),
                    ..DiagnosticsSettingsPatch::default()
                })
                .await
                .is_err()
        );

        // Full reset restores factory defaults across every section.
        let reset = service.reset_all_settings().await?;
        assert_eq!(reset, AppSettings::default());

        let reloaded_repo = Arc::new(JsonFileSettingsRepository::open(&settings_path).await?);
        let reloaded_service = SettingsService::new(
            reloaded_repo,
            Arc::new(InMemoryAppSecretStore::default()),
            EventBus::default(),
        );
        assert_eq!(reloaded_service.load().await?, AppSettings::default());

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}
