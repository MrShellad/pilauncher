//! Instance Detail two-column page verification: conditional sidebar sections
//! (`模组管理` / `光影管理` based on loader & shader engine), atomic SQLite
//! environment persistence ("follow global" switches), and back navigation.

use std::fs::File;
use std::io::Write;

use nsh_testing::Headless;
use ore_nsh_bridge::{CreateInstanceInputDto, LauncherInstances};

use crate::harness::{
    TestResult, acquire_session, press_bounds, seed_vanilla_instance, start_desktop_app, tick_ms,
    wait_for_layout, wait_for_text_contains,
};

fn sidebar_focus_ring_bounds(
    screen: &nsh_testing::Screen,
) -> Option<nsh_core::Bounds<nsh_core::Points>> {
    screen.layout_nodes().iter().find_map(|node| {
        // Left SideMenu column ends around x=365pt on 1280px; ignore right-pane calendar cells.
        if node.bounds.origin.x.0 >= 380.0 {
            return None;
        }
        let st = screen
            .view_style(&format!("view:{}", node.id))
            .ok()
            .flatten()?;
        if st.border_colors.iter().all(|&c| c == 0xFFFF_FFFF) {
            Some(node.bounds)
        } else {
            None
        }
    })
}

fn bounds_overlap(
    a: nsh_core::Bounds<nsh_core::Points>,
    b: nsh_core::Bounds<nsh_core::Points>,
) -> bool {
    let ax1 = a.origin.x.0 + a.size.width.0;
    let ay1 = a.origin.y.0 + a.size.height.0;
    let bx1 = b.origin.x.0 + b.size.width.0;
    let by1 = b.origin.y.0 + b.size.height.0;
    a.origin.x.0 <= bx1 && ax1 >= b.origin.x.0 && a.origin.y.0 <= by1 && ay1 >= b.origin.y.0
}

#[test]
fn opening_detail_focuses_launch_button_and_completes_cover_transition() -> TestResult {
    let _session = acquire_session()?;
    let seeded = seed_vanilla_instance("Minecraft 1.21.4", "1.21.4")?;
    ore_nsh_bridge::set_instance_status_for_test(
        uuid::Uuid::parse_str(&seeded.id)?,
        ore_domain::InstanceStatus::Ready,
    )?;

    let mut app = start_desktop_app()?;
    app.press("text:实例")?;
    app.settle();

    // 1. Open Instance Detail via mouse click in pointer mode:
    //    shared-element cover Hero overlay runs and unmounts cleanly on completion,
    //    `:focus-visible` stays clean (no glaring white ring on mouse click), and
    //    default logical focus is seeded on `启动游戏` so the very first `down`
    //    advances directly to `概览`.
    app.press("label:Minecraft 1.21.4")?;
    app.settle();

    assert!(
        app.screen().layout("text:返回实例列表")?.is_some()
            && app.screen().layout("text:启动游戏")?.is_some(),
        "Clicking instance card must open Instance Detail"
    );
    assert!(
        app.screen().layout("label:实例封面过渡层")?.is_none(),
        "Cover Hero overlay after pointer card click must unmount cleanly after flight"
    );
    assert!(
        sidebar_focus_ring_bounds(app.screen()).is_none(),
        "Pointer click into Instance Detail must respect `:focus-visible` (no white ring on mouse click), found={:?}, launch={:?}",
        sidebar_focus_ring_bounds(app.screen()),
        press_bounds(&app, "text:启动游戏")?
    );

    app.press_keys(&["down"])?;
    app.settle();
    tick_ms(&mut app, 40)?;
    let overview_bounds_after_click = press_bounds(&app, "label:概览")?;
    let ring_after_down = sidebar_focus_ring_bounds(app.screen())
        .ok_or("Pressing `down` after pointer entry must illuminate focus ring")?;
    assert!(
        bounds_overlap(ring_after_down, overview_bounds_after_click),
        "Pointer-opened Instance Detail must default focus to `启动游戏` so first `down` lands on `概览`: ring={ring_after_down:?}, overview={overview_bounds_after_click:?}"
    );

    // 2. Return to Instances list via Escape and re-open via keyboard (`down` -> `enter` on card):
    //    default native focus must immediately land on `启动游戏` with the 2px `#FFFFFF` focus ring,
    //    and pressing `down` once must advance focus to `概览`.
    app.press_keys(&["escape"])?;
    app.settle();
    tick_ms(&mut app, 80)?;

    app.press_keys(&["down"])?;
    app.settle();
    tick_ms(&mut app, 40)?;
    app.press_keys(&["enter"])?;
    app.settle();
    tick_ms(&mut app, 500)?;

    assert!(
        app.screen().layout("text:返回实例列表")?.is_some()
            && app.screen().layout("text:启动游戏")?.is_some(),
        "Activating instance card with Enter must open Instance Detail"
    );
    assert!(
        app.screen().layout("label:实例封面过渡层")?.is_none(),
        "Shared-element cover Hero overlay must unmount cleanly once the flight finishes"
    );

    let launch_bounds = press_bounds(&app, "text:启动游戏")?;
    let initial_ring = sidebar_focus_ring_bounds(app.screen())
        .ok_or("Opening Instance Detail via keyboard must illuminate the `#FFFFFF` focus ring on `启动游戏`")?;
    assert!(
        bounds_overlap(initial_ring, launch_bounds),
        "Default focus ring on Instance Detail must sit on `启动游戏`: ring={initial_ring:?}, launch={launch_bounds:?}"
    );

    app.press_keys(&["down"])?;
    app.settle();
    tick_ms(&mut app, 40)?;
    let overview_bounds = press_bounds(&app, "label:概览")?;
    let next_ring = sidebar_focus_ring_bounds(app.screen())
        .ok_or("Pressing `down` from `启动游戏` must keep the `#FFFFFF` focus ring visible")?;
    assert!(
        bounds_overlap(next_ring, overview_bounds),
        "Pressing `down` from default focus `启动游戏` must land on `概览`: ring={next_ring:?}, overview={overview_bounds:?}"
    );
    Ok(())
}

