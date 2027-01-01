//! Settings page two-column Bedrock layout, all 9 category tabs, conditional
//! controls, Java runtime picker, network connectivity modal, storage cache cleanup,
//! and redacted diagnostics export verification.

use nsh_core::{EdgeInsets, geometry::point, platform::Os, prelude::*};
use nsh_testing::{Headless, TouchAction, TouchPointer};
use ore_nsh_bridge::LauncherSettings;

use crate::harness::{
    TestResult, acquire_session, compiled_bundle, press_bounds, start_desktop_app, tick_ms,
    wait_for_layout,
};

#[test]
fn ui_scale_scales_typography_and_prevents_titlebar_clipping() -> TestResult {
    let _session = acquire_session()?;

    let (title_h_80, pct_w_80, side_h_80) = measure_scale_layout(0.8, "80%")?;
    let (title_h_100, pct_w_100, side_h_100) = measure_scale_layout(1.0, "100%")?;
    let (title_h_110, pct_w_110, side_h_110) = measure_scale_layout(1.1, "110%")?;
    let (title_h_125, pct_w_125, side_h_125) = measure_scale_layout(1.25, "125%")?;
    let (title_h_175, pct_w_175, side_h_175) = measure_scale_layout(1.75, "175%")?;

    assert!(
        title_h_80 < title_h_100
            && title_h_100 < title_h_110
            && title_h_110 < title_h_125
            && title_h_125 > title_h_100 * 1.15
            && title_h_175 > title_h_125 * 1.25,
        "`界面缩放（UI Scale）` TSX typography height must scale with uiScale: 80%={title_h_80:.1}pt, 100%={title_h_100:.1}pt, 110%={title_h_110:.1}pt, 125%={title_h_125:.1}pt, 175%={title_h_175:.1}pt"
    );
    assert!(
        pct_w_80 < pct_w_100
            && pct_w_110 > pct_w_100 * 1.05
            && pct_w_125 > pct_w_100 * 1.1
            && pct_w_175 > pct_w_125 * 1.2,
        "Shrink-wrapped percentage readout must scale horizontally with uiScale: 80%={pct_w_80:.1}pt, 100%={pct_w_100:.1}pt, 110%={pct_w_110:.1}pt, 125%={pct_w_125:.1}pt, 175%={pct_w_175:.1}pt"
    );
    assert!(
        side_h_80 < side_h_100
            && side_h_110 > side_h_100
            && side_h_125 > side_h_100 * 1.15
            && side_h_175 > side_h_125 * 1.25
            && side_h_175 > side_h_100 * 1.60,
        "Sidebar `启动器` section label height must scale with uiScale: 80%={side_h_80:.1}pt, 100%={side_h_100:.1}pt, 110%={side_h_110:.1}pt, 125%={side_h_125:.1}pt, 175%={side_h_175:.1}pt"
    );

    Ok(())
}

fn measure_scale_layout(scale: f64, expected_pct: &str) -> TestResult<(f32, f32, f32)> {
    LauncherSettings::set_ui_scale(scale)?;
    let mut app = start_desktop_app()?;

    // Verify HomePage stays cleanly inside 1280x800 without center/right overlap.
    let launch = press_bounds(&app, "text:启动游戏")?;
    let locker = press_bounds(&app, "text:更衣室")?;
    assert!(
        launch.origin.x.0 >= 0.0
            && launch.origin.x.0 + launch.size.width.0 <= locker.origin.x.0
            && locker.origin.x.0 + locker.size.width.0 <= 1280.0
            && launch.origin.y.0 + launch.size.height.0 <= 800.0,
        "HomePage buttons must stay inside 1280x800 without overlap at {expected_pct}: launch={launch:?}, locker={locker:?}"
    );

    // Navigate to Settings -> `外观与显示`.
    app.press("text:设置")?;
    app.settle();
    app.press("label:外观与显示")?;
    app.settle();

    let pct_bounds = app
        .screen()
        .layout(&format!("text:{expected_pct}"))?
        .ok_or_else(|| {
            format!("Appearance tab must display `{expected_pct}` readout at ui_scale={scale}")
        })?
        .bounds;

    // Check top titlebar tabs: zero clipping above y=0, equal Y alignment, and zero overflow into Settings body.
    let mut first_tab_y: Option<f32> = None;
    let mut max_tab_bottom: f32 = 0.0;
    let mut settings_tab_right: f32 = 0.0;
    for tab_label in ["首页", "实例", "下载", "设置"] {
        let bounds = press_bounds(&app, &format!("text:{tab_label}"))?;
        assert!(
            bounds.origin.y.0 >= 0.0,
            "Tab `{tab_label}` must not clip above top edge at {expected_pct}, got {bounds:?}"
        );
        if let Some(y0) = first_tab_y {
            assert!(
                (bounds.origin.y.0 - y0).abs() <= 2.0,
                "Tab `{tab_label}` must align on single horizontal row at {expected_pct}: expected y={y0:.1}, got {bounds:?}"
            );
        } else {
            first_tab_y = Some(bounds.origin.y.0);
        }
        max_tab_bottom = max_tab_bottom.max(bounds.origin.y.0 + bounds.size.height.0);
        if tab_label == "设置" {
            settings_tab_right = bounds.origin.x.0 + bounds.size.width.0;
        }
    }

    let side_heading = app
        .screen()
        .layout("text:启动器")?
        .ok_or("missing sidebar section heading `启动器`")?
        .bounds;
    assert!(
        max_tab_bottom <= side_heading.origin.y.0 + 1.0,
        "Top titlebar tabs must not overflow into Settings body at {expected_pct}: tab_bottom={max_tab_bottom:.1}pt vs side_heading_y={:.1}pt",
        side_heading.origin.y.0
    );

    let rb_bounds = app
        .screen()
        .layout("text:RB")?
        .ok_or("missing `RB` bumper badge in top titlebar")?
        .bounds;
    assert!(
        app.screen().layout("label:打开任务管理")?.is_none(),
        "Top titlebar must no longer render a static Task Manager button when idle at {expected_pct}"
    );
    assert!(
        rb_bounds.origin.x.0 >= settings_tab_right - 1.0,
        "`RB` badge must sit to the right of `设置` tab at {expected_pct}: settings_right={settings_tab_right:.1}, rb={rb_bounds:?}"
    );
    assert!(
        rb_bounds.origin.x.0 + rb_bounds.size.width.0 <= 1280.0 - 138.0 + 1.0,
        "`RB` badge must clear Windows 138pt caption button reserve at {expected_pct}: rb={rb_bounds:?}"
    );

    let scale_label = app
        .screen()
        .layout("text:界面缩放（UI Scale）")?
        .ok_or("missing `界面缩放（UI Scale）` label")?
        .bounds;
    Ok((
        scale_label.size.height.0,
        pct_bounds.size.width.0,
        side_heading.size.height.0,
    ))
}

#[test]
fn settings_page_all_nine_tabs_and_conditional_controls_render_cleanly() -> TestResult {
    let _session = acquire_session()?;
    let mut app = start_desktop_app()?;

    app.press("text:设置")?;
    app.settle();

    assert_sidebar_and_general_tabs(&mut app)?;
    assert_java_runtime_tab(&mut app)?;
    assert_game_defaults_tab(&mut app)?;
    assert_download_and_network_tab(&mut app)?;
    assert_storage_accounts_and_diagnostics_tabs(&mut app)?;
    Ok(())
}

