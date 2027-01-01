//! Home instance dialogs, Instances page Card/List modes, and live installing
//! overlay (`遮罩`) hover-stability regression tests.

use nsh_testing::Headless;

use crate::harness::{
    TestResult, acquire_session, advance_idle_poll, compiled_bundle, press_bounds,
    seed_vanilla_instance, start_desktop_app, tick_ms,
};

#[test]
fn home_dialogs_sync_instance_cards_and_list_mode() -> TestResult {
    let _session = acquire_session()?;
    let mut app = start_desktop_app()?;

    create_vanilla_via_home_selector(&mut app)?;
    assert_home_opens_instance_detail(&mut app)?;

    app.press("text:实例")?;
    app.settle();
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("Minecraft 1.21.4")),
        "实例 tab must display persisted SQLite instance"
    );

    assert_instances_toolbar_proportions(&app)?;
    assert_redesigned_instance_card(&app)?;
    assert_list_mode_toggle_roundtrip(&mut app)?;
    Ok(())
}

#[test]
fn installing_overlay_updates_in_place_without_remount() -> TestResult {
    let _session = acquire_session()?;
    let seeded = seed_vanilla_instance("Minecraft 1.21.4", "1.21.4")?;
    let inst_uuid = uuid::Uuid::parse_str(&seeded.id)?;

    let mut app = start_desktop_app()?;
    app.press("text:实例")?;
    app.settle();

    let overlay_task_id = uuid::Uuid::new_v4();
    ore_nsh_bridge::set_instance_status_for_test(
        inst_uuid,
        ore_domain::InstanceStatus::Installing,
    )?;
    ore_nsh_bridge::record_task_snapshot_for_test(make_install_snapshot(
        overlay_task_id,
        inst_uuid,
        24,
        12_000_000,
        4_000_000,
        Some(5),
        Some("lwjgl-3.3.3.jar"),
        ore_domain::TaskRunState::Running,
    ))?;
    advance_idle_poll(&mut app)?;

    assert!(
        app.screen().layout("text:正在下载 · 40%")?.is_some()
            && app.screen().layout("text:查看进度")?.is_some()
            && app.screen().layout("text:取消部署")?.is_some(),
        "Card mode must display Bedrock installing overlay (`正在下载 · 40%`, `查看进度`, `取消部署`); texts={:?}",
        app.screen().texts()
    );

    assert_overlay_preserves_button_ids(&mut app, overlay_task_id, inst_uuid)?;
    assert_list_mode_installing_overlay(&mut app)?;

    ore_nsh_bridge::set_instance_status_for_test(inst_uuid, ore_domain::InstanceStatus::Draft)?;
    ore_nsh_bridge::record_task_snapshot_for_test(make_install_snapshot(
        overlay_task_id,
        inst_uuid,
        60,
        30_000_000,
        0,
        None,
        None,
        ore_domain::TaskRunState::Completed,
    ))?;
    let _ = ore_nsh_bridge::clear_finished_tasks_for_test()?;
    Ok(())
}

