//! Bottom-anchored TaskDrawer & dynamic BottomTaskBar verification: no static
//! titlebar button, dynamic bottom status bar (progress bar, speed, percentage only)
//! while tasks are active, click-to-expand, multi-stage extracting pipeline,
//! zero-remount progress ticks, exit animation timing, and direct navigation to
//! Settings -> 下载与网络.

use nsh_testing::Headless;

use crate::harness::{
    TestResult, acquire_session, compiled_bundle, press_bounds, start_desktop_app, tick_ms,
};

#[test]
fn task_drawer_opens_from_bottom_shows_multistep_pipeline_and_navigates_to_network_settings()
-> TestResult {
    let _session = acquire_session()?;
    let mut app = start_desktop_app()?;

    assert_no_titlebar_or_idle_bottom_bar(&app)?;
    assert_empty_drawer_header_and_controls(&mut app)?;

    // Close the empty drawer via header `✕` so we can verify the dynamic bottom task bar on active downloads.
    app.press("text:✕")?;
    tick_ms(&mut app, 260)?;

    let sample_task_id = uuid::Uuid::new_v4();
    ore_nsh_bridge::record_task_snapshot_for_test(make_downloading_snapshot(
        sample_task_id,
        12_582_912,
    ))?;
    tick_ms(&mut app, 350)?;

    assert_dynamic_bottom_task_bar_and_click_expand(&mut app)?;

    // Switch snapshot to multi-stage extracting telemetry and verify Drawer contents & live ticks.
    ore_nsh_bridge::record_task_snapshot_for_test(make_extracting_snapshot(
        sample_task_id,
        184,
        "bin/server/jvm.dll",
    ))?;
    tick_ms(&mut app, 350)?;

    assert_extracting_telemetry(&app)?;
    assert_live_tick_preserves_node_ids(&mut app, sample_task_id)?;
    assert_network_shortcut_and_close_animation(&mut app)?;

    complete_and_clear_task(sample_task_id)?;
    tick_ms(&mut app, 350)?;
    assert!(
        app.screen().layout("label:打开任务管理")?.is_none(),
        "Dynamic bottom task bar must disappear automatically once all active tasks finish"
    );
    Ok(())
}