fn assert_sidebar_and_general_tabs(app: &mut Headless) -> TestResult {
    let mut max_nav_right: f32 = 0.0;
    for nav_item in [
        "通用与行为",
        "外观与显示",
        "控制与输入",
        "Java 运行时",
        "默认游戏配置",
        "下载与网络",
        "存储与数据",
        "账号与安全",
        "诊断与关于",
    ] {
        let item = app
            .screen()
            .layout(&format!("label:{nav_item}"))?
            .ok_or_else(|| format!("Settings left SideMenu must render `{nav_item}`"))?;
        assert!(
            item.bounds.origin.x.0 < 340.0 && item.bounds.size.width.0 <= 320.0,
            "Settings `{nav_item}` must sit inside the compact left SideMenu column (<= 320pt), got {:?}",
            item.bounds
        );
        max_nav_right = max_nav_right.max(item.bounds.origin.x.0 + item.bounds.size.width.0);
    }

    // Verify harmonic two-column split (`1 : φ²` ≈ 27.6% : 72.4%, compact sidebar + generous right pane).
    let side_menu = app
        .screen()
        .layout("label:全局设置分类导航")?
        .ok_or("missing Settings left SideMenu `全局设置分类导航`")?;
    let content_pane = app
        .screen()
        .layout("label:全局设置内容区")?
        .ok_or("missing Settings right content pane `全局设置内容区`")?;
    let ratio = content_pane.bounds.size.width.0 / side_menu.bounds.size.width.0.max(1.0);
    assert!(
        side_menu.bounds.size.width.0 <= 320.0 && (2.4..=3.4).contains(&ratio),
        "Settings two-column split must keep left compact (<= 320pt) and right spacious (~1:φ²), got left={:.1}pt, right={:.1}pt, ratio={ratio:.3}",
        side_menu.bounds.size.width.0,
        content_pane.bounds.size.width.0
    );

    let general_heading = app
        .screen()
        .layout("text:语言与启动")?
        .ok_or("Default Settings tab (`通用与行为`) must render `语言与启动`")?;
    assert!(
        general_heading.bounds.origin.x.0 > max_nav_right,
        "Settings right sheet content must render cleanly to the right of left SideMenu: heading_x={:.1}pt vs nav_right={max_nav_right:.1}pt",
        general_heading.bounds.origin.x.0
    );
    // Proximity hierarchy check (Cuvii): section header must sit closer to its own first item below
    // than to the preceding section's last control above.
    let lang_label = app
        .screen()
        .layout("text:界面语言")?
        .ok_or("missing `界面语言` row label")?
        .bounds;
    let ver_heading = app
        .screen()
        .layout("text:版本列表偏好")?
        .ok_or("missing `版本列表偏好` group heading")?
        .bounds;
    let snap_label = app
        .screen()
        .layout("text:默认显示快照版（Snapshot）")?
        .ok_or("missing `默认显示快照版（Snapshot）` row label")?
        .bounds;
    let hide_btn = press_bounds(app, "text:隐藏至退出后恢复")?;
    let gap_above_group = ver_heading.origin.y.0 - (hide_btn.origin.y.0 + hide_btn.size.height.0);
    let gap_below_group =
        snap_label.origin.y.0 - (ver_heading.origin.y.0 + ver_heading.size.height.0);
    assert!(
        gap_above_group > gap_below_group * 1.5,
        "Group heading `版本列表偏好` must follow top-loose/bottom-tight proximity: above={gap_above_group:.1}pt vs below={gap_below_group:.1}pt"
    );
    assert!(
        lang_label.size.height.0 > general_heading.bounds.size.height.0,
        "Primary setting item title (`界面语言`) must step visibly taller than muted group label (`语言与启动`): body_h={:.1}pt vs group_h={:.1}pt",
        lang_label.size.height.0,
        general_heading.bounds.size.height.0
    );
    assert!(
        app.screen().layout("text:界面语言")?.is_some()
            && app.screen().layout("text:启动游戏后启动器行为")?.is_some()
            && app.screen().layout("text:无障碍")?.is_some()
            && app.screen().layout("text:高对比度模式")?.is_some()
            && app
                .screen()
                .layout("text:减弱动态效果（Reduced Motion）")?
                .is_some(),
        "`通用与行为` must merge language, launcher behavior, and accessibility settings"
    );

    // Toggle high contrast inside `通用与行为`, verifying ThemeProvider rebuild keeps the user on `通用与行为`.
    app.press("label:高对比度模式")?;
    app.settle();
    assert!(
        app.screen().layout("text:界面语言")?.is_some(),
        "Toggling `高对比度模式` must keep the user on `通用与行为`"
    );
    app.press("label:高对比度模式")?;
    app.settle();

    app.press("label:外观与显示")?;
    app.settle();
    assert!(
        app.screen().layout("text:界面缩放（UI Scale）")?.is_some()
            && app.screen().layout("text:界面字体")?.is_some()
            && app.screen().layout("text:系统默认")?.is_some()
            && app.screen().layout("text:像素风格")?.is_some()
            && app.screen().layout("text:OPPO Sans")?.is_some()
            && app.screen().layout("text:首页 3D 玩家皮肤展示")?.is_some()
            && app.screen().layout("text:壁纸与音效")?.is_some()
            && app.screen().layout("text:背景模式")?.is_some()
            && app.screen().layout("text:视差壁纸")?.is_some()
            && app.screen().layout("text:MC 全景")?.is_some()
            && app.screen().layout("text:自定义图片")?.is_some()
            && app.screen().layout("text:当前壁纸主题")?.is_some()
            && app.screen().layout("text:背景视差效果")?.is_some()
            && app.screen().layout("text:视差移动强度")?.is_some()
            && app.screen().layout("text:背景音乐来源")?.is_some()
            && app.screen().layout("text:无障碍")?.is_none(),
        "`外观与显示` must default to 5-layer parallax wallpaper (`视差壁纸`), expose parallax controls under `壁纸与音效`, and omit accessibility (moved to General)"
    );
    for removed in ["等宽字体", "已安装系统字体", "导入字体", "字体效果实时预览"]
    {
        assert!(
            app.screen().layout(&format!("text:{removed}"))?.is_none(),
            "`外观与显示` must not render removed font control `{removed}`"
        );
    }

    // Switch UI font across Pixel -> OPPO Sans -> System cleanly without remounting or leaving the tab.
    app.press("text:像素风格")?;
    app.settle();
    app.press("text:OPPO Sans")?;
    app.settle();
    app.press("text:系统默认")?;
    app.settle();

    // Toggle theme (`浅色` -> `深色 OreUI`), verifying ThemeProvider rebuild keeps
    // Settings pinned on `外观与显示` without jumping back to `通用与行为`.
    app.press("text:浅色")?;
    app.settle();
    assert!(
        app.screen().layout("text:界面缩放（UI Scale）")?.is_some()
            && app.screen().layout("text:OPPO Sans")?.is_some(),
        "Switching to `浅色` theme must keep the user on `外观与显示`"
    );
    app.press("text:深色 OreUI")?;
    app.settle();

    // Toggle Home 3D skin showcase off and verify HomePage hides `更衣室` while keeping `启动游戏`.
    app.press("label:首页 3D 玩家皮肤展示")?;
    app.settle();
    app.press("text:首页")?;
    app.settle();
    assert!(
        app.screen().layout("text:启动游戏")?.is_some()
            && app.screen().layout("text:更衣室")?.is_none(),
        "Disabling `首页 3D 玩家皮肤展示` must unmount the 3D skin showcase on HomePage"
    );
    app.press("text:设置")?;
    app.settle();
    app.press("label:外观与显示")?;
    app.settle();
    app.press("label:首页 3D 玩家皮肤展示")?;
    app.settle();

    app.press("label:控制与输入")?;
    app.settle();
    assert!(
        app.screen().layout("text:手柄键帽图标风格")?.is_some()
            && app.screen().layout("text:确认 / 返回键位布局")?.is_some()
            && app
                .screen()
                .layout("text:左摇杆死区（Deadzone）")?
                .is_some(),
        "`控制与输入` must render glyph style, button layout, and deadzone controls"
    );
    Ok(())
}

fn assert_java_runtime_tab(app: &mut Headless) -> TestResult {
    app.press("label:Java 运行时")?;
    app.settle();
    assert!(
        app.screen().layout("text:按主版本绑定默认 Java")?.is_some()
            && app.screen().layout("text:Java 下载")?.is_some()
            && app.screen().layout("text:Java 版本")?.is_some()
            && app.screen().layout("text:发行源")?.is_some()
            && app.screen().layout("text:确认下载")?.is_some()
            && app
                .screen()
                .layout("text:缺失时自动下载托管 Java 运行时")?
                .is_none(),
        "`Java 运行时` must render binding section and `Java 下载` Select controls + `确认下载`"
    );
    for java_slot in ["Java 8", "Java 17", "Java 21", "Java 25"] {
        assert!(
            app.screen().layout(&format!("text:{java_slot}"))?.is_some(),
            "`Java 运行时` must render `{java_slot}` binding slot"
        );
    }
    assert!(
        app.screen().layout("text:自动匹配")?.is_some()
            && app.screen().layout("text:重新扫描本机 Java")?.is_none(),
        "`Java 运行时` bottom CTA must be `自动匹配` instead of `重新扫描本机 Java`"
    );

    let pick_bounds = press_bounds(app, "text:选择 Java >> nth=0")?;
    let test_bounds = press_bounds(app, "text:测试 >> nth=0")?;
    assert!(
        pick_bounds.size.height.0 >= 48.0 && test_bounds.size.height.0 >= 48.0,
        "`选择 Java` and `测试` must use full `md` button height (>= 48pt), got pick={pick_bounds:?}, test={test_bounds:?}"
    );
    assert!(
        (pick_bounds.origin.y.0 - test_bounds.origin.y.0).abs() <= 2.0,
        "`选择 Java` and `测试` must align on the same bottom row: pick={pick_bounds:?}, test={test_bounds:?}"
    );

    assert_java_picker_dialog(app)
}

fn assert_java_picker_dialog(app: &mut Headless) -> TestResult {
    app.press("text:选择 Java >> nth=0")?;
    app.settle();
    assert!(
        app.screen().layout("text:选择 Java 8 运行时")?.is_some()
            && app.screen().layout("text:系统 Java")?.is_some()
            && app.screen().layout("text:启动器下载的 Java")?.is_some(),
        "`选择 Java` dialog must show title and both source tabs (`系统 Java` / `启动器下载的 Java`)"
    );
    let close_y_sys = app
        .screen()
        .layout("text:关闭")?
        .ok_or("missing `关闭` button on `系统 Java` tab")?
        .bounds
        .origin
        .y
        .0;

    app.press("text:启动器下载的 Java")?;
    app.settle();
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("下载并绑定 Java 8")),
        "Switching to `启动器下载的 Java` tab must offer managed download & bind CTA"
    );
    let close_y_managed = app
        .screen()
        .layout("text:关闭")?
        .ok_or("missing `关闭` button on `启动器下载的 Java` tab")?
        .bounds
        .origin
        .y
        .0;
    assert!(
        (close_y_sys - close_y_managed).abs() <= 1.0,
        "`选择 Java` modal height must stay fixed across source tabs: sys={close_y_sys:.1}pt vs managed={close_y_managed:.1}pt"
    );
    app.press("text:关闭")?;
    tick_ms(app, 300)
}

