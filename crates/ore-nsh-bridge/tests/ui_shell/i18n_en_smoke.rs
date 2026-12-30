//! End-to-end English (`locale = "en"`) UI shell smoke, zero-leakage, and
//! responsive overflow/overlap verification across `1280×800` (Steam Deck / Desktop)
//! and `844×390` (Android landscape).

use nsh_core::platform::Os;
use nsh_testing::Headless;
use ore_nsh_bridge::LauncherSettings;

use crate::harness::{
    TestResult, acquire_session, press_bounds, seed_vanilla_instance, start_app, start_desktop_app,
    tick_ms, wait_for_layout,
};

const KNOWN_NAMESPACES: &[&str] = &[
    "en.common.",
    "en.nav.",
    "en.legend.",
    "en.home.",
    "en.accounts.",
    "en.wardrobe.",
    "en.tasks.",
    "en.onboarding.",
    "en.instances.",
    "en.instanceDetail.",
    "en.createInstance.",
    "en.market.",
    "en.settings.",
    "en.crash.",
    "en.auth.",
    "en.probe.",
    "en.versions.",
    "zh-CN.",
];

/// Exact language-picker strings intentionally containing Chinese characters even in English mode.
const ALLOWED_BILINGUAL_TEXTS: &[&str] = &["简体中文", "中", "Language / 选择界面语言"];