#[test]
fn localized_backend_task_snapshot_switches_live_between_zh_cn_and_en() -> TestResult {
    let _session = acquire_session()?;
    let mut app = start_desktop_app()?;

    let task_id = uuid::Uuid::new_v4();
    let title_loc =
        ore_domain::LocalizedText::new("tasks.title.deploy_instance", "Deploy Survival 1.21.4")
            .with_param("name", "Survival 1.21.4");
    let status_loc = ore_domain::LocalizedText::new(
        "tasks.msg.checking_java",
        "Checking compatible Java 21 runtime...",
    )
    .with_param("major", 21_u32);

    ore_nsh_bridge::record_task_snapshot_for_test(ore_domain::TaskProgressSnapshot {
        task_id,
        instance_id: None,
        title: title_loc.fallback.clone(),
        title_i18n: Some(title_loc),
        task_kind: ore_domain::TaskKind::InstallInstance,
        resource_kind: ore_domain::ResourceKind::MinecraftClient,
        phase: ore_domain::TaskPhase::Preparing,
        stage: ore_domain::TaskStage::ResolvingJava,
        current_step_index: 1,
        steps: vec![
            ore_domain::TaskStepSnapshot {
                id: "metadata".to_owned(),
                label: "Fetch Manifest".to_owned(),
                label_i18n: Some(ore_domain::LocalizedText::new(
                    "tasks.steps.metadata",
                    "Fetch Manifest",
                )),
                phase: ore_domain::TaskPhase::Preparing,
                state: ore_domain::TaskStepState::Completed,
                completed_units: 0,
                total_units: 0,
                detail: None,
                detail_i18n: None,
            },
            ore_domain::TaskStepSnapshot {
                id: "core".to_owned(),
                label: "Core & Libraries".to_owned(),
                label_i18n: Some(ore_domain::LocalizedText::new(
                    "tasks.steps.core",
                    "Core & Libraries",
                )),
                phase: ore_domain::TaskPhase::Downloading,
                state: ore_domain::TaskStepState::Running,
                completed_units: 0,
                total_units: 0,
                detail: None,
                detail_i18n: None,
            },
        ],
        status_message: Some(status_loc.fallback.clone()),
        status_i18n: Some(status_loc),
        completed_items: 0,
        total_items: 0,
        failed_items: 0,
        downloaded_bytes: 0,
        total_bytes: 0,
        speed_bytes_per_sec: 0,
        eta_secs: None,
        active_file: None,
        cancellable: true,
        state: ore_domain::TaskRunState::Running,
    })?;
    tick_ms(&mut app, 350)?;

    // Open TaskDrawer in zh-CN and verify localized Rust payload renders in Chinese.
    app.press_keys(&["mod+j"])?;
    app.settle();
    for expected in [
        "部署 Survival 1.21.4",
        "步骤 2/2 · 核心与依赖",
        "正在检查匹配的 Java 21 运行时...",
    ] {
        assert!(
            app.screen().layout(&format!("text:{expected}"))?.is_some(),
            "Structured backend task must render `{expected}` under zh-CN; on screen: {:?}",
            app.screen().texts()
        );
    }
    app.press("text:详情")?;
    app.settle();
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("✓ 拉取清单")),
        "Expanded details must show localized completed step `✓ 拉取清单`; on screen: {:?}",
        app.screen().texts()
    );

    // Close drawer, switch app locale to English live in Settings, and reopen TaskDrawer.
    app.press("text:✕")?;
    tick_ms(&mut app, 260)?;
    app.press("text:设置")?;
    app.settle();
    app.press("text:English")?;
    app.settle();

    app.press_keys(&["mod+j"])?;
    app.settle();
    for expected in [
        "Deploy Survival 1.21.4",
        "Step 2/2 · Core & Libraries",
        "Checking compatible Java 21 runtime...",
    ] {
        assert!(
            app.screen().layout(&format!("text:{expected}"))?.is_some(),
            "Structured backend task must live-switch to `{expected}` under en; on screen: {:?}",
            app.screen().texts()
        );
    }
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("✓ Fetch Manifest")),
        "Expanded details must live-switch to `✓ Fetch Manifest` under en; on screen: {:?}",
        app.screen().texts()
    );

    complete_and_clear_task(task_id)?;
    tick_ms(&mut app, 350)?;
    Ok(())
}

fn assert_no_titlebar_or_idle_bottom_bar(app: &Headless) -> TestResult {
    assert!(
        app.screen().layout("label:打开任务管理")?.is_none(),
        "Titlebar must not render a static Task Manager button, and BottomTaskBar must stay hidden when idle"
    );
    assert!(
        app.screen().layout("text:任务管理")?.is_none(),
        "Top titlebar must no longer display `任务管理` text"
    );
    Ok(())
}

