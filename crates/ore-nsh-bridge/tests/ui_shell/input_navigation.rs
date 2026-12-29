//! End-to-end headless verification of keyboard keymap navigation, 2D spatial focus
//! activation, modal FocusScope back dismissal, and dynamic `InputLegend` appearance.

use crate::harness::{
    TestResult, acquire_session, seed_vanilla_instance, start_desktop_app, tick_ms,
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

fn has_white_focus_ring(screen: &nsh_testing::Screen) -> bool {
    white_focus_ring_bounds(screen).is_some()
}

#[test]
fn keyboard_shortcuts_switch_tabs_toggle_task_drawer_and_show_dynamic_legend() -> TestResult {
    let _session = acquire_session()?;
    let mut app = start_desktop_app()?;

    // Idle pointer desktop state keeps HomePage backdrop clean (legend appears upon key/pad input).
    assert!(
        app.screen().layout("label:当前可用快捷键提示栏")?.is_none(),
        "HomePage idle desktop state should keep InputLegend hidden until keyboard or gamepad input"
    );

    // Clicking top tabs, side menu items, and controls with the mouse must NEVER illuminate `#FFFFFF` focus rings.
    app.press("text:设置")?;
    app.settle();
    app.press("label:外观与显示")?;
    app.settle();
    app.press("text:浅色")?;
    app.settle();
    assert!(
        !has_white_focus_ring(app.screen()),
        "Mouse clicking Tabs, SideMenuItem, and SegmentedControl must NEVER illuminate a #FFFFFF focus ring"
    );
    app.press("text:深色 OreUI")?;
    app.settle();
    app.press("text:首页")?;
    app.settle();
    assert!(
        !has_white_focus_ring(app.screen()),
        "Returning to 首页 via mouse click must keep #FFFFFF focus rings hidden"
    );

    // Pressing directional navigation activates keyboard modality, reveals InputLegend,
    // AND illuminates the actual 2px `#FFFFFF` white focus ring on `启动游戏`.
    app.press_keys(&["down"])?;
    app.settle();
    tick_ms(&mut app, 50)?;
    assert!(
        app.screen().layout("label:当前可用快捷键提示栏")?.is_some(),
        "Directional keyboard navigation must reveal context-aware InputLegend"
    );
    assert!(
        has_white_focus_ring(app.screen()),
        "Keyboard `down` on HomePage must illuminate a real 2px `#FFFFFF` OreUI Focus Ring"
    );

    // Switching back to mouse control (hover motion or mouse click) must immediately dismiss
    // the keyboard focus ring, and pressing `down` or native gamepad input must restore it.
    app.hover("text:启动游戏")?;
    app.hover("text:更衣室")?;
    app.settle();
    tick_ms(&mut app, 50)?;
    assert!(
        !has_white_focus_ring(app.screen()),
        "Moving the mouse back into pointer control must dismiss the `#FFFFFF` keyboard focus ring"
    );
    app.press_keys(&["down"])?;
    app.settle();
    tick_ms(&mut app, 50)?;
    assert!(
        has_white_focus_ring(app.screen()),
        "Pressing keyboard `down` after mouse movement must cleanly restore the `#FFFFFF` focus ring"
    );

    // Clicking a button with the mouse while keyboard focus is active must NOT leave a white focus ring.
    app.press("text:选择实例")?;
    app.settle();
    tick_ms(&mut app, 120)?;
    assert!(
        !has_white_focus_ring(app.screen()),
        "Opening a dialog via mouse click must NOT illuminate a #FFFFFF focus ring"
    );
    app.press("text:关闭")?;
    app.settle();
    tick_ms(&mut app, 250)?;
    assert!(
        !has_white_focus_ring(app.screen()),
        "Closing a dialog via mouse click must NOT illuminate a #FFFFFF focus ring"
    );

    // Native gamepad input right after mouse clicking MUST still illuminate the `#FFFFFF` focus ring,
    // and clicking again with the mouse MUST immediately extinguish it.
    ore_nsh_bridge::inject_gamepad_action_for_test(
        ore_domain::NavAction::Down,
        ore_domain::GamepadGlyphStyle::Xbox,
        Some("Xbox Wireless Controller".to_owned()),
    );
    tick_ms(&mut app, 100)?;
    assert!(
        has_white_focus_ring(app.screen()),
        "Native gamepad input after mouse click must illuminate the `#FFFFFF` focus ring"
    );
    app.press("text:更衣室")?;
    app.settle();
    tick_ms(&mut app, 120)?;
    assert!(
        !has_white_focus_ring(app.screen()),
        "Mouse clicking after gamepad focus must immediately extinguish the `#FFFFFF` focus ring"
    );
    app.press("text:返回首页")?;
    app.settle();
    tick_ms(&mut app, 250)?;

    // Re-enter keyboard mode on HomePage so subsequent `down` -> `down` -> `enter` tests pure keyboard flow.
    app.press_keys(&["down"])?;
    app.settle();
    tick_ms(&mut app, 50)?;

    // Pressing `down` again spatially advances native NSH focus from `启动游戏` to `选择实例`,
    // and pressing `enter` natively activates the focused button to open `InstanceSelectorDialog`.
    app.press_keys(&["down"])?;
    app.settle();
    tick_ms(&mut app, 50)?;
    app.press_keys(&["enter"])?;
    app.settle();
    tick_ms(&mut app, 150)?;
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("选择或管理游戏实例")),
        "Keyboard `down` -> `down` -> `enter` on HomePage must move native focus to `选择实例` and open the instance selector dialog"
    );
    app.press_keys(&["escape"])?;
    app.settle();
    tick_ms(&mut app, 250)?;
    assert!(
        !app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("选择或管理游戏实例")),
        "`escape` must dismiss the keyboard-opened instance selector dialog cleanly"
    );

    // `]` / `ctrl+tab` cycles top-level tabs cleanly from 首页 -> 实例 -> 下载 -> 设置 -> 首页.
    app.press_keys(&["]"])?;
    app.settle();
    assert!(
        app.screen().texts().iter().any(|t| t.contains("新建实例")),
        "`]` shortcut must switch from 首页 to 实例 page"
    );

    app.press_keys(&["mod+4"])?;
    app.settle();
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("语言与启动")),
        "`mod+4` shortcut must jump directly to 设置 page"
    );

    app.press_keys(&["mod+1"])?;
    app.settle();
    assert!(
        app.screen().layout("text:启动游戏")?.is_some(),
        "`mod+1` shortcut must jump back to 首页"
    );

    // `mod+j` opens global TaskDrawer, and `escape` closes it cleanly.
    app.press_keys(&["mod+j"])?;
    app.settle();
    assert!(
        app.screen().layout("text:队列空闲")?.is_some(),
        "`mod+j` shortcut must open the global Task Manager drawer"
    );

    // While a modal drawer FocusScope has `trap: true`, `]` must NOT switch underlying tabs.
    app.press_keys(&["]"])?;
    app.settle();
    assert!(
        app.screen().layout("text:队列空闲")?.is_some(),
        "Trapped drawer FocusScope must block underlying tab cycling"
    );

    app.press_keys(&["escape"])?;
    tick_ms(&mut app, 350)?;
    assert!(
        app.screen().layout("text:队列空闲")?.is_none()
            && app.screen().layout("text:启动游戏")?.is_some(),
        "`escape` must dismiss the Task Manager drawer and stay on 首页"
    );

    Ok(())
}