fn assert_game_defaults_tab(app: &mut Headless) -> TestResult {
    app.press("label:默认游戏配置")?;
    app.settle();
    assert!(
        app.screen()
            .layout("text:默认内存范围（-Xms ~ -Xmx）")?
            .is_some()
            && app.screen().layout("label:默认内存范围滑块")?.is_some()
            && app.screen().layout("text:垃圾回收器（GC）预设")?.is_some()
            && app
                .screen()
                .layout("text:启动前命令（Pre-launch）")?
                .is_some()
            && app.screen().layout("text:恢复默认游戏配置")?.is_some(),
        "`默认游戏配置` must render unified dual-thumb memory range slider, GC, launch hooks, and reset controls"
    );
    app.press("text:自定义")?;
    app.settle();
    assert!(
        app.screen().layout("text:窗口宽度（px）")?.is_some()
            && app.screen().layout("text:窗口高度（px）")?.is_some(),
        "Selecting custom resolution must reveal width and height inputs"
    );
    app.press("text:G1GC 通用优化")?;
    app.settle();
    app.press("text:恢复默认游戏配置")?;
    app.settle();
    assert!(
        app.screen().layout("text:已恢复默认游戏配置")?.is_some(),
        "Pressing `恢复默认游戏配置` must persist reset and show confirmation toast"
    );
    tick_ms(app, 3200)
}

fn assert_download_and_network_tab(app: &mut Headless) -> TestResult {
    app.press("label:下载与网络")?;
    app.settle();
    assert!(
        app.screen().layout("text:元数据与资源下载源")?.is_some()
            && app.screen().layout("text:最大并发磁盘写入数")?.is_some(),
        "`下载与网络` must render mirror & max concurrent disk writes controls"
    );
    app.press("text:自定义")?;
    app.settle();
    assert!(
        app.screen().layout("text:自定义镜像根地址")?.is_some(),
        "Selecting custom mirror must reveal custom mirror URL field"
    );
    app.press("text:HTTP")?;
    app.settle();
    assert!(
        app.screen().layout("text:代理主机")?.is_some()
            && app.screen().layout("text:端口")?.is_some(),
        "Selecting HTTP proxy must reveal host and port fields"
    );

    assert_connectivity_probe_dialog(app)
}

fn assert_connectivity_probe_dialog(app: &mut Headless) -> TestResult {
    app.press("text:测试下载源连通性（DNS · 源 · CDN）")?;
    app.settle();
    assert!(
        app.screen().layout("text:下载连通性诊断")?.is_some()
            && app.screen().layout("text:DNS 解析")?.is_some()
            && app.screen().layout("text:下载源")?.is_some()
            && app.screen().layout("text:CDN 节点")?.is_some(),
        "Pressing connectivity test must open interactive `下载连通性诊断` modal with DNS / Source / CDN filter tabs"
    );
    let close_y_all = app
        .screen()
        .layout("text:关闭")?
        .ok_or("missing `关闭` button on `全部` tab")?
        .bounds
        .origin
        .y
        .0;

    for (tab, action) in [("DNS 解析", "仅重测 DNS"), ("CDN 节点", "仅重测 CDN")] {
        app.press(&format!("text:{tab}"))?;
        app.settle();
        assert!(
            app.screen().layout(&format!("text:{action}"))?.is_some(),
            "Switching to `{tab}` tab must reveal targeted `{action}` action"
        );
        let close_y = app
            .screen()
            .layout("text:关闭")?
            .ok_or_else(|| format!("missing `关闭` button on `{tab}` tab"))?
            .bounds
            .origin
            .y
            .0;
        assert!(
            (close_y_all - close_y).abs() <= 1.0,
            "Connectivity modal height must stay fixed across tab switches: all={close_y_all:.1}pt vs {tab}={close_y:.1}pt"
        );
    }

    app.press("text:关闭")?;
    tick_ms(app, 300)
}

fn assert_storage_accounts_and_diagnostics_tabs(app: &mut Headless) -> TestResult {
    assert_storage_tab(app)?;

    app.press("label:账号与安全")?;
    app.settle();
    assert!(
        app.screen().layout("text:登录微软正版账号")?.is_some()
            && app.screen().layout("text:首选微软登录通道")?.is_none()
            && app.screen().layout("text:打开账号与好友抽屉")?.is_none()
            && app
                .screen()
                .layout("text:自定义 Azure App Client ID（可选覆写）")?
                .is_none()
            && !app
                .screen()
                .texts()
                .iter()
                .any(|t| t.contains("正版认证通道已就绪")),
        "`账号与安全` must render the single unified Microsoft login entry without removed notice box, login channel selector, drawer redirect, or custom Client ID input"
    );

    app.press("label:诊断与关于")?;
    app.settle();

    // 1. Persisted log level & retention period controls
    app.press("text:详细（Debug）")?;
    app.settle();
    app.press("text:30 天")?;
    app.settle();
    let after_diag = ore_nsh_bridge::LauncherSettings::load()?;
    assert_eq!(after_diag.log_level, "debug");
    assert_eq!(after_diag.log_retention_days, 30);

    // 2. Live launcher log viewer modal (newest-first, permanently mounted ScrollArea)
    app.press("text:查看实时启动器日志")?;
    app.settle();
    tick_ms(app, 80)?;
    assert!(
        app.screen()
            .layout("text:实时启动器日志（已强制脱敏）")?
            .is_some()
            && app.screen().layout("label:启动器实时日志列表")?.is_some()
            && app.screen().layout("label:启动器日志滚动区")?.is_some()
            && app
                .screen()
                .texts()
                .iter()
                .any(|t| t.contains("最新日志置顶")),
        "Pressing `查看实时启动器日志` must open the live redacted launcher log viewer modal with newest-first display"
    );
    app.press("text:关闭")?;
    tick_ms(app, 260)?;

    // 3. Sanitized diagnostic report preview + atomic export verification
    app.press("text:生成脱敏诊断报告")?;
    app.settle();
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("PiLauncher Diagnostic Report"))
            && app
                .screen()
                .texts()
                .iter()
                .any(|t| t.contains("log_level=debug retention_days=30")),
        "Diagnostic report must generate cleanly with live settings inside `诊断与关于`"
    );
    let export_dir = std::env::temp_dir().join(format!("ore-diag-export-{}", uuid::Uuid::new_v4()));
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let exported = rt.block_on(ore_nsh_bridge::LauncherDiagnostics::export_report(Some(
        export_dir.display().to_string(),
    )))?;
    assert!(
        std::path::Path::new(&exported.file_path).is_file() && exported.size_bytes > 80,
        "Exported diagnostic report must be written atomically to disk"
    );
    let _ = std::fs::remove_dir_all(&export_dir);

    // 4. Live embedded THIRD_PARTY_NOTICES.md rendered via native nsh/base TextView Markdown
    app.press("text:查看第三方开源许可声明（THIRD_PARTY_NOTICES）")?;
    app.settle();
    tick_ms(app, 80)?;
    let notices_md = ore_nsh_bridge::LauncherDiagnostics::third_party_notices()?;
    assert!(
        !notices_md.contains("F:\\Dev") && !notices_md.contains("F:/Dev"),
        "Embedded THIRD_PARTY_NOTICES.md must never expose local workspace paths"
    );
    let notice_texts = app.screen().texts();
    assert!(
        notice_texts
            .iter()
            .any(|t| t.contains("Modrinth Open-Source Packages"))
            && notice_texts.iter().any(|t| t.contains("qrcode"))
            && notice_texts
                .iter()
                .any(|t| t.contains("https://github.com/MrShellad/OreUI-NSH"))
            && !notice_texts
                .iter()
                .any(|t| t.contains("## 1. Native Shell")),
        "Third-party notices dialog must render THIRD_PARTY_NOTICES.md as structured Markdown with public repo URL; texts={notice_texts:?}"
    );
    app.press("text:关闭")?;
    tick_ms(app, 260)?;

    // 5. Persisted Alpha developer mode + confirmation-gated full settings reset
    app.press("label:启用开发者模式")?;
    app.settle();
    assert!(
        ore_nsh_bridge::LauncherSettings::load()?.developer_mode,
        "Enabling developer mode must persist to settings.json"
    );
    assert!(
        app.screen()
            .layout("text:恢复默认设置并重载配置")?
            .is_some(),
        "Enabling developer mode must reveal Alpha reset tool"
    );
    app.press("text:恢复默认设置并重载配置")?;
    app.settle();
    tick_ms(app, 80)?;
    assert!(
        app.screen()
            .layout("text:恢复默认设置并重载配置？")?
            .is_some(),
        "Clicking Alpha reset button must require explicit modal confirmation"
    );
    app.press("text:确认恢复默认设置")?;
    app.settle();
    tick_ms(app, 260)?;
    let reset_settings = ore_nsh_bridge::LauncherSettings::load()?;
    assert_eq!(reset_settings.log_level, "info");
    assert_eq!(reset_settings.log_retention_days, 7);
    assert!(!reset_settings.developer_mode);
    Ok(())
}

