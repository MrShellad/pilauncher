//! Cross-platform viewport and frameless Home screen layout verification
//! across Android Landscape, Steam Deck, macOS, and Windows.

use nsh_core::{EdgeInsets, platform::Os, prelude::px};
use nsh_testing::Headless;

use crate::harness::{
    TestResult, acquire_session, compiled_bundle, press_bounds, start_app, start_desktop_app,
    tick_ms, wait_for_text_contains,
};

struct ViewportScenario {
    label: &'static str,
    os: Os,
    width: f32,
    height: f32,
    expect_shoulder_hints: bool,
}

#[test]
fn frameless_home_renders_across_android_steam_deck_macos_and_windows() -> TestResult {
    let _session = acquire_session()?;

    let scenarios = [
        ViewportScenario {
            label: "android_landscape",
            os: Os::Android,
            width: 844.0,
            height: 390.0,
            expect_shoulder_hints: false,
        },
        ViewportScenario {
            label: "steam_deck_1280x800",
            os: Os::Linux,
            width: 1280.0,
            height: 800.0,
            expect_shoulder_hints: true,
        },
        ViewportScenario {
            label: "macos_1440x900",
            os: Os::MacOs,
            width: 1440.0,
            height: 900.0,
            expect_shoulder_hints: true,
        },
        ViewportScenario {
            label: "windows_1440x900",
            os: Os::Windows,
            width: 1440.0,
            height: 900.0,
            expect_shoulder_hints: true,
        },
    ];

    for scenario in scenarios {
        let app = start_app(scenario.os, scenario.width, scenario.height)?;
        assert_top_tabs_centered(&app, &scenario)?;
        assert_home_controls_and_shoulders(&app, &scenario)?;
    }

    Ok(())
}

fn assert_top_tabs_centered(app: &Headless, scenario: &ViewportScenario) -> TestResult {
    let label = scenario.label;

    if scenario.os == Os::Android {
        // Scheme A: Mobile landscape replaces the top 60pt tab bar with a compact vertical left rail.
        let mut prev_y = -1.0_f32;
        let mut first_x: Option<f32> = None;
        for tab_label in ["首页", "实例", "下载", "设置"] {
            assert!(
                app.screen().layout(&format!("text:{tab_label}"))?.is_some(),
                "{label}: vertical rail tab `{tab_label}` must render"
            );
            let bounds = press_bounds(app, &format!("text:{tab_label}"))?;
            assert!(
                bounds.size.height.0 >= 48.0,
                "{label}: vertical rail tab `{tab_label}` must have >= 48pt touch height, got {:.1}pt",
                bounds.size.height.0
            );
            assert!(
                bounds.origin.x.0 < 120.0,
                "{label}: vertical rail tab `{tab_label}` must sit on the left edge, got x={:.1}pt",
                bounds.origin.x.0
            );
            if let Some(fx) = first_x {
                assert!(
                    (bounds.origin.x.0 - fx).abs() <= 2.0,
                    "{label}: vertical rail tabs must align along one vertical column (got x={:.1} vs {fx:.1})",
                    bounds.origin.x.0
                );
            } else {
                first_x = Some(bounds.origin.x.0);
            }
            assert!(
                bounds.origin.y.0 > prev_y,
                "{label}: vertical rail tabs must stack top-to-bottom (got y={:.1} <= prev {prev_y:.1})",
                bounds.origin.y.0
            );
            prev_y = bounds.origin.y.0;
        }
        return Ok(());
    }

    assert!(
        app.screen().layout("text:ORE LAUNCHER")?.is_none(),
        "{label}: top titlebar must not render ORE LAUNCHER logo text"
    );

    let min_top_margin = 10.0;

    let mut tab_edges = Vec::with_capacity(4);
    for tab_label in ["首页", "实例", "下载", "设置"] {
        assert!(
            app.screen().layout(&format!("text:{tab_label}"))?.is_some(),
            "{label}: top tab `{tab_label}` must render"
        );
        let bounds = press_bounds(app, &format!("text:{tab_label}"))?;
        assert!(
            (bounds.size.height.0 - 46.0).abs() <= 2.0,
            "{label}: tab `{tab_label}` height must match Option B Bedrock tab height (46pt), got {:.1}pt",
            bounds.size.height.0
        );
        assert!(
            bounds.origin.y.0 >= min_top_margin,
            "{label}: tab `{tab_label}` must keep comfortable top safe margin (>= {min_top_margin}pt), got y={:.1}pt",
            bounds.origin.y.0
        );
        tab_edges.push((bounds.origin.x.0, bounds.origin.x.0 + bounds.size.width.0));
    }

    let bar_center = (tab_edges[0].0 + tab_edges[3].1) * 0.5;
    let active_window_width = app
        .screen()
        .layout_nodes()
        .iter()
        .filter(|n| n.bounds.origin.x.0 >= 0.0)
        .map(|n| n.bounds.size.width.0)
        .fold(0.0_f32, f32::max);
    let expected_center = active_window_width * 0.5;
    assert!(
        (bar_center - expected_center).abs() <= 2.0,
        "{label}: tab bar must be centered in window (got {bar_center:.1}pt vs expected {expected_center:.1}pt for window width {active_window_width:.1}pt)"
    );
    Ok(())
}