fn assert_empty_drawer_header_and_controls(app: &mut Headless) -> TestResult {
    app.press_keys(&["mod+j"])?;
    app.settle();

    let close_x = app
        .screen()
        .layout("text:✕")?
        .ok_or("Bottom TaskDrawer header must display close icon `✕`")?;
    let status = app
        .screen()
        .layout("text:队列空闲")?
        .ok_or("Bottom TaskDrawer header must display status badge `队列空闲`")?;
    let net_btn = press_bounds(app, "text:下载与网络设置")?;
    assert!(
        status.bounds.origin.y.0 > 240.0,
        "Bottom-anchored TaskDrawer must rise from the lower portion of the 800pt viewport, got status y={:.1}pt",
        status.bounds.origin.y.0
    );

    let header_cy = close_x.bounds.origin.y.0 + close_x.bounds.size.height.0 * 0.5;
    let status_cy = status.bounds.origin.y.0 + status.bounds.size.height.0 * 0.5;
    let net_cy = net_btn.origin.y.0 + net_btn.size.height.0 * 0.5;
    assert!(
        (header_cy - status_cy).abs() <= 16.0 && (header_cy - net_cy).abs() <= 16.0,
        "Queue status & network shortcut must live inline inside the Drawer header alongside `✕`: header_y={header_cy:.1}, status_y={status_cy:.1}, net_y={net_cy:.1}"
    );
    for expected in ["队列空闲", "当前没有进行中的后台任务", "下载与网络设置"]
    {
        assert!(
            app.screen().layout(&format!("text:{expected}"))?.is_some(),
            "Bottom TaskDrawer must render `{expected}`"
        );
    }
    for removed in [
        "全部 0 · 完成 0 · 异常 0",
        "进行中",
        "已完成",
        "异常 / 失败",
        "刷新",
    ] {
        assert!(
            app.screen().layout(&format!("text:{removed}"))?.is_none(),
            "Bottom TaskDrawer must not render removed control `{removed}`"
        );
    }
    assert!(
        app.screen().layout("label:关闭任务管理")?.is_none(),
        "Bottom TaskDrawer footer must not render a duplicate bottom `关闭` button"
    );
    Ok(())
}

fn assert_dynamic_bottom_task_bar_and_click_expand(app: &mut Headless) -> TestResult {
    let bar_bounds = press_bounds(app, "label:打开任务管理")?;
    assert!(
        bar_bounds.origin.y.0 >= 700.0 && bar_bounds.size.width.0 >= 1270.0,
        "Dynamic BottomTaskBar must dock full-width at the bottom edge of the 800pt viewport: {bar_bounds:?}"
    );
    assert!(
        app.screen().layout("label:后台任务总进度")?.is_some(),
        "Dynamic BottomTaskBar must render the progress bar"
    );
    assert!(
        app.screen().layout("text:12.0 MiB/s")?.is_some()
            && app.screen().layout("text:50%")?.is_some(),
        "Dynamic BottomTaskBar must render transfer speed and percentage; on screen: {:?}",
        app.screen().texts()
    );
    assert!(
        app.screen().layout("text:下载 Minecraft 26.4.1")?.is_none(),
        "Dynamic BottomTaskBar must display ONLY progress bar, speed, and percentage (no task title clutter)"
    );

    // Clicking anywhere on the dynamic bottom bar expands TaskDrawer and hides the bar underneath.
    app.press("label:打开任务管理")?;
    app.settle();
    assert!(
        app.screen().layout("text:下载与网络设置")?.is_some(),
        "Clicking BottomTaskBar must expand the full TaskDrawer"
    );
    assert!(
        app.screen().layout("label:打开任务管理")?.is_none(),
        "BottomTaskBar must stay hidden while TaskDrawer is open"
    );
    Ok(())
}