fn assert_storage_tab(app: &mut Headless) -> TestResult {
    app.press("label:存储与数据")?;
    app.settle();
    assert!(
        app.screen().layout("text:启动器数据目录")?.is_some()
            && app
                .screen()
                .layout("text:settings.json（内存缓存）")?
                .is_some()
            && app.screen().layout("text:运行日志（logs/）")?.is_some()
            && app.screen().layout("text:数据根目录 >> nth=1")?.is_some()
            && app.screen().layout("text:实例目录")?.is_some()
            && app.screen().layout("text:资源池目录")?.is_some()
            && app.screen().layout("text:日志目录")?.is_some(),
        "`存储与数据` must render settings.json, logs stat, and 2x2 quick-open directory buttons"
    );

    app.press("text:刷新空间占用统计")?;
    let _ = wait_for_layout(app, "text:空间占用统计", 20, 10)?;
    let toast_title = app
        .screen()
        .layout("text:空间占用统计")?
        .ok_or("Pressing `刷新空间占用统计` must display floating toast")?;
    assert!(
        toast_title.bounds.origin.y.0 > 500.0 && toast_title.bounds.origin.x.0 > 700.0,
        "Floating toast must dock compactly at bottom-right, got {:?}",
        toast_title.bounds
    );
    assert!(
        app.screen().layout("text:0 个实例 · 0 B")?.is_some(),
        "`存储与数据` must display formatted real storage breakdown after refresh"
    );
    tick_ms(app, 3200)?;
    assert!(
        app.screen().layout("text:空间占用统计")?.is_none(),
        "Floating toast must auto-hide after 3 seconds"
    );

    app.press("text:清理下载临时文件与元数据缓存")?;
    app.settle();
    assert!(
        app.screen().layout("text:确认清理缓存")?.is_some(),
        "Pressing cache cleanup must open confirmation dialog"
    );
    app.press("text:确认清理缓存")?;
    tick_ms(app, 300)?;
    let cleared = wait_for_layout(app, "text:缓存已清理", 20, 10)?;
    assert!(
        cleared,
        "Confirming cache cleanup must invoke LauncherStorage.clearCache() and show result toast"
    );
    tick_ms(app, 3600)
}

#[test]
fn background_music_enforces_official_consent_gate_and_custom_folder_controls() -> TestResult {
    let _session = acquire_session()?;

    // 1. Without a Microsoft account, clicking `正版主菜单音乐` must NOT open consent or enable playback.
    let mut app = start_desktop_app()?;
    app.press("text:设置")?;
    app.settle();
    app.press("label:外观与显示")?;
    app.settle();
    assert!(
        app.screen().layout("text:背景音乐来源")?.is_some()
            && app.screen().layout("text:正版主菜单音乐")?.is_some()
            && app.screen().layout("text:自定义文件夹")?.is_some(),
        "`外观与显示` must render Background Music source selector (`关闭 / 正版主菜单音乐 / 自定义文件夹`)"
    );

    app.press("text:正版主菜单音乐")?;
    app.settle();
    assert!(
        app.screen()
            .layout("text:授权读取本机游戏主菜单音乐")?
            .is_none()
            && app.screen().layout("text:需要微软正版授权")?.is_some(),
        "Clicking `正版主菜单音乐` without a Microsoft account must block with warning toast and never open consent dialog"
    );

    // 2. Seed a Microsoft official account + two local Mojang main menu `.ogg` assets, then open consent dialog.
    ore_nsh_bridge::seed_account_for_test("OfficialSteve")?;
    let seeded_tracks = ore_nsh_bridge::seed_local_game_menu_music_for_test()?;
    assert_eq!(seeded_tracks, 2);

    app.press("text:正版主菜单音乐")?;
    app.settle();
    assert!(
        app.screen()
            .layout("text:授权读取本机游戏主菜单音乐")?
            .is_some()
            && app.screen().layout("text:同意并启用主菜单音乐")?.is_some(),
        "With Microsoft account signed in and no prior consent, selecting `正版主菜单音乐` must show explicit consent dialog"
    );

    // 3. Accepting consent starts read-only local playback and reveals transport + revoke controls.
    app.press("text:同意并启用主菜单音乐")?;
    tick_ms(&mut app, 300)?;
    assert!(
        app.screen().layout("text:当前播放")?.is_some()
            && app.screen().layout("text:上一首")?.is_some()
            && app.screen().layout("text:暂停")?.is_some()
            && app.screen().layout("text:下一首")?.is_some()
            && app.screen().layout("text:启动游戏时自动静音")?.is_some()
            && app
                .screen()
                .layout("text:撤回游戏音乐授权并关闭")?
                .is_some(),
        "Accepting consent with local menu music must start playback and show full controls + revoke button"
    );

    // 4. Pause -> Resume -> Next track works cleanly.
    app.press("text:暂停")?;
    app.settle();
    assert!(
        app.screen().layout("text:继续播放")?.is_some(),
        "Pressing `暂停` must switch transport label to `继续播放`"
    );
    app.press("text:继续播放")?;
    app.settle();
    assert!(
        app.screen().layout("text:暂停")?.is_some(),
        "Pressing `继续播放` must resume playback"
    );
    app.press("text:下一首")?;
    app.settle();

    // 4b. Smoothly drag the 1%-step `背景音乐音量` slider across the rail without losing drag.
    let vol_rail = app
        .screen()
        .layout("label:背景音乐音量")?
        .ok_or("missing `背景音乐音量` slider rail")?
        .bounds;
    let vol_w = vol_rail.size.width.0;
    let vol_mid_y = vol_rail.size.height.0 * 0.5;
    app.touch(&[TouchPointer::new(
        3,
        vec![
            TouchAction::Down {
                target: "label:背景音乐音量".to_owned(),
                position: Some(point(px(vol_w * 0.2), px(vol_mid_y))),
            },
            TouchAction::Move {
                position: point(px(vol_w * 0.5), px(vol_mid_y)),
            },
            TouchAction::Move {
                position: point(px(vol_w - 2.0), px(vol_mid_y)),
            },
            TouchAction::Up,
        ],
    )])?;
    app.settle();
    assert!(
        app.screen().layout("text:100% >> nth=1")?.is_some()
            && ore_nsh_bridge::LauncherAudio::state()?.volume >= 0.99,
        "Dragging `背景音乐音量` continuously to the right edge must not cut off and must persist 100%"
    );

    // 5. Revoking consent immediately stops playback and hides linked panel.
    app.press("text:撤回游戏音乐授权并关闭")?;
    app.settle();
    assert!(
        app.screen().layout("text:当前播放")?.is_none()
            && app
                .screen()
                .layout("text:撤回游戏音乐授权并关闭")?
                .is_none(),
        "Revoking game music consent must stop playback and collapse linked controls"
    );

    // 6. Custom folder source works independently without consent dialog.
    app.press("text:自定义文件夹")?;
    app.settle();
    assert!(
        app.screen().layout("text:自定义音乐文件夹")?.is_some()
            && app.screen().layout("text:选择目录")?.is_some(),
        "Selecting `自定义文件夹` must reveal folder picker row without requiring game consent"
    );
    Ok(())
}

#[test]
fn slider_drags_smoothly_and_grabs_both_edges_without_dead_zone() -> TestResult {
    let _session = acquire_session()?;
    LauncherSettings::set_ui_scale(0.8)?;
    let mut app = start_desktop_app()?;

    app.press("text:设置")?;
    app.settle();
    app.press("label:外观与显示")?;
    app.settle();

    assert!(
        app.screen().layout("text:80%")?.is_some(),
        "Slider must start at min (`80%`) for left-edge dead-zone verification"
    );

    let rail = app
        .screen()
        .layout("label:界面缩放比例")?
        .ok_or("missing `界面缩放比例` slider rail")?
        .bounds;
    let rail_w = rail.size.width.0;
    let mid_y = rail.size.height.0 * 0.5;

    // 1. Grab the far-left edge (`x = 2pt`, formerly inside the unclickable dead zone!)
    //    and drag smoothly across the full rail to the far-right edge (`175%`).
    app.touch(&[TouchPointer::new(
        1,
        vec![
            TouchAction::Down {
                target: "label:界面缩放比例".to_owned(),
                position: Some(point(px(2.0), px(mid_y))),
            },
            TouchAction::Move {
                position: point(px(rail_w * 0.4), px(mid_y)),
            },
            TouchAction::Move {
                position: point(px(rail_w * 0.75), px(mid_y)),
            },
            TouchAction::Move {
                position: point(px(rail_w - 2.0), px(mid_y)),
            },
            TouchAction::Up,
        ],
    )])?;
    app.settle();
    assert!(
        app.screen().layout("text:175%")?.is_some(),
        "Dragging from the far-left edge (x=2pt) at 80% must grab the thumb cleanly and commit 175% on release"
    );

    // 2. Re-measure rail at 175% scale, grab the far-right edge (`x = rail_w - 2pt`,
    //    formerly inside the right dead zone!) and drag smoothly all the way back to 80%.
    let rail_max = app
        .screen()
        .layout("label:界面缩放比例")?
        .ok_or("missing `界面缩放比例` slider rail at 175%")?
        .bounds;
    let max_w = rail_max.size.width.0;
    let max_mid_y = rail_max.size.height.0 * 0.5;

    app.touch(&[TouchPointer::new(
        2,
        vec![
            TouchAction::Down {
                target: "label:界面缩放比例".to_owned(),
                position: Some(point(px(max_w - 2.0), px(max_mid_y))),
            },
            TouchAction::Move {
                position: point(px(max_w * 0.5), px(max_mid_y)),
            },
            TouchAction::Move {
                position: point(px(2.0), px(max_mid_y)),
            },
            TouchAction::Up,
        ],
    )])?;
    app.settle();
    assert!(
        app.screen().layout("text:80%")?.is_some(),
        "Dragging from the far-right edge (x=w-2pt) at 175% must grab the thumb cleanly and commit 80% on release"
    );
    Ok(())
}

