//! NSH `#[module]` surface for `settings`.

use nsh_core::prelude::*;
use ore_app_core::{
    AppearanceSettingsPatch, DiagnosticsSettingsPatch, DownloadSettingsPatch, GameDefaultsPatch,
    GeneralSettingsPatch, InputSettingsPatch,
};
use ore_domain::{
    AfterLaunchAction, AndroidGamepadInGameMode, AndroidRendererId, AndroidTouchControlMode,
    BackdropMode, BigScreenMode, DefaultStartPage, DirectionRepeatSpeed, GamepadButtonLayout,
    GamepadGlyphStyle, GcPreset, InputLegendMode, InputRoutingMode, InstancesSortMode,
    InstancesViewMode, LogLevel, MirrorSourceMode, ProxyMode, Redacted, ThemeMode, UiFontPreset,
    parse_env_vars, parse_jvm_args,
};
use ore_ports::InputSource;

use super::host_data_root;
use crate::dto::{
    AndroidRendererDto, SettingsDto, UpdateAppearanceInputDto, UpdateDiagnosticsSettingsInputDto,
    UpdateDownloadSettingsInputDto, UpdateGameDefaultsInputDto, UpdateGeneralSettingsInputDto,
    UpdateInputSettingsInputDto,
};
use crate::runtime::{
    block_on_core, current_host_memory_budget, get_or_init_context, shared_input_service,
    spawn_on_core,
};

/// Global settings bridge module backed by SQLite.
#[module]
pub struct LauncherSettings;