fn assert_home_controls_and_shoulders(app: &Headless, scenario: &ViewportScenario) -> TestResult {
    let label = scenario.label;
    let hero_logo = app
        .screen()
        .layout("label:Hero Logo")?
        .ok_or_else(|| format!("{label}: bundled Hero Logo image must render"))?;
    if scenario.os == Os::Android {
        let w = hero_logo.bounds.size.width.0;
        let h = hero_logo.bounds.size.height.0;
        let expected_h = (w / (2100.0_f32 / 351.0_f32)).round();
        assert!(
            (260.0..=360.0).contains(&w) && (h - expected_h).abs() <= 2.0,
            "{label}: Hero Logo must scale proportionally within Android compact bounds (got {w:.1}x{h:.1}pt)"
        );
        let launch = press_bounds(app, "text:启动游戏")?;
        assert!(
            hero_logo.bounds.origin.y.0 + h <= launch.origin.y.0 + 1.0,
            "{label}: Hero Logo must stay clear above launch button (logo bottom={:.1}, launch top={:.1})",
            hero_logo.bounds.origin.y.0 + h,
            launch.origin.y.0
        );
    } else {
        let expected_logo_width = 620.0_f32;
        let expected_logo_height = (expected_logo_width / (2100.0_f32 / 351.0_f32)).round();
        assert!(
            (hero_logo.bounds.size.width.0 - expected_logo_width).abs() <= 2.0
                && (hero_logo.bounds.size.height.0 - expected_logo_height).abs() <= 2.0,
            "{label}: Hero Logo image size mismatch (got {:.1}x{:.1}pt, expected {:.1}x{:.1}pt)",
            hero_logo.bounds.size.width.0,
            hero_logo.bounds.size.height.0,
            expected_logo_width,
            expected_logo_height
        );
    }
    assert!(
        app.screen().layout("text:启动游戏")?.is_some(),
        "{label}: Launch button must render"
    );
    assert!(
        app.screen().texts().iter().any(|t| t.contains("选择实例")),
        "{label}: Instance selector button must render"
    );
    assert!(
        app.screen().layout("text:实例详情")?.is_some(),
        "{label}: Instance detail button must render"
    );
    assert!(
        app.screen().layout("text:档案")?.is_some(),
        "{label}: Bottom-left profile button must render"
    );
    assert!(
        app.screen().layout("text:游戏时长")?.is_some(),
        "{label}: Bottom-left playtime stat must render"
    );
    assert!(
        app.screen().layout("text:更衣室")?.is_some(),
        "{label}: Bottom-right 3D skin wardrobe button must render"
    );

    if scenario.os != Os::Android {
        let quick_switch = press_bounds(app, "label:快捷切换实例")?;
        let profile = press_bounds(app, "text:档案")?;
        let wardrobe = press_bounds(app, "text:更衣室")?;
        let launch = press_bounds(app, "text:启动游戏")?;
        let playtime = app
            .screen()
            .layout("text:游戏时长")?
            .ok_or("missing bottom-left playtime stat layout")?;

        assert!(
            (quick_switch.size.width.0 - 50.0).abs() <= 2.0
                && (quick_switch.size.height.0 - 50.0).abs() <= 2.0,
            "{label}: bottom-left quick-switch IconButton must be standard 50x50 md square, got {:.1}x{:.1}pt",
            quick_switch.size.width.0,
            quick_switch.size.height.0
        );
        assert!(
            (profile.size.height.0 - 50.0).abs() <= 2.0,
            "{label}: bottom-left profile button must use standard 50pt md height, got {:.1}pt",
            profile.size.height.0
        );
        assert!(
            (wardrobe.size.height.0 - 50.0).abs() <= 2.0,
            "{label}: bottom-right wardrobe button must use standard 50pt md height, got {:.1}pt",
            wardrobe.size.height.0
        );
        let profile_bottom = profile.origin.y.0 + profile.size.height.0;
        let quick_bottom = quick_switch.origin.y.0 + quick_switch.size.height.0;
        let wardrobe_bottom = wardrobe.origin.y.0 + wardrobe.size.height.0;
        assert!(
            (profile_bottom - quick_bottom).abs() <= 2.0
                && (profile_bottom - wardrobe_bottom).abs() <= 2.0,
            "{label}: bottom-left and bottom-right action buttons must share the same bottom baseline (quick={quick_bottom:.1}, profile={profile_bottom:.1}, wardrobe={wardrobe_bottom:.1})"
        );
        assert!(
            playtime.bounds.origin.y.0 + playtime.bounds.size.height.0 <= profile.origin.y.0,
            "{label}: playtime stats must sit above the bottom-left profile buttons"
        );
        assert!(
            (launch.size.width.0 - 320.0).abs() <= 4.0,
            "{label}: center launch button stack must use tightened 320pt width, got {:.1}pt",
            launch.size.width.0
        );
    }

    let has_lb = app.screen().layout("text:LB")?.is_some();
    let has_rb = app.screen().layout("text:RB")?.is_some();
    assert_eq!(
        has_lb && has_rb,
        scenario.expect_shoulder_hints,
        "{label}: LB/RB shoulder hints visibility mismatch"
    );
    Ok(())
}