#[test]
fn detail_seven_tabs_and_atomic_environment_persistence() -> TestResult {
    let _session = acquire_session()?;
    let seeded = seed_vanilla_instance("Minecraft 1.21.4", "1.21.4")?;
    let instance_uuid = uuid::Uuid::parse_str(&seeded.id)?;

    // Seed two real SQLite play sessions (today + yesterday) so Overview statistics
    // and the interactive monthly play-activity calendar verify real persisted data.
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs() as i64;
    let today_session_start = now_secs;
    let yesterday_session_start = now_secs - 86_400;
    ore_nsh_bridge::seed_play_session_for_test(
        instance_uuid,
        today_session_start,
        5_400, // 1h 30m
        Some(0),
        None,
    )?;
    ore_nsh_bridge::seed_play_session_for_test(
        instance_uuid,
        yesterday_session_start,
        1_800, // 30m
        Some(0),
        None,
    )?;
    ore_nsh_bridge::set_instance_play_stats_for_test(
        instance_uuid,
        now_secs - 86_400 * 5,
        Some(today_session_start),
        7_200,
    )?;

    let mut app = start_desktop_app()?;
    app.press("text:实例")?;
    app.settle();
    app.press("label:Minecraft 1.21.4")?;
    app.settle();

    assert_detail_header_and_sidebar(&app)?;
    assert_overview_tab(&mut app)?;
    assert_instance_info_tab(&mut app)?;
    assert_environment_follow_global_and_roundtrip(&mut app)?;
    assert_logs_and_content_tabs(&mut app, instance_uuid)?;

    app.press("text:返回实例列表")?;
    app.settle();
    assert!(
        app.screen().layout("text:新建实例")?.is_some(),
        "Clicking `返回实例列表` must exit Instance Detail back to Instances list"
    );
    Ok(())
}