fn contains_cjk(s: &str) -> bool {
    s.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

/// Audits every visible text node on the current screen under `locale = "en"`:
/// - zero missing `en.*` / `zh-CN.*` fallback keys;
/// - zero unresolved `%{param}` interpolation templates;
/// - zero non-allowlisted CJK strings.
fn assert_clean_english_screen(app: &Headless, screen_name: &str) -> TestResult {
    let texts = app.screen().texts();
    assert!(
        !texts.is_empty(),
        "[{screen_name}] screen rendered zero text nodes"
    );

    let mut fallback_keys = Vec::new();
    let mut unresolved_params = Vec::new();
    let mut leaked_cjk = Vec::new();

    for text in &texts {
        let trimmed = text.trim();
        if KNOWN_NAMESPACES
            .iter()
            .any(|prefix| trimmed.contains(prefix))
        {
            fallback_keys.push(trimmed.to_owned());
        }
        if trimmed.contains("%{") {
            unresolved_params.push(trimmed.to_owned());
        }
        if contains_cjk(trimmed) && !ALLOWED_BILINGUAL_TEXTS.contains(&trimmed) {
            leaked_cjk.push(trimmed.to_owned());
        }
    }

    assert!(
        fallback_keys.is_empty(),
        "[{screen_name}] missing i18n fallback key(s) detected: {fallback_keys:?}"
    );
    assert!(
        unresolved_params.is_empty(),
        "[{screen_name}] unresolved interpolation placeholder(s) detected: {unresolved_params:?}"
    );
    assert!(
        leaked_cjk.is_empty(),
        "[{screen_name}] leaked non-allowlisted CJK text detected: {leaked_cjk:?}"
    );
    Ok(())
}

/// Asserts that a horizontal row of pressable controls fits inside `[0..viewport_w]`
/// with strictly non-overlapping x ranges.
fn assert_horizontal_row_in_bounds(
    app: &Headless,
    screen_name: &str,
    labels: &[&str],
    viewport_w: f32,
) -> TestResult {
    let mut prev_right: Option<(&str, f32)> = None;
    for label in labels {
        let bounds = press_bounds(app, &format!("text:{label}"))?;
        let left = bounds.origin.x.0;
        let right = left + bounds.size.width.0;
        assert!(
            left >= -1.0 && right <= viewport_w + 1.0,
            "[{screen_name}] `{label}` overflows viewport width {viewport_w}pt: left={left:.1}, right={right:.1}"
        );
        if let Some((prev_label, prev_r)) = prev_right {
            // Allow up to 2.5pt overlap for OreUI 2px shared-border collapse (`marginLeft: -2`).
            assert!(
                prev_r <= left + 2.5,
                "[{screen_name}] `{prev_label}` (right={prev_r:.1}) overlaps `{label}` (left={left:.1})"
            );
        }
        prev_right = Some((label, right));
    }
    Ok(())
}

/// Asserts that a vertical column of pressable controls fits inside `[0..viewport_w, 0..viewport_h]`
/// with strictly non-overlapping y ranges.
fn assert_vertical_column_in_bounds(
    app: &Headless,
    screen_name: &str,
    labels: &[&str],
    viewport_w: f32,
    viewport_h: f32,
) -> TestResult {
    let mut prev_bottom: Option<(&str, f32)> = None;
    for label in labels {
        let bounds = press_bounds(app, &format!("text:{label}"))?;
        let left = bounds.origin.x.0;
        let right = left + bounds.size.width.0;
        let top = bounds.origin.y.0;
        let bottom = top + bounds.size.height.0;
        assert!(
            left >= -1.0 && right <= viewport_w + 1.0 && top >= -1.0 && bottom <= viewport_h + 1.0,
            "[{screen_name}] `{label}` overflows viewport {viewport_w}×{viewport_h}pt: {bounds:?}"
        );
        if let Some((prev_label, prev_b)) = prev_bottom {
            assert!(
                prev_b <= top + 2.5,
                "[{screen_name}] `{prev_label}` (bottom={prev_b:.1}) overlaps `{label}` (top={top:.1})"
            );
        }
        prev_bottom = Some((label, bottom));
    }
    Ok(())
}

fn enable_english_locale() -> TestResult {
    LauncherSettings::update_general(ore_nsh_bridge::UpdateGeneralSettingsInputDto {
        locale: Some("en".to_owned()),
        default_start_page: None,
        after_launch_action: None,
        instances_view_mode: None,
        instances_sort_mode: None,
        show_snapshots: None,
        show_old_versions: None,
        open_log_on_launch: None,
        open_crash_report_on_crash: None,
        legal_accepted_version: None,
        legal_accepted_at_ms: None,
        onboarding_completed: None,
        onboarding_version: None,
    })?;
    Ok(())
}

#[test]
fn english_full_app_walkthrough_has_zero_missing_keys_cjk_or_nav_overflow() -> TestResult {
    let _session = acquire_session()?;
    enable_english_locale()?;
    let _inst =
        ore_nsh_bridge::LauncherInstances::create_java(ore_nsh_bridge::CreateInstanceInputDto {
            name: "Fabric 1.21.4".to_owned(),
            folder_name: None,
            game_version: "1.21.4".to_owned(),
            loader_kind: Some("fabric".to_owned()),
            loader_version: Some("0.16.10".to_owned()),
        })?;

    let mut app = start_desktop_app()?;
    tick_ms(&mut app, 80)?;

    // 1. Home (1280×800) + top nav non-overlap & bounds check
    assert_clean_english_screen(&app, "Home")?;
    assert_horizontal_row_in_bounds(
        &app,
        "Home.TopNav",
        &["Home", "Instances", "Downloads", "Settings"],
        1280.0,
    )?;

    // 2. Wardrobe
    app.press("text:Wardrobe")?;
    app.settle();
    assert_clean_english_screen(&app, "Wardrobe")?;
    app.press("text:Back to Home")?;
    app.settle();

    // 3. Global Task Drawer
    app.press_keys(&["mod+j"])?;
    app.settle();
    assert_clean_english_screen(&app, "TaskDrawer")?;
    assert!(
        app.screen().layout("text:Task Manager")?.is_some()
            && app.screen().layout("text:Queue idle")?.is_some(),
        "TaskDrawer must render English title and idle status"
    );
    app.press("label:Close task manager")?;
    tick_ms(&mut app, 260)?;

    // 4. Instances List
    app.press("text:Instances")?;
    app.settle();
    assert_clean_english_screen(&app, "Instances")?;

    // 5. Create Instance Wizard (Choose -> Version -> back to Instances)
    app.press("text:New Instance")?;
    app.settle();
    assert_clean_english_screen(&app, "CreateInstance.Choose")?;
    app.press("text:Custom Instance")?;
    app.settle();
    assert_clean_english_screen(&app, "CreateInstance.Version")?;
    app.press("text:Back to Source")?;
    app.settle();
    app.press("text:Back to Instances")?;
    app.settle();

    // 6. Instance Detail (all visible sidebar tabs for a modded instance)
    app.press("text:Fabric 1.21.4")?;
    app.settle();
    for tab in [
        "Overview",
        "Instance Info",
        "Environment",
        "Mods",
        "Resource Packs",
        "Screenshots",
        "Live Logs",
    ] {
        app.press(&format!("text:{tab}"))?;
        app.settle();
        assert_clean_english_screen(&app, &format!("InstanceDetail.{tab}"))?;
    }

    // 7. Downloads / Marketplace + content tab bar geometry
    app.press("text:Downloads")?;
    app.settle();
    assert_clean_english_screen(&app, "Downloads")?;
    assert_horizontal_row_in_bounds(
        &app,
        "Downloads.ContentTabs",
        &["Mods", "Shaders", "Resources"],
        1280.0,
    )?;

    // 8. Settings (all 9 categories)
    app.press("text:Settings")?;
    app.settle();
    for section in [
        "General",
        "Appearance",
        "Controls & Input",
        "Java Runtime",
        "Game Defaults",
        "Network & Downloads",
        "Storage & Data",
        "Account & Security",
        "Diagnostics & About",
    ] {
        app.press(&format!("text:{section}"))?;
        app.settle();
        assert_clean_english_screen(&app, &format!("Settings.{section}"))?;
    }

    // 9. Onboarding Wizard (Welcome + Legal Terms & Privacy Policy)
    app.press("text:General")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:Re-run Onboarding Wizard", 30, 50)?,
        "Settings -> General must expose English onboarding relaunch CTA"
    );
    app.press("text:Re-run Onboarding Wizard")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:Start Your Blocky World", 30, 50)?,
        "Onboarding Welcome step must render English headline"
    );
    assert_clean_english_screen(&app, "Onboarding.Welcome")?;
    let hero = app
        .screen()
        .layout("text:Start Your Blocky World")?
        .ok_or("missing English welcome hero bounds")?;
    let continue_cta = press_bounds(&app, "text:Continue · Review Terms")?;
    assert!(
        hero.bounds.origin.x.0 + hero.bounds.size.width.0 < continue_cta.origin.x.0,
        "English Welcome step left hero must not overlap right action card"
    );

    app.press("text:Continue · Review Terms")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:Key Terms Summary", 30, 50)?,
        "Onboarding Legal step must render English summary heading"
    );
    assert_clean_english_screen(&app, "Onboarding.Legal")?;

    Ok(())
}