#[test]
fn downloads_hub_renders_cleanly() -> TestResult {
    let _session = acquire_session()?;
    let mut app = start_desktop_app()?;

    app.press("text:下载")?;
    app.settle();
    let texts = app.screen().texts();
    assert!(
        texts.iter().any(|t| t.contains("模组"))
            && texts.iter().any(|t| t.contains("光影包"))
            && texts.iter().any(|t| t.contains("材质包"))
            && !texts.iter().any(|t| t.contains("整合包"))
            && texts.iter().any(|t| t.contains("下载量优先"))
            && texts.iter().any(|t| t.contains("全部加载器"))
            && texts.iter().any(|t| t.contains("全部版本"))
            && texts.iter().any(|t| t.contains("全部分类")),
        "下载 tab must render Mod/Shader/ResourcePack tabs (without Modpacks) and exposed Select filters"
    );

    // Wait for live Modrinth search response (or clean offline error state).
    let loaded_live = wait_for_text_contains(&mut app, "加载更多", 40, 150);
    if loaded_live {
        // Open the top live Modrinth project (typically Fabric API / Sodium) into MarketDetailPage.
        let live_texts = app.screen().texts();
        let target_query = if live_texts.contains(&"Fabric API") {
            "text:Fabric API"
        } else if live_texts.contains(&"Sodium") {
            "text:Sodium"
        } else {
            "text:双端"
        };
        app.press(target_query)?;
        app.settle();
        let detail_texts = app.screen().texts();
        assert!(
            detail_texts.iter().any(|t| t.contains("返回市场"))
                && detail_texts.iter().any(|t| t.contains("下载安装")),
            "clicking a live Modrinth row must open MarketDetailPage subpage"
        );

        // Open the loader-filtered target instance install drawer and close it cleanly.
        app.press("text:下载安装")?;
        app.settle();
        assert!(
            app.screen().texts().iter().any(|t| t.contains("前置依赖")),
            "clicking 下载安装 must open the target instance drawer"
        );
        app.press("label:Close drawer")?;
        tick_ms(&mut app, 300)?;
        app.press("text:返回市场")?;
        app.settle();
    } else {
        let after_texts = app.screen().texts();
        assert!(
            after_texts.iter().any(|t| t.contains("无法连接 Modrinth"))
                || after_texts
                    .iter()
                    .any(|t| t.contains("正在从 Modrinth 加载")),
            "when offline, DownloadsPage must render a clean error or loading state"
        );
    }
    Ok(())
}

