//! End-to-end headless NSH verification for Instance Detail -> `模组管理`:
//! - Real ZIP `.jar` / `.jar.disabled` parsing (`META-INF/neoforge.mods.toml`, `fabric.mod.json`)
//! - Pixel-aligned flat black-outlined row rendering, status counts, and missing-dependency detection
//! - Status filter tabs (`全部` / `已启用` / `已禁用` / `缺失前置`)
//! - Atomic `.jar <-> .jar.disabled` toggle via non-nested sibling `Switch`
//! - Right-docked `ModDetailDrawer` inspection & drawer-only destructive delete confirmation

use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use ore_domain::{
    MarketCategory, MarketProjectDetail, MarketProjectSummary, MarketProjectVersion,
    MarketSearchQuery, MarketSearchResult, MarketVersionFile, OreError, OreResult,
};
use ore_nsh_bridge::{CreateInstanceInputDto, LauncherInstances};
use ore_ports::MarketplaceProvider;
use tokio_util::sync::CancellationToken;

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

fn write_zip_mod(
    path: &Path,
    entry_name: &str,
    content: &str,
    icon_entry: Option<&str>,
) -> TestResult {
    let file = File::create(path)?;
    let mut writer = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default();
    writer.start_file(entry_name, opts)?;
    writer.write_all(content.as_bytes())?;
    if let Some(icon_path) = icon_entry {
        writer.start_file(icon_path, opts)?;
        writer.write_all(TEST_PNG_1X1)?;
    }
    writer.finish()?;
    Ok(())
}

