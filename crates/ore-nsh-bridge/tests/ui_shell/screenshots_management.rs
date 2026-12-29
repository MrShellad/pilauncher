//! Instance Detail -> Screenshots Management (`截图管理`) headless verification:
//! minimal filesystem-backed 16:9 gallery cards (zero inline clutter), sort/filter,
//! full-viewport Lightbox preview + prev/next + one-click `设为启动器壁纸`, safe
//! double-confirmed single & batch deletion, and 2D keyboard/gamepad focus navigation.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use chrono::{Duration, Local};
use ore_nsh_bridge::LauncherBackdrop;

use crate::harness::{
    TestResult, acquire_session, press_bounds, seed_vanilla_instance, start_desktop_app, tick_ms,
    wait_for_layout, wait_for_text_contains,
};

fn write_solid_png(path: &Path, width: u32, height: u32, rgba: [u8; 4]) -> TestResult {
    let file = File::create(path)?;
    let writer = BufWriter::new(file);
    let mut encoder = png::Encoder::new(writer, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut png_writer = encoder.write_header()?;
    let pixel_count = (width as usize) * (height as usize);
    let mut data = Vec::with_capacity(pixel_count * 4);
    for idx in 0..pixel_count {
        // Subtle deterministic pattern so different screenshots yield distinct file sizes.
        let mod_byte = ((idx % 251) as u8).wrapping_mul(rgba[0].max(1));
        data.push(rgba[0].wrapping_add(mod_byte & 0x07));
        data.push(rgba[1]);
        data.push(rgba[2]);
        data.push(rgba[3]);
    }
    png_writer.write_image_data(&data)?;
    Ok(())
}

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
fn screenshots_gallery_lightbox_wallpaper_and_batch_delete() -> TestResult {
    let _session = acquire_session()?;
    let seeded = seed_vanilla_instance("截图画廊测试", "1.21.4")?;
    let instance_uuid = uuid::Uuid::parse_str(&seeded.id)?;
    let shots_dir = ore_nsh_bridge::ensure_screenshots_dir_for_test(instance_uuid)?;

    // Seed 3 real PNG screenshots with Minecraft-format timestamps:
    // - today (newest, 1280x800)
    // - 3 days ago (within week, 640x360)
    // - 45 days ago (older than month, 1920x1080 — largest file)
    let now = Local::now();
    let today_name = format!("{}.png", now.format("%Y-%m-%d_%H.%M.%S"));
    let week_name = format!(
        "{}.png",
        (now - Duration::days(3)).format("%Y-%m-%d_%H.%M.%S")
    );
    let old_name = format!(
        "{}.png",
        (now - Duration::days(45)).format("%Y-%m-%d_%H.%M.%S")
    );
    let today_stem = today_name.trim_end_matches(".png").to_owned();
    let week_stem = week_name.trim_end_matches(".png").to_owned();
    let old_stem = old_name.trim_end_matches(".png").to_owned();

    write_solid_png(&shots_dir.join(&today_name), 1280, 800, [48, 128, 72, 255])?;
    write_solid_png(&shots_dir.join(&week_name), 640, 360, [64, 96, 180, 255])?;
    write_solid_png(&shots_dir.join(&old_name), 1920, 1080, [180, 96, 48, 255])?;

    let mut app = start_desktop_app()?;
    app.press("text:实例")?;
    app.settle();
    app.press("label:截图画廊测试")?;
    app.settle();
    app.press("label:截图管理")?;
    app.settle();

    assert!(
        wait_for_text_contains(&mut app, "全部 (3)", 40, 15),
        "Screenshots tab must load all 3 seeded PNGs; texts={:?}",
        app.screen().texts()
    );

    // 1. Minimal card contract: resolution tags & display stems appear, ZERO inline delete/copy clutter.
    for expected in [
        "1280×800",
        "640×360",
        "1920×1080",
        today_stem.as_str(),
        week_stem.as_str(),
        old_stem.as_str(),
    ] {
        assert!(
            app.screen().texts().iter().any(|t| t.contains(expected)),
            "Gallery cards must render `{expected}`; texts={:?}",
            app.screen().texts()
        );
    }
    assert!(
        app.screen().layout("text:删除截图")?.is_none()
            && app.screen().layout("text:复制图片")?.is_none()
            && app.screen().layout("text:设为启动器壁纸")?.is_none(),
        "Minimal gallery cards must NOT expose inline delete/copy/wallpaper buttons on card surface"
    );

    // 2. Time filter tabs (`今日 (1)` hides older shots, `全部 (3)` restores them).
    app.press("text:今日 (1)")?;
    app.settle();
    assert!(
        app.screen()
            .layout(&format!("label:截图 {today_stem}"))?
            .is_some()
            && app
                .screen()
                .layout(&format!("label:截图 {old_stem}"))?
                .is_none(),
        "Filtering by `今日 (1)` must show only today's screenshot"
    );
    app.press("text:全部 (3)")?;
    app.settle();

    // 3. Open Lightbox on the newest screenshot, verify header counter `1 / 3` and prev/next navigation.
    app.press(&format!("label:截图 {today_stem}"))?;
    app.settle();
    assert!(
        app.screen().layout("text:1 / 3")?.is_some()
            && app.screen().layout("text:复制图片")?.is_some()
            && app.screen().layout("text:设为启动器壁纸")?.is_some()
            && app.screen().layout("text:导出到桌面")?.is_some()
            && app.screen().layout("text:在文件夹中显示")?.is_some()
            && app.screen().layout("text:删除截图")?.is_some(),
        "Clicking a gallery card must open the Lightbox with all inspector actions"
    );

    app.press("label:下一张截图")?;
    app.settle();
    assert!(
        app.screen().layout("text:2 / 3")?.is_some()
            && app.screen().texts().iter().any(|t| t.contains(&week_name)),
        "Clicking `下一张截图` must advance Lightbox to `2 / 3`"
    );

    // 4. One-click `设为启动器壁纸` updates live BackdropService state to `custom_image`.
    app.press("text:设为启动器壁纸")?;
    assert!(
        wait_for_text_contains(&mut app, "已设为启动器壁纸", 30, 15),
        "Clicking `设为启动器壁纸` must display confirmation toast; texts={:?}",
        app.screen().texts()
    );
    let backdrop = LauncherBackdrop::state(Some(seeded.id))?;
    assert_eq!(
        backdrop.mode, "custom_image",
        "Setting screenshot as wallpaper must switch backdrop mode to `custom_image`"
    );
    assert!(
        backdrop
            .custom_wallpaper_path
            .as_deref()
            .is_some_and(|p| p.ends_with(&week_name)),
        "Custom wallpaper path must point to the selected screenshot: {:?}",
        backdrop.custom_wallpaper_path
    );
    assert!(
        backdrop.custom_wallpaper_uri.is_some(),
        "Custom wallpaper file URI must be resolved for BackdropStage rendering"
    );

    // 5. Delete current screenshot (`week_name`) inside Lightbox with secondary confirmation.
    app.press("text:删除截图")?;
    app.settle();
    assert!(
        app.screen().layout("text:确认删除截图")?.is_some()
            && app.screen().layout("text:确认永久删除")?.is_some(),
        "Clicking `删除截图` must open secondary alertDialog confirmation"
    );
    app.press("text:确认永久删除")?;
    assert!(
        wait_for_text_contains(&mut app, "已永久删除截图", 30, 15),
        "Confirming delete must remove screenshot and display toast; texts={:?}",
        app.screen().texts()
    );
    assert!(
        !shots_dir.join(&week_name).exists(),
        "Deleted screenshot must be removed from disk"
    );
    tick_ms(&mut app, 300)?;

    // Close Lightbox and verify 2 screenshots remain.
    app.press("label:关闭截图预览")?;
    app.settle();
    assert!(
        app.screen().layout("text:全部 (2)")?.is_some(),
        "Closing Lightbox after deleting 1 screenshot must show `全部 (2)`"
    );

    // 6. Multi-select batch mode (`多选管理` -> `全选当前` -> `批量删除` -> empty state).
    app.press("text:多选管理")?;
    app.settle();
    assert!(
        app.screen().layout("text:全选当前")?.is_some()
            && app.screen().layout("text:批量导出")?.is_some()
            && app.screen().layout("text:批量删除")?.is_some(),
        "Entering `多选管理` must switch top action bar to batch controls"
    );
    app.press("text:全选当前")?;
    app.settle();
    assert!(
        app.screen().layout("text:已选 2 张")?.is_some(),
        "Pressing `全选当前` must select all 2 visible screenshots"
    );
    app.press("text:批量删除")?;
    app.settle();
    assert!(
        app.screen().layout("text:确认删除 2 张截图")?.is_some(),
        "Batch delete must require secondary alertDialog confirmation"
    );
    app.press("text:确认永久删除")?;
    assert!(
        wait_for_layout(&mut app, "text:还没有游戏截图", 30, 15)?,
        "Deleting remaining screenshots must cleanly display the empty state"
    );
    assert!(
        !shots_dir.join(&today_name).exists() && !shots_dir.join(&old_name).exists(),
        "Batch-deleted screenshots must be removed from disk"
    );
    Ok(())
}

#[test]
fn screenshots_section_two_pane_focus_and_lightbox_trap() -> TestResult {
    let _session = acquire_session()?;
    let seeded = seed_vanilla_instance("截图焦点测试", "1.21.4")?;
    let instance_uuid = uuid::Uuid::parse_str(&seeded.id)?;
    let shots_dir = ore_nsh_bridge::ensure_screenshots_dir_for_test(instance_uuid)?;

    write_solid_png(
        &shots_dir.join("2026-12-27_18.00.00.png"),
        1280,
        720,
        [80, 140, 200, 255],
    )?;

    let mut app = start_desktop_app()?;
    app.press("text:实例")?;
    app.settle();
    app.press("label:截图焦点测试")?;
    app.settle();
    app.press("label:截图管理")?;
    app.settle();
    assert!(
        wait_for_text_contains(&mut app, "全部 (1)", 40, 15),
        "Seeded screenshot must finish loading before focus traversal"
    );

    // Move keyboard focus down left sidebar onto `截图管理`.
    for _ in 0..8 {
        app.press_keys(&["down"])?;
        app.settle();
        tick_ms(&mut app, 30)?;
        if let Some(ring) = white_focus_ring_bounds(app.screen()) {
            let nav_shots = press_bounds(&app, "label:截图管理")?;
            if bounds_overlap(ring, nav_shots) {
                break;
            }
        }
    }
    let nav_shots_bounds = press_bounds(&app, "label:截图管理")?;
    let on_nav_ring = white_focus_ring_bounds(app.screen())
        .ok_or("expected focus ring on `截图管理` sidebar item")?;
    assert!(
        bounds_overlap(on_nav_ring, nav_shots_bounds),
        "Sidebar focus must reach `截图管理`"
    );

    // `right` jumps cleanly into right-pane top action bar (`打开目录`).
    app.press_keys(&["right"])?;
    app.settle();
    tick_ms(&mut app, 40)?;
    let open_dir_bounds = press_bounds(&app, "text:打开目录")?;
    let top_ring = white_focus_ring_bounds(app.screen())
        .ok_or("Pressing `right` from `截图管理` must focus `打开目录`")?;
    assert!(
        bounds_overlap(top_ring, open_dir_bounds),
        "Pressing `right` from `截图管理` must land on `打开目录`: ring={top_ring:?}, open_dir={open_dir_bounds:?}"
    );

    // `up` at top edge stays inside right pane (never jumps across to left sidebar).
    app.press_keys(&["up"])?;
    app.settle();
    tick_ms(&mut app, 40)?;
    let clamped_ring = white_focus_ring_bounds(app.screen())
        .ok_or("Focus ring must remain visible at top edge")?;
    assert!(
        clamped_ring.origin.x.0 >= 380.0,
        "Vertical `up` inside Screenshots pane must NEVER escape to left sidebar: ring={clamped_ring:?}"
    );

    // Descend with `down` through Search -> Time Filter -> Screenshot Card without leaving right pane.
    let card_bounds = press_bounds(&app, "label:截图 2026-12-27_18.00.00")?;
    let mut reached_card = false;
    for _ in 0..8 {
        app.press_keys(&["down"])?;
        app.settle();
        tick_ms(&mut app, 40)?;
        let ring = white_focus_ring_bounds(app.screen())
            .ok_or("Focus ring must remain visible while descending Screenshots pane")?;
        assert!(
            ring.origin.x.0 >= 380.0,
            "Vertical `down` inside Screenshots pane must NEVER escape to left sidebar: ring={ring:?}"
        );
        if bounds_overlap(ring, card_bounds) {
            reached_card = true;
            break;
        }
    }
    assert!(
        reached_card,
        "Vertical `down` in Screenshots pane must reach the screenshot card"
    );

    // Pressing `enter` on the focused card opens Lightbox with focus trapped on `复制图片`.
    app.press_keys(&["enter"])?;
    app.settle();
    tick_ms(&mut app, 80)?;
    assert!(
        app.screen().layout("text:复制图片")?.is_some()
            && app.screen().layout("text:设为启动器壁纸")?.is_some(),
        "Pressing `enter` on focused screenshot card must open Lightbox"
    );
    let copy_bounds = press_bounds(&app, "text:复制图片")?;
    let lightbox_ring = white_focus_ring_bounds(app.screen())
        .ok_or("Opening Lightbox via keyboard must focus `复制图片`")?;
    assert!(
        bounds_overlap(lightbox_ring, copy_bounds),
        "Lightbox initial focus must land on `复制图片`: ring={lightbox_ring:?}, copy={copy_bounds:?}"
    );

    // Pressing `escape` closes Lightbox cleanly; next `escape` returns focus to `截图管理` sidebar.
    app.press_keys(&["escape"])?;
    app.settle();
    tick_ms(&mut app, 80)?;
    assert!(
        app.screen().layout("text:设为启动器壁纸")?.is_none(),
        "First `escape` must close Lightbox"
    );

    app.press_keys(&["escape"])?;
    app.settle();
    tick_ms(&mut app, 40)?;
    let back_nav_ring = white_focus_ring_bounds(app.screen())
        .ok_or("Second `escape` from right pane must focus `截图管理` in left sidebar")?;
    assert!(
        bounds_overlap(back_nav_ring, nav_shots_bounds),
        "Second `escape` must return focus to `截图管理`: ring={back_nav_ring:?}"
    );
    Ok(())
}