#[test]
fn conditional_mods_and_shaders_tabs_follow_instance_capabilities() -> TestResult {
    let _session = acquire_session()?;

    let created = LauncherInstances::create_java(CreateInstanceInputDto {
        name: "动态选项卡测试".to_owned(),
        folder_name: None,
        game_version: "1.21.4".to_owned(),
        loader_kind: Some("neoforge".to_owned()),
        loader_version: Some("21.4.123-beta".to_owned()),
    })?;
    let instance_uuid = uuid::Uuid::parse_str(&created.id)?;

    // 1. Fresh NeoForge instance (no shader mod, no shaderpacks):
    //    `模组管理` MUST show, `光影管理` MUST stay hidden.
    {
        let mut app = start_desktop_app()?;
        app.press("text:实例")?;
        app.settle();
        app.press("label:动态选项卡测试")?;
        app.settle();
        tick_ms(&mut app, 120)?;

        assert!(
            app.screen().layout("label:模组管理")?.is_some(),
            "Modded instance must show `模组管理` tab"
        );
        assert!(
            app.screen().layout("label:光影管理")?.is_none(),
            "Modded instance without shader engine mod or shaderpacks must hide `光影管理` tab"
        );
    }

    // 2. Install enabled Iris mod in `mods/`:
    //    both `模组管理` and `光影管理` MUST appear, and disabling/re-enabling Iris
    //    must reactively hide/restore `光影管理`.
    let mods_dir = ore_nsh_bridge::ensure_mods_dir_for_test(instance_uuid)?;
    {
        let file = File::create(mods_dir.join("iris-neoforge-1.8.4.jar"))?;
        let mut writer = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        writer.start_file("META-INF/neoforge.mods.toml", opts)?;
        writer.write_all(
            br#"
[[mods]]
modId="iris"
displayName="Iris Shaders"
version="1.8.4"
"#,
        )?;
        writer.finish()?;
    }

    let mut app = start_desktop_app()?;
    app.press("text:实例")?;
    app.settle();
    app.press("label:动态选项卡测试")?;
    app.settle();

    assert!(
        wait_for_layout(&mut app, "label:光影管理", 30, 15)?,
        "Modded instance with enabled Iris mod must automatically show `光影管理` tab"
    );

    app.press("label:模组管理")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:Iris Shaders", 30, 15)?,
        "Mods tab must render seeded Iris mod"
    );

    // Disable Iris -> optimistic UI updates immediately & `光影管理` hides reactively.
    app.press("label:启用或禁用模组 Iris Shaders")?;
    assert!(
        wait_for_text_contains(&mut app, "已禁用 (1)", 30, 15),
        "Disabling Iris must update mod disabled count"
    );
    assert!(
        app.screen().layout("label:光影管理")?.is_none(),
        "Disabling the only shader engine mod without shaderpacks must hide `光影管理`"
    );
    // Wait for the async disk rename + busy lock release before toggling Iris back on.
    for _ in 0..30 {
        if mods_dir.join("iris-neoforge-1.8.4.jar.disabled").is_file() {
            app.settle();
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
        app.settle();
    }
    std::thread::sleep(std::time::Duration::from_millis(20));
    app.settle();

    // Re-enable Iris -> `光影管理` reappears immediately.
    app.press("label:启用或禁用模组 Iris Shaders")?;
    assert!(
        wait_for_layout(&mut app, "label:光影管理", 30, 15)?,
        "Re-enabling Iris must restore `光影管理` tab reactively"
    );
    Ok(())
}

