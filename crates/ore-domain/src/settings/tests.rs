use std::path::PathBuf;

use super::*;

#[test]
fn env_vars_parse_and_format_round_trip() {
    let raw = "  # comment\nDRI_PRIME=1\n\n__GL_THREADED_OPTIMIZATIONS=1\nBAD LINE\nFOO=bar=baz\n";
    let parsed = parse_env_vars(raw);
    assert_eq!(
        parsed,
        vec![
            ("DRI_PRIME".to_owned(), "1".to_owned()),
            ("__GL_THREADED_OPTIMIZATIONS".to_owned(), "1".to_owned()),
            ("FOO".to_owned(), "bar=baz".to_owned()),
        ]
    );
    assert_eq!(
        format_env_vars(&parsed),
        "DRI_PRIME=1\n__GL_THREADED_OPTIMIZATIONS=1\nFOO=bar=baz"
    );
}

#[test]
fn gc_preset_parse_and_flags() {
    assert_eq!(GcPreset::parse_str("g1gc"), Some(GcPreset::G1gc));
    assert_eq!(GcPreset::parse_str("ZGC"), Some(GcPreset::Zgc));
    assert_eq!(GcPreset::parse_str("default"), Some(GcPreset::Default));
    assert_eq!(GcPreset::parse_str("unknown"), None);
    assert!(GcPreset::Default.jvm_flags().is_empty());
    assert!(GcPreset::G1gc.jvm_flags().contains(&"-XX:+UseG1GC"));
    assert!(GcPreset::Zgc.jvm_flags().contains(&"-XX:+UseZGC"));
}

#[test]
fn general_enums_parse_and_round_trip() {
    assert_eq!(
        DefaultStartPage::parse_str("home"),
        Some(DefaultStartPage::Home)
    );
    assert_eq!(
        DefaultStartPage::parse_str("INSTANCES"),
        Some(DefaultStartPage::Instances)
    );
    assert_eq!(DefaultStartPage::parse_str("unknown"), None);

    assert_eq!(
        AfterLaunchAction::parse_str("keep_open"),
        Some(AfterLaunchAction::KeepOpen)
    );
    assert_eq!(
        AfterLaunchAction::parse_str("minimize"),
        Some(AfterLaunchAction::Minimize)
    );
    assert_eq!(
        AfterLaunchAction::parse_str("hide_until_exit"),
        Some(AfterLaunchAction::HideUntilExit)
    );
    assert_eq!(AfterLaunchAction::parse_str("quit"), None);

    let defaults = GeneralSettings::default();
    assert_eq!(defaults.default_start_page, DefaultStartPage::Home);
    assert_eq!(defaults.after_launch_action, AfterLaunchAction::KeepOpen);
    assert_eq!(defaults.instances_view_mode, InstancesViewMode::Cards);
    assert_eq!(defaults.instances_sort_mode, InstancesSortMode::LastPlayed);
    assert_eq!(
        InstancesViewMode::parse_str("list"),
        Some(InstancesViewMode::List)
    );
    assert_eq!(
        InstancesSortMode::parse_str("created_at"),
        Some(InstancesSortMode::CreatedAt)
    );
    assert_eq!(
        InstancesSortMode::parse_str("play_time"),
        Some(InstancesSortMode::PlayTime)
    );
    assert!(!defaults.show_snapshots);
    assert!(!defaults.show_old_versions);
    assert!(!defaults.open_log_on_launch);
    assert!(defaults.open_crash_report_on_crash);
    assert_eq!(defaults.legal_accepted_version, 0);
    assert_eq!(defaults.legal_accepted_at_ms, None);
    assert!(!defaults.onboarding_completed);
    assert_eq!(defaults.onboarding_version, 0);
}