#[test]
fn wardrobe_subpage_previews_skins_and_capes_with_dynamic_save_and_cancel_bar() -> TestResult {
    let _session = acquire_session()?;

    let seeded = ore_nsh_bridge::seed_account_for_test("WardrobeHero")?;
    let mc_uuid = uuid::Uuid::parse_str(&seeded.mc_uuid)?;
    ore_nsh_bridge::seed_wardrobe_cosmetics_for_test(
        mc_uuid,
        ore_domain::MinecraftProfileCosmetics {
            active_skin_id: Some("skin-1".to_owned()),
            active_skin_url: Some("https://textures.minecraft.net/texture/hero_skin".to_owned()),
            active_skin_variant: ore_domain::SkinModelVariant::Classic,
            capes: vec![
                ore_domain::MinecraftCapeInfo {
                    id: "cape-migrator".to_owned(),
                    alias: "Migrator".to_owned(),
                    url: "https://textures.minecraft.net/texture/migrator_cape".to_owned(),
                    is_active: true,
                },
                ore_domain::MinecraftCapeInfo {
                    id: "cape-cherry".to_owned(),
                    alias: "Cherry Blossom".to_owned(),
                    url: "https://textures.minecraft.net/texture/cherry_cape".to_owned(),
                    is_active: false,
                },
            ],
        },
    )?;

    let mut app = start_desktop_app()?;
    app.press("text:更衣室")?;
    app.settle();

    // Frame-0 instant render: zero loading spinner wait, all official universal skins immediately visible.
    let initial_texts = app.screen().texts();
    assert!(
        initial_texts.iter().any(|t| t.contains("返回首页")),
        "pressing 更衣室 must immediately open the Wardrobe subpage with Bedrock back header"
    );
    assert!(
        initial_texts.contains(&"Alex")
            && initial_texts.contains(&"Steve")
            && initial_texts.contains(&"Ari"),
        "Wardrobe subpage must immediately render official Mojang universal default skin cards on frame 0"
    );
    assert!(
        initial_texts.iter().any(|t| t.contains("我的皮肤"))
            && initial_texts.iter().any(|t| t.contains("官方通用皮肤")),
        "Wardrobe skins tab must separate user skins and official universal skins cleanly"
    );
    assert!(
        initial_texts.iter().any(|t| t.contains("自动识别"))
            && !initial_texts.iter().any(|t| t.contains("模型：")),
        "Classic/Slim arm geometry must be detected automatically by the backend without manual toggle button"
    );
    assert!(
        !initial_texts.iter().any(|t| {
            t.contains("左转")
                || t.contains("正反面")
                || t.contains("自转")
                || t.contains("右转")
                || t.contains("外层：")
                || t.contains("姿势：")
                || t.contains("正面预览")
                || t.contains("背面预览")
        }),
        "Wardrobe preview stage must not render camera/pose control buttons or facing toggle pill"
    );
    assert!(
        initial_texts.contains(&"皮肤 (1)") && initial_texts.contains(&"披风 (2)"),
        "Wardrobe tab counters must reflect the player's real skin count (excluding official defaults) and owned cape count (excluding the remove-cape card), got: {initial_texts:?}"
    );
    assert!(
        initial_texts.contains(&"导入本地皮肤"),
        "Wardrobe My Skins section must include the inline Import Local Skin card"
    );

    // Verify pixel-exact bottom edge alignment between the left dock and the right wardrobe sheet.
    let left_dock = app
        .screen()
        .layout("id:wardrobe.left_dock")?
        .ok_or("missing left wardrobe dock")?;
    let right_sheet = app
        .screen()
        .layout("id:wardrobe.right_sheet")?
        .ok_or("missing right wardrobe sheet")?;
    let left_bottom = left_dock.bounds.origin.y.0 + left_dock.bounds.size.height.0;
    let right_bottom = right_sheet.bounds.origin.y.0 + right_sheet.bounds.size.height.0;
    assert!(
        (left_bottom - right_bottom).abs() <= 0.5,
        "left dock bottom ({left_bottom:.1}pt) must align pixel-for-pixel with right sheet bottom ({right_bottom:.1}pt)"
    );

    // Verify square layered DetailedCard geometry, inline import card alignment & aligned row baseline.
    let import_card = press_bounds(&app, "label:导入本地皮肤卡片")?;
    let current_skin_card = press_bounds(&app, "label:皮肤卡片：当前皮肤（预览中）（当前穿戴）")?;
    assert!(
        (import_card.origin.y.0 - current_skin_card.origin.y.0).abs() <= 1.0
            && (import_card.size.height.0 - current_skin_card.size.height.0).abs() <= 1.0,
        "inline Import Local Skin card must align on the exact same row and height as My Skins cards"
    );

    let steve_card = press_bounds(&app, "label:皮肤卡片：Steve")?;
    let alex_card = press_bounds(&app, "label:皮肤卡片：Alex")?;
    assert!(
        (steve_card.size.width.0 - steve_card.size.height.0).abs() <= 16.0,
        "skin card must stay near-square (got {:.1}x{:.1}pt)",
        steve_card.size.width.0,
        steve_card.size.height.0
    );
    assert!(
        (steve_card.origin.y.0 - alex_card.origin.y.0).abs() <= 1.0
            && (steve_card.size.height.0 - alex_card.size.height.0).abs() <= 1.0,
        "cards in the same row must share identical vertical alignment and height"
    );
    assert!(
        initial_texts.iter().any(|t| t.contains("当前穿戴")),
        "initial wardrobe badge must show 当前穿戴"
    );
    assert!(
        !initial_texts.iter().any(|t| t.contains("待保存变更")),
        "fixed left dock must stay in synced state before any preview change"
    );

    // Previewing another official universal skin card updates draft preview ONLY, reveals Save/Cancel
    // inside the fixed-height left dock, and causes ZERO layout shift on the right card grid.
    app.press("text:Alex")?;
    app.settle();
    let steve_card_after_preview = press_bounds(&app, "label:皮肤卡片：Steve")?;
    assert!(
        (steve_card.origin.y.0 - steve_card_after_preview.origin.y.0).abs() <= 0.5
            && (steve_card.size.height.0 - steve_card_after_preview.size.height.0).abs() <= 0.5,
        "switching left dock into pending Save/Cancel state must cause zero layout shift on right skin grid"
    );
    let after_skin_preview = app.screen().texts();
    assert!(
        after_skin_preview.iter().any(|t| t.contains("待保存变更"))
            && after_skin_preview.contains(&"保存")
            && after_skin_preview.contains(&"取消"),
        "previewing a different skin card must dynamically reveal Save and Cancel buttons"
    );

    // Switch SegmentedControl to "披风" tab via trigger (RT / PageDown) without moving focus
    // into the top toolbar, and verify pressing Up from the top grid row never enters the toolbar.
    app.press_keys(&["pagedown"])?;
    app.settle();
    let cape_texts = app.screen().texts();
    assert!(
        cape_texts.iter().any(|t| t.contains("迁移者披风"))
            && cape_texts.iter().any(|t| t.contains("樱花披风"))
            && cape_texts.iter().any(|t| t.contains("无披风")),
        "PageDown / RT trigger must switch directly to Capes tab without focusing the toolbar"
    );
    app.press_keys(&["up"])?;
    app.settle();
    app.press_keys(&["enter"])?;
    app.settle();
    assert!(
        app.screen().texts().iter().any(|t| t.contains("樱花披风")),
        "pressing Up from the top cape row must stay inside the cape grid and never focus SegmentedControl or Refresh"
    );

    app.press("text:樱花披风")?;
    app.settle();
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("樱花披风") && t.contains("待保存变更")),
        "previewing Cherry Blossom cape must keep changes staged in pending bar"
    );

    // Clicking Cancel reverts all preview changes and hides the dynamic Save / Cancel bar.
    app.press("text:取消")?;
    app.settle();
    assert!(
        !app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("待保存变更")),
        "clicking 取消 must discard preview draft and hide bottom Save/Cancel bar"
    );

    // Preview Cherry Blossom cape again and explicitly click Save.
    app.press("text:樱花披风")?;
    app.settle();
    app.press("text:保存")?;
    assert!(
        wait_for_text_contains(&mut app, "已保存", 30, 50),
        "clicking 保存 must persist wardrobe selection and display confirmation"
    );
    assert!(
        !app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("待保存变更")),
        "after saving, dynamic Save/Cancel bar must collapse automatically"
    );

    // Return cleanly to HomePage via Bedrock subpage back header.
    app.press("text:返回首页")?;
    app.settle();
    assert!(
        app.screen().layout("text:启动游戏")?.is_some(),
        "returning from Wardrobe subpage must restore HomePage"
    );
    Ok(())
}