fn assert_extracting_telemetry(app: &Headless) -> TestResult {
    for expected in [
        "1 运行中 · 解压中",
        "安装 Java 21 (Adoptium)",
        "步骤 3/4 · 校验与解压",
        "已解压 184 / 420 项",
    ] {
        assert!(
            app.screen().layout(&format!("text:{expected}"))?.is_some(),
            "TaskDrawer must render multi-stage extracting telemetry `{expected}`; on screen: {:?}",
            app.screen().texts()
        );
    }
    assert!(
        app.screen().layout("text:44%")?.is_some(),
        "TaskCardRow must display single non-duplicated percentage `44%`"
    );
    assert!(
        app.screen().layout("text:0 B/s")?.is_none(),
        "Non-transfer extracting phase must never display misleading `0 B/s`"
    );

    // Scroll viewport must sit flush edge-to-edge against the Drawer header & slim footer dividers
    // (no floating 16pt clipping gap above or below scrolled task cards).
    let scroll_bounds = app
        .screen()
        .layout("label:任务管理列表")?
        .ok_or("missing `label:任务管理列表` scroll viewport")?
        .bounds;
    let header_net_btn = press_bounds(app, "text:下载与网络设置")?;
    let footer_text = app
        .screen()
        .texts()
        .into_iter()
        .find(|t| t.contains("并发") && t.contains("写入"))
        .ok_or("missing slim footer concurrency telemetry text")?;
    let footer_status = app
        .screen()
        .layout(&format!("text:{footer_text}"))?
        .ok_or("missing slim footer concurrency telemetry bounds")?
        .bounds;
    let scroll_top = scroll_bounds.origin.y.0;
    let scroll_bottom = scroll_bounds.origin.y.0 + scroll_bounds.size.height.0;
    let header_to_scroll = scroll_top - (header_net_btn.origin.y.0 + header_net_btn.size.height.0);
    let scroll_to_footer = footer_status.origin.y.0 - scroll_bottom;
    assert!(
        scroll_bounds.origin.x.0 <= 2.0 && scroll_bounds.size.width.0 >= 1270.0,
        "TaskDrawer scroll viewport must span flush edge-to-edge: {scroll_bounds:?}"
    );
    assert!(
        header_to_scroll <= 20.0 && scroll_to_footer <= 24.0,
        "TaskDrawer scroll viewport must clip flush against header & footer borders without outer 16pt gap: header_to_scroll={header_to_scroll:.1}pt, scroll_to_footer={scroll_to_footer:.1}pt, scroll={scroll_bounds:?}"
    );
    Ok(())
}

fn assert_live_tick_preserves_node_ids(app: &mut Headless, task_id: uuid::Uuid) -> TestResult {
    let cancel_before = app
        .screen()
        .press_target("text:取消")?
        .ok_or("missing `取消` button before progress tick")?;
    let detail_before = app
        .screen()
        .press_target("text:详情")?
        .ok_or("missing `详情` button before progress tick")?;

    app.press("text:详情")?;
    app.settle();
    let expanded_texts = app.screen().texts();
    assert!(
        app.screen().layout("text:收起详情")?.is_some()
            && app
                .screen()
                .layout(&format!("text:任务 ID：{task_id}"))?
                .is_some()
            && expanded_texts.iter().any(|t| t.contains("✓ 解析源"))
            && expanded_texts.iter().any(|t| t.contains("探测注册")),
        "Clicking `详情` must expand the full step list and task detail pane on the very first click"
    );

    ore_nsh_bridge::record_task_snapshot_for_test(make_extracting_snapshot(
        task_id,
        252,
        "bin/java.exe",
    ))?;
    tick_ms(app, 350)?;

    assert!(
        app.screen().layout("text:60%")?.is_some()
            && app.screen().layout("text:收起详情")?.is_some(),
        "Live progress update must patch percentage in place while keeping detail pane expanded"
    );
    let cancel_after = app
        .screen()
        .press_target("text:取消")?
        .ok_or("missing `取消` button after progress tick")?;
    let detail_after = app
        .screen()
        .press_target("text:收起详情")?
        .ok_or("missing `收起详情` button after progress tick")?;
    assert_eq!(
        cancel_before, cancel_after,
        "`取消` button must keep the exact same NodeId across 300ms progress ticks so clicks are never swallowed"
    );
    assert_eq!(
        detail_before, detail_after,
        "`详情` button must keep the exact same NodeId across 300ms progress ticks so clicks are never swallowed"
    );

    app.press("text:收起详情")?;
    app.settle();
    assert!(
        app.screen().layout("text:详情")?.is_some(),
        "Clicking `收起详情` must collapse cleanly on the first click"
    );
    Ok(())
}