#[test]
fn instances_layout_and_sorting_persist_across_restarts() -> TestResult {
    let _session = acquire_session()?;

    let alpha = seed_vanilla_instance("Alpha 最早游玩空", "1.21.4")?;
    let beta = seed_vanilla_instance("Beta 游玩最长", "1.21.4")?;
    let gamma = seed_vanilla_instance("Gamma 最近游玩", "1.21.4")?;

    // Distinct order for each sort criterion:
    // - `最近游玩` (`last_played`): Gamma (1_700_009_000) -> Beta (1_700_005_000) -> Alpha (None)
    // - `安装时间` (`created_at`):  Alpha (1_700_003_000) -> Gamma (1_700_002_000) -> Beta (1_700_001_000)
    // - `游玩时长` (`play_time`):   Beta (7200s)          -> Gamma (300s)          -> Alpha (60s)
    ore_nsh_bridge::set_instance_play_stats_for_test(
        uuid::Uuid::parse_str(&alpha.id)?,
        1_700_003_000,
        None,
        60,
    )?;
    ore_nsh_bridge::set_instance_play_stats_for_test(
        uuid::Uuid::parse_str(&beta.id)?,
        1_700_001_000,
        Some(1_700_005_000),
        7_200,
    )?;
    ore_nsh_bridge::set_instance_play_stats_for_test(
        uuid::Uuid::parse_str(&gamma.id)?,
        1_700_002_000,
        Some(1_700_009_000),
        300,
    )?;

    let row_y = |app: &Headless, name: &str| -> TestResult<f32> {
        Ok(press_bounds(app, &format!("label:{name}"))?.origin.y.0)
    };

    {
        let mut app = start_desktop_app()?;
        app.press("text:实例")?;
        app.settle();

        // Switch to List mode and verify default `最近游玩` order.
        app.press("label:切换到列表模式")?;
        app.settle();
        let (y_gamma, y_beta, y_alpha) = (
            row_y(&app, "Gamma 最近游玩")?,
            row_y(&app, "Beta 游玩最长")?,
            row_y(&app, "Alpha 最早游玩空")?,
        );
        assert!(
            y_gamma < y_beta && y_beta < y_alpha,
            "Default `最近游玩` sort must order Gamma < Beta < Alpha; y=({y_gamma:.1}, {y_beta:.1}, {y_alpha:.1})"
        );

        // Switch sort to `安装时间` -> Alpha < Gamma < Beta.
        app.press("label:实例排序方式")?;
        app.settle();
        app.press("text:安装时间")?;
        app.settle();
        let (y_alpha, y_gamma, y_beta) = (
            row_y(&app, "Alpha 最早游玩空")?,
            row_y(&app, "Gamma 最近游玩")?,
            row_y(&app, "Beta 游玩最长")?,
        );
        assert!(
            y_alpha < y_gamma && y_gamma < y_beta,
            "`安装时间` sort must order Alpha < Gamma < Beta; y=({y_alpha:.1}, {y_gamma:.1}, {y_beta:.1})"
        );

        // Switch sort to `游玩时长` -> Beta < Gamma < Alpha.
        app.press("label:实例排序方式")?;
        app.settle();
        app.press("text:游玩时长")?;
        app.settle();
        let (y_beta, y_gamma, y_alpha) = (
            row_y(&app, "Beta 游玩最长")?,
            row_y(&app, "Gamma 最近游玩")?,
            row_y(&app, "Alpha 最早游玩空")?,
        );
        assert!(
            y_beta < y_gamma && y_gamma < y_alpha,
            "`游玩时长` sort must order Beta < Gamma < Alpha; y=({y_beta:.1}, {y_gamma:.1}, {y_alpha:.1})"
        );
    }

    // Re-launch a brand-new desktop app instance and confirm List mode + `游玩时长` persisted.
    let mut restarted = start_desktop_app()?;
    restarted.press("text:实例")?;
    restarted.settle();
    assert!(
        restarted.screen().layout("label:切换到卡片模式")?.is_some(),
        "Saved List layout mode must persist across launcher restarts"
    );
    assert!(
        restarted.screen().layout("text:游玩时长")?.is_some(),
        "Saved `游玩时长` sort mode must persist across launcher restarts"
    );
    assert!(
        !restarted
            .screen()
            .texts()
            .iter()
            .any(|t| t.contains("全部实例")),
        "Removed instance count badge must remain absent after restart"
    );
    let (y_beta, y_gamma, y_alpha) = (
        row_y(&restarted, "Beta 游玩最长")?,
        row_y(&restarted, "Gamma 最近游玩")?,
        row_y(&restarted, "Alpha 最早游玩空")?,
    );
    assert!(
        y_beta < y_gamma && y_gamma < y_alpha,
        "Persisted `游玩时长` sort order must be restored immediately on restart; y=({y_beta:.1}, {y_gamma:.1}, {y_alpha:.1})"
    );
    Ok(())
}

