//! End-to-end UI shell regression tests for the full-stage OOBE onboarding wizard,
//! mandatory User Agreement & Privacy Policy gate, pure gamepad / Focus Trap safety,
//! direct HomePage first-instance CTA, ui_scale scaling, and Android landscape layout.

use nsh_core::{EdgeInsets, platform::Os, prelude::px};
use ore_domain::{GamepadGlyphStyle, NavAction};
use ore_nsh_bridge::{LauncherInstances, LauncherSettings};

use crate::harness::{
    TestResult, acquire_session, compiled_bundle, press_bounds, start_app, start_desktop_app,
    tick_ms, wait_for_layout, wait_for_text_contains,
};

fn inject_xbox(action: NavAction) {
    ore_nsh_bridge::inject_gamepad_action_for_test(
        action,
        GamepadGlyphStyle::Xbox,
        Some("Xbox Wireless Controller".to_owned()),
    );
}

#[test]
fn onboarding_full_wizard_enforces_legal_gate_and_creates_first_instance() -> TestResult {
    let _session = acquire_session()?;
    let mut app = start_desktop_app()?;

    // 1. Re-enter onboarding from Settings -> 通用与行为 -> 重新运行新用户引导
    app.press("text:设置")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:重新运行新用户引导", 30, 50)?,
        "Settings -> 通用与行为 should expose 重新运行新用户引导"
    );
    app.press("text:重新运行新用户引导")?;
    app.settle();

    // 2. Step 0 (Welcome — Scheme A Console Hero Split): verify left hero & right stone card
    assert!(
        wait_for_layout(&mut app, "text:开启你的方块世界", 30, 50)?,
        "Welcome step left hero heading must render"
    );
    assert!(
        app.screen().layout("text:继续 · 阅读协议与隐私")?.is_some(),
        "Welcome step primary CTA must render"
    );
    let left_hero = app
        .screen()
        .layout("text:开启你的方块世界")?
        .ok_or("missing left hero heading bounds")?;
    let right_cta = press_bounds(&app, "text:继续 · 阅读协议与隐私")?;
    assert!(
        left_hero.bounds.origin.x.0 + left_hero.bounds.size.width.0 < right_cta.origin.x.0,
        "Scheme A Console Hero Split must place left hero copy cleanly to the left of right card CTA"
    );
    assert!(
        app.screen().layout("text:跳过引导")?.is_none(),
        "Welcome step must not expose a skip-onboarding button before legal consent"
    );

    // 3. Step 1 (Mandatory Legal & Privacy Gate): verify summary, tab switching, and no skip button
    app.press("text:继续 · 阅读协议与隐私")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:核心条款速览", 30, 50)?,
        "Legal step summary card must render"
    );
    assert!(
        app.screen().layout("text:同意协议并继续配置")?.is_some(),
        "Legal step primary accept button must render"
    );
    assert!(
        app.screen().layout("text:跳过引导")?.is_none(),
        "Legal consent step must not expose a skip-onboarding bypass in header"
    );

    // Switch between Terms and Privacy Policy tabs inside LegalDocumentViewer
    app.press("text:隐私政策")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:PiLauncher 隐私政策", 30, 50)?,
        "Switching to Privacy Policy tab must render privacy policy heading"
    );

    // Decline modal opens safely without exiting when user presses 返回查看协议
    app.press("text:不同意并退出")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:返回查看协议", 30, 50)?,
        "Decline confirmation dialog must render safe Return button"
    );
    app.press("text:返回查看协议")?;
    tick_ms(&mut app, 200)?;
    assert!(
        app.screen().layout("text:返回查看协议")?.is_none(),
        "Decline confirmation dialog should dismiss back to legal step"
    );

    // Accept legal agreement -> persists legal_accepted_version = 1 and advances to Step 2
    app.press("text:同意协议并继续配置")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:实时视觉预览", 30, 50)?,
        "Step 2 Look & Input preview should render after legal consent"
    );
    let after_legal = LauncherSettings::load()?;
    assert_eq!(after_legal.legal_accepted_version, 1);
    assert!(after_legal.legal_accepted_at_ms.is_some());
    assert!(
        app.screen().layout("text:跳过引导")?.is_some(),
        "Header skip action unlocks only after explicit legal consent"
    );

    // 4. Step 2 -> Step 3 (Network & Storage)
    app.press("text:下一步：网络与目录")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:网络与存储概览", 30, 50)?,
        "Step 3 Network & Storage summary should render"
    );

    // 5. Step 3 -> Step 4 (Microsoft Account — skippable)
    app.press("text:下一步：微软账号")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:微软正版账号", 30, 50)?,
        "Step 4 Microsoft Account step should render"
    );

    // 6. Step 4 -> Step 5 (Java Environment & Optional Consents)
    app.press("text:稍后登录，继续下一步")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:Java 运行环境体检", 30, 50)?,
        "Step 5 Java Environment check should render"
    );

    // 7. Step 5 -> Step 6 (First Instance Quick-Start — default Vanilla preset)
    app.press("text:下一步：首个实例")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:创建首个实例", 30, 50)?,
        "Step 6 First Instance quick-start should render"
    );

    // 8. Complete onboarding -> creates default instance (draft in ephemeral test mode), persists onboarding_completed, returns to HomePage
    app.press("text:完成并后台部署实例")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:部署游戏", 40, 50)?,
        "Completing onboarding must land cleanly on HomePage with dynamic `部署游戏` CTA for newly created draft instance"
    );

    let final_settings = LauncherSettings::load()?;
    assert!(final_settings.onboarding_completed);
    assert_eq!(final_settings.onboarding_version, 1);

    let instances = LauncherInstances::list()?;
    assert_eq!(
        instances.len(),
        1,
        "Completing onboarding with default preset should create the first Vanilla instance"
    );

    // 9. Verify Settings -> 诊断与关于 shows consent record and opens the shared legal dialog
    app.press("text:设置")?;
    app.settle();
    assert!(wait_for_layout(&mut app, "text:诊断与关于", 30, 50)?);
    app.press("text:诊断与关于")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:查看用户协议与隐私政策", 30, 50)?,
        "Diagnostics & About section must expose legal viewer button"
    );
    assert!(
        wait_for_text_contains(&mut app, "已确认 v1", 20, 50),
        "Diagnostics & About section must display the accepted legal version"
    );
    app.press("text:查看用户协议与隐私政策")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:PiLauncher 用户协议（使用条款）", 30, 50)?,
        "Legal document viewer dialog must open from Diagnostics & About"
    );

    Ok(())
}