#[test]
fn modded_instance_scans_filters_toggles_inspects_and_deletes_local_mods() -> TestResult {
    let _session = acquire_session()?;

    let created = LauncherInstances::create_java(CreateInstanceInputDto {
        name: "NeoForge 模组测试".to_owned(),
        folder_name: None,
        game_version: "1.21.4".to_owned(),
        loader_kind: Some("neoforge".to_owned()),
        loader_version: Some("21.4.123-beta".to_owned()),
    })?;
    let instance_uuid = uuid::Uuid::parse_str(&created.id)?;
    let mods_dir = ore_nsh_bridge::ensure_mods_dir_for_test(instance_uuid)?;

    write_zip_mod(
        &mods_dir.join("sodium-neoforge-0.6.5.jar"),
        "META-INF/neoforge.mods.toml",
        r#"
[[mods]]
modId="sodium"
displayName="Sodium"
version="0.6.5"
iconFile="sodium-icon.png"
authors="JellySquid"
description="Modern rendering engine."
"#,
        Some("sodium-icon.png"),
    )?;
    write_zip_mod(
        &mods_dir.join("iris-neoforge-1.8.4.jar"),
        "META-INF/neoforge.mods.toml",
        r#"
[[mods]]
modId="iris"
displayName="Iris Shaders"
version="1.8.4"
iconFile="iris-logo.png"
authors="coderbot"
description="Shader loader for Minecraft."
[[dependencies.iris]]
modId="fake_jar_only_dep"
type="required"
"#,
        Some("assets/iris/textures/gui/iris-logo.png"),
    )?;
    // Seed Iris's authoritative platform dependencies into SQLite (JAR deps are ignored).
    ore_nsh_bridge::seed_mod_platform_deps_for_test(
        ore_domain::InstalledModRecord {
            instance_id: instance_uuid,
            provider: "modrinth".to_owned(),
            project_id: "YL57xq9U".to_owned(),
            project_slug: "iris".to_owned(),
            project_title: "Iris Shaders".to_owned(),
            content_kind: ore_domain::MarketContentKind::Mod,
            version_id: "ver-iris".to_owned(),
            version_number: "1.8.4".to_owned(),
            file_name: "iris-neoforge-1.8.4.jar".to_owned(),
            file_sha1: None,
            file_sha512: None,
            installed_as_dep: false,
            installed_at: "2026-12-25T00:00:00Z".to_owned(),
        },
        vec![
            ore_domain::InstalledModDependencyEdge {
                instance_id: instance_uuid,
                provider: "modrinth".to_owned(),
                project_id: "YL57xq9U".to_owned(),
                dep_project_id: "AANobbMI".to_owned(),
                dep_version_id: None,
                dep_project_title: Some("Sodium".to_owned()),
                dep_file_name: Some("sodium-neoforge-0.6.5.jar".to_owned()),
                dependency_type: ore_domain::MarketDependencyKind::Required,
            },
            ore_domain::InstalledModDependencyEdge {
                instance_id: instance_uuid,
                provider: "modrinth".to_owned(),
                project_id: "YL57xq9U".to_owned(),
                dep_project_id: "MISSING_CORE_ID".to_owned(),
                dep_version_id: None,
                dep_project_title: Some("Missing Core".to_owned()),
                dep_file_name: None,
                dependency_type: ore_domain::MarketDependencyKind::Required,
            },
        ],
    )?;
    write_zip_mod(
        &mods_dir.join("xaero-minimap-24.7.0.jar.disabled"),
        "fabric.mod.json",
        r#"{
            "id": "xaerominimap",
            "name": "Xaero's Minimap",
            "version": "24.7.0",
            "authors": ["xaero96"]
        }"#,
        None,
    )?;

    let mut app = start_desktop_app()?;
    app.press("text:实例")?;
    app.settle();
    app.press("label:NeoForge 模组测试")?;
    app.settle();
    app.press("label:模组管理")?;
    app.settle();

    assert!(
        wait_for_layout(&mut app, "text:Sodium", 30, 15)?,
        "Mods tab must scan and render seeded local mods; texts={:?}",
        app.screen().texts()
    );
    for expected in [
        "添加模组",
        "导入本地 .jar",
        "打开目录",
        "检查更新",
        "全部 (3)",
        "已启用 (2)",
        "已禁用 (1)",
        "可更新 (0)",
        "缺失前置 (1)",
        "Sodium",
        "Iris Shaders",
        "Xaero's Minimap",
        "缺少前置: Missing Core",
    ] {
        assert!(
            app.screen().texts().iter().any(|t| t.contains(expected)),
            "Mods management view must display `{expected}`; texts={:?}",
            app.screen().texts()
        );
    }
    assert!(
        !app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("fake_jar_only_dep")),
        "JAR-internal dependencies must NEVER be displayed in Mod Management"
    );

    // Switching sidebar tabs away and back must reuse cached store instantaneously without re-fetching.
    app.press("label:资源包")?;
    app.settle();
    app.press("label:模组管理")?;
    app.settle();
    assert!(
        app.screen().layout("text:Sodium")?.is_some()
            && app.screen().layout("text:Iris Shaders")?.is_some()
            && app
                .screen()
                .layout("text:正在扫描并解析本地模组元数据...")?
                .is_none(),
        "Switching away from and back to `模组管理` must render cached mods immediately with zero refetch"
    );
    assert!(
        app.screen().layout("text:共 3 个")?.is_none()
            && app
                .screen()
                .layout("text:NeoForge 21.4.123-beta")?
                .is_none()
            && app.screen().layout("text:NeoForge")?.is_none(),
        "Top action bar and mod list rows must omit redundant loader/count badges"
    );
    assert!(
        app.screen().layout("label:删除模组 Sodium")?.is_none()
            && app
                .screen()
                .layout("label:删除模组 Iris Shaders")?
                .is_none()
            && app
                .screen()
                .layout("label:删除模组 Xaero's Minimap")?
                .is_none(),
        "Mod list rows must NOT render inline delete buttons (delete lives exclusively in ModDetailDrawer)"
    );

    // Pixel-alignment geometry assertions across normal row vs warning-rail row.
    let sodium_icon = app
        .screen()
        .layout("label:Sodium 图标")?
        .ok_or("missing Sodium icon layout")?
        .bounds;
    let iris_icon = app
        .screen()
        .layout("label:Iris Shaders 图标")?
        .ok_or("missing Iris Shaders icon layout")?
        .bounds;
    assert!(
        (sodium_icon.origin.x.0 - iris_icon.origin.x.0).abs() <= 0.1,
        "Warning rail must NOT shift mod icon X alignment: sodium_x={:.2}, iris_x={:.2}",
        sodium_icon.origin.x.0,
        iris_icon.origin.x.0
    );
    let sodium_row = press_bounds(&app, "label:查看模组详情 Sodium")?;
    let iris_row = press_bounds(&app, "label:查看模组详情 Iris Shaders")?;
    assert!(
        (sodium_row.origin.x.0 - iris_row.origin.x.0).abs() <= 0.1
            && (sodium_row.size.width.0 - iris_row.size.width.0).abs() <= 0.1
            && (sodium_row.size.height.0 - iris_row.size.height.0).abs() <= 0.1,
        "Mod rows must have identical pixel-aligned geometry: sodium={sodium_row:?}, iris={iris_row:?}"
    );
    let sodium_switch = press_bounds(&app, "label:启用或禁用模组 Sodium")?;
    let iris_switch = press_bounds(&app, "label:启用或禁用模组 Iris Shaders")?;
    assert!(
        (sodium_switch.origin.x.0 - iris_switch.origin.x.0).abs() <= 0.1,
        "Mod row switches must share identical X alignment: sodium={sodium_switch:?}, iris={iris_switch:?}"
    );
    let (_, _, add_w) = button_rect(&app, "添加模组")?;
    let (_, _, import_w) = button_rect(&app, "导入本地 .jar")?;
    let (_, _, dir_w) = button_rect(&app, "打开目录")?;
    let (_, _, check_w) = button_rect(&app, "检查更新")?;
    assert!(
        (add_w - import_w).abs() <= 0.5
            && (import_w - dir_w).abs() <= 0.5
            && (dir_w - check_w).abs() <= 0.5
            && add_w >= 172.0,
        "Left action buttons must share identical width sized to the longest label: add={add_w:.1}, import={import_w:.1}, dir={dir_w:.1}, check={check_w:.1}"
    );

    // Filter to disabled mods only, then restore all.
    app.press("text:已禁用 (1)")?;
    app.settle();
    assert!(
        app.screen().layout("text:Xaero's Minimap")?.is_some()
            && app.screen().layout("text:Sodium")?.is_none(),
        "Filtering by `已禁用 (1)` must show only disabled mods"
    );
    app.press("text:全部 (3)")?;
    app.settle();

    // Toggle Sodium off via its non-nested sibling Switch and verify disk rename.
    app.press("label:启用或禁用模组 Sodium")?;
    assert!(
        wait_for_text_contains(&mut app, "已禁用 (2)", 30, 15),
        "Toggling Sodium off must update disabled count to 2; texts={:?}",
        app.screen().texts()
    );
    assert!(
        !mods_dir.join("sodium-neoforge-0.6.5.jar").exists()
            && mods_dir
                .join("sodium-neoforge-0.6.5.jar.disabled")
                .is_file(),
        "Disabling Sodium must atomically rename .jar to .jar.disabled on disk"
    );

    // Open ModDetailDrawer for Iris Shaders, verify titlebar docking & metadata, then close.
    app.press("label:查看模组详情 Iris Shaders")?;
    app.settle();
    let drawer_title = app
        .screen()
        .layout("text:模组详情")?
        .ok_or("Pressing mod row main area must open ModDetailDrawer")?
        .bounds;
    assert!(
        drawer_title.origin.y.0 >= 58.0,
        "Shared BedrockSideDrawer must dock below the desktop titlebar without colliding with caption buttons, got y={:.1}pt",
        drawer_title.origin.y.0
    );
    assert!(
        app.screen()
            .layout("text:iris-neoforge-1.8.4.jar")?
            .is_some()
            && app.screen().layout("text:必需前置依赖")?.is_some(),
        "ModDetailDrawer must render file & dependency details"
    );
    app.press("text:✕")?;
    tick_ms(&mut app, 300)?;
    assert!(
        app.screen().layout("text:必需前置依赖")?.is_none(),
        "Closing ModDetailDrawer must dismiss drawer cleanly"
    );

    // Delete Xaero's Minimap exclusively from inside ModDetailDrawer -> alertDialog confirmation.
    app.press("label:查看模组详情 Xaero's Minimap")?;
    app.settle();
    assert!(
        app.screen().layout("text:删除模组")?.is_some(),
        "ModDetailDrawer footer must expose `删除模组` action"
    );
    app.press("text:删除模组")?;
    app.settle();
    assert!(
        app.screen().layout("text:确认删除模组")?.is_some()
            && app.screen().layout("text:确认永久删除")?.is_some(),
        "Drawer `删除模组` button must open destructive confirmation alertDialog"
    );
    app.press("text:确认永久删除")?;
    tick_ms(&mut app, 300)?;
    assert!(
        wait_for_text_contains(&mut app, "全部 (2)", 30, 15),
        "Confirming delete must remove mod from list; texts={:?}",
        app.screen().texts()
    );
    assert!(
        !mods_dir.join("xaero-minimap-24.7.0.jar.disabled").exists(),
        "Confirmed delete must remove mod file from disk"
    );

    // Click `+ 添加模组` to open instance-scoped reused DownloadsPage.
    app.press("text:添加模组")?;
    app.settle();
    assert!(
        app.screen().layout("text:返回模组管理")?.is_some()
            && app
                .screen()
                .texts()
                .iter()
                .any(|t| t.contains("添加模组 · NeoForge 模组测试"))
            && app
                .screen()
                .texts()
                .iter()
                .any(|t| t.contains("NeoForge 模组测试 · MC 1.21.4")),
        "Clicking `添加模组` must reuse DownloadsPage in instance-scoped mode with MC version & loader context; texts={:?}",
        app.screen().texts()
    );
    assert!(
        app.screen().layout("text:光影包")?.is_none()
            && app.screen().layout("text:材质包")?.is_none()
            && app.screen().layout("text:整合包")?.is_none()
            && app.screen().layout("text:全部加载器")?.is_none()
            && app.screen().layout("text:全部版本")?.is_none(),
        "Instance-scoped add-mod page must omit top resource type tabs and manual loader/version selectors"
    );
    assert!(
        wait_for_text_contains(&mut app, "已安装 2", 30, 15),
        "Instance-scoped market header must reflect installed mod count; texts={:?}",
        app.screen().texts()
    );
    let market_scroll = app
        .screen()
        .layout("label:模组市场列表")?
        .ok_or("Instance-scoped DownloadsPage must render `模组市场列表` ScrollArea")?
        .bounds;
    let scroll_bottom = market_scroll.origin.y.0 + market_scroll.size.height.0;
    assert!(
        scroll_bottom >= 798.0,
        "Instance-scoped market ScrollArea must clip flush against the bottom edge of the 800pt viewport (0px gap), got bottom={scroll_bottom:.1}pt"
    );

    // If live Modrinth search arrives, verify already-installed mods (e.g. Sodium) are tagged `已安装`.
    if wait_for_text_contains(&mut app, "Sodium", 30, 150) {
        assert!(
            app.screen().texts().contains(&"已安装"),
            "Already-installed mods in the current instance must be marked `已安装`; texts={:?}",
            app.screen().texts()
        );
    }

    // Back button returns directly to `模组管理` and restores Instance Detail header.
    app.press("text:返回模组管理")?;
    app.settle();
    assert!(
        app.screen().layout("text:返回实例列表")?.is_some()
            && wait_for_layout(&mut app, "text:Sodium", 30, 15)?,
        "Clicking `返回模组管理` must return to the instance Mods tab with header restored"
    );

    Ok(())
}