fn assert_network_shortcut_and_close_animation(app: &mut Headless) -> TestResult {
    app.press("text:下载与网络设置")?;
    app.settle();
    tick_ms(app, 260)?;
    assert!(
        app.screen().layout("text:元数据与资源下载源")?.is_some()
            && app.screen().layout("text:最大并发磁盘写入数")?.is_some(),
        "Clicking `下载与网络设置` in TaskDrawer must land directly on Settings -> 下载与网络"
    );
    assert!(
        app.screen().layout("text:下载与网络设置")?.is_none(),
        "Bottom TaskDrawer must unmount after its 220ms exit animation finishes"
    );

    // BottomTaskBar reappears on Settings while the active task is still running, and clicks expand TaskDrawer.
    let settings_bar = press_bounds(app, "label:打开任务管理")?;
    assert!(
        settings_bar.origin.y.0 >= 700.0,
        "BottomTaskBar must reappear at the bottom on Settings while tasks remain active: {settings_bar:?}"
    );
    app.press("label:打开任务管理")?;
    app.settle();
    assert!(
        app.screen().layout("text:下载与网络设置")?.is_some(),
        "TaskDrawer must be summonable from Settings screen via BottomTaskBar as well"
    );
    // Pause the manual clock before pressing `✕` so `press`'s settle does not fast-forward
    // past the entire 220ms slide-down exit animation before we assert mid-exit visibility
    // (nsh 0.12.0 selector matching clips views once their transform slides off-screen).
    app.pause_clock()?;
    app.press("text:✕")?;
    app.run_for(std::time::Duration::from_millis(80))?;
    assert!(
        app.screen().layout("text:下载与网络设置")?.is_some(),
        "Bottom TaskDrawer must stay mounted during its 220ms slide-down exit animation"
    );
    app.resume_clock()?;
    tick_ms(app, 260)?;
    assert!(
        app.screen().layout("text:下载与网络设置")?.is_none(),
        "Pressing header `✕` must unmount the bottom TaskDrawer after the exit animation completes"
    );
    Ok(())
}