#[test]
fn onboarding_accept_and_skip_persists_legal_and_shows_create_first_instance_cta() -> TestResult {
    let _session = acquire_session()?;
    let mut app = start_desktop_app()?;

    // Enter onboarding from Settings -> 通用与行为
    app.press("text:设置")?;
    app.settle();
    assert!(wait_for_layout(
        &mut app,
        "text:重新运行新用户引导",
        30,
        50
    )?);
    app.press("text:重新运行新用户引导")?;
    app.settle();

    // Advance from Welcome to Legal Gate
    assert!(wait_for_layout(
        &mut app,
        "text:继续 · 阅读协议与隐私",
        30,
        50
    )?);
    app.press("text:继续 · 阅读协议与隐私")?;
    app.settle();
    assert!(wait_for_layout(
        &mut app,
        "text:同意并跳过配置进入",
        30,
        50
    )?);

    // Choose "同意并跳过配置进入" -> persists legal + onboarding completion with 0 instances
    app.press("text:同意并跳过配置进入")?;
    app.settle();

    // HomePage hero CTA should now guide user with "创建首个实例" instead of dead-end "启动游戏"
    assert!(
        wait_for_layout(&mut app, "text:创建首个实例", 30, 50)?,
        "HomePage primary CTA must show 创建首个实例 when onboarding is completed with 0 instances"
    );

    let settings = LauncherSettings::load()?;
    assert_eq!(settings.legal_accepted_version, 1);
    assert!(settings.onboarding_completed);
    assert_eq!(LauncherInstances::list()?.len(), 0);

    // Clicking "创建首个实例" must jump straight into CreateInstanceFlow (not empty selector dialog)
    app.press("text:创建首个实例")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:自定义实例", 30, 50)?,
        "Clicking 创建首个实例 on HomePage must open CreateInstanceFlow directly"
    );

    Ok(())
}