struct StubUpdateMarket {
    updates: HashMap<String, MarketProjectVersion>,
}

#[async_trait]
impl MarketplaceProvider for StubUpdateMarket {
    fn provider_id(&self) -> &'static str {
        "modrinth"
    }
    async fn list_categories(&self, _cancel: CancellationToken) -> OreResult<Vec<MarketCategory>> {
        Ok(Vec::new())
    }
    async fn search(
        &self,
        _query: &MarketSearchQuery,
        _cancel: CancellationToken,
    ) -> OreResult<MarketSearchResult> {
        Ok(MarketSearchResult {
            hits: Vec::new(),
            offset: 0,
            limit: 20,
            total_hits: 0,
        })
    }
    async fn get_project(
        &self,
        id_or_slug: &str,
        _cancel: CancellationToken,
    ) -> OreResult<MarketProjectDetail> {
        Err(OreError::NotFound {
            entity: "project",
            id: id_or_slug.to_owned(),
        })
    }
    async fn list_versions(
        &self,
        _id_or_slug: &str,
        _loaders: &[String],
        _game_versions: &[String],
        _cancel: CancellationToken,
    ) -> OreResult<Vec<MarketProjectVersion>> {
        Ok(Vec::new())
    }
    async fn get_projects_batch(
        &self,
        _ids: &[String],
        _cancel: CancellationToken,
    ) -> OreResult<Vec<MarketProjectSummary>> {
        Ok(Vec::new())
    }
    async fn lookup_version_by_sha1(
        &self,
        _sha1: &str,
        _cancel: CancellationToken,
    ) -> OreResult<Option<MarketProjectVersion>> {
        Ok(None)
    }
    async fn check_updates_by_sha1_batch(
        &self,
        hashes: &[String],
        _loaders: &[String],
        _game_versions: &[String],
        _cancel: CancellationToken,
    ) -> OreResult<HashMap<String, MarketProjectVersion>> {
        let mut out = HashMap::new();
        for h in hashes {
            let lower = h.to_ascii_lowercase();
            if let Some(ver) = self.updates.get(&lower) {
                out.insert(lower, ver.clone());
            }
        }
        Ok(out)
    }
}

