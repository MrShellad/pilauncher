//! Create Instance 3-step Bedrock wizard (`自定义` / `版本手风琴` / `引导器` / `实例概览`).

use nsh_testing::Headless;

use crate::harness::{
    TestResult, acquire_session, button_rect, compiled_bundle, press_bounds, start_desktop_app,
    tick_ms, wait_for_text_contains,
};

fn white_focus_ring_bounds(
    screen: &nsh_testing::Screen,
) -> Option<nsh_core::Bounds<nsh_core::Points>> {
    screen.layout_nodes().iter().find_map(|node| {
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
fn three_step_wizard_persists_neoforge_instance() -> TestResult {
    let _session = acquire_session()?;
    let mut app = start_desktop_app()?;

    app.press("text:实例")?;
    app.settle();
    let tab_y_before = app
        .screen()
        .layout("text:首页")?
        .ok_or("missing 首页 tab before opening Create Instance")?
        .bounds
        .origin
        .y
        .0;

    app.press("text:新建实例")?;
    app.settle();

    assert_source_selection_step(&mut app, tab_y_before)?;
    let v_back = assert_version_selection_step(&mut app)?;
    assert_loader_selection_step(&mut app, v_back)?;
    assert_overview_step_and_submit(&mut app, v_back)?;
    Ok(())
}

#[test]
fn choose_source_step_scales_proportionally_with_ui_scale() -> TestResult {
    let _session = acquire_session()?;

    // 1. Measure baseline geometry at 100% uiScale.
    let (h_100, chip_h_100) = {
        let mut app = start_desktop_app()?;
        app.press("text:实例")?;
        app.settle();
        app.press("text:新建实例")?;
        app.settle();
        let card_h = press_bounds(&app, "label:自定义实例")?.size.height.0;
        let chip_h = app
            .screen()
            .layout("text:NeoForge")?
            .ok_or("missing NeoForge chip at 100%")?
            .bounds
            .size
            .height
            .0;
        (card_h, chip_h)
    };

    // 2. Switch uiScale to 125% and verify both card and chip text scale proportionally.
    ore_nsh_bridge::LauncherSettings::set_ui_scale(1.25)?;
    let (h_125, chip_h_125) = {
        let mut app = start_desktop_app()?;
        app.press("text:实例")?;
        app.settle();
        app.press("text:新建实例")?;
        app.settle();
        let card = press_bounds(&app, "label:自定义实例")?;
        let modpack = press_bounds(&app, "label:浏览整合包")?;
        assert!(
            (card.origin.y.0 - modpack.origin.y.0).abs() <= 1.0
                && (card.size.width.0 - modpack.size.width.0).abs() <= 2.0,
            "At 125% uiScale on 1280x800, both Hero Cards must remain side-by-side and equal: card={card:?}, modpack={modpack:?}"
        );
        let chip_h = app
            .screen()
            .layout("text:NeoForge")?
            .ok_or("missing NeoForge chip at 125%")?
            .bounds
            .size
            .height
            .0;
        (card.size.height.0, chip_h)
    };

    assert!(
        h_125 > h_100 * 1.08 && chip_h_125 > chip_h_100 * 1.15,
        "ChooseSourceStep cards and chip typography must scale with uiScale: card {h_100:.1} -> {h_125:.1}, chip {chip_h_100:.1} -> {chip_h_125:.1}"
    );
    Ok(())
}

fn assert_source_selection_step(app: &mut Headless, tab_y_before: f32) -> TestResult {
    let home_tab = app
        .screen()
        .layout("text:首页")?
        .ok_or("Row 1 main tabs must remain visible when entering Create Instance subpage")?;
    assert!(
        (home_tab.bounds.origin.y.0 - tab_y_before).abs() <= 0.5,
        "Opening Create Instance must NOT lift or shift Row 1 titlebar tabs: before={tab_y_before:.1}pt vs after={:.1}pt",
        home_tab.bounds.origin.y.0
    );

    let choose_title = app
        .screen()
        .layout("text:新建实例")?
        .ok_or("Row 2 Bedrock ScreenHeader must display centered title `新建实例`")?;
    assert!(
        choose_title.bounds.origin.y.0 >= 62.0 && choose_title.bounds.origin.y.0 < 126.0,
        "Row 2 Bedrock ScreenHeader must dock directly beneath Row 1 titlebar, got y={:.1}pt",
        choose_title.bounds.origin.y.0
    );
    let choose_center = choose_title.bounds.origin.x.0 + choose_title.bounds.size.width.0 * 0.5;
    assert!(
        (choose_center - 640.0).abs() <= 4.0,
        "Row 2 ScreenHeader title must stay centered on window axis (640pt), got {choose_center:.1}pt"
    );
    assert!(
        app.screen().layout("text:选择实例创建方式")?.is_none()
            && app
                .screen()
                .layout("text:独立模组、存档、光影与截图目录隔离")?
                .is_none()
            && app
                .screen()
                .layout("text:自动解析清单并下载全套模组与资源依赖")?
                .is_none(),
        "Step 0 Plan B must omit the redundant top heading and card bullet lists"
    );
    for expected in [
        "自定义实例",
        "开始自定义配置",
        "浏览整合包",
        "浏览整合包市场",
        "从外部导入实例",
        "开始导入",
    ] {
        assert!(
            app.screen().layout(&format!("text:{expected}"))?.is_some(),
            "Create transition page must display `{expected}`"
        );
    }

    // Verify entering redesigned ImportInstanceView, switching to the external guide pane, and returning cleanly.
    app.press("label:从外部导入实例")?;
    app.settle();
    let import_texts = app.screen().texts();
    assert!(
        import_texts.iter().any(|t| t.contains("导入本地整合包"))
            && import_texts
                .iter()
                .any(|t| t.contains("选择本地整合包开始导入"))
            && import_texts.iter().any(|t| t.contains("选择整合包文件"))
            && !import_texts.iter().any(|t| t.contains(".pipack（专属）"))
            && import_texts
                .iter()
                .any(|t| t.contains("添加启动器或游戏目录"))
            && import_texts.iter().any(|t| t.contains("返回创建方式")),
        "Pressing 从外部导入实例 must enter redesigned ImportInstanceView without legacy format cards; texts={import_texts:?}"
    );
    app.press("label:第三方启动器 / 目录")?;
    app.settle();
    let guide_texts = app.screen().texts();
    assert!(
        guide_texts.iter().any(|t| t.contains("PCL2 / HMCL 根目录"))
            && guide_texts
                .iter()
                .any(|t| t.contains("选择启动器或游戏目录")),
        "Switching to 第三方启动器 / 目录 must render portable launcher folder guide; texts={guide_texts:?}"
    );
    app.press("text:返回创建方式")?;
    app.settle();

    // Verify balanced Plan B geometry: two equal side-by-side Hero Cards above a compact full-width import bar.
    let custom_card = press_bounds(app, "label:自定义实例")?;
    let modpack_card = press_bounds(app, "label:浏览整合包")?;
    let import_bar = press_bounds(app, "label:从外部导入实例")?;
    assert!(
        (custom_card.origin.y.0 - modpack_card.origin.y.0).abs() <= 1.0
            && (custom_card.size.width.0 - modpack_card.size.width.0).abs() <= 2.0
            && custom_card.size.height.0 >= 300.0
            && import_bar.origin.y.0 > custom_card.origin.y.0 + custom_card.size.height.0
            && import_bar.size.height.0 <= 96.0
            && (import_bar.origin.x.0 - custom_card.origin.x.0).abs() <= 2.0,
        "Plan B geometry mismatch: custom={custom_card:?}, modpack={modpack_card:?}, import={import_bar:?}"
    );

    app.press("label:浏览整合包")?;
    app.settle();
    let modpack_texts = app.screen().texts();
    assert!(
        modpack_texts.iter().any(|t| t.contains("选择整合包"))
            && modpack_texts.iter().any(|t| t.contains("返回创建方式"))
            && modpack_texts.iter().any(|t| t.contains("Modrinth"))
            && modpack_texts.iter().any(|t| t.contains("下载量优先"))
            && modpack_texts.iter().any(|t| t.contains("全部加载器"))
            && modpack_texts.iter().any(|t| t.contains("全部版本"))
            && modpack_texts.iter().any(|t| t.contains("全部分类")),
        "Pressing 浏览整合包 card must enter the live Modpack Browser inside Create Instance; texts={modpack_texts:?}"
    );
    app.press("text:返回创建方式")?;
    app.settle();
    assert!(
        app.screen().layout("label:自定义实例")?.is_some(),
        "Pressing 返回创建方式 from Modpack Browser must return cleanly to Create Instance Step 0"
    );
    Ok(())
}

fn assert_version_selection_step(app: &mut Headless) -> TestResult<(f32, f32, f32)> {
    app.press("label:自定义实例")?;
    app.settle();

    let v_back = button_rect(app, "返回创建方式")?;
    assert!(
        v_back.1 >= 62.0 && v_back.1 < 118.0,
        "Row 2 flush back segment must sit inside the second unified header row, got y={:.1}pt",
        v_back.1
    );
    let v_step_1 = app
        .screen()
        .layout("text:1. 游戏版本")?
        .ok_or("Row 2 ScreenHeader must display centered step breadcrumb on Step 1")?;
    assert!(
        v_step_1.bounds.origin.y.0 >= 62.0 && v_step_1.bounds.origin.y.0 < 118.0,
        "Step breadcrumb must live inside Row 2 ScreenHeader (not a third bar), got y={:.1}pt",
        v_step_1.bounds.origin.y.0
    );
    assert!(
        app.screen().layout("text:下一步：选择引导器")?.is_none()
            && app.screen().layout("text:下一步：实例概览")?.is_none(),
        "Version selection step must not show a top-right Next button (enter by picking a version)"
    );
    for major in ["26.4", "1.21", "1.20"] {
        assert!(
            app.screen().layout(&format!("text:{major}"))?.is_some(),
            "Left version sidebar must display major version `{major}`"
        );
    }
    assert!(
        !app.screen().texts().iter().any(|t| t.contains("系列")),
        "Version sidebar and headings must not contain `系列`"
    );
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("Minecraft 26.4.1")),
        "Right version list must initially show latest 26.4 Deep Freeze releases"
    );

    assert_accordion_bedrock_proportions(app)?;
    app.press("text:1.20")?;
    app.settle();
    if app.screen().layout("text:Minecraft 1.20.4")?.is_none() {
        app.press("text:1.20")?;
        app.settle();
    }
    app.press("text:Minecraft 1.20.4")?;
    app.settle();
    if app.screen().layout("text:返回版本选择")?.is_none() {
        if app.screen().layout("text:Minecraft 1.20.4")?.is_none() {
            app.press("text:1.20")?;
            app.settle();
        }
        app.press("text:Minecraft 1.20.4")?;
        app.settle();
    }
    Ok(v_back)
}

fn assert_accordion_bedrock_proportions(app: &Headless) -> TestResult {
    let acc_header = button_rect(app, "正式版")?;
    let first_item = button_rect(app, "Minecraft 26.4.1")?;
    assert!(
        (acc_header.0 - first_item.0).abs() <= 1.0 && (acc_header.2 - first_item.2).abs() <= 1.0,
        "Accordion ListItem must align flush and match header width: header={acc_header:?}, item={first_item:?}"
    );
    let acc_h = press_bounds(app, "text:正式版")?.size.height.0;
    let item_h = press_bounds(app, "text:Minecraft 26.4.1")?.size.height.0;
    assert!(
        (acc_h - 44.0).abs() <= 2.0,
        "Accordion header height must match Bedrock 4.4rem (44pt), got {acc_h:.1}pt"
    );
    assert!(
        item_h >= 70.0 && item_h / acc_h >= 1.55,
        "ListItem height ({item_h:.1}pt) vs Accordion header ({acc_h:.1}pt) must match Bedrock 7.2rem : 4.4rem (~1.64x)"
    );
    Ok(())
}

fn assert_loader_selection_step(app: &mut Headless, v_back: (f32, f32, f32)) -> TestResult {
    let l_back = button_rect(app, "返回版本选择")?;
    assert!(
        (v_back.0 - l_back.0).abs() <= 2.0
            && (v_back.1 - l_back.1).abs() <= 2.0
            && (v_back.2 - l_back.2).abs() <= 2.0,
        "Row 2 flush back segment must stay locked without jumping across steps: {v_back:?} vs {l_back:?}"
    );
    assert!(
        app.screen().layout("text:原版")?.is_some()
            && app.screen().layout("text:模组引导器")?.is_some(),
        "Left loader SideMenu must group loaders into two categories (`原版` and `模组引导器`)"
    );
    for loader_name in ["原版 (Vanilla)", "NeoForge", "Fabric"] {
        assert!(
            app.screen()
                .layout(&format!("label:{loader_name}"))?
                .is_some(),
            "Loader sidebar must render `{loader_name}` option"
        );
    }
    assert!(
        app.screen().texts().iter().any(|t| t.contains("Java 17")),
        "Loader step must show Java 17 requirement for MC 1.20.4"
    );
    let vanilla_intro = app
        .screen()
        .layout("text:官方纯净 Minecraft 客户端，无需额外模组引导器，稳定轻量、开箱即用。")?
        .ok_or("Vanilla right pane must show concise one-line description")?;
    assert!(
        vanilla_intro.bounds.size.height.0 <= 26.0,
        "Vanilla intro copy should fit cleanly on a single line, got height={:.1}pt",
        vanilla_intro.bounds.size.height.0
    );
    let enter_overview_btn = button_rect(app, "进入实例概览")?;
    assert!(
        enter_overview_btn.0 > 320.0 && enter_overview_btn.2 >= 420.0,
        "Vanilla single-row `进入实例概览` CTA must be a wide Bedrock full-width bar in the right pane, got {enter_overview_btn:?}"
    );

    assert_single_line_step_breadcrumb(app)?;
    assert_back_to_versions_and_pick_neoforge(app)
}

fn assert_single_line_step_breadcrumb(app: &Headless) -> TestResult {
    let mut prev_x = -1.0_f32;
    let mut base_y: Option<f32> = None;
    for step_lbl in ["1. 游戏版本", "2. 引导器", "3. 实例概览"] {
        let layout = app
            .screen()
            .layout(&format!("text:{step_lbl}"))?
            .ok_or_else(|| format!("missing step tag `{step_lbl}`"))?;
        let y = layout.bounds.origin.y.0;
        let x = layout.bounds.origin.x.0;
        if let Some(first_y) = base_y {
            assert!(
                (y - first_y).abs() <= 2.0,
                "Step breadcrumb `{step_lbl}` must stay on a single line without wrapping: y={y:.1}pt vs first_y={first_y:.1}pt"
            );
        } else {
            base_y = Some(y);
        }
        assert!(
            x > prev_x,
            "Step breadcrumb `{step_lbl}` must flow left-to-right: x={x:.1}pt <= prev_x={prev_x:.1}pt"
        );
        prev_x = x;
    }
    Ok(())
}

fn assert_back_to_versions_and_pick_neoforge(app: &mut Headless) -> TestResult {
    app.press("text:返回版本选择")?;
    app.settle();
    assert!(
        app.screen().layout("text:正式版")?.is_some(),
        "Clicking top Row 2 `返回版本选择` must navigate back to Step 1 version list"
    );
    app.press("text:Minecraft 1.20.4")?;
    app.settle();
    if app.screen().layout("label:NeoForge")?.is_none() {
        app.press("text:Minecraft 1.20.4")?;
        app.settle();
    }

    ore_nsh_bridge::seed_loader_versions_for_test(ore_app_core::LoaderVersionsCatalog {
        game_version: "1.20.4".to_owned(),
        loader_kind: ore_domain::ModLoaderKind::NeoForge,
        supported: true,
        from_cache: true,
        versions: vec![
            ore_app_core::LoaderVersionEntry {
                version: "20.4.237".to_owned(),
                stable: true,
                recommended: true,
                release_date: Some("2024-06-18".to_owned()),
                maven_version: None,
            },
            ore_app_core::LoaderVersionEntry {
                version: "20.4.223".to_owned(),
                stable: true,
                recommended: false,
                release_date: Some("2024-05-09".to_owned()),
                maven_version: None,
            },
        ],
    })
    .map_err(|e| format!("failed to seed loader versions: {e}"))?;

    app.press("label:NeoForge")?;
    let loaded = wait_for_text_contains(app, "20.4.237", 30, 25);
    assert!(
        app.screen().layout("text:进入实例概览")?.is_none(),
        "Selecting a mod loader must replace the Vanilla CTA with the loader version list"
    );
    assert!(
        loaded,
        "Selecting NeoForge must list compatible NeoForge versions in the right pane"
    );

    app.press("text:NeoForge 20.4.223")?;
    app.settle();
    Ok(())
}

fn assert_overview_step_and_submit(app: &mut Headless, v_back: (f32, f32, f32)) -> TestResult {
    let o_back = button_rect(app, "返回引导器选择")?;
    let o_right = button_rect(app, "确认创建实例")?;
    assert!(
        (v_back.0 - o_back.0).abs() <= 2.0 && (v_back.2 - o_back.2).abs() <= 2.0,
        "Overview flush back segment must match locked alignment: {v_back:?} vs {o_back:?}"
    );
    assert!(
        o_right.1 >= 62.0 && o_right.1 < 118.0 && o_right.0 + o_right.2 > 1200.0,
        "Overview flush confirm segment must span cleanly inside Row 2, got {o_right:?}"
    );

    assert_overview_columns_and_fields(app)?;

    app.press("text:确认创建实例")?;
    app.settle();
    assert!(
        app.screen().layout("label:返回引导器版本")?.is_none()
            && app.screen().layout("text:首页")?.is_some(),
        "Finishing Create Instance must collapse Row 2 ScreenHeader and keep Row 1 main Tabs bar"
    );
    let after_create_texts = app.screen().texts();
    assert!(
        after_create_texts
            .iter()
            .any(|t| t.contains("Minecraft 1.20.4 NeoForge"))
            && after_create_texts
                .iter()
                .any(|t| t.contains("1.20.4 · NeoForge")),
        "Newly created instance must persist to SQLite and render in 实例 list; texts={after_create_texts:?}"
    );
    assert!(
        ore_nsh_bridge::LauncherInstances::list()?
            .iter()
            .any(|inst| {
                inst.slug == "minecraft-1.20.4-neoforge"
                    && inst.loader_version.as_deref() == Some("20.4.223")
            }),
        "Custom folder name slug and selected loader version must persist in SQLite"
    );
    Ok(())
}

fn assert_overview_columns_and_fields(app: &Headless) -> TestResult {
    let info_bounds = app
        .screen()
        .layout("text:当前实例信息")?
        .ok_or("Overview left column must show 当前实例信息")?;
    let edit_bounds = app
        .screen()
        .layout("text:编辑实例配置")?
        .ok_or("Overview right column must show 编辑实例配置")?;
    assert!(
        info_bounds.bounds.origin.x.0 < edit_bounds.bounds.origin.x.0,
        "Overview must use left-info ({:.1}pt) / right-edit ({:.1}pt) two-column layout",
        info_bounds.bounds.origin.x.0,
        edit_bounds.bounds.origin.x.0
    );
    assert!(
        app.screen().layout("text:实例名称")?.is_some()
            && app.screen().layout("text:文件夹名称")?.is_some()
            && app.screen().layout("text:最大内存分配 (Xmx)")?.is_none(),
        "Overview must expose name/folder inputs and omit per-instance Xmx override"
    );
    assert!(
        app.screen().texts().iter().any(|t| t.contains("跟随全局"))
            && app
                .screen()
                .texts()
                .iter()
                .any(|t| t.contains("NeoForge 20.4.223")),
        "Overview left summary must show global memory inheritance and selected loader version"
    );

    let dir_label = app
        .screen()
        .layout("text:隔离目录")?
        .ok_or("missing 隔离目录 label")?;
    let dir_value = app
        .screen()
        .layout("text:instances/minecraft-1.20.4-neoforge/")?
        .ok_or("missing 隔离目录 value")?;
    assert!(
        dir_value.bounds.origin.x.0
            >= dir_label.bounds.origin.x.0 + dir_label.bounds.size.width.0 - 1.0,
        "StatItem value must never overlap its left label: label={:?}, value={:?}",
        dir_label.bounds,
        dir_value.bounds
    );
    assert!(
        dir_value.bounds.origin.x.0 + dir_value.bounds.size.width.0
            <= edit_bounds.bounds.origin.x.0,
        "StatItem value must never overflow into the right column: value={:?}, right_col_x={:.1}",
        dir_value.bounds,
        edit_bounds.bounds.origin.x.0
    );
    Ok(())
}

#[test]
fn import_view_follows_two_pane_vertical_focus_without_jumping() -> TestResult {
    let _session = acquire_session()?;
    let mut app = start_desktop_app()?;

    app.press("text:实例")?;
    app.settle();
    app.press("text:新建实例")?;
    app.settle();
    app.press("label:从外部导入实例")?;
    app.settle();
    tick_ms(&mut app, 60)?;

    let nav_local_bounds = press_bounds(&app, "label:本地整合包文件")?;
    let nav_guide_bounds = press_bounds(&app, "label:第三方启动器 / 目录")?;

    // 1. Pressing Down in the left sidebar steps strictly vertically inside sidebar (never jumping right).
    app.press_keys(&["down"])?;
    app.settle();
    tick_ms(&mut app, 40)?;
    let ring_after_down = white_focus_ring_bounds(app.screen())
        .ok_or("Down key must show white focus ring on 第三方启动器 / 目录")?;
    assert!(
        bounds_overlap(ring_after_down, nav_guide_bounds) && ring_after_down.origin.x.0 < 380.0,
        "Down from 本地整合包文件 must land strictly on 第三方启动器 / 目录 in left sidebar: ring={ring_after_down:?}, expected={nav_guide_bounds:?}"
    );

    // 2. Activate 第三方启动器 / 目录 via Enter, then press Right to enter the right pane cleanly.
    app.press_keys(&["enter"])?;
    app.settle();
    tick_ms(&mut app, 40)?;
    let guide_pick_bounds = press_bounds(&app, "text:选择启动器或游戏目录")?;

    app.press_keys(&["right"])?;
    app.settle();
    tick_ms(&mut app, 40)?;
    let ring_in_right = white_focus_ring_bounds(app.screen())
        .ok_or("Right from left sidebar must focus topmost control in right pane")?;
    assert!(
        bounds_overlap(ring_in_right, guide_pick_bounds) && ring_in_right.origin.x.0 >= 360.0,
        "Right from sidebar must land on 选择启动器或游戏目录 in right pane: ring={ring_in_right:?}, expected={guide_pick_bounds:?}"
    );

    // 3. Pressing Up/Down inside right pane must clamp inside right pane (NEVER jump back to left sidebar).
    app.press_keys(&["up"])?;
    app.settle();
    tick_ms(&mut app, 40)?;
    let ring_clamped_up = white_focus_ring_bounds(app.screen())
        .ok_or("Up at top of right pane must preserve focus ring")?;
    assert!(
        ring_clamped_up.origin.x.0 >= 360.0 && bounds_overlap(ring_clamped_up, guide_pick_bounds),
        "Up in right pane must never jump to left sidebar: ring={ring_clamped_up:?}"
    );

    // 4. Pressing Left at left boundary of right pane returns cleanly to active left sidebar item.
    app.press_keys(&["left"])?;
    app.settle();
    tick_ms(&mut app, 40)?;
    let ring_returned_left = white_focus_ring_bounds(app.screen())
        .ok_or("Left at right-pane boundary must return focus to left sidebar")?;
    assert!(
        bounds_overlap(ring_returned_left, nav_guide_bounds),
        "Left from right pane must return to active 第三方启动器 / 目录 item: ring={ring_returned_left:?}"
    );

    // 5. Re-enter right pane, press Escape once -> returns to sidebar; press Escape again -> exits ImportView.
    app.press_keys(&["right"])?;
    app.settle();
    tick_ms(&mut app, 40)?;
    app.press_keys(&["escape"])?;
    app.settle();
    tick_ms(&mut app, 40)?;
    let ring_after_esc1 = white_focus_ring_bounds(app.screen())
        .ok_or("First Escape from right pane must focus active sidebar item")?;
    assert!(
        bounds_overlap(ring_after_esc1, nav_guide_bounds)
            || bounds_overlap(ring_after_esc1, nav_local_bounds),
        "First Escape from right pane must return focus to left sidebar instead of exiting: ring={ring_after_esc1:?}"
    );

    app.press_keys(&["escape"])?;
    app.settle();
    tick_ms(&mut app, 60)?;
    assert!(
        app.screen().layout("label:自定义实例")?.is_some(),
        "Second Escape from left sidebar must exit ImportInstanceView back to ChooseSourceStep"
    );
    Ok(())
}

#[test]
fn android_landscape_local_pack_import_hides_format_cards_and_keeps_title_single_line() -> TestResult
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
        right: nsh_core::prelude::px(24.0),
        bottom: nsh_core::prelude::px(24.0),
        left: nsh_core::prelude::px(44.0),
    };
    let mut app = nsh_testing::Headless::start(config)?;
    app.first_render()?;

    app.press("text:实例")?;
    app.settle();
    app.press("text:新建实例")?;
    app.settle();
    app.press("label:从外部导入实例")?;
    app.settle();

    let texts = app.screen().texts();
    assert!(
        !texts.iter().any(|t| t.contains(".pipack（专属）"))
            && !texts.iter().any(|t| t.contains(".mrpack / CurseForge"))
            && !texts.iter().any(|t| t.contains("MultiMC / Prism / MCBBS")),
        "LocalPackPane must omit the removed bottom format capability cards; texts={texts:?}"
    );

    let title_bounds = app
        .screen()
        .layout("text:选择本地整合包开始导入")?
        .ok_or("missing LocalPackPane empty title `选择本地整合包开始导入`")?
        .bounds;
    assert!(
        title_bounds.size.height.0 <= 26.0,
        "LocalPackPane empty title must stay strictly single-line on Android landscape (<= 26pt), got {title_bounds:?}"
    );

    Ok(())
}