#[module]
impl LauncherSettings {
    /// Loads current application settings and synchronizes live `ore-input` runtime tuning.
    pub fn load() -> Result<SettingsDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let settings = ctx.settings.load().await.map_err(|err| err.to_string())?;
            let input_svc = shared_input_service();
            let effective_routing = if settings.input.enable_gamepad {
                settings.input.routing_mode
            } else {
                InputRoutingMode::KeyboardSteamInput
            };
            input_svc.set_routing_mode(effective_routing);
            input_svc.set_tuning(
                settings.input.button_layout,
                settings.input.stick_deadzone_pct,
                settings.input.repeat_speed,
            );
            Ok(SettingsDto::from(&settings))
        })
    }

    /// Applies an atomic partial patch to general launcher behavior, locale, version filters,
    /// and runtime/crash feedback preferences, persisting immediately to `settings.json`.
    pub fn update_general(input: UpdateGeneralSettingsInputDto) -> Result<SettingsDto, String> {
        let default_start_page = match input.default_start_page {
            Some(raw) => Some(
                DefaultStartPage::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported default_start_page: {raw}"))?,
            ),
            None => None,
        };
        let after_launch_action = match input.after_launch_action {
            Some(raw) => Some(
                AfterLaunchAction::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported after_launch_action: {raw}"))?,
            ),
            None => None,
        };
        let instances_view_mode = match input.instances_view_mode {
            Some(raw) => Some(
                InstancesViewMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported instances_view_mode: {raw}"))?,
            ),
            None => None,
        };
        let instances_sort_mode = match input.instances_sort_mode {
            Some(raw) => Some(
                InstancesSortMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported instances_sort_mode: {raw}"))?,
            ),
            None => None,
        };
        let patch = GeneralSettingsPatch {
            locale: input.locale,
            default_start_page,
            after_launch_action,
            instances_view_mode,
            instances_sort_mode,
            show_snapshots: input.show_snapshots,
            show_old_versions: input.show_old_versions,
            open_log_on_launch: input.open_log_on_launch,
            open_crash_report_on_crash: input.open_crash_report_on_crash,
            legal_accepted_version: input.legal_accepted_version,
            legal_accepted_at_ms: input.legal_accepted_at_ms.map(|ts| (ts > 0).then_some(ts)),
            onboarding_completed: input.onboarding_completed,
            onboarding_version: input.onboarding_version,
        };
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .settings
                .update_general_settings(patch)
                .await
                .map_err(|err| err.to_string())?;
            Ok(SettingsDto::from(&updated))
        })
    }

    /// Updates `ui_scale` and persists it to `settings.json`.
    pub fn set_ui_scale(ui_scale: f64) -> Result<SettingsDto, String> {
        Self::update_appearance(UpdateAppearanceInputDto {
            ui_scale: Some(ui_scale),
            ..UpdateAppearanceInputDto::default()
        })
    }

    /// Applies an atomic partial patch to appearance, UI font, home visuals, and accessibility
    /// settings and persists them to `settings.json`.
    pub fn update_appearance(input: UpdateAppearanceInputDto) -> Result<SettingsDto, String> {
        let theme = match input.theme {
            Some(raw) => Some(
                ThemeMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported theme mode: {raw}"))?,
            ),
            None => None,
        };
        let big_screen_mode = match input.big_screen_mode {
            Some(raw) => Some(
                BigScreenMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported big_screen_mode: {raw}"))?,
            ),
            None => None,
        };
        let ui_font_preset = match input.ui_font_preset {
            Some(raw) => Some(
                UiFontPreset::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported ui_font_preset: {raw}"))?,
            ),
            None => None,
        };
        let backdrop_mode = match input.backdrop_mode {
            Some(raw) => Some(
                BackdropMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported backdrop_mode: {raw}"))?,
            ),
            None => None,
        };
        let patch = AppearanceSettingsPatch {
            theme,
            ui_scale: input.ui_scale.map(|s| s as f32),
            big_screen_mode,
            ui_font_preset,
            show_home_skin_3d: input.show_home_skin_3d,
            allow_instance_pack_theme: input.allow_instance_pack_theme,
            backdrop_mode,
            high_contrast: input.high_contrast,
            reduced_motion: input.reduced_motion,
        };
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .settings
                .update_appearance_settings(patch)
                .await
                .map_err(|err| err.to_string())?;
            Ok(SettingsDto::from(&updated))
        })
    }

    /// Applies an atomic partial patch to controller, routing strategy, and `InputLegend` settings,
    /// persisting immediately to `settings.json` and updating the live `ore-input` backend.
    pub fn update_input(input: UpdateInputSettingsInputDto) -> Result<SettingsDto, String> {
        let routing_mode = match input.routing_mode {
            Some(raw) => Some(
                InputRoutingMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported input routing_mode: {raw}"))?,
            ),
            None => None,
        };
        let button_layout = match input.button_layout {
            Some(raw) => Some(
                GamepadButtonLayout::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported input button_layout: {raw}"))?,
            ),
            None => None,
        };
        let stick_deadzone_pct = match input.stick_deadzone_pct {
            Some(pct) => {
                let bounded = u8::try_from(pct)
                    .map_err(|_| format!("stick_deadzone_pct out of range (15..=60): {pct}"))?;
                Some(bounded)
            }
            None => None,
        };
        let repeat_speed = match input.repeat_speed {
            Some(raw) => Some(
                DirectionRepeatSpeed::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported input repeat_speed: {raw}"))?,
            ),
            None => None,
        };
        let legend_mode = match input.legend_mode {
            Some(raw) => Some(
                InputLegendMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported input legend_mode: {raw}"))?,
            ),
            None => input.show_input_legend.map(|show| {
                if show {
                    InputLegendMode::Auto
                } else {
                    InputLegendMode::Hidden
                }
            }),
        };
        let glyph_override = match input.glyph_override {
            Some(raw) => {
                let trimmed = raw.trim();
                if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
                    Some(None)
                } else {
                    Some(Some(GamepadGlyphStyle::parse_str(trimmed).ok_or_else(
                        || format!("unsupported glyph_override: {raw}"),
                    )?))
                }
            }
            None => None,
        };
        let patch = InputSettingsPatch {
            enable_gamepad: input.enable_gamepad,
            routing_mode,
            button_layout,
            stick_deadzone_pct,
            repeat_speed,
            legend_mode,
            glyph_override,
            haptic_feedback_enabled: input.haptic_feedback_enabled,
        };
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .settings
                .update_input_settings(patch)
                .await
                .map_err(|err| err.to_string())?;
            let input_svc = shared_input_service();
            let effective_routing = if updated.input.enable_gamepad {
                updated.input.routing_mode
            } else {
                InputRoutingMode::KeyboardSteamInput
            };
            input_svc.set_routing_mode(effective_routing);
            input_svc.set_tuning(
                updated.input.button_layout,
                updated.input.stick_deadzone_pct,
                updated.input.repeat_speed,
            );
            Ok(SettingsDto::from(&updated))
        })
    }

    /// Updates global `default_memory_max_mb` (used by newly deployed instances) and persists to `settings.json`.
    pub fn set_default_memory_max_mb(memory_max_mb: u32) -> Result<SettingsDto, String> {
        Self::update_game_defaults(UpdateGameDefaultsInputDto {
            default_memory_max_mb: Some(memory_max_mb),
            ..UpdateGameDefaultsInputDto::default()
        })
    }

    /// Applies an atomic partial patch to default Java Edition game configuration and persists to `settings.json`.
    pub fn update_game_defaults(input: UpdateGameDefaultsInputDto) -> Result<SettingsDto, String> {
        let default_gc_preset = match input.default_gc_preset {
            Some(raw) => Some(
                GcPreset::parse_str(&raw).ok_or_else(|| format!("unsupported GC preset: {raw}"))?,
            ),
            None => None,
        };
        let android_renderer_id = match input.android_renderer_id {
            Some(raw) => Some(
                AndroidRendererId::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported android_renderer_id: {raw}"))?,
            ),
            None => None,
        };
        let android_resolution_scale_pct = match input.android_resolution_scale_pct {
            Some(pct) => {
                let bounded = u8::try_from(pct.min(100))
                    .unwrap_or(ore_domain::DEFAULT_ANDROID_RESOLUTION_SCALE_PCT);
                Some(ore_domain::clamp_android_resolution_scale_pct(bounded))
            }
            None => None,
        };
        let android_touch_control_mode = match input.android_touch_control_mode {
            Some(raw) => Some(
                AndroidTouchControlMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported android_touch_control_mode: {raw}"))?,
            ),
            None => None,
        };
        let android_gamepad_in_game_mode = match input.android_gamepad_in_game_mode {
            Some(raw) => Some(
                AndroidGamepadInGameMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported android_gamepad_in_game_mode: {raw}"))?,
            ),
            None => None,
        };
        let mem_budget = current_host_memory_budget();
        let default_memory_max_mb = input
            .default_memory_max_mb
            .map(|mb| mb.clamp(512, mem_budget.max_allocatable_mb));
        let default_memory_min_mb = input
            .default_memory_min_mb
            .map(|mb| mb.clamp(256, mem_budget.max_allocatable_mb));
        let patch = GameDefaultsPatch {
            default_memory_max_mb,
            default_memory_min_mb,
            auto_download_jre: input.auto_download_jre,
            default_fullscreen: input.default_fullscreen,
            default_window_width: input.default_window_width.map(|w| (w > 0).then_some(w)),
            default_window_height: input.default_window_height.map(|h| (h > 0).then_some(h)),
            enable_gamemode: input.enable_gamemode,
            enable_mangohud: input.enable_mangohud,
            default_gc_preset,
            default_jvm_args: input.default_jvm_args.map(|raw| parse_jvm_args(&raw)),
            default_env_vars: input.default_env_vars.map(|raw| parse_env_vars(&raw)),
            default_pre_launch_hook: input.default_pre_launch_hook.map(Some),
            default_wrapper_command: input.default_wrapper_command.map(Some),
            default_post_exit_hook: input.default_post_exit_hook.map(Some),
            android_renderer_id,
            android_resolution_scale_pct,
            android_touch_control_mode,
            android_gamepad_in_game_mode,
        };
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .settings
                .update_game_defaults(patch)
                .await
                .map_err(|err| err.to_string())?;
            Ok(SettingsDto::from(&updated))
        })
    }

    /// Resets default Java Edition game configuration to recommended defaults while keeping Java paths.
    pub fn reset_game_defaults() -> Result<SettingsDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .settings
                .reset_game_defaults()
                .await
                .map_err(|err| err.to_string())?;
            Ok(SettingsDto::from(&updated))
        })
    }

    /// Atomically updates diagnostics log level, log retention period, and Alpha developer mode,
    /// hot-reloading the live tracing verbosity filter and pruning expired logs immediately.
    pub fn update_diagnostics(
        input: UpdateDiagnosticsSettingsInputDto,
    ) -> Result<SettingsDto, String> {
        let log_level = match input.log_level {
            Some(raw) => Some(
                LogLevel::parse_str(&raw).ok_or_else(|| format!("unsupported log level: {raw}"))?,
            ),
            None => None,
        };
        let log_retention_days = match input.log_retention_days {
            Some(d) => Some(
                u16::try_from(d).map_err(|_| format!("invalid log retention days value: {d}"))?,
            ),
            None => None,
        };
        let patch = DiagnosticsSettingsPatch {
            log_level,
            log_retention_days,
            developer_mode: input.developer_mode,
        };
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .update_diagnostics_settings(patch)
                .await
                .map_err(|err| err.to_string())?;
            Ok(SettingsDto::from(&updated))
        })
    }

    /// Resets all launcher settings back to factory defaults, hot-reconfigures live download,
    /// audio, backdrop, tracing, and input subsystems, and returns the fresh `SettingsDto`.
    pub fn reset_all() -> Result<SettingsDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let defaults = ctx
                .reset_all_settings()
                .await
                .map_err(|err| err.to_string())?;
            let input_svc = shared_input_service();
            input_svc.set_routing_mode(defaults.input.routing_mode);
            input_svc.set_tuning(
                defaults.input.button_layout,
                defaults.input.stick_deadzone_pct,
                defaults.input.repeat_speed,
            );
            Ok(SettingsDto::from(&defaults))
        })
    }

    /// Atomically updates download mirror, concurrency, retries, and proxy settings
    /// (persisting optional proxy password encrypted in SQLite) and hot-reconfigures the download engine.
    pub fn update_download_settings(
        input: UpdateDownloadSettingsInputDto,
    ) -> Result<SettingsDto, String> {
        let mirror_mode = match input.mirror_mode {
            Some(raw) => Some(
                MirrorSourceMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported mirror source mode: {raw}"))?,
            ),
            None => None,
        };
        let proxy_mode = match input.proxy_mode {
            Some(raw) => Some(
                ProxyMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported proxy mode: {raw}"))?,
            ),
            None => None,
        };
        let proxy_port = match input.proxy_port {
            Some(0) => Some(None),
            Some(p) if p <= u32::from(u16::MAX) => Some(Some(p as u16)),
            Some(p) => return Err(format!("proxy_port out of range 1..=65535: {p}")),
            None => None,
        };
        let proxy_password = if input.clear_proxy_password == Some(true) {
            Some(None)
        } else {
            input.proxy_password.map(|pw| {
                if pw.is_empty() {
                    None
                } else {
                    Some(Redacted::new(pw))
                }
            })
        };

        let patch = DownloadSettingsPatch {
            mirror_mode,
            custom_mirror_url: input.custom_mirror_url.map(Some),
            max_concurrency: input.max_concurrency,
            max_concurrent_writes: input.max_concurrent_writes,
            max_retries: input.max_retries,
            proxy_mode,
            proxy_host: input.proxy_host.map(Some),
            proxy_port,
            proxy_username: input.proxy_username.map(Some),
            proxy_password,
        };
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .update_download_settings(patch)
                .await
                .map_err(|err| err.to_string())?;
            Ok(SettingsDto::from(&updated))
        })
    }

    /// Lists available built-in (MobileGlues / GL4ES) and dynamically discovered external plugin
    /// Android OpenGL/GLES renderers.
    pub async fn list_android_renderers() -> Result<Vec<AndroidRendererDto>, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx
                .list_android_renderers()
                .await
                .map_err(|err| err.to_string())?;
            Ok(list.iter().map(AndroidRendererDto::from).collect())
        })
        .await
    }
}