fn create_vanilla_via_home_selector(app: &mut Headless) -> TestResult {
    let select_label = app
        .screen()
        .texts()
        .into_iter()
        .find(|t| t.contains("选择实例"))
        .ok_or("missing instance selector button")?;
    app.press(&format!("text:{select_label}"))?;
    app.settle();
    assert!(
        app.screen().layout("text:新建原版 Java 实例")?.is_none()
            && app.screen().layout("text:新建实例")?.is_some(),
        "InstanceSelectorDialog must expose `新建实例` instead of the removed legacy quick-create button"
    );

    // Clicking `新建实例` closes the dialog and opens the standard CreateInstanceFlow subpage.
    app.press("text:新建实例")?;
    app.settle();
    tick_ms(app, 260)?;
    assert!(
        app.screen().layout("label:自定义实例")?.is_some()
            && app.screen().layout("label:浏览整合包")?.is_some()
            && app.screen().layout("text:选择或管理游戏实例")?.is_none(),
        "Clicking `新建实例` in InstanceSelectorDialog must enter the standard CreateInstanceFlow; texts={:?}",
        app.screen().texts()
    );

    // Seed a deterministic 1.21.4 Vanilla instance, refresh via F5, and select it via InstanceSelectorDialog.
    let _ = seed_vanilla_instance("Minecraft 1.21.4", "1.21.4")?;
    app.press("text:首页")?;
    app.settle();
    app.press_keys(&["f5"])?;
    app.settle();
    app.press("text:选择实例 · Minecraft 1.21.4")?;
    app.settle();
    app.press("label:Minecraft 1.21.4")?;
    app.settle();
    tick_ms(app, 260)?;

    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("Minecraft 1.21.4")),
        "Selected instance must appear on 首页"
    );
    Ok(())
}

#[test]
fn android_landscape_instance_selector_uses_inline_footer_and_opens_create_flow() -> TestResult {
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
        right: nsh_core::prelude::px(24.0),
        bottom: nsh_core::prelude::px(24.0),
        left: nsh_core::prelude::px(44.0),
    };
    let mut app = nsh_testing::Headless::start(config)?;
    app.first_render()?;

    app.press("text:选择实例")?;
    app.settle();
    tick_ms(&mut app, 150)?;

    // 1. Mobile landscape footer renders `[关闭]` and `[新建实例]` side-by-side on one row above gesture bar.
    let close_btn = press_bounds(&app, "text:关闭")?;
    let create_btn = press_bounds(&app, "text:新建实例")?;
    let empty_title = app
        .screen()
        .layout("text:暂无可用实例")?
        .ok_or("missing empty state inside Android InstanceSelectorDialog")?
        .bounds;
    assert!(
        close_btn.origin.y.0 >= 0.0
            && close_btn.origin.y.0 + close_btn.size.height.0 <= 390.0 - 20.0,
        "Android InstanceSelectorDialog footer must sit above gesture bar, got {close_btn:?}"
    );
    assert!(
        (close_btn.origin.y.0 - create_btn.origin.y.0).abs() <= 2.0
            && close_btn.origin.x.0 + close_btn.size.width.0 <= create_btn.origin.x.0 + 1.0,
        "Android InstanceSelectorDialog must place `关闭` and `新建实例` on one horizontal row: close={close_btn:?}, create={create_btn:?}"
    );
    assert!(
        empty_title.origin.y.0 >= 44.0
            && empty_title.origin.y.0 + empty_title.size.height.0 <= close_btn.origin.y.0 - 4.0,
        "Empty state inside Android InstanceSelectorDialog must stay fully visible above inline footer: empty={empty_title:?}, footer_top={:.1}",
        close_btn.origin.y.0
    );

    // 2. Pressing `新建实例` closes the selector modal and enters standard CreateInstanceFlow.
    app.press("text:新建实例")?;
    app.settle();
    tick_ms(&mut app, 260)?;
    assert!(
        app.screen().layout("label:自定义实例")?.is_some()
            && app.screen().layout("label:浏览整合包")?.is_some()
            && app.screen().layout("text:选择或管理游戏实例")?.is_none(),
        "Pressing `新建实例` on Android InstanceSelectorDialog must navigate straight to CreateInstanceFlow; texts={:?}",
        app.screen().texts()
    );
    Ok(())
}

fn assert_home_opens_instance_detail(app: &mut Headless) -> TestResult {
    app.press("text:实例详情")?;
    app.settle();
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("返回实例列表"))
            && app
                .screen()
                .texts()
                .iter()
                .any(|t| t.contains("Minecraft 1.21.4")),
        "clicking 实例详情 on Home must open the selected instance's detail subpage"
    );
    app.press("text:返回实例列表")?;
    tick_ms(app, 200)
}