#[test]
fn mod_update_check_displays_badges_banner_drawer_and_keeps_alignment() -> TestResult {
    let _session = acquire_session()?;

    let created = LauncherInstances::create_java(CreateInstanceInputDto {
        name: "模组更新检测测试".to_owned(),
        folder_name: None,
        game_version: "1.21.4".to_owned(),
        loader_kind: Some("neoforge".to_owned()),
        loader_version: Some("21.4.123-beta".to_owned()),
    })?;
    let instance_uuid = uuid::Uuid::parse_str(&created.id)?;
    let mods_dir = ore_nsh_bridge::ensure_mods_dir_for_test(instance_uuid)?;

    let sodium_path = mods_dir.join("sodium-neoforge-0.6.5.jar");
    let iris_path = mods_dir.join("iris-neoforge-1.8.4.jar");
    write_zip_mod(
        &sodium_path,
        "META-INF/neoforge.mods.toml",
        "[[mods]]\nmodId=\"sodium\"\ndisplayName=\"Sodium\"\nversion=\"0.6.5\"\niconFile=\"sodium.png\"\n",
        Some("sodium.png"),
    )?;
    write_zip_mod(
        &iris_path,
        "META-INF/neoforge.mods.toml",
        "[[mods]]\nmodId=\"iris\"\ndisplayName=\"Iris Shaders\"\nversion=\"1.8.4\"\niconFile=\"iris.png\"\n",
        Some("iris.png"),
    )?;

    let scanned = ore_nsh_bridge::list_mods_for_test(instance_uuid)?;
    let sodium_sha1 = scanned
        .iter()
        .find(|m| m.mod_id == "sodium")
        .ok_or("missing scanned sodium")?
        .sha1
        .clone();
    let iris_sha1 = scanned
        .iter()
        .find(|m| m.mod_id == "iris")
        .ok_or("missing scanned iris")?
        .sha1
        .clone();

    let mut updates = HashMap::new();
    // Genuine update for Sodium (different version ID & different primary file SHA-1).
    updates.insert(
        sodium_sha1,
        MarketProjectVersion {
            id: "ver-sodium-0613".to_owned(),
            project_id: "AANobbMI".to_owned(),
            name: "Sodium 0.6.13".to_owned(),
            version_number: "0.6.13".to_owned(),
            version_type: "release".to_owned(),
            date_published: "2026-02-01T00:00:00Z".to_owned(),
            downloads: 5000,
            loaders: vec!["neoforge".to_owned()],
            game_versions: vec!["1.21.4".to_owned()],
            files: vec![MarketVersionFile {
                url: "https://cdn.example/sodium-0.6.13.jar".to_owned(),
                filename: "sodium-0.6.13.jar".to_owned(),
                primary: true,
                size: 2048,
                sha1: Some("1111111111111111111111111111111111111111".to_owned()),
                sha512: None,
                fallback_webpage_url: None,
            }],
            dependencies: Vec::new(),
        },
    );
    // Same-SHA-1 response for Iris must be filtered out as NOT an update (Modrinth guard).
    updates.insert(
        iris_sha1.clone(),
        MarketProjectVersion {
            id: "ver-iris-same-file".to_owned(),
            project_id: "YL57xq9U".to_owned(),
            name: "Iris 1.8.4".to_owned(),
            version_number: "1.8.4".to_owned(),
            version_type: "release".to_owned(),
            date_published: "2026-01-01T00:00:00Z".to_owned(),
            downloads: 5000,
            loaders: vec!["neoforge".to_owned()],
            game_versions: vec!["1.21.4".to_owned()],
            files: vec![MarketVersionFile {
                url: "https://cdn.example/iris-1.8.4.jar".to_owned(),
                filename: "iris-1.8.4.jar".to_owned(),
                primary: true,
                size: 2048,
                sha1: Some(iris_sha1),
                sha512: None,
                fallback_webpage_url: None,
            }],
            dependencies: Vec::new(),
        },
    );

    ore_nsh_bridge::set_market_provider_for_test(Some(Arc::new(StubUpdateMarket { updates })))?;

    let mut app = start_desktop_app()?;
    app.press("text:实例")?;
    app.settle();
    app.press("label:模组更新检测测试")?;
    app.settle();
    app.press("label:模组管理")?;
    app.settle();

    assert!(
        wait_for_layout(&mut app, "text:Sodium", 30, 15)?,
        "Mods tab must list seeded mods"
    );

    let (_, add_y_before, _) = button_rect(&app, "添加模组")?;

    // Click `检查更新` -> batch check flags Sodium (1 updatable), filters out Iris same-SHA-1,
    // and displays the result as a bottom-floating auto-hiding Toast with zero sheet layout shift.
    app.press("text:检查更新")?;
    assert!(
        wait_for_text_contains(&mut app, "发现 1 个模组有可用更新", 30, 15),
        "Clicking `检查更新` must display update banner for 1 updatable mod; texts={:?}",
        app.screen().texts()
    );
    let (_, add_y_after, _) = button_rect(&app, "添加模组")?;
    assert!(
        (add_y_before - add_y_after).abs() <= 0.5,
        "Floating update-check Toast must NOT push the mods sheet down: before={add_y_before:.1}, after={add_y_after:.1}"
    );
    let toast_box = app
        .screen()
        .layout("text:已完成 2 个模组检测，发现 1 个模组有可用更新。")?
        .ok_or("Update check summary must appear inside the floating Toast")?
        .bounds;
    assert!(
        toast_box.origin.y.0 >= 650.0,
        "Update check Toast must float near the bottom of the viewport, got y={:.1}pt",
        toast_box.origin.y.0
    );
    // Advance virtual timer past 4000ms auto-dismiss threshold and confirm Toast hides cleanly.
    tick_ms(&mut app, 4200)?;
    assert!(
        app.screen()
            .layout("text:已完成 2 个模组检测，发现 1 个模组有可用更新。")?
            .is_none(),
        "Floating update-check Toast must auto-hide after timeout"
    );
    for expected in ["可更新 (1)", "全部更新 (1)", "可更新 0.6.13"] {
        assert!(
            app.screen().texts().iter().any(|t| t.contains(expected)),
            "Update check UI must display `{expected}`; texts={:?}",
            app.screen().texts()
        );
    }

    // Even with an update action button on Sodium's row, icons and right-pinned Switches stay pixel-aligned.
    let sodium_icon = app
        .screen()
        .layout("label:Sodium 图标")?
        .ok_or("missing Sodium icon")?
        .bounds;
    let iris_icon = app
        .screen()
        .layout("label:Iris Shaders 图标")?
        .ok_or("missing Iris icon")?
        .bounds;
    let sodium_switch = press_bounds(&app, "label:启用或禁用模组 Sodium")?;
    let iris_switch = press_bounds(&app, "label:启用或禁用模组 Iris Shaders")?;
    assert!(
        (sodium_icon.origin.x.0 - iris_icon.origin.x.0).abs() <= 0.1
            && (sodium_switch.origin.x.0 - iris_switch.origin.x.0).abs() <= 0.1,
        "Update button on updatable row must preserve strict pixel alignment of icon & Switch columns"
    );

    // Filter to `可更新 (1)` -> isolates Sodium cleanly.
    app.press("text:可更新 (1)")?;
    app.settle();
    assert!(
        app.screen().layout("text:Sodium")?.is_some()
            && app.screen().layout("text:Iris Shaders")?.is_none(),
        "Filtering by `可更新 (1)` must show only updatable mods"
    );

    // Inspect Sodium in drawer -> shows `发现可用更新` and `更新至 v0.6.13`.
    app.press("label:查看模组详情 Sodium")?;
    app.settle();
    assert!(
        app.screen().layout("text:发现可用更新")?.is_some()
            && app.screen().layout("text:更新至 v0.6.13")?.is_some(),
        "ModDetailDrawer must expose update summary and one-click `更新至 v0.6.13` button"
    );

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
fn mods_section_two_pane_focus_reaches_top_actions_and_rows_without_sidebar_escape() -> TestResult {
    let _session = acquire_session()?;

    let created = LauncherInstances::create_java(CreateInstanceInputDto {
        name: "模组焦点测试".to_owned(),
        folder_name: None,
        game_version: "1.21.4".to_owned(),
        loader_kind: Some("neoforge".to_owned()),
        loader_version: Some("21.4.123-beta".to_owned()),
    })?;
    let instance_uuid = uuid::Uuid::parse_str(&created.id)?;
    let mods_dir = ore_nsh_bridge::ensure_mods_dir_for_test(instance_uuid)?;

    write_zip_mod(
        &mods_dir.join("iris-1.8.4.jar"),
        "META-INF/neoforge.mods.toml",
        r#"
[[mods]]
modId="iris"
displayName="Iris Shaders"
version="1.8.4"
"#,
        None,
    )?;
    write_zip_mod(
        &mods_dir.join("sodium-0.6.5.jar"),
        "META-INF/neoforge.mods.toml",
        r#"
[[mods]]
modId="sodium"
displayName="Sodium"
version="0.6.5"
"#,
        None,
    )?;

    let mut app = start_desktop_app()?;
    app.press("text:实例")?;
    app.settle();
    app.press("label:模组焦点测试")?;
    app.settle();
    app.press("label:模组管理")?;
    app.settle();
    assert!(
        wait_for_layout(&mut app, "text:Iris Shaders", 30, 15)?,
        "Mods list must load before keyboard focus navigation check"
    );

    // Activate keyboard navigation on sidebar, move down to `模组管理` and press `right`
    // -> must jump directly into top-left action button `添加模组`.
    for _ in 0..5 {
        app.press_keys(&["down"])?;
        app.settle();
        tick_ms(&mut app, 30)?;
        if let Some(ring) = white_focus_ring_bounds(app.screen()) {
            let nav_mods = press_bounds(&app, "label:模组管理")?;
            if bounds_overlap(ring, nav_mods) {
                break;
            }
        }
    }
    let nav_mods_bounds = press_bounds(&app, "label:模组管理")?;
    let on_nav_ring = white_focus_ring_bounds(app.screen())
        .ok_or("expected focus ring on `模组管理` sidebar item")?;
    assert!(
        bounds_overlap(on_nav_ring, nav_mods_bounds),
        "Sidebar focus must reach `模组管理`: ring={on_nav_ring:?}, nav={nav_mods_bounds:?}"
    );

    app.press_keys(&["right"])?;
    app.settle();
    tick_ms(&mut app, 40)?;
    let add_btn_bounds = press_bounds(&app, "text:添加模组")?;
    let top_ring = white_focus_ring_bounds(app.screen())
        .ok_or("Pressing `right` from `模组管理` must focus `添加模组`")?;
    assert!(
        bounds_overlap(top_ring, add_btn_bounds),
        "Pressing `right` from `模组管理` must land on top-left `添加模组`: ring={top_ring:?}, add={add_btn_bounds:?}"
    );

    // Pressing `up` at the top edge of right pane must NEVER jump across to the left sidebar.
    app.press_keys(&["up"])?;
    app.settle();
    tick_ms(&mut app, 40)?;
    let top_clamped_ring = white_focus_ring_bounds(app.screen())
        .ok_or("Focus ring must remain visible after top-edge `up`")?;
    assert!(
        top_clamped_ring.origin.x.0 >= 380.0 && bounds_overlap(top_clamped_ring, add_btn_bounds),
        "Pressing `up` on top action bar must stay in right pane (never escape to left sidebar): ring={top_clamped_ring:?}"
    );

    // Pressing `right` moves across the top action bar (`导入本地 .jar`).
    app.press_keys(&["right"])?;
    app.settle();
    tick_ms(&mut app, 40)?;
    let import_bounds = press_bounds(&app, "text:导入本地 .jar")?;
    let import_ring =
        white_focus_ring_bounds(app.screen()).ok_or("expected focus ring on `导入本地 .jar`")?;
    assert!(
        bounds_overlap(import_ring, import_bounds),
        "Pressing `right` from `添加模组` must focus `导入本地 .jar`: ring={import_ring:?}, import={import_bounds:?}"
    );

    // Traverse downward through Search -> Segmented Filter -> Mod Row 1 -> Mod Row 2.
    let mut reached_row1 = false;
    let mut reached_row2 = false;
    let row1_bounds = press_bounds(&app, "label:查看模组详情 Iris Shaders")?;
    let row2_bounds = press_bounds(&app, "label:查看模组详情 Sodium")?;
    for _ in 0..8 {
        app.press_keys(&["down"])?;
        app.settle();
        tick_ms(&mut app, 40)?;
        let ring = white_focus_ring_bounds(app.screen())
            .ok_or("Focus ring must stay visible while descending Mods pane")?;
        assert!(
            ring.origin.x.0 >= 380.0,
            "Vertical `down` inside Mods pane must NEVER jump to left sidebar: ring={ring:?}"
        );
        if bounds_overlap(ring, row1_bounds) {
            reached_row1 = true;
        }
        if bounds_overlap(ring, row2_bounds) {
            reached_row2 = true;
            break;
        }
    }
    assert!(
        reached_row1 && reached_row2,
        "Vertical `down` in Mods pane must reach both mod rows (row1={reached_row1}, row2={reached_row2})"
    );

    // Pressing `down` past the last mod row must NEVER jump across to the left sidebar.
    app.press_keys(&["down"])?;
    app.settle();
    tick_ms(&mut app, 40)?;
    let bottom_ring = white_focus_ring_bounds(app.screen())
        .ok_or("Focus ring must remain on last mod row at bottom edge")?;
    assert!(
        bottom_ring.origin.x.0 >= 380.0 && bounds_overlap(bottom_ring, row2_bounds),
        "Pressing `down` at bottom of Mods list must stay on last row (never jump to sidebar): ring={bottom_ring:?}"
    );

    // Pressing `right` on the mod row moves to its sibling Switch, and `enter` toggles Sodium off.
    app.press_keys(&["right"])?;
    app.settle();
    tick_ms(&mut app, 40)?;
    let sodium_switch = press_bounds(&app, "label:启用或禁用模组 Sodium")?;
    let switch_ring = white_focus_ring_bounds(app.screen())
        .ok_or("Pressing `right` on mod row must focus its trailing Switch")?;
    assert!(
        bounds_overlap(switch_ring, sodium_switch),
        "Pressing `right` on Sodium row must focus its Switch: ring={switch_ring:?}, switch={sodium_switch:?}"
    );

    app.press_keys(&["enter"])?;
    app.settle();
    assert!(
        wait_for_text_contains(&mut app, "已禁用 (1)", 30, 15),
        "Pressing `enter` on focused mod Switch must toggle Sodium to disabled"
    );

    // Pressing `left` returns to the row inspect button and `enter` opens ModDetailDrawer.
    app.press_keys(&["left"])?;
    app.settle();
    tick_ms(&mut app, 40)?;
    app.press_keys(&["enter"])?;
    app.settle();
    tick_ms(&mut app, 120)?;
    assert!(
        app.screen().layout("text:模组详情")?.is_some(),
        "Pressing `enter` on focused mod row must open ModDetailDrawer"
    );

    // Pressing `escape` closes ModDetailDrawer, next `escape` returns focus to `模组管理` sidebar,
    // and final `escape` exits Instance Detail back to Instances list.
    app.press_keys(&["escape"])?;
    app.settle();
    tick_ms(&mut app, 260)?;
    assert!(
        app.screen().layout("text:模组详情")?.is_none(),
        "First `escape` must close ModDetailDrawer"
    );

    app.press_keys(&["escape"])?;
    app.settle();
    tick_ms(&mut app, 40)?;
    let returned_nav_ring = white_focus_ring_bounds(app.screen())
        .ok_or("Second `escape` from right pane must focus `模组管理` in left sidebar")?;
    assert!(
        bounds_overlap(returned_nav_ring, nav_mods_bounds),
        "Second `escape` must return focus to `模组管理` sidebar item: ring={returned_nav_ring:?}"
    );

    app.press_keys(&["escape"])?;
    app.settle();
    tick_ms(&mut app, 80)?;
    assert!(
        app.screen().layout("text:新建实例")?.is_some(),
        "Final `escape` from left sidebar must exit Instance Detail back to Instances list"
    );
    Ok(())
}
