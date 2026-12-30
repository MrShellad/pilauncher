use std::sync::Arc;

use ore_domain::{
    AfterLaunchAction, AppSettings, BackdropMode, BigScreenMode, DefaultStartPage,
    DirectionRepeatSpeed, GamepadButtonLayout, GamepadGlyphStyle, GcPreset, InputLegendMode,
    InputRoutingMode, InstancesSortMode, InstancesViewMode, LogLevel, MirrorSourceMode, ProxyMode,
    Redacted, ThemeMode, UiFontPreset,
};

use std::path::PathBuf;

use super::*;
use crate::settings_store::{InMemorySettingsRepository, JsonFileSettingsRepository};
use uuid::Uuid;

#[tokio::test]
async fn update_and_reset_game_defaults_persists_cleanly() -> Result<(), Box<dyn std::error::Error>>
{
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
            android_renderer_id: Some(ore_domain::AndroidRendererId::gl4es()),
            android_resolution_scale_pct: Some(80),
            android_touch_control_mode: Some(ore_domain::AndroidTouchControlMode::TouchController),
            android_gamepad_in_game_mode: Some(ore_domain::AndroidGamepadInGameMode::NativeGamepad),
        })
        .await?;

    assert_eq!(updated.java.default_memory_max_mb, 8192);
    assert_eq!(updated.java.android.renderer_id.as_str(), "gl4es");
    assert_eq!(updated.java.android.resolution_scale_pct, 80);
    assert_eq!(
        updated.java.android.touch_control_mode,
        ore_domain::AndroidTouchControlMode::TouchController
    );
    assert_eq!(
        updated.java.android.gamepad_in_game_mode,
        ore_domain::AndroidGamepadInGameMode::NativeGamepad
    );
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
            haptic_feedback_enabled: Some(false),
        })
        .await?;

    assert!(!updated.input.enable_gamepad);
    assert!(!updated.input.haptic_feedback_enabled);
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
            allow_instance_pack_theme: Some(false),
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