#[test]
fn native_gamepad_bridge_dispatches_actions_and_switches_playstation_legend_glyphs() -> TestResult {
    let _session = acquire_session()?;
    let mut app = start_desktop_app()?;

    // Inject PlayStation controller R1 (`TabNext`) through the real Rust `OreInputService` -> `LauncherInput.pollState()` bridge.
    ore_nsh_bridge::inject_gamepad_action_for_test(
        ore_domain::NavAction::TabNext,
        ore_domain::GamepadGlyphStyle::PlayStation,
        Some("Sony DualSense Wireless Controller".to_owned()),
    );
    tick_ms(&mut app, 80)?;

    assert!(
        app.screen().texts().iter().any(|t| t.contains("新建实例")),
        "Native gamepad R1 (`TabNext`) must cycle from 首页 to 实例 page"
    );
    assert!(
        app.screen().layout("label:当前可用快捷键提示栏")?.is_some()
            && app.screen().layout("text:✕")?.is_some(),
        "PlayStation gamepad input must reveal InputLegend with PlayStation Cross (`✕`) glyphs"
    );

    // Native gamepad `ToggleTasks` (`Share` on PlayStation / `View` on Xbox & Steam Deck) opens and closes TaskDrawer.
    ore_nsh_bridge::inject_gamepad_action_for_test(
        ore_domain::NavAction::ToggleTasks,
        ore_domain::GamepadGlyphStyle::PlayStation,
        Some("Sony DualSense Wireless Controller".to_owned()),
    );
    tick_ms(&mut app, 80)?;
    assert!(
        app.screen().layout("text:队列空闲")?.is_some(),
        "Native gamepad `ToggleTasks` (`Share`/`View`) must open the global TaskDrawer"
    );

    ore_nsh_bridge::inject_gamepad_action_for_test(
        ore_domain::NavAction::ToggleTasks,
        ore_domain::GamepadGlyphStyle::PlayStation,
        Some("Sony DualSense Wireless Controller".to_owned()),
    );
    tick_ms(&mut app, 80)?;
    tick_ms(&mut app, 280)?;
    assert!(
        app.screen().layout("text:队列空闲")?.is_none(),
        "Pressing native gamepad `ToggleTasks` again must close TaskDrawer cleanly"
    );

    Ok(())
}