#[test]
fn onboarding_pure_gamepad_focus_trap_and_quick_next_completes_without_mouse() -> TestResult {
    let _session = acquire_session()?;
    let mut app = start_desktop_app()?;

    // Open onboarding via Settings
    app.press("text:设置")?;
    app.settle();
    assert!(wait_for_layout(
        &mut app,
        "text:重新运行新用户引导",
        30,
        50
    )?);
    app.press("text:重新运行新用户引导")?;
    app.settle();
    tick_ms(&mut app, 120)?;
    assert!(wait_for_layout(&mut app, "text:开启你的方块世界", 30, 50)?);

    // Focus Trap verification on Welcome: Ctrl+1..4 and RB/LB must NEVER escape to main tabs
    app.press_keys(&["ctrl+1"])?;
    app.settle();
    inject_xbox(NavAction::TabNext);
    tick_ms(&mut app, 120)?;
    assert!(
        app.screen().layout("text:开启你的方块世界")?.is_some(),
        "Trapped Welcome step must block Ctrl+1 and gamepad RB from leaking to main tabs"
    );

    // Gamepad A on Welcome -> Step 1 (Legal Gate)
    inject_xbox(NavAction::Confirm);
    tick_ms(&mut app, 180)?;
    assert!(
        wait_for_layout(&mut app, "text:核心条款速览", 30, 50)?,
        "Gamepad Confirm on Welcome must advance to Step 1 Legal Gate"
    );

    // Focus Trap verification on Step 1 (Legal Gate): RB and Ctrl+4 must NOT bypass legal consent
    inject_xbox(NavAction::TabNext);
    tick_ms(&mut app, 120)?;
    app.press_keys(&["ctrl+4"])?;
    app.settle();
    assert!(
        app.screen().layout("text:核心条款速览")?.is_some(),
        "Legal Gate must never be bypassed by RB or Ctrl+4"
    );

    // Gamepad A on Step 1 -> accepts legal and advances to Step 2 (Look & Input)
    inject_xbox(NavAction::Confirm);
    tick_ms(&mut app, 180)?;
    assert!(
        wait_for_layout(&mut app, "text:实时视觉预览", 30, 50)?,
        "Gamepad Confirm on Legal Gate must accept agreement and advance to Step 2"
    );

    // Gamepad RB quick-next on Step 2 -> Step 3 (Network & Storage)
    inject_xbox(NavAction::TabNext);
    tick_ms(&mut app, 180)?;
    assert!(
        wait_for_layout(&mut app, "text:网络与存储概览", 30, 50)?,
        "Gamepad RB quick-next on Step 2 must advance to Step 3"
    );

    // Gamepad RB quick-next on Step 3 -> Step 4 (Account)
    inject_xbox(NavAction::TabNext);
    tick_ms(&mut app, 180)?;
    assert!(
        wait_for_layout(&mut app, "text:微软正版账号", 30, 50)?,
        "Gamepad RB quick-next on Step 3 must advance to Step 4"
    );

    // Gamepad Y (ContextAction) skips optional Step 4 -> Step 5 (Environment)
    inject_xbox(NavAction::ContextAction);
    tick_ms(&mut app, 180)?;
    assert!(
        wait_for_layout(&mut app, "text:Java 运行环境体检", 30, 50)?,
        "Gamepad Y on Step 4 must skip sign-in and advance to Step 5"
    );

    // Gamepad RB quick-next on Step 5 -> Step 6 (First Instance)
    inject_xbox(NavAction::TabNext);
    tick_ms(&mut app, 180)?;
    assert!(
        wait_for_layout(&mut app, "text:创建首个实例", 30, 50)?,
        "Gamepad RB quick-next on Step 5 must advance to Step 6"
    );

    // Gamepad A on Step 6 completes onboarding with default Vanilla preset and returns to HomePage
    inject_xbox(NavAction::Confirm);
    tick_ms(&mut app, 240)?;
    assert!(
        wait_for_layout(&mut app, "text:部署游戏", 40, 50)?,
        "Gamepad Confirm on Step 6 must complete onboarding and land on HomePage with dynamic `部署游戏` CTA"
    );
    assert_eq!(LauncherInstances::list()?.len(), 1);

    Ok(())
}

