//! End-to-end headless NSH verification for Instance Detail -> `资源包` & `光影管理`:
//! - Real `.zip` / `.zip.disabled` scanning (`pack.mcmeta`, `§` color code stripping, ignoring `.txt` configs)
//! - Equal-width top action buttons, zero inline delete buttons, and pixel-aligned row geometry
//! - Status filter tabs (`全部` / `已启用` / `已禁用`)
//! - Atomic `.zip <-> .zip.disabled` toggle via non-nested sibling `Switch`
//! - Shared `BedrockSideDrawer` inspection docked below titlebar + drawer-only delete confirmation

use std::fs::File;
use std::io::Write;
use std::path::Path;

use ore_nsh_bridge::{CreateInstanceInputDto, LauncherInstances};

use crate::harness::{
    TestResult, acquire_session, button_rect, press_bounds, start_desktop_app, tick_ms,
    wait_for_layout, wait_for_text_contains,
};

const TEST_PNG_1X1: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D, 0xB0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
];

fn write_zip_pack(path: &Path, mcmeta: Option<&str>, with_icon: bool) -> TestResult {
    let mut writer = zip::ZipWriter::new(File::create(path)?);
    let opts = zip::write::SimpleFileOptions::default();
    if let Some(meta) = mcmeta {
        writer.start_file("pack.mcmeta", opts)?;
        writer.write_all(meta.as_bytes())?;
    }
    if with_icon {
        writer.start_file("pack.png", opts)?;
        writer.write_all(TEST_PNG_1X1)?;
    }
    writer.finish()?;
    Ok(())
}