#[test]
fn general_settings_persist_and_drive_start_page_and_version_filters() -> TestResult {
    let _session = acquire_session()?;
    let mut app = start_desktop_app()?;

    // Verify default landing page is Home (`首页`) and NOT Instances (`新建实例`).
    assert!(
        app.screen().layout("text:新建实例")?.is_none()
            && app.screen().layout("text:启动游戏")?.is_some(),
        "Fresh launcher with default_start_page=home must land on HomePage; texts={:?}",
        app.screen().texts()
    );

    // Open Settings -> 通用与行为 (default settings section) and toggle all 7 controls via UI.
    app.press("text:设置")?;
    app.settle();

    app.press("text:实例列表")?;
    app.settle();
    app.press("text:隐藏至退出后恢复")?;
    app.settle();
    app.press("label:默认显示快照版")?;
    app.settle();
    app.press("label:默认显示远古版本")?;
    app.settle();
    app.press("label:启动游戏时自动打开日志控制台")?;
    app.settle();
    app.press("label:游戏崩溃时自动弹出崩溃诊断")?;
    app.settle();
    app.press("text:English")?;
    app.settle();
    assert!(
        app.screen().layout("text:Interface Language")?.is_some()
            && app.screen().layout("text:Default Start Page")?.is_some(),
        "Switching locale to English must immediately re-render Settings in English; texts={:?}",
        app.screen().texts()
    );

    let saved = LauncherSettings::load()?;
    assert_eq!(saved.locale, "en");
    assert_eq!(saved.default_start_page, "instances");
    assert_eq!(saved.after_launch_action, "hide_until_exit");
    assert!(saved.show_snapshots);
    assert!(saved.show_old_versions);
    assert!(saved.open_log_on_launch);
    assert!(!saved.open_crash_report_on_crash);

    // Cold restart a fresh app instance: it must open directly on Instances in English!
    let mut relaunched = start_desktop_app()?;
    assert!(
        relaunched.screen().layout("text:New Instance")?.is_some(),
        "Setting default_start_page=instances + locale=en must start directly on English InstancesManagePage; texts={:?}",
        relaunched.screen().texts()
    );

    // Open Create Instance -> Custom Instance -> Step 1 version picker:
    // Both Snapshot (`26.4-snapshot-1`) and Old Beta/Alpha (`Beta` / `Alpha`) must be visible!
    relaunched.press("text:New Instance")?;
    relaunched.settle();
    relaunched.press("text:Custom Instance")?;
    relaunched.settle();

    let texts_with_all = relaunched.screen().texts();
    assert!(
        texts_with_all
            .iter()
            .any(|t| t.contains("Snapshots / Pre-releases")),
        "Enabling show_snapshots must show the `Snapshots / Pre-releases` accordion in Step 1; texts={texts_with_all:?}"
    );
    assert!(
        texts_with_all
            .iter()
            .any(|t| t.contains("Ancient Versions")),
        "Enabling show_old_versions must show the `Ancient Versions` group in the version sidebar under en; texts={texts_with_all:?}"
    );

    // Turning both filters off hides snapshots and old versions immediately on fresh picker.
    let _ = LauncherSettings::update_general(ore_nsh_bridge::UpdateGeneralSettingsInputDto {
        show_snapshots: Some(false),
        show_old_versions: Some(false),
        ..ore_nsh_bridge::UpdateGeneralSettingsInputDto::default()
    })?;
    let mut filtered_app = start_desktop_app()?;
    filtered_app.press("text:New Instance")?;
    filtered_app.settle();
    filtered_app.press("text:Custom Instance")?;
    filtered_app.settle();
    let texts_release_only = filtered_app.screen().texts();
    assert!(
        !texts_release_only
            .iter()
            .any(|t| t.contains("Snapshots / Pre-releases")),
        "Disabling show_snapshots must hide snapshots in Step 1; texts={texts_release_only:?}"
    );
    assert!(
        !texts_release_only
            .iter()
            .any(|t| t.contains("Ancient Versions")),
        "Disabling show_old_versions must hide the `Ancient Versions` group in Step 1; texts={texts_release_only:?}"
    );
    Ok(())
}

#[test]
fn crash_diagnostics_dialog_opens_on_abnormal_exit_and_respects_toggle() -> TestResult {
    let _session = acquire_session()?;

    let created =
        ore_nsh_bridge::LauncherInstances::create_java(ore_nsh_bridge::CreateInstanceInputDto {
            name: "Crash Test Survival".to_owned(),
            folder_name: None,
            game_version: "1.21.4".to_owned(),
            loader_kind: Some("vanilla".to_owned()),
            loader_version: None,
        })?;
    let uuid = uuid::Uuid::parse_str(&created.id)?;
    ore_nsh_bridge::set_instance_status_for_test(uuid, ore_domain::InstanceStatus::Running)?;

    let mut app = start_desktop_app()?;

    // Simulate abnormal crash exit (`Running` -> `Ready` with non-zero exit code + summary).
    ore_nsh_bridge::seed_instance_logs_for_test(
        uuid,
        vec![(
            ore_app_core::GameLogStream::Stderr,
            "java.lang.OutOfMemoryError: Java heap space".to_owned(),
        )],
    )?;
    ore_nsh_bridge::record_instance_exit_for_test(
        uuid,
        Some(1),
        Some("检测到 OutOfMemoryError：JVM 堆内存不足".to_owned()),
    )?;
    ore_nsh_bridge::set_instance_status_for_test(uuid, ore_domain::InstanceStatus::Ready)?;

    crate::harness::advance_idle_poll(&mut app)?;

    let crash_texts = app.screen().texts();
    assert!(
        crash_texts
            .iter()
            .any(|t| t.contains("游戏异常退出 · 崩溃诊断"))
            && crash_texts.iter().any(|t| t.contains("退出码 1"))
            && crash_texts.iter().any(|t| t.contains("OutOfMemoryError")),
        "Abnormal exit with open_crash_report_on_crash=true must open CrashDiagnosticsDialog; texts={crash_texts:?}"
    );

    // Clicking `打开运行日志控制台` navigates straight to Instance Detail -> Logs section.
    app.press("text:打开运行日志控制台")?;
    app.settle();
    let log_texts = app.screen().texts();
    assert!(
        log_texts.iter().any(|t| t.contains("运行日志"))
            && log_texts.iter().any(|t| t.contains("OutOfMemoryError")),
        "Pressing `打开运行日志控制台` must open InstanceDetailPage on the logs console; texts={log_texts:?}"
    );

    // Now disable `open_crash_report_on_crash` and simulate another crash: dialog must NOT open.
    let _ = LauncherSettings::update_general(ore_nsh_bridge::UpdateGeneralSettingsInputDto {
        open_crash_report_on_crash: Some(false),
        ..ore_nsh_bridge::UpdateGeneralSettingsInputDto::default()
    })?;
    ore_nsh_bridge::set_instance_status_for_test(uuid, ore_domain::InstanceStatus::Running)?;
    let mut muted_app = start_desktop_app()?;
    ore_nsh_bridge::record_instance_exit_for_test(
        uuid,
        Some(137),
        Some("进程被系统终止 (SIGKILL)".to_owned()),
    )?;
    ore_nsh_bridge::set_instance_status_for_test(uuid, ore_domain::InstanceStatus::Ready)?;
    crate::harness::advance_idle_poll(&mut muted_app)?;
    assert!(
        !muted_app
            .screen()
            .texts()
            .iter()
            .any(|t| t.contains("游戏异常退出 · 崩溃诊断")),
        "Disabling open_crash_report_on_crash must suppress automatic crash diagnostics dialog"
    );
    Ok(())
}