#[test]
fn onboarding_ui_scale_125_and_android_landscape_stay_within_viewport_bounds() -> TestResult {
    let _session = acquire_session()?;

    // 1. Desktop 1280x800 @ 125% ui_scale
    let _ = LauncherSettings::set_ui_scale(1.25)?;
    let mut desktop = start_desktop_app()?;
    desktop.press("text:设置")?;
    desktop.settle();
    assert!(wait_for_layout(
        &mut desktop,
        "text:重新运行新用户引导",
        30,
        50
    )?);
    desktop.press("text:重新运行新用户引导")?;
    desktop.settle();
    assert!(wait_for_layout(
        &mut desktop,
        "text:继续 · 阅读协议与隐私",
        30,
        50
    )?);
    desktop.press("text:继续 · 阅读协议与隐私")?;
    desktop.settle();
    assert!(wait_for_layout(
        &mut desktop,
        "text:同意协议并继续配置",
        30,
        50
    )?);

    let accept_bounds = press_bounds(&desktop, "text:同意协议并继续配置")?;
    let decline_bounds = press_bounds(&desktop, "text:不同意并退出")?;
    assert!(
        accept_bounds.origin.x.0 >= 0.0
            && accept_bounds.origin.x.0 + accept_bounds.size.width.0 <= 1280.5
            && accept_bounds.origin.y.0 + accept_bounds.size.height.0 <= 800.5,
        "125% ui_scale legal accept button must stay inside 1280x800 viewport: {accept_bounds:?}"
    );
    assert!(
        decline_bounds.origin.x.0 >= 0.0
            && decline_bounds.origin.y.0 + decline_bounds.size.height.0 <= 800.5,
        "125% ui_scale legal decline button must stay inside 1280x800 viewport: {decline_bounds:?}"
    );

    // 2. Android sensorLandscape compact viewport (844x390) @ 100% ui_scale
    let _ = LauncherSettings::set_ui_scale(1.0)?;
    let mut android = start_app(Os::Android, 844.0, 390.0)?;
    android.press("text:设置")?;
    android.settle();
    assert!(wait_for_layout(
        &mut android,
        "text:重新运行新用户引导",
        30,
        50
    )?);
    android.press("text:重新运行新用户引导")?;
    android.settle();
    assert!(wait_for_layout(
        &mut android,
        "text:继续 · 阅读协议与隐私",
        30,
        50
    )?);
    android.press("text:继续 · 阅读协议与隐私")?;
    android.settle();
    assert!(
        wait_for_layout(&mut android, "text:同意协议并继续配置", 30, 50)?,
        "Android landscape legal gate must render cleanly"
    );

    let android_accept = press_bounds(&android, "text:同意协议并继续配置")?;
    assert!(
        android_accept.origin.x.0 >= 0.0
            && android_accept.origin.x.0 + android_accept.size.width.0 <= 844.5
            && android_accept.origin.y.0 + android_accept.size.height.0 <= 390.5,
        "Android landscape legal accept button must fit inside 844x390 viewport: {android_accept:?}"
    );

    Ok(())
}