fn assert_detail_header_and_sidebar(app: &Headless) -> TestResult {
    let detail_back = app
        .screen()
        .layout("text:返回实例列表")?
        .ok_or("Instance Detail page must dock Row 2 ScreenHeader with `返回实例列表`")?;
    assert!(
        detail_back.bounds.origin.y.0 >= 62.0 && detail_back.bounds.origin.y.0 < 120.0,
        "Instance Detail Row 2 ScreenHeader must sit beneath Row 1 titlebar, got y={:.1}pt",
        detail_back.bounds.origin.y.0
    );

    for nav_tab in ["概览", "实例信息", "环境", "运行日志", "资源包", "截图管理"]
    {
        let item = app
            .screen()
            .layout(&format!("label:{nav_tab}"))?
            .ok_or_else(|| format!("Instance Detail left SideMenu must render `{nav_tab}`"))?;
        assert!(
            item.bounds.origin.x.0 < 460.0,
            "Instance Detail `{nav_tab}` item must live in left SideMenu column, got x={:.1}pt",
            item.bounds.origin.x.0
        );
    }
    for hidden_tab in ["模组管理", "光影管理"] {
        assert!(
            app.screen()
                .layout(&format!("label:{hidden_tab}"))?
                .is_none(),
            "Vanilla instance must hide `{hidden_tab}` tab in Instance Detail SideMenu"
        );
    }

    let launch_bounds = press_bounds(app, "text:部署游戏")?;
    assert!(
        launch_bounds.origin.x.0 < 100.0
            && launch_bounds.size.width.0 >= 280.0
            && launch_bounds.size.height.0 >= 48.0
            && launch_bounds.size.height.0 <= 52.0,
        "Draft instance primary CTA `部署游戏` must span full width at standard `md` height inside left SideMenu, got {launch_bounds:?}"
    );
    Ok(())
}

#[test]
fn dynamic_launch_cta_reflects_instance_status_on_home_and_detail() -> TestResult {
    let _session = acquire_session()?;
    let seeded = seed_vanilla_instance("动态按钮测试", "1.21.4")?;
    let instance_uuid = uuid::Uuid::parse_str(&seeded.id)?;

    let cases = [
        (
            ore_domain::InstanceStatus::Draft,
            "部署游戏",
            Some("部署游戏"),
        ),
        (
            ore_domain::InstanceStatus::Broken,
            "修复游戏",
            Some("修复游戏"),
        ),
        (
            ore_domain::InstanceStatus::Ready,
            "启动游戏",
            Some("启动游戏"),
        ),
        (
            ore_domain::InstanceStatus::Running,
            "运行中 · 停止游戏",
            Some("停止游戏"),
        ),
        (
            ore_domain::InstanceStatus::Installing,
            "正在下载 · 查看进度",
            None, // Installing instance opens TaskDrawer rather than Instance Detail from Home/Instances.
        ),
    ];

    for (status, home_label, detail_label) in cases {
        ore_nsh_bridge::set_instance_status_for_test(instance_uuid, status)?;
        let mut app = start_desktop_app()?;
        assert!(
            app.screen()
                .layout(&format!("text:{home_label}"))?
                .is_some(),
            "HomePage Hero button for status {status:?} must render `{home_label}`; texts={:?}",
            app.screen().texts()
        );

        if let Some(expected_detail) = detail_label {
            app.press("text:实例详情")?;
            app.settle();
            assert!(
                app.screen()
                    .layout(&format!("text:{expected_detail}"))?
                    .is_some(),
                "InstanceDetailPage launch button for status {status:?} must render `{expected_detail}`; texts={:?}",
                app.screen().texts()
            );
        }
    }

    // Verify InstanceDetailPage itself also reflects `Installing` dynamically when already inside Detail.
    ore_nsh_bridge::set_instance_status_for_test(instance_uuid, ore_domain::InstanceStatus::Ready)?;
    let mut app = start_desktop_app()?;
    app.press("text:实例详情")?;
    app.settle();
    assert!(
        app.screen().layout("text:启动游戏")?.is_some(),
        "Ready instance in Detail must initially display `启动游戏`"
    );
    ore_nsh_bridge::set_instance_status_for_test(
        instance_uuid,
        ore_domain::InstanceStatus::Installing,
    )?;
    // Trigger global refresh (`f5`) so the open Instance Detail view updates live in-place.
    app.press_keys(&["f5"])?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:正在部署 · 查看进度", 20, 20)?,
        "Detail primary CTA must switch dynamically to `正在部署 · 查看进度` when status becomes Installing; texts={:?}",
        app.screen().texts()
    );
    Ok(())
}