#[test]
fn gamepad_slider_adjust_lock_mode_and_destructive_dialog_trap_work_end_to_end() -> TestResult {
    let _session = acquire_session()?;
    let mut app = start_desktop_app()?;

    // Navigate directly to Settings, then use pure gamepad navigation to select `外观与显示`
    // (`Down` wakes focus on `通用`, second `Down` moves to `外观与显示`, `Confirm` selects it).
    app.press_keys(&["mod+4"])?;
    app.settle();
    for action in [
        ore_domain::NavAction::Down,
        ore_domain::NavAction::Down,
        ore_domain::NavAction::Confirm,
    ] {
        ore_nsh_bridge::inject_gamepad_action_for_test(
            action,
            ore_domain::GamepadGlyphStyle::Xbox,
            Some("Xbox Wireless Controller".to_owned()),
        );
        tick_ms(&mut app, 100)?;
    }
    assert!(
        app.screen().texts().iter().any(|t| t.contains("100%")),
        "Pure gamepad navigation to 外观与显示 should show 100% UI scale"
    );

    // Move spatial focus from the sidebar item rightward onto the UI Scale slider (`useSliderFocus`):
    // 1) Bottom triggers (`RT` = ScrollDown, `LT` = ScrollUp) must adjust the Slider directly
    //    WITHOUT moving focus away from the Slider (even across ThemeProvider ui_scale remounts!).
    ore_nsh_bridge::inject_gamepad_action_for_test(
        ore_domain::NavAction::Right,
        ore_domain::GamepadGlyphStyle::Xbox,
        Some("Xbox Wireless Controller".to_owned()),
    );
    tick_ms(&mut app, 100)?;
    assert!(
        app.screen().texts().iter().any(|t| t.contains("减小"))
            && app.screen().texts().iter().any(|t| t.contains("增大")),
        "Focused Slider must show LT 减小 / RT 增大 trigger hints in InputLegend"
    );
    ore_nsh_bridge::inject_gamepad_action_for_test(
        ore_domain::NavAction::ScrollDown,
        ore_domain::GamepadGlyphStyle::Xbox,
        Some("Xbox Wireless Controller".to_owned()),
    );
    tick_ms(&mut app, 100)?;
    assert!(
        app.screen().texts().iter().any(|t| t.contains("110%")),
        "Pressing RT (ScrollDown) on focused UI Scale Slider must step directly from 100% to 110%"
    );
    ore_nsh_bridge::inject_gamepad_action_for_test(
        ore_domain::NavAction::ScrollUp,
        ore_domain::GamepadGlyphStyle::Xbox,
        Some("Xbox Wireless Controller".to_owned()),
    );
    tick_ms(&mut app, 100)?;
    assert!(
        app.screen().texts().iter().any(|t| t.contains("100%")),
        "Pressing LT (ScrollUp) on focused UI Scale Slider must step back to 100% without losing Slider focus"
    );

    // 2) Pressing gamepad Confirm on the still-focused Slider also enters console adjust lock-mode.
    ore_nsh_bridge::inject_gamepad_action_for_test(
        ore_domain::NavAction::Confirm,
        ore_domain::GamepadGlyphStyle::Xbox,
        Some("Xbox Wireless Controller".to_owned()),
    );
    tick_ms(&mut app, 100)?;
    assert!(
        app.screen().texts().iter().any(|t| t.contains("调节数值")),
        "Confirming a focused Slider via gamepad must enter adjust lock-mode and update InputLegend"
    );

    // Pressing Right in adjust mode increments UI scale across discrete presets:
    // 100% -> 110% -> 125% -> 175%, and stepping Left returns through 125% -> 110% -> 100% -> 80%.
    for expected in ["110%", "125%", "175%"] {
        ore_nsh_bridge::inject_gamepad_action_for_test(
            ore_domain::NavAction::Right,
            ore_domain::GamepadGlyphStyle::Xbox,
            Some("Xbox Wireless Controller".to_owned()),
        );
        tick_ms(&mut app, 80)?;
        assert!(
            app.screen().texts().iter().any(|t| t.contains(expected)),
            "Gamepad Right in Slider adjust mode must step UI scale to {expected}"
        );
    }
    for expected in ["125%", "110%", "100%", "80%"] {
        ore_nsh_bridge::inject_gamepad_action_for_test(
            ore_domain::NavAction::Left,
            ore_domain::GamepadGlyphStyle::Xbox,
            Some("Xbox Wireless Controller".to_owned()),
        );
        tick_ms(&mut app, 80)?;
        assert!(
            app.screen().texts().iter().any(|t| t.contains(expected)),
            "Gamepad Left in Slider adjust mode must step UI scale to {expected}"
        );
    }

    // Pressing Back exits adjust mode cleanly while staying on Settings page.
    ore_nsh_bridge::inject_gamepad_action_for_test(
        ore_domain::NavAction::Back,
        ore_domain::GamepadGlyphStyle::Xbox,
        Some("Xbox Wireless Controller".to_owned()),
    );
    tick_ms(&mut app, 80)?;
    assert!(
        !app.screen().texts().iter().any(|t| t.contains("调节数值")),
        "Gamepad Back must exit Slider adjust lock-mode"
    );

    // Switch to 存储与数据 and trigger destructive Clear Cache dialog (`trap: true`, default focus on Cancel).
    app.press("label:存储与数据")?;
    app.settle();
    app.press("text:清理下载临时文件与元数据缓存")?;
    tick_ms(&mut app, 120)?;
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("确认清理缓存")),
        "Clicking Clear Cache must open the confirmation dialog"
    );

    // While trapped in the confirmation dialog, `]` must NOT switch top-level tabs away from Settings.
    app.press_keys(&["]"])?;
    app.settle();
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("确认清理缓存")),
        "Trapped destructive dialog must block underlying top-level tab switching"
    );

    // Pressing Back (`B` / `Escape`) closes the confirmation dialog safely.
    app.press_keys(&["escape"])?;
    tick_ms(&mut app, 250)?;
    assert!(
        !app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("确认清理缓存")),
        "Escape must dismiss the destructive confirmation dialog cleanly"
    );

    Ok(())
}