#[test]
fn controls_and_input_settings_persist_sync_runtime_and_drive_legend() -> TestResult {
    let _session = acquire_session()?;
    let mut app = start_desktop_app()?;

    // Open Settings -> 控制与输入.
    app.press("text:设置")?;
    app.settle();
    app.press("label:控制与输入")?;
    app.settle();

    // Update routing, button layout, deadzone slider, repeat speed, legend mode, and glyph style.
    app.press("text:仅原生手柄")?;
    app.settle();
    app.press("text:Nintendo（B 确认 / A 返回）")?;
    app.settle();
    app.press("text:较快")?;
    app.settle();
    app.press("text:始终显示")?;
    app.settle();
    app.press("text:PS")?;
    app.settle();

    // Drag the Left Stick Deadzone slider smoothly from center to right edge (60%).
    let deadzone_rail = app
        .screen()
        .layout("label:左摇杆死区阈值")?
        .ok_or("missing `左摇杆死区阈值` slider rail")?
        .bounds;
    let rail_w = deadzone_rail.size.width.0;
    let rail_mid_y = deadzone_rail.size.height.0 * 0.5;
    app.touch(&[TouchPointer::new(
        1,
        vec![
            TouchAction::Down {
                target: "label:左摇杆死区阈值".to_owned(),
                position: Some(point(px(rail_w * 0.44), px(rail_mid_y))),
            },
            TouchAction::Move {
                position: point(px(rail_w - 2.0), px(rail_mid_y)),
            },
            TouchAction::Up,
        ],
    )])?;
    app.settle();

    // Verify full persistence in settings.json DTO.
    let saved = LauncherSettings::load()?;
    assert!(saved.enable_gamepad);
    assert_eq!(saved.input_routing_mode, "gamepad_only");
    assert_eq!(saved.input_button_layout, "swapped");
    assert_eq!(saved.input_stick_deadzone_pct, 60);
    assert_eq!(saved.input_repeat_speed, "fast");
    assert_eq!(saved.input_legend_mode, "always");
    assert!(saved.show_input_legend);
    assert_eq!(saved.input_glyph_override.as_deref(), Some("playstation"));

    // Verify live ore-input backend immediately picked up swapped layout, 0.60 deadzone, and fast repeat.
    let live_cfg = ore_nsh_bridge::current_input_config_for_test();
    assert_eq!(
        live_cfg.button_layout,
        ore_domain::GamepadButtonLayout::Swapped
    );
    assert!((live_cfg.stick_enter_deadzone - 0.60).abs() < 0.001);
    assert_eq!(
        live_cfg.repeat_initial_delay,
        std::time::Duration::from_millis(240)
    );
    assert_eq!(
        live_cfg.repeat_interval,
        std::time::Duration::from_millis(70)
    );

    // With legend_mode="always" + glyph_override="playstation" + button_layout="swapped",
    // InputLegend must be visible immediately (even in pointer mode) with swapped PlayStation glyphs,
    // and the key reference list must update confirm/back rows.
    let texts = app.screen().texts();
    assert!(
        app.screen().layout("label:当前可用快捷键提示栏")?.is_some(),
        "legend_mode=always must show bottom InputLegend immediately"
    );
    assert!(
        texts.iter().any(|t| t.contains("Enter / Space / B（○）")),
        "Swapped button layout must update the quick-reference confirm hint; texts={texts:?}"
    );
    assert!(
        app.screen().layout("text:○")?.is_some(),
        "PlayStation + swapped layout must render ○ keycap in InputLegend; texts={texts:?}"
    );

    // Cold restart preserves legend_mode="always" on HomePage idle state without needing a key press.
    let mut relaunched = start_desktop_app()?;
    assert!(
        relaunched
            .screen()
            .layout("label:当前可用快捷键提示栏")?
            .is_some(),
        "Cold restart with legend_mode=always must immediately display InputLegend on HomePage"
    );

    // Switching legend_mode to `隐藏` hides both bottom InputLegend and top LB/RB keycaps,
    // and disabling `启用原生手柄轮询` persists cleanly.
    relaunched.press("text:设置")?;
    relaunched.settle();
    relaunched.press("label:控制与输入")?;
    relaunched.settle();
    relaunched.press("text:隐藏")?;
    relaunched.settle();
    relaunched.press("label:启用原生手柄轮询")?;
    relaunched.settle();

    let after_hide = LauncherSettings::load()?;
    assert_eq!(after_hide.input_legend_mode, "hidden");
    assert!(!after_hide.show_input_legend);
    assert!(!after_hide.enable_gamepad);
    assert!(
        relaunched
            .screen()
            .layout("label:当前可用快捷键提示栏")?
            .is_none()
            && relaunched.screen().layout("text:LB")?.is_none()
            && relaunched.screen().layout("text:RB")?.is_none(),
        "legend_mode=hidden must hide both bottom InputLegend and top LB/RB shoulder keycaps"
    );
    Ok(())
}

#[test]
fn layered_backdrop_and_mc_panorama_consent_gate_flow() -> TestResult {
    let _session = acquire_session()?;

    // Seed an installed 1.21.4 panorama JAR and a matching instance.
    ore_nsh_bridge::seed_installed_panorama_jar_for_test("1.21.4")?;
    let inst = crate::harness::seed_vanilla_instance("Panorama Survival", "1.21.4")?;

    // 1. Cold start defaults to `scenic` (5-layer interactive parallax winter wallpaper).
    let initial = ore_nsh_bridge::LauncherBackdrop::state(Some(inst.id.clone()))?;
    assert_eq!(initial.mode, "scenic");
    assert!(initial.parallax_enabled);
    assert_eq!(initial.block_reason.as_deref(), Some("disabled"));
    assert!(initial.active_source_path.is_none());

    let mut app = start_desktop_app()?;
    for layer_label in [
        "label:视差壁纸极光夜空",
        "label:视差壁纸雪山森林",
        "label:视差壁纸雪屋木桥",
        "label:视差壁纸篝火人物",
        "label:视差壁纸前景雪枝",
    ] {
        assert!(
            app.screen().layout(layer_label)?.is_some(),
            "Default 5-layer parallax wallpaper must render `{layer_label}` on Home"
        );
    }

    app.press("text:设置")?;
    app.settle();
    app.press("label:外观与显示")?;
    app.settle();
    assert!(
        app.screen().layout("text:极光雪夜（5 层视差）")?.is_some()
            && app.screen().layout("text:背景视差效果")?.is_some()
            && app.screen().layout("text:视差移动强度")?.is_some(),
        "Default `视差壁纸` settings must show theme label, parallax switch, and parallax strength slider"
    );

    // Custom image mode exposes local file picker button directly in Settings.
    app.press("text:自定义图片")?;
    app.settle();
    assert!(
        app.screen().layout("text:选择本地壁纸图片")?.is_some(),
        "`自定义图片` mode must expose `选择本地壁纸图片` action in Settings"
    );

    // Switching to `MC 全景` without Microsoft account surfaces the MSA requirement notice.
    app.press("text:MC 全景")?;
    app.settle();
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t
                .contains("需先登录微软正版账号后，方可只读加载本机已安装的 Minecraft 全景背景")),
        "Appearance settings must explain Microsoft account requirement for local official panorama"
    );

    // 2. Sign in Microsoft account -> now gated only by explicit informed consent modal.
    let _msa = ore_nsh_bridge::seed_account_for_test("PanoramaHero")?;
    let mut authed_app = start_desktop_app()?;
    authed_app.press("text:设置")?;
    authed_app.settle();
    authed_app.press("label:外观与显示")?;
    authed_app.settle();
    assert!(
        authed_app
            .screen()
            .layout("text:授权启用 MC 动态全景")?
            .is_some(),
        "Signed-in MSA user without consent must see the explicit panorama consent trigger"
    );

    // Open PanoramaConsentDialog and confirm informed consent.
    authed_app.press("text:授权启用 MC 动态全景")?;
    authed_app.settle();
    assert!(
        authed_app
            .screen()
            .texts()
            .iter()
            .any(|t| t.contains("授权读取本机游戏全景背景")),
        "Clicking consent button must open PanoramaConsentDialog"
    );
    authed_app.press("text:同意并启用 MC 动态全景")?;
    authed_app.settle();

    let after_consent = ore_nsh_bridge::LauncherBackdrop::state(Some(inst.id.clone()))?;
    assert!(after_consent.consent_accepted);
    assert_eq!(after_consent.block_reason, None);
    assert_eq!(after_consent.active_archive_kind.as_deref(), Some("zip"));
    assert_eq!(
        after_consent.active_label.as_deref(),
        Some("Minecraft 1.21.4")
    );
    assert!(
        authed_app
            .screen()
            .layout("text:撤回游戏全景授权")?
            .is_some(),
        "Once consented, Appearance settings must expose the consent revocation button"
    );

    // 3. Revoking consent immediately blocks official panorama and restores fallback notice.
    authed_app.press("text:撤回游戏全景授权")?;
    authed_app.settle();
    let after_revoke = ore_nsh_bridge::LauncherBackdrop::state(Some(inst.id))?;
    assert!(!after_revoke.consent_accepted);
    assert_eq!(
        after_revoke.block_reason.as_deref(),
        Some("consent_required")
    );
    assert!(after_revoke.active_source_path.is_none());

    // 4. Switching backdrop mode back to `视差壁纸` persists cleanly and restores parallax controls.
    authed_app.press("text:视差壁纸")?;
    authed_app.settle();
    assert_eq!(LauncherSettings::load()?.backdrop_mode, "scenic");
    assert!(
        authed_app.screen().layout("text:背景视差效果")?.is_some()
            && authed_app.screen().layout("text:视差移动强度")?.is_some(),
        "5-layer parallax wallpaper mode must expose `背景视差效果` switch and `视差移动强度` slider"
    );
    Ok(())
}