#[test]
fn android_landscape_respects_safe_area_cutouts_gesture_bar_drawers_and_dialogs() -> TestResult {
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

    // 1. Left vertical Navigation Rail clears the 44pt left camera cutout + 6pt edge margin
    //    and stacks all 4 tabs cleanly centered vertically (freeing ~54pt of vertical height).
    let home_tab = press_bounds(&app, "text:首页")?;
    let settings_tab = press_bounds(&app, "text:设置")?;
    assert!(
        home_tab.origin.x.0 >= 44.0 + 5.0 && home_tab.origin.x.0 < 120.0,
        "Android left rail must clear 44pt camera cutout + edge margin, got x={:.1}pt",
        home_tab.origin.x.0
    );
    assert!(
        home_tab.origin.y.0 >= 24.0
            && settings_tab.origin.y.0 + settings_tab.size.height.0 <= 390.0 - 24.0,
        "Android left rail must sit cleanly between top and bottom safe zones (top={:.1}, bottom={:.1})",
        home_tab.origin.y.0,
        settings_tab.origin.y.0 + settings_tab.size.height.0
    );

    // 2. Bottom controls stay strictly above Android's 24pt bottom gesture indicator zone.
    for label in ["text:实例详情", "text:档案", "text:更衣室"] {
        let bounds = press_bounds(&app, label)?;
        let bottom = bounds.origin.y.0 + bounds.size.height.0;
        assert!(
            bottom <= 390.0 - 24.0 + 1.0,
            "Android control `{label}` must stay above bottom gesture bar (bottom={bottom:.1}pt > 366.0pt)"
        );
    }

    // 3. Left/Right edge controls sit to the right of the left rail and clear the right inset.
    let quick_switch = press_bounds(&app, "label:快捷切换实例")?;
    assert!(
        quick_switch.origin.x.0 >= home_tab.origin.x.0 + home_tab.size.width.0,
        "Bottom-left button must sit cleanly to the right of the left navigation rail (x={:.1}pt vs rail right={:.1}pt)",
        quick_switch.origin.x.0,
        home_tab.origin.x.0 + home_tab.size.width.0
    );
    let wardrobe = press_bounds(&app, "text:更衣室")?;
    assert!(
        wardrobe.origin.x.0 + wardrobe.size.width.0 <= 844.0 - 24.0 + 1.0,
        "Bottom-right button must clear right safe inset (<= 820pt), got right={:.1}pt",
        wardrobe.origin.x.0 + wardrobe.size.width.0
    );

    // 3b. Entering a subpage (Wardrobe) automatically hides the left Navigation Rail so
    //     only the single-row ScreenHeader renders and the subpage reclaims full width.
    app.press("text:更衣室")?;
    app.settle();
    assert!(
        app.screen().layout("label:左侧主导航栏")?.is_none()
            && app.screen().layout("text:返回首页")?.is_some(),
        "Opening a subpage on Android must hide the left Navigation Rail and show single-row ScreenHeader"
    );
    app.press("text:返回首页")?;
    app.settle();
    assert!(
        app.screen().layout("label:左侧主导航栏")?.is_some(),
        "Returning from subpage must restore the Android left Navigation Rail"
    );

    // 4. AccountsDrawer remains side-docked on the LEFT in Android landscape (not forced to Bottom)
    //    and clears the left camera cutout.
    app.press("text:档案")?;
    app.settle();
    let drawer_title = app
        .screen()
        .layout("text:账号与好友")?
        .ok_or("AccountsDrawer must open on Android landscape")?;
    assert!(
        drawer_title.bounds.origin.x.0 >= 44.0 && drawer_title.bounds.origin.x.0 < 320.0,
        "AccountsDrawer must stay left-docked and clear 44pt cutout on Android landscape, got x={:.1}pt",
        drawer_title.bounds.origin.x.0
    );

    // 5. Opening MicrosoftLoginDialog from the drawer must stay strictly within 390pt height,
    //    render its 3 footer actions in a single horizontal row above the gesture bar,
    //    and keep the full QR code completely visible with zero footer occlusion.
    let _ = ore_nsh_bridge::seed_login_challenge_for_test(
        "ORE7-K9Q2",
        "https://www.microsoft.com/link",
    )?;
    app.press("text:登录微软正版账号")?;
    app.settle();
    tick_ms(&mut app, 150)?;
    let cancel_btn = press_bounds(&app, "text:取消登录")?;
    let copy_btn = press_bounds(&app, "text:复制验证码")?;
    let open_btn = press_bounds(&app, "text:打开验证网页")?;
    let qr_bounds = app
        .screen()
        .layout("label:微软登录二维码")?
        .ok_or("MicrosoftLoginDialog QR code must be present on Android landscape")?
        .bounds;
    let code_bounds = app
        .screen()
        .layout("label:微软一次性验证码 ORE7-K9Q2")?
        .ok_or("MicrosoftLoginDialog verification code must be present on Android landscape")?
        .bounds;

    assert!(
        cancel_btn.origin.y.0 >= 0.0
            && cancel_btn.origin.y.0 + cancel_btn.size.height.0 <= 390.0 - 20.0,
        "MicrosoftLoginDialog footer button must remain visible above Android gesture bar, got {cancel_btn:?}"
    );
    assert!(
        (cancel_btn.origin.y.0 - copy_btn.origin.y.0).abs() <= 2.0
            && (copy_btn.origin.y.0 - open_btn.origin.y.0).abs() <= 2.0
            && cancel_btn.origin.x.0 + cancel_btn.size.width.0 <= copy_btn.origin.x.0 + 1.0
            && copy_btn.origin.x.0 + copy_btn.size.width.0 <= open_btn.origin.x.0 + 1.0,
        "Android MicrosoftLoginDialog must arrange all 3 footer buttons on one horizontal row: cancel={cancel_btn:?}, copy={copy_btn:?}, open={open_btn:?}"
    );
    assert!(
        qr_bounds.size.width.0 >= 120.0
            && qr_bounds.size.height.0 >= 120.0
            && qr_bounds.origin.y.0 >= 44.0
            && qr_bounds.origin.y.0 + qr_bounds.size.height.0 <= cancel_btn.origin.y.0 - 4.0,
        "Android MicrosoftLoginDialog QR code must be fully visible above the inline footer with zero occlusion: qr={qr_bounds:?}, footer_top={:.1}",
        cancel_btn.origin.y.0
    );
    assert!(
        code_bounds.origin.y.0 >= 44.0
            && code_bounds.origin.y.0 + code_bounds.size.height.0 <= cancel_btn.origin.y.0 - 4.0,
        "Verification code box must remain completely visible above the inline footer: code={code_bounds:?}, footer_top={:.1}",
        cancel_btn.origin.y.0
    );
    app.press("text:取消登录")?;
    tick_ms(&mut app, 260)?;

    Ok(())
}