#[test]
fn android_landscape_all_onboarding_steps_prevent_overflow_and_bottom_bar_occlusion() -> TestResult
{
    let _session = acquire_session()?;

    let bundle = compiled_bundle()?;
    let mut config = nsh_engine::EngineConfig {
        viewport: nsh_core::Size::new(px(844.0), px(390.0)),
        clock: nsh_engine::Clock::manual(std::time::SystemTime::now()),
        ui_sets: vec![
            nsh_base::registry(),
            nsh_oreui::registry(),
            ore_nsh_bridge::registry(),
        ],
        ..nsh_engine::EngineConfig::new(bundle)
    };
    config.environment.os = Os::Android;
    config.environment.safe_area = EdgeInsets {
        top: px(0.0),
        right: px(24.0),
        bottom: px(24.0),
        left: px(44.0),
    };
    let mut app = nsh_testing::Headless::start(config)?;
    app.first_render()?;

    let assert_step_geometry = |app: &nsh_testing::Headless,
                                step_name: &str,
                                left_scroll_label: &str,
                                right_footer_btn: &str|
     -> TestResult {
        let footer_bar = app
            .screen()
            .layout("label:引导底栏操作区")?
            .ok_or_else(|| format!("{step_name}: missing bottom action bar"))?;
        let right_btn = press_bounds(app, right_footer_btn)?;
        let left_scroll = app
            .screen()
            .layout(left_scroll_label)?
            .ok_or_else(|| format!("{step_name}: missing left ScrollArea `{left_scroll_label}`"))?;

        // Left scrollable pane must NEVER bleed below or overlap the bottom action bar.
        let scroll_bottom = left_scroll.bounds.origin.y.0 + left_scroll.bounds.size.height.0;
        let footer_top = footer_bar.bounds.origin.y.0;
        assert!(
            scroll_bottom <= footer_top + 1.0,
            "{step_name}: left ScrollArea bottom ({scroll_bottom:.1}pt) must stay strictly above bottom action bar ({footer_top:.1}pt)"
        );

        // Footer bar & trailing button must respect Android left/right cutout insets & bottom gesture bar.
        assert!(
            footer_bar.bounds.origin.x.0 >= 44.0,
            "{step_name}: bottom action bar must clear 44pt left cutout (got x={:.1}pt)",
            footer_bar.bounds.origin.x.0
        );
        assert!(
            right_btn.origin.x.0 + right_btn.size.width.0 <= 844.0 - 24.0 + 1.0,
            "{step_name}: right footer button must clear 24pt right safe inset (got right={:.1}pt)",
            right_btn.origin.x.0 + right_btn.size.width.0
        );
        let footer_bottom = footer_bar.bounds.origin.y.0 + footer_bar.bounds.size.height.0;
        assert!(
            footer_bottom <= 390.0 - 24.0 + 1.0,
            "{step_name}: bottom action bar must stay above 24pt Android gesture bar (bottom={footer_bottom:.1}pt)"
        );
        Ok(())
    };

    // Enter onboarding from Settings -> 通用与行为
    app.press("text:设置")?;
    app.settle();
    assert!(wait_for_layout(
        &mut app,
        "text:重新运行新用户引导",
        30,
        50
    )?);
    app.press("text:重新运行新用户引导")?;
    app.settle();

    // Step 0: Welcome
    assert!(wait_for_layout(
        &mut app,
        "text:继续 · 阅读协议与隐私",
        30,
        50
    )?);
    let welcome_cta = press_bounds(&app, "text:继续 · 阅读协议与隐私")?;
    assert!(
        welcome_cta.origin.y.0 + welcome_cta.size.height.0 <= 390.0 - 24.0 + 1.0
            && welcome_cta.origin.x.0 + welcome_cta.size.width.0 <= 844.0 - 24.0 + 1.0,
        "Step 0 Welcome CTA must stay inside Android safe area: {welcome_cta:?}"
    );
    app.press("text:继续 · 阅读协议与隐私")?;
    app.settle();

    // Step 1: Legal Consent (3 bottom buttons + scrollable left summary)
    assert!(wait_for_layout(
        &mut app,
        "text:同意协议并继续配置",
        30,
        50
    )?);
    assert_step_geometry(
        &app,
        "Step 1 Legal",
        "label:核心条款速览列表",
        "text:同意协议并继续配置",
    )?;
    let skip_btn = press_bounds(&app, "text:同意并跳过配置进入")?;
    let decline_btn = press_bounds(&app, "text:不同意并退出")?;
    let accept_btn = press_bounds(&app, "text:同意协议并继续配置")?;
    assert!(
        decline_btn.origin.x.0 >= 44.0
            && decline_btn.origin.x.0 + decline_btn.size.width.0 <= skip_btn.origin.x.0 + 1.0
            && skip_btn.origin.x.0 + skip_btn.size.width.0 <= accept_btn.origin.x.0 + 1.0,
        "Step 1 all 3 bottom buttons must fit side-by-side without overlap on Android landscape"
    );
    app.press("text:同意协议并继续配置")?;
    app.settle();

    // Step 2: Look & Input
    assert!(wait_for_layout(
        &mut app,
        "text:下一步：网络与目录",
        30,
        50
    )?);
    assert_step_geometry(
        &app,
        "Step 2 Look & Input",
        "label:实时视觉预览区域",
        "text:下一步：网络与目录",
    )?;
    app.press("text:下一步：网络与目录")?;
    app.settle();

    // Step 3: Network & Storage
    assert!(wait_for_layout(&mut app, "text:下一步：微软账号", 30, 50)?);
    assert_step_geometry(
        &app,
        "Step 3 Network & Storage",
        "label:网络与存储概览列表",
        "text:下一步：微软账号",
    )?;

    // Seed Device Code QR before entering Step 4 so we validate the real compact QR layout!
    let _ = ore_nsh_bridge::seed_login_challenge_for_test(
        "ORE7-K9Q2",
        "https://www.microsoft.com/link",
    )?;
    app.press("text:下一步：微软账号")?;
    app.settle();
    tick_ms(&mut app, 150)?;

    // Step 4: Account (seeded QR + scrollable left & right panes)
    assert!(wait_for_layout(
        &mut app,
        "text:稍后登录，继续下一步",
        30,
        50
    )?);
    assert_step_geometry(
        &app,
        "Step 4 Account",
        "label:微软账号登录说明",
        "text:稍后登录，继续下一步",
    )?;
    let qr_box = app
        .screen()
        .layout("label:微软登录二维码")?
        .ok_or("Step 4 must render compact QR code on Android landscape")?;
    assert!(
        qr_box.bounds.size.width.0 <= 132.0 && qr_box.bounds.size.height.0 <= 132.0,
        "Step 4 QR box must use compact sizing on Android landscape, got {:.1}x{:.1}pt",
        qr_box.bounds.size.width.0,
        qr_box.bounds.size.height.0
    );
    app.press("text:稍后登录，继续下一步")?;
    app.settle();

    // Step 5: Environment
    assert!(wait_for_layout(&mut app, "text:下一步：首个实例", 30, 50)?);
    assert_step_geometry(
        &app,
        "Step 5 Environment",
        "label:Java 运行环境体检列表",
        "text:下一步：首个实例",
    )?;
    app.press("text:下一步：首个实例")?;
    app.settle();

    // Step 6: First Instance
    assert!(wait_for_layout(
        &mut app,
        "text:完成并后台部署实例",
        30,
        50
    )?);
    assert_step_geometry(
        &app,
        "Step 6 First Instance",
        "label:首个实例概览区",
        "text:完成并后台部署实例",
    )?;

    Ok(())
}