#[test]
fn android_landscape_settings_uses_flush_edge_to_edge_workbench() -> TestResult {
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
    let mut app = Headless::start(config)?;
    app.first_render()?;

    app.press("text:设置")?;
    app.settle();
    assert!(wait_for_layout(&mut app, "text:语言与启动", 30, 50)?);

    let rail = app
        .screen()
        .layout("label:左侧主导航栏")?
        .ok_or("missing Android left navigation rail on Settings")?
        .bounds;
    let side_scroll = app
        .screen()
        .layout("label:全局设置分类导航")?
        .ok_or("missing Settings SideMenu scroll area")?
        .bounds;
    let content_scroll = app
        .screen()
        .layout("label:全局设置内容区")?
        .ok_or("missing Settings content ScrollArea")?
        .bounds;

    // 1. Flush seamless 3-tier split: zero outer black gap between rail -> sidebar -> content.
    let rail_right = rail.origin.x.0 + rail.size.width.0;
    let side_right = side_scroll.origin.x.0 + side_scroll.size.width.0;
    assert!(
        (side_scroll.origin.x.0 - rail_right).abs() <= 4.0,
        "Settings SideMenu must dock flush against left rail (rail_right={rail_right:.1}pt, side_x={:.1}pt)",
        side_scroll.origin.x.0
    );
    assert!(
        (content_scroll.origin.x.0 - side_right).abs() <= 4.0,
        "Settings content must dock flush against SideMenu with zero card gap or 20pt scrollbar gutter (side_right={side_right:.1}pt, content_x={:.1}pt)",
        content_scroll.origin.x.0
    );

    // 2. Slim sidebar (<= 180pt) + wide edge-to-edge content (>= 520pt, reaching right edge).
    assert!(
        side_scroll.size.width.0 <= 180.0,
        "Mobile Settings SideMenu must stay slim (<= 180pt), got {:.1}pt",
        side_scroll.size.width.0
    );
    assert!(
        content_scroll.size.width.0 >= 520.0
            && content_scroll.origin.x.0 + content_scroll.size.width.0 >= 840.0,
        "Mobile Settings content must reclaim full width to right edge, got {content_scroll:?}"
    );
    assert!(
        content_scroll.origin.y.0 <= 2.0 && content_scroll.size.height.0 >= 386.0,
        "Mobile Settings content must run edge-to-edge vertically without top/bottom dark bands, got {content_scroll:?}"
    );

    Ok(())
}

#[test]
fn memory_slider_ceiling_adapts_to_physical_ram_and_live_occupancy() -> TestResult {
    let _session = acquire_session()?;
    const GIB: u64 = 1024 * 1024 * 1024;

    // Case 1: 8 GiB host with 4 GiB currently in use -> reserves 3 GiB, safe ceiling = 5 GiB (5120 MB).
    ore_nsh_bridge::set_host_memory_override_for_test(Some((8 * GIB, 4 * GIB)));
    let budget_8g = ore_nsh_bridge::LauncherApp::host_memory();
    assert_eq!(budget_8g.total_mb, 8192);
    assert_eq!(budget_8g.reserved_mb, 3072);
    assert_eq!(budget_8g.max_allocatable_mb, 5120);

    // Oversized bridge request is clamped cleanly to the live safe ceiling.
    let clamped = LauncherSettings::set_default_memory_max_mb(16384)?;
    assert_eq!(clamped.default_memory_max_mb, 5120);

    let mut app = start_desktop_app()?;
    app.press("text:设置")?;
    app.settle();
    app.press("label:默认游戏配置")?;
    app.settle();

    let texts_8g = app.screen().texts().join(" | ");
    assert!(
        texts_8g.contains("默认内存范围（-Xms ~ -Xmx）")
            && texts_8g.contains("物理内存 8\u{00A0}GB")
            && texts_8g.contains("安全上限 5\u{00A0}GB")
            && !texts_8g.contains("16\u{00A0}GB"),
        "8 GiB host memory range slider must show unified title and dynamic 5 GB ceiling without hardcoded 16 GB; texts={texts_8g}"
    );

    // Drag the lower (-Xms) thumb across the upper (-Xmx) thumb on the unified dual-thumb RangeSlider:
    // structurally clamped so `-Xms` can never exceed `-Xmx`.
    let slider_bounds = app
        .screen()
        .layout("label:默认内存范围滑块")?
        .ok_or("missing unified dual-thumb memory RangeSlider")?
        .bounds;
    let local_cy = slider_bounds.size.height.0 * 0.5;
    let start_local_x = 16.0_f32;
    let far_right_local_x = slider_bounds.size.width.0 - 8.0;
    app.touch(&[nsh_testing::TouchPointer::new(
        1,
        vec![
            nsh_testing::TouchAction::Down {
                target: "label:默认内存范围滑块".into(),
                position: Some(nsh_core::geometry::point(px(start_local_x), px(local_cy))),
            },
            nsh_testing::TouchAction::Move {
                position: nsh_core::geometry::point(px(far_right_local_x), px(local_cy)),
            },
            nsh_testing::TouchAction::Up,
        ],
    )])?;
    app.settle();
    let after_low_drag = LauncherSettings::load()?;
    assert!(
        after_low_drag.default_memory_min_mb <= after_low_drag.default_memory_max_mb,
        "Dragging -Xms thumb must never exceed -Xmx: min={} > max={}",
        after_low_drag.default_memory_min_mb,
        after_low_drag.default_memory_max_mb
    );
    assert_eq!(
        after_low_drag.default_memory_min_mb, after_low_drag.default_memory_max_mb,
        "Dragging -Xms thumb past -Xmx must clamp cleanly to -Xmx ({} MB)",
        after_low_drag.default_memory_max_mb
    );

    // Case 2: Switch live host override to a 32 GiB workstation with 10 GiB used -> ceiling rises to 24 GiB.
    ore_nsh_bridge::set_host_memory_override_for_test(Some((32 * GIB, 22 * GIB)));
    app.press("label:通用与行为")?;
    app.settle();
    app.press("label:默认游戏配置")?;
    app.settle();

    let texts_32g = app.screen().texts().join(" | ");
    assert!(
        texts_32g.contains("物理内存 32\u{00A0}GB") && texts_32g.contains("安全上限 24\u{00A0}GB"),
        "32 GiB host memory slider must refresh dynamically to 24 GB safe ceiling; texts={texts_32g}"
    );

    ore_nsh_bridge::set_host_memory_override_for_test(None);
    Ok(())
}