fn assert_overview_tab(app: &mut Headless) -> TestResult {
    // Overview is strictly dedicated to player statistics, calendar heatmap & session history.
    assert!(
        app.screen().layout("text:实例名称")?.is_none()
            && app.screen().layout("text:检查与修复")?.is_none()
            && app.screen().layout("text:删除此实例")?.is_none(),
        "Overview tab must be cleanly decoupled from instance metadata editing and maintenance actions"
    );
    for expected in [
        "游玩时长",
        "2 小时",
        "启动次数",
        "2 次",
        "连续游玩",
        "2 天",
        "最近游玩",
        "今天",
        "游玩日历",
        "热力图例：少",
        "近期游玩记录",
        "正常退出",
    ] {
        assert!(
            app.screen().texts().iter().any(|t| t.contains(expected)),
            "Overview tab must render real play statistics & calendar element `{expected}`; texts={:?}",
            app.screen().texts()
        );
    }

    // Calendar month navigation (`上个月` reveals `本月`, clicking `本月` returns cleanly).
    app.press("label:上个月")?;
    app.settle();
    assert!(
        app.screen().layout("text:本月")?.is_some(),
        "Navigating to previous month on PlayActivityCalendar must reveal `本月` jump button"
    );
    app.press("text:本月")?;
    app.settle();
    assert!(
        app.screen().layout("text:本月")?.is_none(),
        "Clicking `本月` must return to the current month and hide the jump button"
    );
    Ok(())
}

fn assert_instance_info_tab(app: &mut Headless) -> TestResult {
    app.press("label:实例信息")?;
    app.settle();

    assert!(
        app.screen().layout("text:版本与核心信息")?.is_some()
            && app
                .screen()
                .texts()
                .iter()
                .any(|t| t.contains("Minecraft 1.21.4"))
            && app.screen().layout("text:Java Edition")?.is_some()
            && app.screen().layout("text:安装时间")?.is_some()
            && app.screen().layout("text:实例目录")?.is_some(),
        "Instance Info tab must display structured version/loader/install-time/directory metadata"
    );
    assert!(
        app.screen().layout("text:实例名称")?.is_some(),
        "Instance Info tab must render auto-saved 实例名称 field"
    );
    assert!(
        app.screen().layout("text:保存实例名称")?.is_none(),
        "Instance Info tab must auto-save atomically without a manual Save button"
    );
    assert!(
        app.screen().layout("text:首页当前选中")?.is_none(),
        "Instance Detail right pane must remove the redundant top header strip"
    );
    assert!(
        app.screen().layout("text:部署与文件完整性")?.is_some()
            && app.screen().layout("text:检查与修复")?.is_some()
            && app.screen().layout("text:打开实例目录")?.is_some()
            && app.screen().layout("text:删除此实例")?.is_some()
            && app.screen().layout("text:立即部署原版")?.is_none()
            && app.screen().layout("text:检查完整性")?.is_none(),
        "Instance Info tab must host `检查与修复`, `打开实例目录`, and `删除此实例`"
    );

    assert_integrity_check_modal_flow(app)
}

fn assert_integrity_check_modal_flow(app: &mut Headless) -> TestResult {
    app.press("text:检查与修复")?;
    app.settle();
    assert!(
        app.screen().layout("text:实例完整性检查")?.is_some()
            && app.screen().layout("text:正在检查实例完整性...")?.is_some()
            && app
                .screen()
                .layout("text:版本元数据清单（version.json）")?
                .is_some()
            && app.screen().layout("text:立即部署并修复")?.is_none(),
        "Opening `检查与修复` must display visual scanning modal before revealing repair CTA"
    );

    for _ in 0..6 {
        tick_ms(app, 70)?;
    }
    let repair_ready = wait_for_layout(app, "text:立即部署并修复", 25, 15)?;
    assert!(
        repair_ready && app.screen().layout("text:发现问题")?.is_some(),
        "Completing integrity scan on un-deployed instance must show issues and reveal repair button; texts={:?}",
        app.screen().texts()
    );

    app.press("text:关闭")?;
    tick_ms(app, 300)?;
    assert!(
        app.screen().layout("text:实例完整性检查")?.is_none(),
        "Closing IntegrityCheckDialog must dismiss the modal cleanly"
    );
    Ok(())
}