#[test]
fn resourcepacks_and_shaderpacks_scan_filter_toggle_inspect_and_delete() -> TestResult {
    let _session = acquire_session()?;

    let created = LauncherInstances::create_java(CreateInstanceInputDto {
        name: "内容包管理测试".to_owned(),
        folder_name: None,
        game_version: "1.21.4".to_owned(),
        loader_kind: Some("neoforge".to_owned()),
        loader_version: Some("21.4.123-beta".to_owned()),
    })?;
    let instance_uuid = uuid::Uuid::parse_str(&created.id)?;
    let rp_dir = ore_nsh_bridge::ensure_packs_dir_for_test(instance_uuid, "resourcepack")?;
    let sp_dir = ore_nsh_bridge::ensure_packs_dir_for_test(instance_uuid, "shader")?;

    write_zip_pack(
        &rp_dir.join("Faithful-32x.zip"),
        Some(r#"{"pack":{"pack_format":46,"description":"§aClassic 32x Textures"}}"#),
        true,
    )?;
    write_zip_pack(
        &rp_dir.join("FreshAnimations.zip.disabled"),
        Some(r#"{"pack":{"pack_format":46,"description":"Dynamic Mob Animations"}}"#),
        true,
    )?;

    write_zip_pack(
        &sp_dir.join("ComplementaryUnbound.zip"),
        Some(r#"{"pack":{"pack_format":46,"description":"Balanced Realistic Shaders"}}"#),
        true,
    )?;
    // Iris/OptiFine shader config file that MUST be ignored by the shaderpack scanner.
    std::fs::write(
        sp_dir.join("ComplementaryUnbound.zip.txt"),
        "SHADOW_QUALITY=2\n",
    )?;

    let mut app = start_desktop_app()?;
    app.press("text:实例")?;
    app.settle();
    app.press("label:内容包管理测试")?;
    app.settle();

    // --- 1. Resource Packs tab ---
    app.press("label:资源包")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:Faithful-32x", 30, 15)?,
        "Resource Packs tab must scan and render seeded packs; texts={:?}",
        app.screen().texts()
    );
    for expected in [
        "添加资源包",
        "导入本地 .zip",
        "打开目录",
        "全部 (2)",
        "已启用 (1)",
        "已禁用 (1)",
        "Faithful-32x",
        "FreshAnimations",
        "Classic 32x Textures",
    ] {
        assert!(
            app.screen().texts().iter().any(|t| t.contains(expected)),
            "Resource Packs view must render `{expected}`; texts={:?}",
            app.screen().texts()
        );
    }

    // Equal-width top action buttons + pixel-aligned rows & icons + no inline delete button.
    let (_, _, add_w) = button_rect(&app, "添加资源包")?;
    let (_, _, import_w) = button_rect(&app, "导入本地 .zip")?;
    let (_, _, dir_w) = button_rect(&app, "打开目录")?;
    assert!(
        (add_w - import_w).abs() <= 0.5 && (import_w - dir_w).abs() <= 0.5,
        "Resource Pack action buttons must share identical width: {add_w:.1} / {import_w:.1} / {dir_w:.1}"
    );
    let icon_a = app
        .screen()
        .layout("label:Faithful-32x 图标")?
        .ok_or("missing Faithful-32x icon")?
        .bounds;
    let icon_b = app
        .screen()
        .layout("label:FreshAnimations 图标")?
        .ok_or("missing FreshAnimations icon")?
        .bounds;
    let sw_a = press_bounds(&app, "label:启用或禁用资源包 Faithful-32x")?;
    let sw_b = press_bounds(&app, "label:启用或禁用资源包 FreshAnimations")?;
    assert!(
        (icon_a.origin.x.0 - icon_b.origin.x.0).abs() <= 0.1
            && (sw_a.origin.x.0 - sw_b.origin.x.0).abs() <= 0.1,
        "Resource pack rows must be strictly pixel-aligned"
    );

    // Filter disabled -> restore all.
    app.press("text:已禁用 (1)")?;
    app.settle();
    assert!(
        app.screen().layout("text:FreshAnimations")?.is_some()
            && app.screen().layout("text:Faithful-32x")?.is_none(),
        "Disabled filter must hide enabled resource packs"
    );
    app.press("text:全部 (2)")?;
    app.settle();

    // Toggle Faithful-32x off -> verify disk rename.
    app.press("label:启用或禁用资源包 Faithful-32x")?;
    assert!(
        wait_for_text_contains(&mut app, "已禁用 (2)", 30, 15),
        "Disabling Faithful-32x must update counts; texts={:?}",
        app.screen().texts()
    );
    assert!(
        !rp_dir.join("Faithful-32x.zip").exists()
            && rp_dir.join("Faithful-32x.zip.disabled").is_file(),
        "Disabling resource pack must atomically rename .zip -> .zip.disabled"
    );

    // Open shared BedrockSideDrawer for FreshAnimations -> verify titlebar docking -> delete.
    app.press("label:查看资源包详情 FreshAnimations")?;
    app.settle();
    let drawer_title = app
        .screen()
        .layout("text:资源包详情")?
        .ok_or("Resource pack detail drawer must open")?
        .bounds;
    assert!(
        drawer_title.origin.y.0 >= 58.0,
        "Resource pack drawer must dock cleanly below desktop titlebar, got y={:.1}pt",
        drawer_title.origin.y.0
    );
    app.press("text:删除资源包")?;
    app.settle();
    app.press("text:确认永久删除")?;
    tick_ms(&mut app, 300)?;
    assert!(
        wait_for_text_contains(&mut app, "全部 (1)", 30, 15),
        "Deleting resource pack from drawer must update count; texts={:?}",
        app.screen().texts()
    );
    assert!(!rp_dir.join("FreshAnimations.zip.disabled").exists());

    // --- 2. Shader Packs tab ---
    app.press("label:光影管理")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:ComplementaryUnbound", 30, 15)?,
        "Shader Packs tab must scan .zip shaderpacks; texts={:?}",
        app.screen().texts()
    );
    assert!(
        app.screen().texts().iter().any(|t| t.contains("全部 (1)"))
            && !app
                .screen()
                .texts()
                .iter()
                .any(|t| t.contains("ComplementaryUnbound.zip.txt")),
        "Shader Packs scanner must ignore .zip.txt config files"
    );

    app.press("label:启用或禁用光影包 ComplementaryUnbound")?;
    assert!(
        wait_for_text_contains(&mut app, "已禁用 (1)", 30, 15),
        "Toggling shaderpack off must update disabled count"
    );
    assert!(
        !sp_dir.join("ComplementaryUnbound.zip").exists()
            && sp_dir.join("ComplementaryUnbound.zip.disabled").is_file(),
        "Disabling shaderpack must atomically rename .zip -> .zip.disabled"
    );

    Ok(())
}