fn assert_instances_toolbar_proportions(app: &Headless) -> TestResult {
    let toggle_bounds = press_bounds(app, "label:切换到列表模式")?;
    assert!(
        toggle_bounds.origin.x.0 <= 32.0
            && (toggle_bounds.size.width.0 - 48.0).abs() <= 4.0
            && (toggle_bounds.size.height.0 - 48.0).abs() <= 4.0,
        "Top-left Card/List toggle must sit at top-left matching Bedrock 4.8rem×4.4rem square, got {toggle_bounds:?}"
    );
    assert!(
        !app.screen().texts().iter().any(|t| t.contains("全部实例")),
        "Instances toolbar must not render the removed instance count badge; texts={:?}",
        app.screen().texts()
    );
    let sort_bounds = press_bounds(app, "label:实例排序方式")?;
    assert!(
        (sort_bounds.origin.y.0 - toggle_bounds.origin.y.0).abs() <= 4.0
            && sort_bounds.size.height.0 >= 46.0
            && sort_bounds.size.height.0 <= 52.0,
        "Sort selector must align pixel-flush beside the layout toggle at standard `md` height, got {sort_bounds:?}"
    );

    let create_bounds = press_bounds(app, "text:新建实例")?;
    assert!(
        (create_bounds.size.width.0 - 256.0).abs() <= 4.0,
        "Instances top CTA must match Bedrock PlayScreen 25.6rem (256pt) width, got {:.1}pt",
        create_bounds.size.width.0
    );
    assert!(
        create_bounds.size.height.0 >= 46.0 && create_bounds.size.height.0 <= 52.0,
        "Instances top CTA must match Bedrock standard 4.4rem height (46..=52pt outer incl. focus frame), got {:.1}pt",
        create_bounds.size.height.0
    );
    assert!(
        (toggle_bounds.origin.y.0 - create_bounds.origin.y.0).abs() <= 4.0,
        "Top-left toggle (y={:.1}) and top-right CTA (y={:.1}) must align on the same header row",
        toggle_bounds.origin.y.0,
        create_bounds.origin.y.0
    );
    Ok(())
}

fn assert_redesigned_instance_card(app: &Headless) -> TestResult {
    let _card_id = app
        .screen()
        .press_target("label:Minecraft 1.21.4")?
        .ok_or("missing instance card in default Card mode")?;
    let card_bounds = press_bounds(app, "label:Minecraft 1.21.4")?;
    assert!(
        card_bounds.size.width.0 < 480.0,
        "Default Card mode on 1280px must render 3-column cards (< 480pt wide), got {:.1}pt",
        card_bounds.size.width.0
    );
    assert!(
        app.screen().layout("text:删除")?.is_none(),
        "Redesigned instance card must NOT expose a bare `删除` button on the card surface"
    );
    assert!(
        app.screen()
            .texts()
            .iter()
            .all(|t| !t.contains("instances/")
                && !t.contains("已就绪")
                && !t.contains("JE 1.21.4")),
        "Redesigned instance card must omit folder paths, `已就绪`, and redundant subtitle text"
    );
    for removed_btn in ["text:启动", "text:部署实例", "text:修复部署", "text:停止"] {
        assert!(
            app.screen().layout(removed_btn)?.is_none(),
            "Card mode instance card must NOT render removed launch button `{removed_btn}`"
        );
    }
    assert!(
        app.screen()
            .layout("label:Minecraft 1.21.4 已是首页默认")?
            .is_none()
            && app
                .screen()
                .layout("label:将 Minecraft 1.21.4 设为首页默认")?
                .is_none(),
        "Card mode instance card must NOT render removed ★ favorite/default button"
    );
    assert!(
        app.screen()
            .layout("label:Minecraft 1.21.4 更多操作")?
            .is_none()
            && app.screen().layout("text:实例详情")?.is_none(),
        "Instances page must not render the removed `⋯` menu button or bottom InputLegend bar"
    );
    Ok(())
}