#[test]
fn android_landscape_task_drawer_uses_scheme_a_single_line_steps_and_no_header_counts() -> TestResult
{
    let _session = acquire_session()?;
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
        right: nsh_core::prelude::px(0.0),
        bottom: nsh_core::prelude::px(24.0),
        left: nsh_core::prelude::px(44.0),
    };
    let mut app = nsh_testing::Headless::start(config)?;
    app.first_render()?;

    let task_id = uuid::Uuid::new_v4();
    ore_nsh_bridge::record_task_snapshot_for_test(ore_domain::TaskProgressSnapshot {
        task_id,
        instance_id: None,
        title: "部署 Minecraft 1.21.1 NeoForge".to_owned(),
        title_i18n: None,
        task_kind: ore_domain::TaskKind::InstallModLoader,
        resource_kind: ore_domain::ResourceKind::MinecraftAsset,
        phase: ore_domain::TaskPhase::Downloading,
        stage: ore_domain::TaskStage::DownloadingAssets,
        current_step_index: 2,
        steps: vec![
            ore_domain::TaskStepSnapshot {
                id: "manifest".to_owned(),
                label: "拉取清单".to_owned(),
                label_i18n: None,
                phase: ore_domain::TaskPhase::Preparing,
                state: ore_domain::TaskStepState::Completed,
                completed_units: 1,
                total_units: 1,
                detail: None,
                detail_i18n: None,
            },
            ore_domain::TaskStepSnapshot {
                id: "core".to_owned(),
                label: "核心与依赖".to_owned(),
                label_i18n: None,
                phase: ore_domain::TaskPhase::Downloading,
                state: ore_domain::TaskStepState::Completed,
                completed_units: 86,
                total_units: 86,
                detail: None,
                detail_i18n: None,
            },
            ore_domain::TaskStepSnapshot {
                id: "assets".to_owned(),
                label: "游戏资源".to_owned(),
                label_i18n: None,
                phase: ore_domain::TaskPhase::Downloading,
                state: ore_domain::TaskStepState::Running,
                completed_units: 1170,
                total_units: 3890,
                detail: None,
                detail_i18n: None,
            },
            ore_domain::TaskStepSnapshot {
                id: "loader".to_owned(),
                label: "引导器安装".to_owned(),
                label_i18n: None,
                phase: ore_domain::TaskPhase::Installing,
                state: ore_domain::TaskStepState::Pending,
                completed_units: 0,
                total_units: 0,
                detail: None,
                detail_i18n: None,
            },
            ore_domain::TaskStepSnapshot {
                id: "env".to_owned(),
                label: "部署环境".to_owned(),
                label_i18n: None,
                phase: ore_domain::TaskPhase::Installing,
                state: ore_domain::TaskStepState::Pending,
                completed_units: 0,
                total_units: 0,
                detail: None,
                detail_i18n: None,
            },
            ore_domain::TaskStepSnapshot {
                id: "verify".to_owned(),
                label: "校验就绪".to_owned(),
                label_i18n: None,
                phase: ore_domain::TaskPhase::Verifying,
                state: ore_domain::TaskStepState::Pending,
                completed_units: 0,
                total_units: 0,
                detail: None,
                detail_i18n: None,
            },
        ],
        status_message: Some("下载共享游戏资源".to_owned()),
        status_i18n: None,
        completed_items: 1170,
        total_items: 3890,
        failed_items: 0,
        downloaded_bytes: 153_406_668,
        total_bytes: 828_899_328,
        speed_bytes_per_sec: 394_445,
        eta_secs: Some(1713),
        active_file: None,
        cancellable: true,
        state: ore_domain::TaskRunState::Running,
    })?;
    struct TaskGuard(uuid::Uuid);
    impl Drop for TaskGuard {
        fn drop(&mut self) {
            let _ = complete_and_clear_task(self.0);
        }
    }
    let _guard = TaskGuard(task_id);

    // Advance two 350ms timer ticks so idle 600ms polling picks up the seeded snapshot.
    tick_ms(&mut app, 350)?;
    tick_ms(&mut app, 350)?;

    app.press("label:打开任务管理")?;
    app.settle();

    let texts = app.screen().texts();
    assert!(
        !texts
            .iter()
            .any(|t| t.contains("全部 ") && t.contains("异常 ")),
        "TaskDrawer header must omit the removed `全部 X · 完成 Y · 异常 Z` counts; texts={texts:?}"
    );
    assert!(
        app.screen().layout("label:关闭任务管理")?.is_none()
            && app.screen().layout("text:关闭")?.is_none(),
        "TaskDrawer footer must omit the duplicate bottom `关闭` button and idle gamepad keycaps on touch Android; texts={texts:?}"
    );

    // Compact step strip must stay strictly single-line (no orphan `› 校验就绪` wrap).
    let step_bounds = app
        .screen()
        .layout("text:步骤 3/6 · 游戏资源")?
        .ok_or("missing compact single-line step label `步骤 3/6 · 游戏资源`")?
        .bounds;
    assert!(
        step_bounds.size.height.0 <= 22.0,
        "Compact step strip must remain strictly single-line on Android landscape, got {step_bounds:?}"
    );

    // Expanding `详情` reveals all 6 steps cleanly.
    app.press("text:详情")?;
    app.settle();
    assert!(
        app.screen().texts().iter().any(|t| t.contains("校验就绪")),
        "Expanding `详情` must show full 6-step list including `校验就绪`"
    );

    drop(_guard);
    tick_ms(&mut app, 350)?;
    Ok(())
}

fn make_downloading_snapshot(
    task_id: uuid::Uuid,
    speed_bytes_per_sec: u64,
) -> ore_domain::TaskProgressSnapshot {
    ore_domain::TaskProgressSnapshot {
        task_id,
        instance_id: None,
        title: "下载 Minecraft 26.4.1".to_owned(),
        title_i18n: None,
        task_kind: ore_domain::TaskKind::InstallInstance,
        resource_kind: ore_domain::ResourceKind::MinecraftAsset,
        phase: ore_domain::TaskPhase::Downloading,
        stage: ore_domain::TaskStage::DownloadingAssets,
        current_step_index: 1,
        steps: Vec::new(),
        status_message: Some("下载共享游戏资源".to_owned()),
        status_i18n: None,
        completed_items: 120,
        total_items: 240,
        failed_items: 0,
        downloaded_bytes: 50_000_000,
        total_bytes: 100_000_000,
        speed_bytes_per_sec,
        eta_secs: Some(4),
        active_file: Some("client.jar".to_owned()),
        cancellable: true,
        state: ore_domain::TaskRunState::Running,
    }
}