fn assert_environment_follow_global_and_roundtrip(app: &mut Headless) -> TestResult {
    app.press("label:环境")?;
    app.settle();
    assert_environment_follow_global_controls(app)?;

    // Clicking disabled resolution segment while following global must NOT switch away from global default.
    let _ = app.press("text:1280×800");
    app.settle();
    assert!(
        app.screen().layout("text:实例独立")?.is_none()
            && app.screen().layout("text:4 GB（4096 MB）")?.is_some(),
        "Environment controls must remain locked to global defaults while follow-global switches are enabled"
    );
    assert!(
        app.screen().layout("text:保存环境配置")?.is_none(),
        "Environment tab must persist each setting atomically without a manual bottom Save button"
    );

    // Toggle off `窗口与显示跟随全局`, pick `自定义` resolution to verify Level 2 inputs, then
    // pick `1280×800` and prove atomic SQLite persistence survives leaving & re-entering Detail.
    app.press("label:窗口与显示跟随全局")?;
    app.settle();
    assert!(
        app.screen().layout("text:实例独立")?.is_some(),
        "Disabling `窗口与显示跟随全局` must switch group badge to `实例独立`"
    );
    app.press("text:自定义")?;
    app.settle();
    assert!(
        app.screen().layout("text:窗口宽度（px）")?.is_some()
            && app.screen().layout("text:窗口高度（px）")?.is_some(),
        "Selecting `自定义` resolution must reveal Level 2 width/height inputs matching Global Settings"
    );
    app.press("text:1280×800")?;
    app.settle();

    app.press("text:返回实例列表")?;
    app.settle();
    app.press("label:Minecraft 1.21.4")?;
    app.settle();
    app.press("label:环境")?;
    app.settle();
    assert!(
        app.screen().layout("text:实例独立")?.is_some(),
        "Atomic 1280×800 window override must survive leaving and re-entering Instance Detail (SQLite round-trip)"
    );
    assert!(
        ore_nsh_bridge::LauncherInstances::list()?
            .iter()
            .any(|inst| {
                inst.java_config.as_ref().is_some_and(|cfg| {
                    cfg.window_width == Some(1280) && cfg.window_height == Some(800)
                })
            }),
        "Window resolution 1280×800 must persist in SQLite"
    );
    Ok(())
}

fn assert_environment_follow_global_controls(app: &Headless) -> TestResult {
    for switch_lbl in [
        "内存分配跟随全局",
        "Java 与启动参数跟随全局",
        "窗口与显示跟随全局",
    ] {
        assert!(
            app.screen()
                .layout(&format!("label:{switch_lbl}"))?
                .is_some(),
            "Environment tab must render `{switch_lbl}` switch"
        );
    }
    for visible_param in [
        "最大内存（-Xmx）",
        "4 GB（4096 MB）",
        "全屏启动游戏",
        "窗口分辨率",
        "1280×800",
        "自定义",
        "自定义 Java 可执行文件路径（留空自动匹配）",
        "额外 JVM 参数（空格分隔）",
        "启动包装命令（Steam Deck / Linux 可选）",
    ] {
        assert!(
            app.screen()
                .layout(&format!("text:{visible_param}"))?
                .is_some(),
            "Environment parameter `{visible_param}` must remain visible while following global defaults"
        );
    }
    Ok(())
}