fn assert_list_mode_toggle_roundtrip(app: &mut Headless) -> TestResult {
    app.press("label:切换到列表模式")?;
    app.settle();
    assert!(
        app.screen().layout("label:切换到卡片模式")?.is_some(),
        "Clicking top-left toggle must switch to List mode (`切换到卡片模式`)"
    );
    let list_row_bounds = press_bounds(app, "label:Minecraft 1.21.4")?;
    assert!(
        list_row_bounds.size.width.0 > 900.0,
        "List mode row must expand horizontally across the page (> 900pt), got {:.1}pt",
        list_row_bounds.size.width.0
    );

    app.press("label:切换到卡片模式")?;
    app.settle();
    assert!(
        app.screen().layout("label:切换到列表模式")?.is_some(),
        "Clicking top-left toggle again must return to Card mode (`切换到列表模式`)"
    );
    Ok(())
}

fn assert_overlay_preserves_button_ids(
    app: &mut Headless,
    task_id: uuid::Uuid,
    inst_uuid: uuid::Uuid,
) -> TestResult {
    let view_btn_before = app
        .screen()
        .press_target("text:查看进度")?
        .ok_or("missing `查看进度` button before speed tick")?;
    let cancel_btn_before = app
        .screen()
        .press_target("text:取消部署")?
        .ok_or("missing `取消部署` button before speed tick")?;

    ore_nsh_bridge::record_task_snapshot_for_test(make_install_snapshot(
        task_id,
        inst_uuid,
        39,
        19_500_000,
        8_500_000,
        Some(2),
        Some("guava.jar"),
        ore_domain::TaskRunState::Running,
    ))?;
    tick_ms(app, 350)?;

    assert!(
        app.screen().layout("text:正在下载 · 65%")?.is_some(),
        "Card overlay percentage must update in place to `正在下载 · 65%`"
    );
    let view_btn_after = app
        .screen()
        .press_target("text:查看进度")?
        .ok_or("missing `查看进度` button after speed tick")?;
    let cancel_btn_after = app
        .screen()
        .press_target("text:取消部署")?
        .ok_or("missing `取消部署` button after speed tick")?;
    assert_eq!(
        view_btn_before, view_btn_after,
        "`查看进度` button must keep the exact same native NodeId across speed ticks so hover never flickers"
    );
    assert_eq!(
        cancel_btn_before, cancel_btn_after,
        "`取消部署` button must keep the exact same native NodeId across speed ticks so hover never flickers"
    );
    Ok(())
}

fn assert_list_mode_installing_overlay(app: &mut Headless) -> TestResult {
    app.press("label:切换到列表模式")?;
    app.settle();
    assert!(
        app.screen().layout("text:正在下载 · 65%")?.is_some()
            && app.screen().layout("text:查看进度")?.is_some()
            && app.screen().layout("text:取消部署")?.is_some(),
        "List mode must also display full-row installing overlay"
    );
    app.press("label:切换到卡片模式")?;
    app.settle();
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn make_install_snapshot(
    task_id: uuid::Uuid,
    inst_uuid: uuid::Uuid,
    completed_items: u64,
    downloaded_bytes: u64,
    speed_bytes_per_sec: u64,
    eta_secs: Option<u64>,
    active_file: Option<&str>,
    state: ore_domain::TaskRunState,
) -> ore_domain::TaskProgressSnapshot {
    let completed = state == ore_domain::TaskRunState::Completed;
    ore_domain::TaskProgressSnapshot {
        task_id,
        instance_id: Some(inst_uuid),
        title: "部署 Minecraft 1.21.4 (1.21.4)".to_owned(),
        title_i18n: None,
        task_kind: ore_domain::TaskKind::InstallInstance,
        resource_kind: ore_domain::ResourceKind::MinecraftClient,
        phase: if completed {
            ore_domain::TaskPhase::Completed
        } else {
            ore_domain::TaskPhase::Downloading
        },
        stage: if completed {
            ore_domain::TaskStage::RegisteringRuntime
        } else {
            ore_domain::TaskStage::DownloadingLibraries
        },
        current_step_index: if completed { 4 } else { 1 },
        steps: Vec::new(),
        status_message: None,
        status_i18n: None,
        completed_items,
        total_items: 60,
        failed_items: 0,
        downloaded_bytes,
        total_bytes: 30_000_000,
        speed_bytes_per_sec,
        eta_secs,
        active_file: active_file.map(ToOwned::to_owned),
        cancellable: !completed,
        state,
    }
}