#[test]
fn input_enums_and_defaults_round_trip() {
    assert_eq!(
        GamepadButtonLayout::parse_str("standard"),
        Some(GamepadButtonLayout::Standard)
    );
    assert_eq!(
        GamepadButtonLayout::parse_str("swapped"),
        Some(GamepadButtonLayout::Swapped)
    );
    assert_eq!(GamepadButtonLayout::parse_str("invalid"), None);

    assert_eq!(
        DirectionRepeatSpeed::parse_str("slow"),
        Some(DirectionRepeatSpeed::Slow)
    );
    assert_eq!(
        DirectionRepeatSpeed::parse_str("normal"),
        Some(DirectionRepeatSpeed::Normal)
    );
    assert_eq!(
        DirectionRepeatSpeed::parse_str("fast"),
        Some(DirectionRepeatSpeed::Fast)
    );
    assert_eq!(DirectionRepeatSpeed::parse_str("turbo"), None);
    assert!(DirectionRepeatSpeed::Fast.timing_ms().0 < DirectionRepeatSpeed::Normal.timing_ms().0);
    assert!(DirectionRepeatSpeed::Normal.timing_ms().0 < DirectionRepeatSpeed::Slow.timing_ms().0);

    assert_eq!(
        InputLegendMode::parse_str("auto"),
        Some(InputLegendMode::Auto)
    );
    assert_eq!(
        InputLegendMode::parse_str("always"),
        Some(InputLegendMode::Always)
    );
    assert_eq!(
        InputLegendMode::parse_str("hidden"),
        Some(InputLegendMode::Hidden)
    );
    assert!(InputLegendMode::Auto.is_enabled());
    assert!(InputLegendMode::Always.is_enabled());
    assert!(!InputLegendMode::Hidden.is_enabled());

    let defaults = InputSettings::default();
    assert!(defaults.enable_gamepad);
    assert_eq!(defaults.routing_mode, InputRoutingMode::Auto);
    assert_eq!(defaults.button_layout, GamepadButtonLayout::Standard);
    assert_eq!(defaults.stick_deadzone_pct, DEFAULT_STICK_DEADZONE_PCT);
    assert_eq!(defaults.repeat_speed, DirectionRepeatSpeed::Normal);
    assert_eq!(defaults.legend_mode, InputLegendMode::Auto);
    assert!(defaults.show_input_legend());
    assert!(defaults.glyph_override.is_none());
}

#[test]
fn reset_game_defaults_preserves_java_bindings() {
    let mut java = JavaSettings::default();
    java.java_paths_by_major
        .insert(21, PathBuf::from("/opt/jdk21/bin/java"));
    java.default_memory_max_mb = 8192;
    java.default_fullscreen = true;
    java.default_gc_preset = GcPreset::Zgc;
    java.default_hooks.wrapper = Some("gamemoderun".to_owned());

    java.reset_game_defaults();

    assert_eq!(java.default_memory_max_mb, 4096);
    assert_eq!(java.default_memory_min_mb, 512);
    assert!(!java.default_fullscreen);
    assert_eq!(java.default_gc_preset, GcPreset::Default);
    assert!(java.default_hooks.wrapper.is_none());
    assert_eq!(
        java.java_paths_by_major.get(&21),
        Some(&PathBuf::from("/opt/jdk21/bin/java"))
    );
}

#[test]
fn diagnostics_settings_defaults_and_validation() {
    assert_eq!(LogLevel::parse_str("info"), Some(LogLevel::Info));
    assert_eq!(LogLevel::parse_str("DEBUG"), Some(LogLevel::Debug));
    assert_eq!(LogLevel::parse_str("trace"), None);
    assert!(DiagnosticsSettings::is_valid_retention_days(3));
    assert!(DiagnosticsSettings::is_valid_retention_days(7));
    assert!(DiagnosticsSettings::is_valid_retention_days(30));
    assert!(!DiagnosticsSettings::is_valid_retention_days(14));

    let defaults = DiagnosticsSettings::default();
    assert_eq!(defaults.log_level, LogLevel::Info);
    assert_eq!(defaults.log_retention_days, 7);
    assert!(!defaults.developer_mode);

    let appearance = AppearanceSettings::default();
    assert_eq!(appearance.locale, "system");
}
