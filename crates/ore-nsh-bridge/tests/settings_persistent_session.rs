//! Non-ephemeral (persistent on-disk `data_dir`) regression test verifying that
//! modifying settings or accounts in a real persistent session (`is_ephemeral == false`)
//! NEVER remounts the root `<App />` component or bounces the user back to Home (`首页`).

use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use nsh_core::{Size as Viewport, platform::Os, prelude::*};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use ore_domain::AppSettings;
use ore_nsh_bridge::{LauncherAccounts, LauncherSettings, LauncherStorage};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

struct TempDataRoot(PathBuf);

impl TempDataRoot {
    fn create(prefix: &str) -> TestResult<Self> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!(
            "orelauncher-{prefix}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDataRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn wait_for_layout(app: &mut Headless, query: &str, attempts: usize) -> TestResult<bool> {
    for _ in 0..attempts {
        app.settle();
        if app.screen().layout(query)?.is_some() {
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    Ok(false)
}

#[test]
fn persistent_session_settings_and_account_updates_never_bounce_back_to_home() -> TestResult {
    let temp_root = TempDataRoot::create("persistent-settings")?;

    // Pre-seed an onboarded `settings.json` inside `temp_root` so the launcher starts
    // directly into the main shell with `isEphemeral === false` (matching desktop-runner).
    let mut initial = AppSettings::default();
    initial.appearance.locale = "zh-CN".to_owned();
    initial.general.onboarding_completed = true;
    initial.general.onboarding_version = 1;
    initial.general.legal_accepted_version = 1;
    initial.general.legal_accepted_at_ms = Some(1_735_000_000_000);
    std::fs::write(
        temp_root.path().join("settings.json"),
        serde_json::to_string_pretty(&initial)?,
    )?;

    let ui_entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/App.tsx");
    let sets = vec![
        nsh_base::registry(),
        nsh_oreui::registry(),
        ore_nsh_bridge::registry(),
    ];
    let bundle = nsh_testing::compile_tsx(&ui_entry, &sets)
        .map_err(|err| format!("ui/App.tsx failed to compile: {err:?}"))?;

    let mut config = EngineConfig {
        viewport: Viewport::new(px(1280.0), px(800.0)),
        clock: nsh_engine::Clock::manual(SystemTime::now()),
        ui_sets: sets,
        data_dir: Some(temp_root.path().to_path_buf()),
        ..EngineConfig::new(bundle)
    };
    config.environment.os = Os::Windows;

    let mut app = Headless::start(config)?;
    app.first_render()?;

    // Confirm this process actually initialized the non-ephemeral persistent SQLite/JSON root.
    let storage = LauncherStorage::summary()?;
    assert!(
        !storage.is_ephemeral,
        "Regression test must run in non-ephemeral mode (is_ephemeral=false), got {storage:?}"
    );
    assert!(
        app.screen().layout("text:设置")?.is_some()
            && app.screen().layout("text:首页")?.is_some()
            && app.screen().layout("text:开启你的方块世界")?.is_none(),
        "Onboarded persistent session must land on HomePage main shell (not onboarding), texts={:?}",
        app.screen().texts()
    );

    // Seed two accounts so we can also test `accounts.set(...)` inside Settings -> 账号与安全.
    let _acc_a = ore_nsh_bridge::seed_account_for_test("PersistentSteve")?;
    let _acc_b = ore_nsh_bridge::seed_account_for_test("PersistentAlex")?;

    // Navigate to Settings (`设置`).
    app.press("text:设置")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:语言与启动", 20)?,
        "Settings -> 通用与行为 must render"
    );

    // 1. General setting (`commitGeneral` -> `settings.set(...)`): toggle `默认显示快照版`.
    app.press("label:默认显示快照版")?;
    app.settle();
    assert!(
        app.screen().layout("text:语言与启动")?.is_some()
            && app.screen().layout("label:全局设置分类导航")?.is_some(),
        "Changing General setting in persistent session must stay on Settings -> 通用与行为, not bounce back to Home; texts={:?}",
        app.screen().texts()
    );
    assert!(LauncherSettings::load()?.show_snapshots);

    // 2. High contrast toggle (`commitAppearance` + ThemeProvider rebuild) inside `通用与行为`.
    app.press("label:高对比度模式")?;
    app.settle();
    assert!(
        app.screen().layout("text:语言与启动")?.is_some()
            && app.screen().layout("label:全局设置分类导航")?.is_some(),
        "Toggling 高对比度模式 in persistent session must stay on Settings -> 通用与行为; texts={:?}",
        app.screen().texts()
    );
    app.press("label:高对比度模式")?;
    app.settle();

    // 3. Appearance tab (`外观与显示`): UI font + Light/Dark theme switch.
    app.press("label:外观与显示")?;
    app.settle();
    assert!(wait_for_layout(&mut app, "text:界面缩放（UI Scale）", 20)?);

    app.press("text:OPPO Sans")?;
    app.settle();
    assert!(
        app.screen().layout("text:界面缩放（UI Scale）")?.is_some()
            && app.screen().layout("label:全局设置分类导航")?.is_some(),
        "Changing UI font in persistent session must stay on Settings -> 外观与显示; texts={:?}",
        app.screen().texts()
    );

    app.press("text:浅色")?;
    app.settle();
    assert!(
        app.screen().layout("text:界面缩放（UI Scale）")?.is_some()
            && app.screen().layout("label:全局设置分类导航")?.is_some(),
        "Switching theme in persistent session must stay on Settings -> 外观与显示; texts={:?}",
        app.screen().texts()
    );
    app.press("text:深色 OreUI")?;
    app.settle();

    // 4. Input tab (`控制与输入`): `commitInput` -> `settings.set(...)`.
    app.press("label:控制与输入")?;
    app.settle();
    assert!(wait_for_layout(&mut app, "text:启用原生手柄轮询", 20)?);

    app.press("label:启用原生手柄轮询")?;
    app.settle();
    assert!(
        app.screen().layout("text:启用原生手柄轮询")?.is_some()
            && app.screen().layout("label:全局设置分类导航")?.is_some(),
        "Toggling gamepad support in persistent session must stay on Settings -> 控制与输入; texts={:?}",
        app.screen().texts()
    );

    // 5. Network tab (`下载与网络`): `commitDownload` -> `settings.set(...)`.
    app.press("label:下载与网络")?;
    app.settle();
    assert!(wait_for_layout(&mut app, "text:BMCLAPI", 20)?);

    app.press("text:BMCLAPI")?;
    app.settle();
    assert!(
        app.screen().layout("text:BMCLAPI")?.is_some()
            && app.screen().layout("label:全局设置分类导航")?.is_some(),
        "Changing download mirror in persistent session must stay on Settings -> 下载与网络; texts={:?}",
        app.screen().texts()
    );

    // 6. Diagnostics tab (`诊断与关于`): `commitDiagnostics` -> `settings.set(...)`.
    app.press("label:诊断与关于")?;
    app.settle();
    assert!(wait_for_layout(&mut app, "text:启动器日志级别", 20)?);

    app.press("text:详细（Debug）")?;
    app.settle();
    assert!(
        app.screen().layout("text:启动器日志级别")?.is_some()
            && app.screen().layout("label:全局设置分类导航")?.is_some(),
        "Changing log level in persistent session must stay on Settings -> 诊断与关于; texts={:?}",
        app.screen().texts()
    );

    // 7. Accounts tab (`账号与安全`): `accounts.set(...)` via account switch.
    app.press("label:账号与安全")?;
    app.settle();
    assert!(wait_for_layout(&mut app, "text:微软正版账号", 20)?);
    if app
        .screen()
        .layout("label:设置页切换到 PersistentSteve")?
        .is_some()
    {
        app.press("label:设置页切换到 PersistentSteve")?;
        app.settle();
        assert!(
            app.screen().layout("text:微软正版账号")?.is_some()
                && app.screen().layout("label:全局设置分类导航")?.is_some(),
            "Switching active account in persistent session must stay on Settings -> 账号与安全; texts={:?}",
            app.screen().texts()
        );
    }

    // Cleanup seeded accounts before closing.
    for acc in LauncherAccounts::list()? {
        let _ = LauncherAccounts::logout(acc.id);
    }
    Ok(())
}
