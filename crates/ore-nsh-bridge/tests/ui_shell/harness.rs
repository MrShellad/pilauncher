//! Shared headless NSH test harness: cached TSX bundle compilation, RAII
//! bridge state isolation, deterministic viewport startup, and geometry assertions.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use nsh_core::{Bounds, Size as Viewport, platform::Os, prelude::*};
use nsh_engine::{Bundle, EngineConfig};
use nsh_testing::Headless;
use ore_nsh_bridge::{
    LauncherAccounts, LauncherAudio, LauncherBackdrop, LauncherInstances, LauncherSettings,
};

pub(crate) type TestResult<T = ()> = Result<T, Box<dyn Error>>;

static BRIDGE_TEST_GUARD: Mutex<()> = Mutex::new(());
static COMPILED_BUNDLE: OnceLock<Result<Bundle, String>> = OnceLock::new();

/// RAII guard serializing access to the shared in-memory bridge context and
/// cleaning persisted test instances, accounts, tasks, and defaults on entry & exit.
pub(crate) struct BridgeSession {
    _lock: MutexGuard<'static, ()>,
}

impl Drop for BridgeSession {
    fn drop(&mut self) {
        let _ = clean_bridge_state();
    }
}

/// Acquires an isolated bridge test session with a clean SQLite/memory baseline.
pub(crate) fn acquire_session() -> TestResult<BridgeSession> {
    let lock = BRIDGE_TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
    clean_bridge_state()?;
    Ok(BridgeSession { _lock: lock })
}

/// Removes residual instances, accounts, finished tasks, and resets game defaults.
pub(crate) fn clean_bridge_state() -> TestResult {
    if let Ok(instances) = LauncherInstances::list() {
        for inst in instances {
            let _ = LauncherInstances::remove(inst.id);
        }
    }
    if let Ok(accounts) = LauncherAccounts::list() {
        for acc in accounts {
            let _ = LauncherAccounts::logout(acc.id);
        }
    }
    let _ = LauncherAccounts::reset_login_status();
    let _ = ore_nsh_bridge::clear_finished_tasks_for_test();
    let _ = ore_nsh_bridge::cleanup_ephemeral_files_for_test();
    ore_nsh_bridge::reset_input_service_for_test();
    ore_nsh_bridge::set_host_memory_override_for_test(None);
    let _ = ore_nsh_bridge::set_market_provider_for_test(None);
    nsh_oreui::set_external_focus_visible(false);
    let _ = LauncherSettings::update_input(ore_nsh_bridge::UpdateInputSettingsInputDto {
        enable_gamepad: Some(true),
        routing_mode: Some("auto".to_owned()),
        button_layout: Some("standard".to_owned()),
        stick_deadzone_pct: Some(35),
        repeat_speed: Some("normal".to_owned()),
        legend_mode: Some("auto".to_owned()),
        glyph_override: Some("auto".to_owned()),
        show_input_legend: None,
        haptic_feedback_enabled: Some(true),
    });
    let _ = LauncherSettings::reset_game_defaults();
    let _ = LauncherAudio::revoke_consent();
    let _ = LauncherAudio::update_config(ore_nsh_bridge::UpdateAudioConfigInputDto {
        source: Some("off".to_owned()),
        custom_folder_path: Some(String::new()),
        volume: Some(0.35),
        pause_when_game_running: Some(true),
    });
    let _ = LauncherBackdrop::revoke_consent(None);
    let _ = LauncherBackdrop::update_config(
        ore_nsh_bridge::UpdateBackdropConfigInputDto {
            mode: Some("panorama".to_owned()),
            panorama_source: Some("follow_selected_instance".to_owned()),
            panorama_version_id: Some(String::new()),
            panorama_custom_path: Some(String::new()),
            custom_wallpaper_path: Some(String::new()),
            panorama_use_resource_pack: Some(true),
            panorama_rotation_speed: Some(1.0),
            panorama_blur: Some(0.20),
            parallax_enabled: Some(true),
            parallax_strength: Some(0.50),
            parallax_gyro_enabled: Some(true),
        },
        None,
    );
    let _ = LauncherSettings::update_general(ore_nsh_bridge::UpdateGeneralSettingsInputDto {
        locale: Some("zh-CN".to_owned()),
        default_start_page: Some("home".to_owned()),
        after_launch_action: Some("keep_open".to_owned()),
        instances_view_mode: Some("cards".to_owned()),
        instances_sort_mode: Some("last_played".to_owned()),
        show_snapshots: Some(false),
        show_old_versions: Some(false),
        open_log_on_launch: Some(false),
        open_crash_report_on_crash: Some(true),
        legal_accepted_version: Some(0),
        legal_accepted_at_ms: Some(0),
        onboarding_completed: Some(false),
        onboarding_version: Some(0),
    });
    let _ = LauncherSettings::update_appearance(ore_nsh_bridge::UpdateAppearanceInputDto {
        theme: Some("dark".to_owned()),
        ui_scale: Some(1.0),
        big_screen_mode: Some("auto".to_owned()),
        ui_font_preset: Some("system".to_owned()),
        show_home_skin_3d: Some(true),
        allow_instance_pack_theme: Some(true),
        backdrop_mode: Some("scenic".to_owned()),
        high_contrast: Some(false),
        reduced_motion: Some(false),
    });
    Ok(())
}