fn assert_logs_and_content_tabs(app: &mut Headless, instance_uuid: uuid::Uuid) -> TestResult {
    app.press("label:运行日志")?;
    app.settle();
    assert!(
        app.screen().layout("text:控制台")?.is_some()
            && app.screen().layout("text:暂无运行日志")?.is_some(),
        "Logs tab must render simplified `控制台` header and empty state before launch"
    );
    let refresh_logs_bounds = press_bounds(app, "text:刷新日志")?;
    assert!(
        refresh_logs_bounds.size.height.0 >= 48.0
            && refresh_logs_bounds.size.height.0 <= 52.0
            && refresh_logs_bounds.size.width.0 >= 110.0,
        "Logs `刷新日志` button must use standard `md` height and comfortable width, got {refresh_logs_bounds:?}"
    );

    let content_tabs = [
        ("资源包", "暂无已安装的资源包"),
        ("截图管理", "还没有游戏截图"),
    ];
    for (tab, empty_copy) in content_tabs {
        app.press(&format!("label:{tab}"))?;
        app.settle();
        assert!(
            app.screen().texts().iter().any(|t| t.contains(empty_copy)),
            "{tab} tab must render `{empty_copy}`"
        );
    }

    // Seed representative files right before entering `导出整合包` so Step 2 renders
    // 3 cards (`config/`, `mods/`, `resourcepacks/`) and verifies strict 2-column alignment.
    let inst_mods_dir = ore_nsh_bridge::ensure_mods_dir_for_test(instance_uuid)?;
    let inst_root = inst_mods_dir
        .parent()
        .ok_or("mods dir should have parent instance dir")?;
    std::fs::write(inst_mods_dir.join("sodium.jar"), b"fake-mod-jar-bytes")?;
    std::fs::create_dir_all(inst_root.join("config"))?;
    std::fs::write(inst_root.join("config").join("sodium.json"), b"{}")?;
    std::fs::create_dir_all(inst_root.join("resourcepacks"))?;
    std::fs::write(inst_root.join("resourcepacks").join("pack.zip"), b"zip")?;

    app.press("label:导出整合包")?;
    app.settle();
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("格式与信息")),
        "导出整合包 tab must render `格式与信息`"
    );
    // Step 1: non-button step indicator, concise format buttons, and NO Export submit button yet
    let step1_texts = app.screen().texts();
    for expected in [
        "格式与信息",
        "打包文件",
        ".pipack 专属主题",
        "PiLauncher (.pipack)",
        "反查 Modrinth / CurseForge 远程链接",
        "下一步",
    ] {
        assert!(
            step1_texts.iter().any(|t| t.contains(expected)),
            "Export Step 1 must visibly render `{expected}`; got {step1_texts:?}"
        );
    }
    assert!(
        !step1_texts.iter().any(|t| t.contains("选择目录并导出")),
        "Export submit CTA must NOT appear on Step 1; got {step1_texts:?}"
    );

    // Step 2: advance via 下一步 -> 2-column file bundle, extra folder CTA & quick presets
    app.press("text:下一步")?;
    app.settle();
    tick_ms(app, 60)?;
    let step2_texts = app.screen().texts();
    for expected in [
        "选择打包文件",
        "精简分享（默认）",
        "全选含存档",
        "添加额外目录",
        "推荐打包内容",
        "config/",
        "mods/",
        "resourcepacks/",
        "模组核心参数、配方与玩法平衡性配置",
        "上一步",
        "下一步",
    ] {
        assert!(
            step2_texts.iter().any(|t| t.contains(expected)),
            "Export Step 2 must visibly render `{expected}`; got {step2_texts:?}"
        );
    }

    // Verify strict geometric alignment:
    // 1. Group header `推荐打包内容` must NOT be overlapped by the first row of cards.
    // 2. Row 1 left card (`config/`) and Row 2 left card (`resourcepacks/`) must share
    //    exact left X and card width (no flex-basis drift between rows).
    // 3. Description text must sit cleanly aligned under the checkbox label.
    let grp_b = app
        .screen()
        .layout("text:推荐打包内容")?
        .ok_or("Missing `推荐打包内容` layout")?
        .bounds;
    let cfg_b = app
        .screen()
        .layout("text:config/")?
        .ok_or("Missing `config/` layout")?
        .bounds;
    let mods_b = app
        .screen()
        .layout("text:mods/")?
        .ok_or("Missing `mods/` layout")?
        .bounds;
    let rp_b = app
        .screen()
        .layout("text:resourcepacks/")?
        .ok_or("Missing `resourcepacks/` layout")?
        .bounds;
    let cfg_desc_b = app
        .screen()
        .layout("text:模组核心参数、配方与玩法平衡性配置")?
        .ok_or("Missing config desc layout")?
        .bounds;
    let cfg_meta_b = app
        .screen()
        .layout("text:1 个文件 · 2 B")?
        .ok_or("Missing config meta layout")?
        .bounds;
    let rp_meta_b = app
        .screen()
        .layout("text:1 个文件 · 3 B")?
        .ok_or("Missing resourcepacks meta layout")?
        .bounds;

    let toolbar_btn_b = app
        .screen()
        .layout("text:精简分享（默认）")?
        .ok_or("Missing toolbar button layout")?
        .bounds;

    assert!(
        toolbar_btn_b.origin.y.0 + toolbar_btn_b.size.height.0 <= grp_b.origin.y.0,
        "Toolbar buttons must sit clearly above `推荐打包内容` without overlap: btn={toolbar_btn_b:?}, grp={grp_b:?}"
    );
    assert!(
        grp_b.origin.y.0 + grp_b.size.height.0 <= cfg_b.origin.y.0 - 8.0,
        "Group header `推荐打包内容` must sit clearly above row 1 cards without overlap: grp={grp_b:?}, cfg={cfg_b:?}"
    );
    assert!(
        (cfg_b.origin.x.0 - rp_b.origin.x.0).abs() <= 1.0,
        "Left column labels `config/` and `resourcepacks/` must share exact X: cfg={cfg_b:?}, rp={rp_b:?}"
    );
    assert!(
        (cfg_b.origin.y.0 - mods_b.origin.y.0).abs() <= 1.0,
        "Row 1 cards `config/` and `mods/` must be on the same horizontal row: cfg={cfg_b:?}, mods={mods_b:?}"
    );
    // Right-edge alignment of column 1 across Row 1 (`config/`) and Row 2 (`resourcepacks/`):
    let cfg_meta_right = cfg_meta_b.origin.x.0 + cfg_meta_b.size.width.0;
    let rp_meta_right = rp_meta_b.origin.x.0 + rp_meta_b.size.width.0;
    assert!(
        (cfg_meta_right - rp_meta_right).abs() <= 1.5,
        "Column 1 right edge must align strictly across Row 1 and Row 2: cfg_right={cfg_meta_right:.1}, rp_right={rp_meta_right:.1}, cfg_meta={cfg_meta_b:?}, rp_meta={rp_meta_b:?}, mods={mods_b:?}"
    );
    assert!(
        (cfg_desc_b.origin.x.0 - cfg_b.origin.x.0).abs() <= 1.5,
        "Description text must align cleanly with checkbox label X: desc={cfg_desc_b:?}, label={cfg_b:?}"
    );
    assert!(
        !step2_texts.iter().any(|t| t.contains("选择目录并导出")),
        "Export submit CTA must NOT appear on Step 2 for .pipack; got {step2_texts:?}"
    );

    // Step 3 (final step for .pipack): live 16:9 preview + layout cards + final Export submit button
    app.press("text:下一步")?;
    app.settle();
    let step3_texts = app.screen().texts();
    for expected in [
        "首页大致预览 (16:9)",
        "在 Logo 下方显示 Minecraft 版本与引导器徽标",
        "在该整合包首页隐藏右下角 3D 皮肤展示",
        "左翼海报式",
        "选择目录并导出 .pipack",
    ] {
        assert!(
            step3_texts.iter().any(|t| t.contains(expected)),
            "Export Step 3 must visibly render `{expected}`; got {step3_texts:?}"
        );
    }
    Ok(())
}