#[test]
fn instance_selector_reuses_list_mode_rows_and_navigates_with_keyboard_focus() -> TestResult {
    let _session = acquire_session()?;
    let _first = seed_vanilla_instance("Alpha Survival", "1.21.4")?;
    let _second = seed_vanilla_instance("Beta Creative", "1.21.4")?;
    let mut app = start_desktop_app()?;
    let home_texts_before = app.screen().texts();
    let expected_next_instance = if home_texts_before
        .iter()
        .any(|t| t.contains("选择实例 · Alpha Survival"))
    {
        "Beta Creative"
    } else {
        "Alpha Survival"
    };

    // Open InstanceSelectorDialog via pure keyboard (`down` -> `down` -> `enter`).
    app.press_keys(&["down"])?;
    app.settle();
    tick_ms(&mut app, 50)?;
    app.press_keys(&["down"])?;
    app.settle();
    tick_ms(&mut app, 50)?;
    app.press_keys(&["enter"])?;
    app.settle();
    tick_ms(&mut app, 180)?;

    // Must reuse the Bedrock list-mode row format (`1.21.4 · 原版`), never show a bare `删除` button.
    let texts = app.screen().texts();
    assert!(
        texts.iter().any(|t| t.contains("选择或管理游戏实例"))
            && texts.iter().any(|t| t.contains("1.21.4 · 原版"))
            && app.screen().layout("text:删除")?.is_none(),
        "InstanceSelectorDialog must reuse Bedrock list-mode rows without bare `删除` buttons; texts={texts:?}"
    );

    // Must illuminate a 2px `#FFFFFF` focus ring inside the modal upon opening in keyboard mode.
    let has_white_ring = |screen: &nsh_testing::Screen| -> bool {
        screen.layout_nodes().iter().any(|node| {
            screen
                .view_style(&format!("view:{}", node.id))
                .ok()
                .flatten()
                .is_some_and(|st| st.border_colors.iter().all(|&c| c == 0xFFFF_FFFF))
        })
    };
    assert!(
        has_white_ring(app.screen()),
        "Opening InstanceSelectorDialog in keyboard mode must illuminate the #FFFFFF focus ring on the active instance row"
    );

    // Move focus down to the second instance row and press Enter to select it and close the modal.
    app.press_keys(&["down"])?;
    app.settle();
    tick_ms(&mut app, 80)?;
    app.press_keys(&["enter"])?;
    app.settle();
    tick_ms(&mut app, 250)?;

    let after_texts = app.screen().texts();
    assert!(
        !after_texts.iter().any(|t| t.contains("选择或管理游戏实例"))
            && after_texts
                .iter()
                .any(|t| t.contains(&format!("选择实例 · {expected_next_instance}"))),
        "Keyboard `down` + `enter` inside InstanceSelectorDialog must select `{expected_next_instance}` and close modal; texts={after_texts:?}"
    );

    Ok(())
}

