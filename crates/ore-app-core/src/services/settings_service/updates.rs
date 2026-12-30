//! Atomic category-scoped setting update mutations for [`SettingsService`].

use ore_domain::{AppSettings, OreResult};

use super::patches::{normalize_locale_preference, normalize_optional_text};
use super::validation::validate_settings;
use super::{
    AppearanceSettingsPatch, DiagnosticsSettingsPatch, DownloadSettingsPatch, GameDefaultsPatch,
    GeneralSettingsPatch, InputSettingsPatch, SECRET_KEY_PROXY_PASSWORD, SettingsService,
};

impl SettingsService {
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
        if let Some(allow_pack_theme) = patch.allow_instance_pack_theme {
            app.allow_instance_pack_theme = allow_pack_theme;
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
        if let Some(haptic_feedback_enabled) = patch.haptic_feedback_enabled {
            input.haptic_feedback_enabled = haptic_feedback_enabled;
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
        if let Some(renderer) = patch.android_renderer_id {
            java.android.renderer_id = renderer;
        }
        if let Some(scale_pct) = patch.android_resolution_scale_pct {
            java.android.resolution_scale_pct =
                ore_domain::clamp_android_resolution_scale_pct(scale_pct);
        }
        if let Some(touch_mode) = patch.android_touch_control_mode {
            java.android.touch_control_mode = touch_mode;
        }
        if let Some(gamepad_mode) = patch.android_gamepad_in_game_mode {
            java.android.gamepad_in_game_mode = gamepad_mode;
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
}