fn ui_entry_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/App.tsx")
}

fn all_sets() -> Vec<nsh_core::element::Registry> {
    vec![
        nsh_base::registry(),
        nsh_oreui::registry(),
        ore_nsh_bridge::registry(),
    ]
}

/// Compiles `ui/App.tsx` once per test binary and returns a cloned bundle.
pub(crate) fn compiled_bundle() -> TestResult<Bundle> {
    let cached = COMPILED_BUNDLE.get_or_init(|| {
        nsh_testing::compile_tsx(ui_entry_path(), &all_sets())
            .map_err(|err| format!("ui/App.tsx failed to compile: {err:?}"))
    });
    match cached {
        Ok(bundle) => Ok(bundle.clone()),
        Err(err) => Err(err.clone().into()),
    }
}

/// Starts a headless NSH application on the given platform and viewport and performs first render.
pub(crate) fn start_app(os: Os, width: f32, height: f32) -> TestResult<Headless> {
    let bundle = compiled_bundle()?;
    let mut config = EngineConfig {
        viewport: Viewport::new(px(width), px(height)),
        clock: nsh_engine::Clock::manual(std::time::SystemTime::now()),
        ui_sets: all_sets(),
        ..EngineConfig::new(bundle)
    };
    config.environment.os = os;
    let mut app = Headless::start(config)?;
    app.first_render()?;
    Ok(app)
}

/// Starts the standard 1280×800 Windows desktop / Steam Deck viewport.
pub(crate) fn start_desktop_app() -> TestResult<Headless> {
    start_app(Os::Windows, 1280.0, 800.0)
}

/// Advances the manual clock by `millis` milliseconds and settles reactive updates.
pub(crate) fn tick_ms(app: &mut Headless, millis: u64) -> TestResult {
    app.fast_forward(Duration::from_millis(millis))?;
    app.settle();
    Ok(())
}

/// Advances two 350ms ticks so the 600ms idle task/instance poll is guaranteed to fire
/// regardless of `idleTick` parity.
pub(crate) fn advance_idle_poll(app: &mut Headless) -> TestResult {
    tick_ms(app, 350)?;
    tick_ms(app, 350)
}

/// Returns the bounding box of the outer press target matching `query`.
pub(crate) fn press_bounds(app: &Headless, query: &str) -> TestResult<Bounds<Points>> {
    let target_id = app
        .screen()
        .press_target(query)?
        .ok_or_else(|| format!("missing press target `{query}`"))?;
    let nodes = app.screen().layout_nodes();
    let bounds = nodes
        .iter()
        .find(|n| n.id == target_id)
        .ok_or_else(|| format!("missing layout node for `{query}`"))?
        .bounds;
    Ok(bounds)
}

/// Returns `(x, y, width)` of the outer pressable button matching `text:{label}`.
pub(crate) fn button_rect(app: &Headless, label: &str) -> TestResult<(f32, f32, f32)> {
    let bounds = press_bounds(app, &format!("text:{label}"))?;
    Ok((bounds.origin.x.0, bounds.origin.y.0, bounds.size.width.0))
}

/// Polls `app.settle()` until `query` layout appears or `attempts` elapse.
pub(crate) fn wait_for_layout(
    app: &mut Headless,
    query: &str,
    attempts: usize,
    sleep_ms: u64,
) -> TestResult<bool> {
    for _ in 0..attempts {
        app.settle();
        if app.screen().layout(query)?.is_some() {
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(sleep_ms));
    }
    Ok(false)
}

/// Polls `app.settle()` until screen texts contain `needle` or `attempts` elapse.
pub(crate) fn wait_for_text_contains(
    app: &mut Headless,
    needle: &str,
    attempts: usize,
    sleep_ms: u64,
) -> bool {
    for _ in 0..attempts {
        app.settle();
        if app.screen().texts().iter().any(|t| t.contains(needle)) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(sleep_ms));
    }
    false
}

/// Seeds a default Vanilla 1.21.4 instance directly in SQLite via the bridge API.
pub(crate) fn seed_vanilla_instance(
    name: &str,
    version: &str,
) -> TestResult<ore_nsh_bridge::InstanceDto> {
    let created = LauncherInstances::create_java(ore_nsh_bridge::CreateInstanceInputDto {
        name: name.to_owned(),
        folder_name: None,
        game_version: version.to_owned(),
        loader_kind: Some("vanilla".to_owned()),
        loader_version: None,
    })?;
    Ok(created)
}