#[test]
fn english_android_landscape_844x390_renders_without_overflow_or_overlap() -> TestResult {
    let _session = acquire_session()?;
    enable_english_locale()?;
    let _inst = seed_vanilla_instance("Mobile World", "1.21.4")?;

    let mut app = start_app(Os::Android, 844.0, 390.0)?;
    tick_ms(&mut app, 80)?;

    // 1. Home (844×390) + left vertical nav rail fit & non-overlap
    assert_clean_english_screen(&app, "Android.Home")?;
    assert_vertical_column_in_bounds(
        &app,
        "Android.Home.NavRail",
        &["Home", "Instances", "Downloads", "Settings"],
        844.0,
        390.0,
    )?;

    // 2. Instances (844×390)
    app.press("text:Instances")?;
    app.settle();
    assert_clean_english_screen(&app, "Android.Instances")?;
    let new_inst = press_bounds(&app, "text:New Instance")?;
    assert!(
        new_inst.origin.x.0 >= 0.0 && new_inst.origin.x.0 + new_inst.size.width.0 <= 844.0 + 1.0,
        "Android Instances `New Instance` button must fit inside 844pt width: {new_inst:?}"
    );

    // 3. Downloads (844×390)
    app.press("text:Downloads")?;
    app.settle();
    assert_clean_english_screen(&app, "Android.Downloads")?;

    // 4. Settings (844×390)
    app.press("text:Settings")?;
    app.settle();
    assert_clean_english_screen(&app, "Android.Settings")?;
    for label in ["General", "Appearance", "Controls & Input"] {
        let bounds = press_bounds(&app, &format!("text:{label}"))?;
        assert!(
            bounds.origin.x.0 >= 0.0 && bounds.origin.x.0 + bounds.size.width.0 <= 844.0 + 1.0,
            "Android Settings sidebar item `{label}` must stay inside 844pt viewport: {bounds:?}"
        );
    }

    Ok(())
}