#[test]
fn settings_two_pane_focus_switches_segments_selects_and_dialogs_end_to_end() -> TestResult {
    let _session = acquire_session()?;
    let mut app = start_desktop_app()?;

    // 1. Mouse clicking a Switch in Settings must NEVER illuminate a `#FFFFFF` focus ring.
    app.press("text:设置")?;
    app.settle();
    app.press("label:默认显示快照版")?;
    app.settle();
    assert!(
        !has_white_focus_ring(app.screen()),
        "Mouse clicking a Settings Switch must NEVER illuminate a #FFFFFF focus ring"
    );
    // Reset show_snapshots back to false via click so keyboard/gamepad toggle is deterministic.
    app.press("label:默认显示快照版")?;
    app.settle();

    // 2. Pure gamepad & keyboard navigation:
    //    Pressing Right ONCE immediately after entering Settings (without needing a prior Down wake)
    //    must jump straight to the topmost control in the right pane (`界面语言` SegmentedControl).
    let send_pad = |app: &mut nsh_testing::Headless, action: ore_domain::NavAction| -> TestResult {
        ore_nsh_bridge::inject_gamepad_action_for_test(
            action,
            ore_domain::GamepadGlyphStyle::Xbox,
            Some("Xbox Wireless Controller".to_owned()),
        );
        tick_ms(app, 90)
    };

    send_pad(&mut app, ore_domain::NavAction::Right)?; // single Right immediately enters topmost right-pane item (`界面语言`)
    let seg_ring = white_focus_ring_bounds(app.screen())
        .ok_or("Single Right press in Settings must illuminate #FFFFFF focus ring on topmost right-pane control")?;
    assert!(
        seg_ring.size.width.0 >= 300.0,
        "Group-focused SegmentedControl #FFFFFF focus ring must wrap the full bar (>= 300pt), got {:.1}pt",
        seg_ring.size.width.0
    );
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("返回分类栏")),
        "Single Right press into Settings right pane must update InputLegend to `返回分类栏`; texts={:?}",
        app.screen().texts()
    );
    assert!(
        app.screen().texts().iter().any(|t| t.contains("LT"))
            && app.screen().texts().iter().any(|t| t.contains("RT"))
            && app.screen().texts().iter().any(|t| t.contains("上一项"))
            && app.screen().texts().iter().any(|t| t.contains("下一项")),
        "Focusing a SegmentedControl via gamepad must display LT/RT trigger hints in InputLegend; texts={:?}",
        app.screen().texts()
    );

    // Pressing Right again on a single-row SegmentedControl must stay pinned on the same control (no sideways jump).
    send_pad(&mut app, ore_domain::NavAction::Right)?;
    let seg_ring_after_right = white_focus_ring_bounds(app.screen())
        .ok_or("Focus ring must remain on SegmentedControl after Right press")?;
    assert!(
        (seg_ring_after_right.origin.y.0 - seg_ring.origin.y.0).abs() <= 1.0
            && (seg_ring_after_right.origin.x.0 - seg_ring.origin.x.0).abs() <= 1.0,
        "Pressing Right on a trigger-controlled SegmentedControl must not jump focus sideways or vertically"
    );

    // Pressing Left from a right-pane single-column row returns cleanly to the active sidebar item,
    // and pressing Right once jumps straight back to the topmost right-pane setting (`界面语言`).
    send_pad(&mut app, ore_domain::NavAction::Left)?;
    assert!(
        app.screen().texts().iter().any(|t| t.contains("确认分类")),
        "Pressing Left from a right-pane row must return cleanly to the left sidebar"
    );
    send_pad(&mut app, ore_domain::NavAction::Right)?;
    let seg_ring_reenter = white_focus_ring_bounds(app.screen())
        .ok_or("Re-entering right pane via single Right must focus topmost setting")?;
    assert!(
        (seg_ring_reenter.origin.y.0 - seg_ring.origin.y.0).abs() <= 1.0,
        "Re-entering right pane via Right must always land on the topmost setting row"
    );

    // Bottom triggers (`RT` = ScrollDown, `LT` = ScrollUp) switch the focused SegmentedControl immediately
    // (default locale starts at `zh-CN` -> index 1 of `[system, zh-CN, en]`).
    assert_eq!(ore_nsh_bridge::LauncherSettings::load()?.locale, "zh-CN");
    send_pad(&mut app, ore_domain::NavAction::ScrollDown)?;
    assert_eq!(
        ore_nsh_bridge::LauncherSettings::load()?.locale,
        "en",
        "Pressing RT (ScrollDown) on `界面语言` SegmentedControl must advance from zh-CN to en"
    );
    // Pressing RT again at the right edge clamps cleanly without losing focus.
    send_pad(&mut app, ore_domain::NavAction::ScrollDown)?;
    assert_eq!(
        ore_nsh_bridge::LauncherSettings::load()?.locale,
        "en",
        "Pressing RT (ScrollDown) at the last segment must clamp cleanly at en"
    );
    send_pad(&mut app, ore_domain::NavAction::ScrollUp)?;
    assert_eq!(
        ore_nsh_bridge::LauncherSettings::load()?.locale,
        "zh-CN",
        "Pressing LT (ScrollUp) on `界面语言` must step back from en to zh-CN"
    );
    send_pad(&mut app, ore_domain::NavAction::ScrollUp)?;
    assert_eq!(
        ore_nsh_bridge::LauncherSettings::load()?.locale,
        "system",
        "Pressing LT (ScrollUp) again on `界面语言` must step back from zh-CN to system"
    );
    send_pad(&mut app, ore_domain::NavAction::ScrollDown)?;
    assert_eq!(
        ore_nsh_bridge::LauncherSettings::load()?.locale,
        "zh-CN",
        "Pressing RT (ScrollDown) from system must advance back to zh-CN"
    );

    // Move down across 3 SegmentedControls (界面语言 -> 默认起始页面 -> 启动后行为 -> 默认显示快照版 Switch)
    send_pad(&mut app, ore_domain::NavAction::Down)?;
    send_pad(&mut app, ore_domain::NavAction::Down)?;
    send_pad(&mut app, ore_domain::NavAction::Down)?;
    let switch_ring = white_focus_ring_bounds(app.screen())
        .ok_or("Focused Settings Switch must illuminate its #FFFFFF focus ring")?;
    assert!(
        (60.0..=120.0).contains(&switch_ring.size.width.0),
        "Focused Settings Switch #FFFFFF focus ring must wrap the entire switch (60..=120pt), got {:.1}pt",
        switch_ring.size.width.0
    );
    send_pad(&mut app, ore_domain::NavAction::Confirm)?;
    assert!(
        ore_nsh_bridge::LauncherSettings::load()?.show_snapshots,
        "Gamepad navigation down to `默认显示快照版` Switch + Confirm must persist show_snapshots=true"
    );

    // Press Back (`B`) from the right pane -> returns focus to the left sidebar (`确认分类`).
    send_pad(&mut app, ore_domain::NavAction::Back)?;
    assert!(
        app.screen().texts().iter().any(|t| t.contains("确认分类")),
        "Pressing Back from Settings right pane must return focus to the left sidebar; texts={:?}",
        app.screen().texts()
    );

    // 3. Keyboard disabled-child skipping in `控制与输入`:
    //    Navigate to `控制与输入`, turn off `启用原生手柄轮询`, then press `down` once:
    //    focus must skip all 4 disabled child controls and land directly on `提示栏显示模式`!
    app.press_keys(&["down"])?;
    app.settle();
    tick_ms(&mut app, 60)?;
    app.press_keys(&["down"])?;
    app.settle();
    tick_ms(&mut app, 60)?;
    app.press_keys(&["enter"])?;
    app.settle();
    tick_ms(&mut app, 60)?;
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("启用原生手柄轮询")),
        "Keyboard down x2 + enter from 通用与行为 must switch to 控制与输入"
    );

    // Cross right onto `启用原生手柄轮询` Switch and disable it with Enter/Space.
    app.press_keys(&["right"])?;
    app.settle();
    tick_ms(&mut app, 60)?;
    app.press_keys(&["space"])?;
    app.settle();
    tick_ms(&mut app, 60)?;
    assert!(
        !ore_nsh_bridge::LauncherSettings::load()?.enable_gamepad,
        "Pressing Space on focused `启用原生手柄轮询` Switch must disable gamepad polling"
    );

    // Press `down` once: must skip the 4 disabled child controls directly to `提示栏显示模式`,
    // then `pagedown` (keyboard trigger equivalent of RT) switches cleanly from `auto` to `always`.
    app.press_keys(&["down"])?;
    app.settle();
    tick_ms(&mut app, 60)?;
    app.press_keys(&["pagedown"])?;
    app.settle();
    tick_ms(&mut app, 60)?;
    assert_eq!(
        ore_nsh_bridge::LauncherSettings::load()?.input_legend_mode,
        "always",
        "Disabled gamepad child controls must be skipped cleanly, landing focus on `提示栏显示模式` and switching via trigger (`pagedown`)"
    );

    // Return to sidebar via Escape, then move down to `Java 运行时` and test `FocusableSelect` + `JavaPickerDialog` trap.
    app.press_keys(&["escape"])?;
    app.settle();
    tick_ms(&mut app, 60)?;
    app.press_keys(&["down"])?;
    app.settle();
    tick_ms(&mut app, 60)?;
    app.press_keys(&["enter"])?;
    app.settle();
    tick_ms(&mut app, 60)?;
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("按主版本绑定默认 Java")),
        "Keyboard down + enter from 控制与输入 must switch to Java 运行时"
    );

    // Move right onto `Java 版本` FocusableSelect, open dropdown, select `Java 17 (LTS)`.
    app.press_keys(&["right"])?;
    app.settle();
    tick_ms(&mut app, 60)?;
    app.press_keys(&["enter"])?;
    app.settle();
    tick_ms(&mut app, 80)?;
    // Dropdown is trapped: `]` must not leave Settings.
    app.press_keys(&["]"])?;
    app.settle();
    app.press_keys(&["down"])?;
    app.settle();
    tick_ms(&mut app, 60)?;
    app.press_keys(&["enter"])?;
    app.settle();
    tick_ms(&mut app, 80)?;
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("Java 17 (LTS)")),
        "FocusableSelect in Java 运行时 must allow keyboard option selection cleanly"
    );

    // Navigate down to Java 8 `选择 Java` button and open `JavaPickerDialog` (trapped).
    app.press_keys(&["down"])?; // 发行源 Select
    app.settle();
    tick_ms(&mut app, 50)?;
    app.press_keys(&["down"])?; // 确认下载 Button
    app.settle();
    tick_ms(&mut app, 50)?;
    app.press_keys(&["down"])?; // Java 8 path TextField
    app.settle();
    tick_ms(&mut app, 50)?;
    app.press_keys(&["down"])?; // Java 8 选择 Java Button
    app.settle();
    tick_ms(&mut app, 50)?;
    app.press_keys(&["enter"])?;
    app.settle();
    tick_ms(&mut app, 120)?;
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("选择 Java 8 运行时")),
        "Pure keyboard navigation must reach and open JavaPickerDialog"
    );
    assert!(
        has_white_focus_ring(app.screen()),
        "Opening JavaPickerDialog via keyboard must illuminate the #FFFFFF focus ring inside the modal"
    );
    app.press_keys(&["]"])?;
    app.settle();
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("选择 Java 8 运行时")),
        "Trapped JavaPickerDialog must block top-level `]` tab switching"
    );
    app.press_keys(&["escape"])?;
    app.settle();
    tick_ms(&mut app, 250)?;
    assert!(
        !app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("选择 Java 8 运行时")),
        "Escape must dismiss JavaPickerDialog cleanly"
    );

    Ok(())
}