#[test]
fn mobile_only_haptics_and_gyro_parallax_settings_gate_and_persist() -> TestResult {
    let _session = acquire_session()?;

    // Use the production default `scenic` 5-layer parallax wallpaper mode.
    ore_nsh_bridge::LauncherBackdrop::update_config(
        ore_nsh_bridge::UpdateBackdropConfigInputDto {
            mode: Some("scenic".to_owned()),
            ..ore_nsh_bridge::UpdateBackdropConfigInputDto::default()
        },
        None,
    )?;

    // 0. Factory defaults have both mobile haptics and gyro parallax enabled.
    assert!(
        LauncherSettings::load()?.haptic_feedback_enabled,
        "haptic_feedback_enabled must default to true"
    );
    assert!(
        ore_nsh_bridge::LauncherBackdrop::state(None)?.parallax_gyro_enabled,
        "parallax_gyro_enabled must default to true"
    );

    // 1. Desktop (Windows): neither mobile-only setting may appear in Settings.
    {
        let mut desktop = start_desktop_app()?;
        desktop.press("text:设置")?;
        desktop.settle();

        desktop.press("label:控制与输入")?;
        desktop.settle();
        assert!(
            desktop.screen().layout("text:启用原生手柄轮询")?.is_some(),
            "Desktop Input settings must still render gamepad controls"
        );
        assert!(
            desktop.screen().layout("text:触觉反馈")?.is_none()
                && desktop.screen().layout("text:振动反馈")?.is_none(),
            "Desktop Input settings must hide mobile-only haptic feedback controls"
        );

        desktop.press("label:外观与显示")?;
        desktop.settle();
        assert!(
            desktop.screen().layout("text:背景视差效果")?.is_some(),
            "Desktop Appearance settings must still render parallax toggle"
        );
        assert!(
            desktop.screen().layout("text:陀螺仪视差")?.is_none(),
            "Desktop Appearance settings must hide mobile-only gyroscope parallax switch"
        );

        desktop.press("label:默认游戏配置")?;
        desktop.settle();
        assert!(
            desktop
                .screen()
                .layout("text:图形渲染与触控（Android）")?
                .is_none()
                && desktop.screen().layout("text:图形渲染器")?.is_none(),
            "Desktop Game Defaults must hide Android-only renderer & touch controls"
        );
    }

    // 2. Mobile (Android landscape): both mobile-only switches appear, persist, and gate gyro polling.
    ore_nsh_bridge::inject_gyro_parallax_for_test(Some((0.65, -0.40)));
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
    let mut mobile = Headless::start(config)?;
    mobile.first_render()?;
    tick_ms(&mut mobile, 80)?;

    // HomePage on Android with default Scenic + Parallax + Gyro ON activates sensor polling.
    let active_gyro = ore_nsh_bridge::LauncherInput::poll_gyro_parallax()
        .ok_or("Android HomePage must activate gyroscope parallax sensor polling by default")?;
    assert!(active_gyro.available);
    assert!((active_gyro.x - 0.65).abs() < 1e-4);
    assert!((active_gyro.y - (-0.40)).abs() < 1e-4);

    // Open Settings -> 控制与输入: mobile-only `振动反馈` switch is visible and persists toggles.
    mobile.press("text:设置")?;
    mobile.settle();
    assert!(wait_for_layout(&mut mobile, "text:语言与启动", 30, 50)?);

    // Leaving HomePage pauses gyro sensor polling automatically to save battery.
    assert!(
        ore_nsh_bridge::LauncherInput::poll_gyro_parallax().is_none(),
        "Leaving HomePage into Settings must stop hardware gyroscope polling"
    );

    mobile.press("label:控制与输入")?;
    mobile.settle();
    assert!(
        mobile.screen().layout("text:触觉反馈")?.is_some()
            && mobile.screen().layout("text:振动反馈")?.is_some(),
        "Android Input settings must display mobile-only `触觉反馈 / 振动反馈` switch"
    );

    mobile.press("label:振动反馈")?;
    mobile.settle();
    assert!(
        !LauncherSettings::load()?.haptic_feedback_enabled,
        "Toggling `振动反馈` off on Android must persist haptic_feedback_enabled = false"
    );

    mobile.press("label:振动反馈")?;
    mobile.settle();
    assert!(
        LauncherSettings::load()?.haptic_feedback_enabled,
        "Toggling `振动反馈` back on must persist haptic_feedback_enabled = true"
    );

    // Open 外观与显示: mobile-only `陀螺仪视差` switch is visible (default ON) and persists toggles.
    mobile.press("label:外观与显示")?;
    mobile.settle();
    assert!(
        mobile.screen().layout("text:背景视差效果")?.is_some()
            && mobile.screen().layout("text:陀螺仪视差")?.is_some(),
        "Android Appearance settings must display mobile-only `陀螺仪视差` switch under `背景视差效果`"
    );

    mobile.press("label:陀螺仪视差")?;
    mobile.settle();
    assert!(
        !ore_nsh_bridge::LauncherBackdrop::state(None)?.parallax_gyro_enabled,
        "Toggling `陀螺仪视差` off must persist parallax_gyro_enabled = false"
    );

    // Open 默认游戏配置: Android-only renderer, resolution scale, and control selectors appear and persist.
    mobile.press("label:默认游戏配置")?;
    mobile.settle();
    assert!(
        mobile
            .screen()
            .layout("text:图形渲染与触控（Android）")?
            .is_some()
            && mobile.screen().layout("text:图形渲染器")?.is_some()
            && mobile.screen().layout("text:渲染分辨率缩放")?.is_some()
            && mobile.screen().layout("text:触控操控模式")?.is_some()
            && mobile.screen().layout("text:游戏内物理手柄模式")?.is_some(),
        "Android Game Defaults must display renderer, scale, touch control, and in-game gamepad controls"
    );
    let android_defaults = LauncherSettings::load()?;
    assert_eq!(android_defaults.android_renderer_id, "mobileglues");
    assert_eq!(android_defaults.android_resolution_scale_pct, 100);
    assert_eq!(android_defaults.android_touch_control_mode, "auto");
    assert_eq!(android_defaults.android_gamepad_in_game_mode, "auto");

    mobile.press("text:GL4ES（老版本兼容）")?;
    mobile.settle();
    mobile.press("text:TouchController")?;
    mobile.settle();
    mobile.press("text:原生透传")?;
    mobile.settle();
    let after_android_edits = LauncherSettings::load()?;
    assert_eq!(after_android_edits.android_renderer_id, "gl4es");
    assert_eq!(
        after_android_edits.android_touch_control_mode,
        "touch_controller"
    );
    assert_eq!(
        after_android_edits.android_gamepad_in_game_mode,
        "native_gamepad"
    );

    // Returning to HomePage with gyro disabled keeps hardware sensor queue off.
    mobile.press("text:首页")?;
    mobile.settle();
    tick_ms(&mut mobile, 80)?;
    assert!(
        ore_nsh_bridge::LauncherInput::poll_gyro_parallax().is_none(),
        "Returning to Android HomePage with `陀螺仪视差` disabled must keep sensor polling inactive"
    );

    ore_nsh_bridge::inject_gyro_parallax_for_test(None);
    Ok(())
}

#[test]
fn android_landscape_crash_diagnostics_dialog_fits_summary_and_inline_footer() -> TestResult {
    let _session = acquire_session()?;

    let created =
        ore_nsh_bridge::LauncherInstances::create_java(ore_nsh_bridge::CreateInstanceInputDto {
            name: "Android 崩溃诊断测试".to_owned(),
            folder_name: None,
            game_version: "1.21.4".to_owned(),
            loader_kind: Some("vanilla".to_owned()),
            loader_version: None,
        })?;
    let uuid = uuid::Uuid::parse_str(&created.id)?;
    ore_nsh_bridge::set_instance_status_for_test(uuid, ore_domain::InstanceStatus::Running)?;

    let bundle = compiled_bundle()?;
    let mut config = nsh_engine::EngineConfig {
        viewport: nsh_core::Size::new(nsh_core::prelude::px(844.0), nsh_core::prelude::px(390.0)),
        clock: nsh_engine::Clock::manual(std::time::SystemTime::now()),
        ui_sets: vec![
            nsh_base::registry(),
            nsh_oreui::registry(),
            ore_nsh_bridge::registry(),
        ],
        ..nsh_engine::EngineConfig::new(bundle)
    };
    config.environment.os = nsh_core::platform::Os::Android;
    config.environment.safe_area = nsh_core::EdgeInsets {
        top: nsh_core::prelude::px(0.0),
        right: nsh_core::prelude::px(24.0),
        bottom: nsh_core::prelude::px(24.0),
        left: nsh_core::prelude::px(44.0),
    };
    let mut app = nsh_testing::Headless::start(config)?;
    app.first_render()?;

    ore_nsh_bridge::seed_instance_logs_for_test(
        uuid,
        vec![
            (
                ore_app_core::GameLogStream::Stdout,
                "[DEBUG] Found JLI lib".to_owned(),
            ),
            (
                ore_app_core::GameLogStream::Stderr,
                "Permission denied: runtime/java/25/aarch64/bin/java".to_owned(),
            ),
        ],
    )?;
    ore_nsh_bridge::record_instance_exit_for_test(
        uuid,
        Some(134),
        Some("退出码 134：图形驱动 / OpenGL 上下文初始化失败 (GLFW Error)".to_owned()),
    )?;
    ore_nsh_bridge::set_instance_status_for_test(uuid, ore_domain::InstanceStatus::Ready)?;

    crate::harness::advance_idle_poll(&mut app)?;

    let crash_texts = app.screen().texts();
    assert!(
        crash_texts
            .iter()
            .any(|t| t.contains("游戏异常退出 · 崩溃诊断")),
        "Android abnormal exit must open CrashDiagnosticsDialog; texts={crash_texts:?}"
    );

    // 1. All 3 footer actions sit horizontally on one row above Android gesture bar.
    let close_btn = press_bounds(&app, "text:关闭")?;
    let export_btn = press_bounds(&app, "text:导出脱敏诊断日志包")?;
    let logs_btn = press_bounds(&app, "text:打开运行日志控制台")?;
    assert!(
        close_btn.origin.y.0 >= 0.0
            && close_btn.origin.y.0 + close_btn.size.height.0 <= 390.0 - 20.0,
        "CrashDiagnosticsDialog inline footer must stay above gesture bar, got {close_btn:?}"
    );
    assert!(
        (close_btn.origin.y.0 - export_btn.origin.y.0).abs() <= 2.0
            && (export_btn.origin.y.0 - logs_btn.origin.y.0).abs() <= 2.0
            && close_btn.origin.x.0 + close_btn.size.width.0 <= export_btn.origin.x.0 + 1.0
            && export_btn.origin.x.0 + export_btn.size.width.0 <= logs_btn.origin.x.0 + 1.0,
        "Android CrashDiagnosticsDialog must render all 3 footer buttons on one horizontal row: close={close_btn:?}, export={export_btn:?}, logs={logs_btn:?}"
    );

    // 2. Both the instance title header and the red crash summary remain completely visible
    //    above the inline footer with zero clipping/occlusion.
    let inst_title = app
        .screen()
        .layout("text:Android 崩溃诊断测试")?
        .ok_or("missing instance name inside CrashDiagnosticsDialog")?
        .bounds;
    let summary_title = app
        .screen()
        .layout("text:崩溃摘要")?
        .ok_or("missing `崩溃摘要` heading inside CrashDiagnosticsDialog")?
        .bounds;
    assert!(
        inst_title.origin.y.0 >= 44.0
            && summary_title.origin.y.0 > inst_title.origin.y.0
            && summary_title.origin.y.0 + summary_title.size.height.0 <= close_btn.origin.y.0 - 4.0,
        "Instance heading and crash summary must stay completely visible above inline footer: inst={inst_title:?}, summary={summary_title:?}, footer_top={:.1}",
        close_btn.origin.y.0
    );

    app.press("text:关闭")?;
    tick_ms(&mut app, 260)?;
    Ok(())
}