fn make_extracting_snapshot(
    task_id: uuid::Uuid,
    extracted_units: u64,
    active_file: &str,
) -> ore_domain::TaskProgressSnapshot {
    ore_domain::TaskProgressSnapshot {
        task_id,
        instance_id: None,
        title: "安装 Java 21 (Adoptium)".to_owned(),
        title_i18n: None,
        task_kind: ore_domain::TaskKind::InstallJava,
        resource_kind: ore_domain::ResourceKind::JavaRuntime,
        phase: ore_domain::TaskPhase::Extracting,
        stage: ore_domain::TaskStage::ExtractingArchive,
        current_step_index: 2,
        steps: vec![
            ore_domain::TaskStepSnapshot {
                id: "resolve".to_owned(),
                label: "解析源".to_owned(),
                label_i18n: None,
                phase: ore_domain::TaskPhase::Preparing,
                state: ore_domain::TaskStepState::Completed,
                completed_units: 0,
                total_units: 0,
                detail: None,
                detail_i18n: None,
            },
            ore_domain::TaskStepSnapshot {
                id: "download".to_owned(),
                label: "下载".to_owned(),
                label_i18n: None,
                phase: ore_domain::TaskPhase::Downloading,
                state: ore_domain::TaskStepState::Completed,
                completed_units: 1,
                total_units: 1,
                detail: None,
                detail_i18n: None,
            },
            ore_domain::TaskStepSnapshot {
                id: "verify_extract".to_owned(),
                label: "校验与解压".to_owned(),
                label_i18n: None,
                phase: ore_domain::TaskPhase::Extracting,
                state: ore_domain::TaskStepState::Running,
                completed_units: extracted_units,
                total_units: 420,
                detail: Some(active_file.to_owned()),
                detail_i18n: None,
            },
            ore_domain::TaskStepSnapshot {
                id: "register".to_owned(),
                label: "探测注册".to_owned(),
                label_i18n: None,
                phase: ore_domain::TaskPhase::Installing,
                state: ore_domain::TaskStepState::Pending,
                completed_units: 0,
                total_units: 0,
                detail: None,
                detail_i18n: None,
            },
        ],
        status_message: Some(format!("下载完成，正在解压 ({extracted_units} / 420)")),
        status_i18n: None,
        completed_items: 1,
        total_items: 1,
        failed_items: 0,
        downloaded_bytes: 48_000_000,
        total_bytes: 48_000_000,
        speed_bytes_per_sec: 0,
        eta_secs: None,
        active_file: Some(active_file.to_owned()),
        cancellable: true,
        state: ore_domain::TaskRunState::Running,
    }
}

fn complete_and_clear_task(task_id: uuid::Uuid) -> TestResult {
    ore_nsh_bridge::record_task_snapshot_for_test(ore_domain::TaskProgressSnapshot {
        task_id,
        instance_id: None,
        title: "安装 Java 21 (Adoptium)".to_owned(),
        title_i18n: None,
        task_kind: ore_domain::TaskKind::InstallJava,
        resource_kind: ore_domain::ResourceKind::JavaRuntime,
        phase: ore_domain::TaskPhase::Completed,
        stage: ore_domain::TaskStage::RegisteringRuntime,
        current_step_index: 3,
        steps: Vec::new(),
        status_message: Some("已完成".to_owned()),
        status_i18n: None,
        completed_items: 1,
        total_items: 1,
        failed_items: 0,
        downloaded_bytes: 48_000_000,
        total_bytes: 48_000_000,
        speed_bytes_per_sec: 0,
        eta_secs: None,
        active_file: None,
        cancellable: false,
        state: ore_domain::TaskRunState::Completed,
    })?;
    let _ = ore_nsh_bridge::clear_finished_tasks_for_test()?;
    Ok(())
}
