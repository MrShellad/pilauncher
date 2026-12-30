//! End-to-end headless NSH verification for Resource Downloads (`DownloadsPage`) focus navigation:
//! - Pointer mode must NEVER show a fake `#FFFFFF` border on the first list row
//! - Keyboard & native gamepad navigation across category `SegmentedControl`, `FocusableSelect`
//!   (with trapped dropdown `MenuItem` navigation and focus restoration), `MarketSearchDialog`
//!   (with quick-search chips), `MarketListRow`, `MarketDetailPage` (`下载安装` / tabs / versions),
//!   and `MarketInstallDrawer` (with trapped compatible instance rows and `Esc`/`B` unwind)

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;
use tokio::sync::Notify;

use async_trait::async_trait;
use ore_domain::{
    GamepadGlyphStyle, MarketCategory, MarketContentKind, MarketEnvironment, MarketProjectDetail,
    MarketProjectSummary, MarketProjectVersion, MarketSearchQuery, MarketSearchResult,
    MarketVersionFile, NavAction, OreResult,
};
use ore_nsh_bridge::{CreateInstanceInputDto, LauncherInstances};
use ore_ports::MarketplaceProvider;
use tokio_util::sync::CancellationToken;

use crate::harness::{
    TestResult, acquire_session, compiled_bundle, press_bounds, start_desktop_app, tick_ms,
    wait_for_text_contains,
};

fn white_focus_ring_bounds(
    screen: &nsh_testing::Screen,
) -> Option<nsh_core::Bounds<nsh_core::Points>> {
    screen.layout_nodes().iter().find_map(|node| {
        let is_white = screen
            .view_style(&format!("view:{}", node.id))
            .ok()
            .flatten()
            .is_some_and(|st| st.border_colors.iter().all(|&c| c == 0xFFFF_FFFF));
        is_white.then_some(node.bounds)
    })
}

fn has_white_focus_ring(screen: &nsh_testing::Screen) -> bool {
    white_focus_ring_bounds(screen).is_some()
}

fn send_pad(app: &mut nsh_testing::Headless, action: NavAction) -> TestResult {
    ore_nsh_bridge::inject_gamepad_action_for_test(
        action,
        GamepadGlyphStyle::Xbox,
        Some("Xbox Wireless Controller".to_owned()),
    );
    tick_ms(app, 100)
}

struct StubMarketplaceProvider;

impl StubMarketplaceProvider {
    fn sample_projects() -> Vec<MarketProjectSummary> {
        let mut projects = vec![
            MarketProjectSummary {
                id: "proj-sodium".to_owned(),
                slug: "sodium".to_owned(),
                title: "Sodium".to_owned(),
                description: "Modern rendering engine for Minecraft.".to_owned(),
                author: "jellysquid3".to_owned(),
                icon_url: None,
                kind: MarketContentKind::Mod,
                categories: vec!["optimization".to_owned(), "adventure".to_owned()],
                loaders: vec!["fabric".to_owned(), "neoforge".to_owned()],
                game_versions: vec!["1.21.4".to_owned(), "1.21.1".to_owned()],
                environment: MarketEnvironment::Client,
                downloads: 42_000_000,
                follows: 120_000,
                date_modified: "2026-12-01T00:00:00Z".to_owned(),
            },
            MarketProjectSummary {
                id: "proj-iris".to_owned(),
                slug: "iris".to_owned(),
                title: "Iris Shaders".to_owned(),
                description: "Modern shaders mod for Minecraft.".to_owned(),
                author: "coderbot".to_owned(),
                icon_url: None,
                kind: MarketContentKind::Mod,
                categories: vec!["optimization".to_owned()],
                loaders: vec!["fabric".to_owned(), "neoforge".to_owned()],
                game_versions: vec!["1.21.4".to_owned(), "1.21.1".to_owned()],
                environment: MarketEnvironment::Client,
                downloads: 28_000_000,
                follows: 95_000,
                date_modified: "2026-12-02T00:00:00Z".to_owned(),
            },
            MarketProjectSummary {
                id: "proj-complementary".to_owned(),
                slug: "complementary-reimagined".to_owned(),
                title: "Complementary Reimagined".to_owned(),
                description: "Preserving the elements of Minecraft with exceptional quality."
                    .to_owned(),
                author: "EminGT".to_owned(),
                icon_url: None,
                kind: MarketContentKind::Shader,
                categories: vec!["realistic".to_owned()],
                loaders: vec!["iris".to_owned()],
                game_versions: vec!["1.21.4".to_owned()],
                environment: MarketEnvironment::Client,
                downloads: 18_000_000,
                follows: 70_000,
                date_modified: "2026-12-03T00:00:00Z".to_owned(),
            },
            MarketProjectSummary {
                id: "proj-fabulously-optimized".to_owned(),
                slug: "fabulously-optimized".to_owned(),
                title: "Fabulously Optimized".to_owned(),
                description: "Simple Minecraft modpack focusing on performance and graphics."
                    .to_owned(),
                author: "robotkoer".to_owned(),
                icon_url: None,
                kind: MarketContentKind::Modpack,
                categories: vec!["optimization".to_owned()],
                loaders: vec!["fabric".to_owned()],
                game_versions: vec!["1.21.4".to_owned()],
                environment: MarketEnvironment::Client,
                downloads: 12_500_000,
                follows: 64_000,
                date_modified: "2026-12-04T00:00:00Z".to_owned(),
            },
        ];

        for idx in 2..=10 {
            projects.push(MarketProjectSummary {
                id: format!("proj-shader-{idx}"),
                slug: format!("sample-shader-{idx}"),
                title: format!("Sample Shader {idx}"),
                description: format!("Atmospheric shader pack #{idx}."),
                author: "shader_author".to_owned(),
                icon_url: None,
                kind: MarketContentKind::Shader,
                categories: vec!["realistic".to_owned()],
                loaders: vec!["iris".to_owned()],
                game_versions: vec!["1.21.4".to_owned()],
                environment: MarketEnvironment::Client,
                downloads: 500_000 / idx as u64,
                follows: 5_000 / idx as u64,
                date_modified: format!("2026-12-{idx:02}T00:00:00Z"),
            });
        }

        for idx in 3..=12 {
            projects.push(MarketProjectSummary {
                id: format!("proj-mod-{idx}"),
                slug: format!("sample-mod-{idx}"),
                title: format!("Sample Mod {idx}"),
                description: format!("Performance and gameplay enhancement mod #{idx}."),
                author: "ore_tester".to_owned(),
                icon_url: None,
                kind: MarketContentKind::Mod,
                categories: vec!["optimization".to_owned()],
                loaders: vec!["fabric".to_owned(), "neoforge".to_owned()],
                game_versions: vec!["1.21.4".to_owned()],
                environment: MarketEnvironment::Client,
                downloads: 1_000_000 / idx as u64,
                follows: 10_000 / idx as u64,
                date_modified: format!("2026-12-{idx:02}T00:00:00Z"),
            });
        }
        projects
    }
}

#[async_trait]
impl MarketplaceProvider for StubMarketplaceProvider {
    fn provider_id(&self) -> &'static str {
        "modrinth"
    }

    async fn list_categories(&self, _cancel: CancellationToken) -> OreResult<Vec<MarketCategory>> {
        Ok(vec![
            MarketCategory {
                provider_id: "adventure".to_owned(),
                canonical_key: "adventure".to_owned(),
                kind: MarketContentKind::Mod,
                group: "categories".to_owned(),
                fallback_label: "Adventure".to_owned(),
            },
            MarketCategory {
                provider_id: "cursed".to_owned(),
                canonical_key: "cursed".to_owned(),
                kind: MarketContentKind::Mod,
                group: "categories".to_owned(),
                fallback_label: "Cursed".to_owned(),
            },
            MarketCategory {
                provider_id: "mobs".to_owned(),
                canonical_key: "mobs".to_owned(),
                kind: MarketContentKind::Mod,
                group: "categories".to_owned(),
                fallback_label: "Mobs".to_owned(),
            },
            MarketCategory {
                provider_id: "optimization".to_owned(),
                canonical_key: "optimization".to_owned(),
                kind: MarketContentKind::Mod,
                group: "categories".to_owned(),
                fallback_label: "Optimization".to_owned(),
            },
            MarketCategory {
                provider_id: "realistic".to_owned(),
                canonical_key: "realistic".to_owned(),
                kind: MarketContentKind::Shader,
                group: "categories".to_owned(),
                fallback_label: "Realistic".to_owned(),
            },
        ])
    }

    async fn search(
        &self,
        query: &MarketSearchQuery,
        _cancel: CancellationToken,
    ) -> OreResult<MarketSearchResult> {
        let needle = query.query.trim().to_ascii_lowercase();
        let hits: Vec<MarketProjectSummary> = Self::sample_projects()
            .into_iter()
            .filter(|p| p.kind == query.kind)
            .filter(|p| needle.is_empty() || p.title.to_ascii_lowercase().contains(&needle))
            .collect();
        let total_hits = hits.len() as u32;
        Ok(MarketSearchResult {
            hits,
            offset: query.offset,
            limit: query.limit,
            total_hits,
        })
    }

    async fn get_project(
        &self,
        id_or_slug: &str,
        _cancel: CancellationToken,
    ) -> OreResult<MarketProjectDetail> {
        let sum = Self::sample_projects()
            .into_iter()
            .find(|p| p.id == id_or_slug || p.slug == id_or_slug)
            .unwrap_or_else(|| Self::sample_projects().remove(0));
        Ok(MarketProjectDetail {
            id: sum.id,
            slug: sum.slug,
            title: sum.title,
            description: sum.description,
            body: "## Overview\n\nHigh-performance Minecraft rendering.".to_owned(),
            author: sum.author,
            icon_url: None,
            kind: sum.kind,
            categories: sum.categories,
            loaders: sum.loaders,
            game_versions: sum.game_versions,
            environment: sum.environment,
            downloads: sum.downloads,
            follows: sum.follows,
            updated_at: sum.date_modified.clone(),
            published_at: sum.date_modified,
            license_id: Some("LGPL-3.0-only".to_owned()),
            source_url: None,
            issues_url: None,
            wiki_url: None,
            gallery: Vec::new(),
        })
    }

    async fn list_versions(
        &self,
        id_or_slug: &str,
        _loaders: &[String],
        _game_versions: &[String],
        _cancel: CancellationToken,
    ) -> OreResult<Vec<MarketProjectVersion>> {
        let versions = (1..=10)
            .map(|idx| MarketProjectVersion {
                id: format!("ver-{id_or_slug}-{idx}"),
                project_id: id_or_slug.to_owned(),
                name: format!("Release 1.{idx}.0"),
                version_number: format!("1.{idx}.0"),
                version_type: "release".to_owned(),
                date_published: format!("2026-12-{idx:02}T00:00:00Z"),
                downloads: 1000 * idx as u64,
                loaders: vec!["fabric".to_owned(), "neoforge".to_owned()],
                game_versions: vec!["1.21.4".to_owned()],
                files: vec![MarketVersionFile {
                    url: format!("https://example.invalid/{id_or_slug}-1.{idx}.0.jar"),
                    filename: format!("{id_or_slug}-1.{idx}.0.jar"),
                    primary: true,
                    size: 512_000,
                    sha1: None,
                    sha512: None,
                    fallback_webpage_url: None,
                }],
                dependencies: Vec::new(),
            })
            .collect();
        Ok(versions)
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
}

#[test]
fn downloads_page_toolbar_select_dropdown_and_search_dialog_work_with_focus_navigation()
-> TestResult {
    let _session = acquire_session()?;
    ore_nsh_bridge::set_market_provider_for_test(Some(Arc::new(StubMarketplaceProvider)))?;

    let mut app = start_desktop_app()?;
    app.press("text:下载")?;
    app.settle();
    assert!(
        wait_for_text_contains(&mut app, "Iris Shaders", 40, 25),
        "Stub marketplace list should render Sodium and Iris Shaders"
    );

    // Pointer mode must NEVER show a fake permanent `#FFFFFF` border on the first row.
    assert!(
        !has_white_focus_ring(app.screen()),
        "DownloadsPage in pointer mode must NOT display any `#FFFFFF` focus ring"
    );

    // Gamepad `Down` wakes focus on the active category tab (`模组`) and reveals InputLegend.
    send_pad(&mut app, NavAction::Down)?;
    assert!(
        has_white_focus_ring(app.screen()),
        "Gamepad navigation on DownloadsPage must illuminate a real `#FFFFFF` focus ring"
    );
    assert!(
        app.screen().layout("label:当前可用快捷键提示栏")?.is_some(),
        "Gamepad navigation on DownloadsPage must reveal InputLegend"
    );

    // Move Right across `模组` -> `光影包` -> `材质包` -> `排序方式` Select, open dropdown, trap tabs, select `最近更新`.
    for _ in 0..3 {
        send_pad(&mut app, NavAction::Right)?;
    }
    send_pad(&mut app, NavAction::Confirm)?;
    tick_ms(&mut app, 80)?;
    assert!(
        app.screen().texts().iter().any(|t| t.contains("最近更新")),
        "Confirming focused `排序方式` Select via gamepad must open dropdown options; texts={:?}",
        app.screen().texts()
    );

    // While Select dropdown is open (`trap: true`), `]` must NOT switch top-level tabs away from 下载.
    app.press_keys(&["]"])?;
    app.settle();
    assert!(
        app.screen().texts().iter().any(|t| t.contains("最近更新")),
        "Trapped Select dropdown must block underlying top-level tab cycling"
    );

    // Move down to `最近更新` and confirm -> closes dropdown and applies new sort option.
    send_pad(&mut app, NavAction::Down)?;
    send_pad(&mut app, NavAction::Confirm)?;
    tick_ms(&mut app, 80)?;
    // Confirming `最近更新` in Select dropdown must apply it and close the dropdown.
    assert!(
        app.screen().texts().iter().any(|t| t.contains("最近更新"))
            && !app.screen().texts().iter().any(|t| t.contains("最多收藏")),
        "Confirming `最近更新` in Select dropdown must apply it and close the dropdown"
    );

    // Move Right across `模组加载器` -> `游戏版本` -> `内容分类` Select and open it to verify
    // localized categories with Modrinth-adapted SVG icons render and select cleanly.
    for _ in 0..3 {
        send_pad(&mut app, NavAction::Right)?;
    }
    send_pad(&mut app, NavAction::Confirm)?;
    tick_ms(&mut app, 100)?;
    // Opening `内容分类` dropdown must render localized categories with SVG icons; texts={:?}
    assert!(
        app.screen().texts().iter().any(|t| t.contains("冒险探索"))
            && app.screen().texts().iter().any(|t| t.contains("生物生态"))
            && app.screen().texts().iter().any(|t| t.contains("性能优化")),
        "Opening `内容分类` dropdown must render localized categories with SVG icons; texts={:?}",
        app.screen().texts()
    );
    send_pad(&mut app, NavAction::Back)?;
    tick_ms(&mut app, 80)?;

    // Verify icon-to-text vertical pixel alignment inside MarketListRow Category badge (`冒险探索`):
    // 12×12 icon center Y and 12pt/16pt text center Y must align within 0.5pt.
    {
        let text_bounds = app
            .screen()
            .layout("text:冒险探索")?
            .ok_or("missing badge label `text:冒险探索`")?
            .bounds;
        let text_center_y = text_bounds.origin.y.0 + text_bounds.size.height.0 * 0.5;
        let nodes = app.screen().layout_nodes();
        let icon_bounds = nodes
            .iter()
            .find(|n| {
                let b = n.bounds;
                (b.size.width.0 - 12.0).abs() <= 0.5
                    && (b.size.height.0 - 12.0).abs() <= 0.5
                    && b.origin.x.0 < text_bounds.origin.x.0
                    && (text_bounds.origin.x.0 - (b.origin.x.0 + b.size.width.0)) <= 10.0
                    && ((b.origin.y.0 + b.size.height.0 * 0.5) - text_center_y).abs() <= 4.0
            })
            .ok_or("missing 12px icon beside `text:冒险探索`")?
            .bounds;
        let icon_center_y = icon_bounds.origin.y.0 + icon_bounds.size.height.0 * 0.5;
        assert!(
            (icon_center_y - text_center_y).abs() <= 0.5,
            "Category badge `冒险探索` icon center ({icon_center_y:.2}) and text center ({text_center_y:.2}) must be pixel-aligned (<= 0.5pt)"
        );
    }

    // Verify the fused icon + loader strip shares one outer border (`76×98` at 1.0x) with zero
    // vertical gap between the square icon (`72px` inner) and the unified `#D6C285` loader bar (`22px` incl. shared top seam).
    {
        let frame = app
            .screen()
            .layout("label:Sodium 图标与加载器组合")?
            .ok_or("missing fused icon+loader frame for Sodium")?
            .bounds;
        let bar = app
            .screen()
            .layout("label:Sodium 支持加载器条")?
            .ok_or("missing unified loader bar for Sodium")?
            .bounds;
        assert!(
            (frame.size.width.0 - 76.0).abs() <= 0.5 && (frame.size.height.0 - 98.0).abs() <= 0.5,
            "Fused icon+loader frame must be compact 76×98 at 1.0x; got {frame:?}"
        );
        assert!(
            (bar.origin.y.0 - (frame.origin.y.0 + 74.0)).abs() <= 0.5
                && ((bar.origin.y.0 + bar.size.height.0)
                    - (frame.origin.y.0 + frame.size.height.0 - 2.0))
                    .abs()
                    <= 0.5,
            "Unified loader bar must sit flush against icon bottom seam inside shared frame; frame={frame:?}, bar={bar:?}"
        );
    }

    // Gamepad ContextAction (`Y`) must open MarketSearchDialog (previously broken `store.searchOpen`).
    send_pad(&mut app, NavAction::ContextAction)?;
    tick_ms(&mut app, 100)?;
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("搜索模组与资源")),
        "Gamepad Y (`ContextAction`) on DownloadsPage must open MarketSearchDialog"
    );

    // Pressing Back (`B`) closes MarketSearchDialog cleanly.
    send_pad(&mut app, NavAction::Back)?;
    tick_ms(&mut app, 250)?;
    assert!(
        !app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("搜索模组与资源")),
        "Gamepad Back must dismiss MarketSearchDialog cleanly"
    );

    Ok(())
}

#[test]
fn downloads_page_list_to_detail_versions_and_install_drawer_roundtrip_without_mouse() -> TestResult
{
    let _session = acquire_session()?;
    ore_nsh_bridge::set_market_provider_for_test(Some(Arc::new(StubMarketplaceProvider)))?;

    let _fabric = LauncherInstances::create_java(CreateInstanceInputDto {
        name: "Fabric 测试服".to_owned(),
        folder_name: None,
        game_version: "1.21.4".to_owned(),
        loader_kind: Some("fabric".to_owned()),
        loader_version: Some("0.16.10".to_owned()),
    })?;

    let mut app = start_desktop_app()?;
    app.press_keys(&["mod+3"])?;
    app.settle();
    assert!(
        wait_for_text_contains(&mut app, "Iris Shaders", 40, 25),
        "Stub marketplace list should load under `mod+3` Downloads tab"
    );

    // Wake focus on `模组` -> Down to `Sodium` -> Down to `Iris Shaders` -> Confirm opens detail page.
    send_pad(&mut app, NavAction::Down)?;
    send_pad(&mut app, NavAction::Down)?;
    send_pad(&mut app, NavAction::Down)?;
    send_pad(&mut app, NavAction::Confirm)?;
    assert!(
        wait_for_text_contains(&mut app, "项目简介", 40, 25),
        "Confirming focused `Iris Shaders` row must open MarketDetailPage; texts={:?}",
        app.screen().texts()
    );
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("Iris Shaders"))
            && has_white_focus_ring(app.screen()),
        "Entering MarketDetailPage via gamepad must illuminate focus on primary `下载安装` button"
    );

    // Verify icon-to-text vertical pixel alignment inside MarketDetailPage badges & chips
    // (`性能优化` 12px icon, `客户端` 12px icon, `Fabric` 14px icon).
    for (text_query, expected_icon_size) in [
        ("text:性能优化", 12.0_f32),
        ("text:客户端", 12.0_f32),
        ("text:Fabric", 14.0_f32),
    ] {
        let text_bounds = app
            .screen()
            .layout(text_query)?
            .ok_or_else(|| format!("missing detail badge label `{text_query}`"))?
            .bounds;
        let text_center_y = text_bounds.origin.y.0 + text_bounds.size.height.0 * 0.5;
        let nodes = app.screen().layout_nodes();
        let icon_bounds = nodes
            .iter()
            .find(|n| {
                let b = n.bounds;
                (b.size.width.0 - expected_icon_size).abs() <= 0.5
                    && (b.size.height.0 - expected_icon_size).abs() <= 0.5
                    && b.origin.x.0 < text_bounds.origin.x.0
                    && (text_bounds.origin.x.0 - (b.origin.x.0 + b.size.width.0)) <= 10.0
                    && ((b.origin.y.0 + b.size.height.0 * 0.5) - text_center_y).abs() <= 4.0
            })
            .ok_or_else(|| format!("missing {expected_icon_size}px icon beside `{text_query}`"))?
            .bounds;
        let icon_center_y = icon_bounds.origin.y.0 + icon_bounds.size.height.0 * 0.5;
        assert!(
            (icon_center_y - text_center_y).abs() <= 0.5,
            "Detail badge `{text_query}` icon center ({icon_center_y:.2}) and text center ({text_center_y:.2}) must be pixel-aligned (<= 0.5pt)"
        );
    }

    // Navigate Right from `下载安装` to `项目简介`, then Right to `版本列表` and Confirm to switch tab.
    send_pad(&mut app, NavAction::Right)?;
    send_pad(&mut app, NavAction::Right)?;
    send_pad(&mut app, NavAction::Confirm)?;
    tick_ms(&mut app, 100)?;
    assert!(
        app.screen().texts().iter().any(|t| t.contains("1.1.0")),
        "Gamepad navigation to `版本列表` tab and Confirm must display paginated version rows; texts={:?}",
        app.screen().texts()
    );

    // Gamepad PrimaryAction (`X`) on MarketDetailPage opens MarketInstallDrawer (`trap: true`).
    send_pad(&mut app, NavAction::PrimaryAction)?;
    tick_ms(&mut app, 120)?;
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("安装 Iris Shaders"))
            && app
                .screen()
                .texts()
                .iter()
                .any(|t| t.contains("Fabric 测试服")),
        "Gamepad PrimaryAction on MarketDetailPage must open MarketInstallDrawer with compatible Fabric instance"
    );
    assert!(
        has_white_focus_ring(app.screen()),
        "Opening MarketInstallDrawer via gamepad must illuminate `#FFFFFF` focus ring on compatible instance row"
    );

    // Trapped install drawer blocks `]` tab switching.
    app.press_keys(&["]"])?;
    app.settle();
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("安装 Iris Shaders")),
        "Trapped MarketInstallDrawer must block underlying tab switching"
    );

    // First Back closes MarketInstallDrawer; second Back returns to DownloadsPage list.
    send_pad(&mut app, NavAction::Back)?;
    tick_ms(&mut app, 250)?;
    assert!(
        !app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("安装 Iris Shaders"))
            && app.screen().texts().iter().any(|t| t.contains("项目简介")),
        "First Back must close MarketInstallDrawer and stay on MarketDetailPage"
    );

    send_pad(&mut app, NavAction::Back)?;
    tick_ms(&mut app, 150)?;
    assert!(
        !app.screen().texts().iter().any(|t| t.contains("项目简介"))
            && app.screen().texts().iter().any(|t| t.contains("Sodium")),
        "Second Back must close MarketDetailPage and return to DownloadsPage list"
    );
    assert!(
        has_white_focus_ring(app.screen()),
        "Returning from MarketDetailPage via Back must restore `#FFFFFF` focus ring on DownloadsPage"
    );

    Ok(())
}

#[test]
fn downloads_page_pure_keyboard_navigates_rows_detail_and_pointer_extinguishes_ring() -> TestResult
{
    let _session = acquire_session()?;
    ore_nsh_bridge::set_market_provider_for_test(Some(Arc::new(StubMarketplaceProvider)))?;

    let mut app = start_desktop_app()?;
    app.press_keys(&["mod+3"])?;
    app.settle();
    assert!(
        wait_for_text_contains(&mut app, "Iris Shaders", 40, 25),
        "Stub marketplace list should load under `mod+3` Downloads tab"
    );

    // Pure keyboard `down` -> `down` -> `enter` opens Sodium detail page.
    app.press_keys(&["down"])?;
    app.settle();
    tick_ms(&mut app, 60)?;
    assert!(
        has_white_focus_ring(app.screen()),
        "Keyboard `down` on DownloadsPage must illuminate a real `#FFFFFF` focus ring"
    );

    app.press_keys(&["down"])?;
    app.settle();
    tick_ms(&mut app, 60)?;
    app.press_keys(&["enter"])?;
    app.settle();
    assert!(
        wait_for_text_contains(&mut app, "项目简介", 40, 25),
        "Keyboard `down` -> `down` -> `enter` must open Sodium MarketDetailPage; texts={:?}",
        app.screen().texts()
    );
    assert!(
        app.screen().texts().iter().any(|t| t.contains("Sodium")),
        "Detail page must display Sodium"
    );

    // Keyboard `escape` closes MarketDetailPage back to list.
    app.press_keys(&["escape"])?;
    app.settle();
    tick_ms(&mut app, 120)?;
    assert!(
        !app.screen().texts().iter().any(|t| t.contains("项目简介"))
            && app
                .screen()
                .texts()
                .iter()
                .any(|t| t.contains("Iris Shaders")),
        "Keyboard `escape` must return from MarketDetailPage to DownloadsPage list"
    );

    // Moving the mouse back to pointer control must extinguish the `#FFFFFF` focus ring.
    app.hover("text:Sodium")?;
    app.hover("text:Iris Shaders")?;
    app.settle();
    tick_ms(&mut app, 60)?;
    assert!(
        !has_white_focus_ring(app.screen()),
        "Switching back to mouse pointer on DownloadsPage must extinguish the `#FFFFFF` focus ring"
    );

    Ok(())
}

#[test]
fn downloads_page_first_row_ring_is_unclipped_and_mid_list_focus_stays_centered() -> TestResult {
    let _session = acquire_session()?;
    ore_nsh_bridge::set_market_provider_for_test(Some(Arc::new(StubMarketplaceProvider)))?;

    let mut app = start_desktop_app()?;
    app.press_keys(&["mod+3"])?;
    app.settle();
    assert!(
        wait_for_text_contains(&mut app, "Sample Mod 6", 40, 25),
        "Stub marketplace list should render 12 scrollable mod rows"
    );

    let scroll_bounds = app
        .screen()
        .layout("label:模组市场列表")?
        .ok_or("missing ScrollArea `label:模组市场列表`")?
        .bounds;

    // Step 1: Down wakes toolbar (`模组`), second Down focuses first list row (`Sodium`).
    // Verify the first row's `2px` `#FFFFFF` focus ring top edge is strictly unclipped inside ScrollArea.
    send_pad(&mut app, NavAction::Down)?;
    send_pad(&mut app, NavAction::Down)?;
    tick_ms(&mut app, 250)?;

    let first_ring = white_focus_ring_bounds(app.screen())
        .ok_or("first MarketListRow must illuminate a `#FFFFFF` focus ring")?;
    assert!(
        first_ring.origin.y.0 >= scroll_bounds.origin.y.0,
        "First row top focus ring ({:.1}) must NOT be clipped above ScrollArea top ({:.1})",
        first_ring.origin.y.0,
        scroll_bounds.origin.y.0
    );

    // Step 2: Advance 6 rows deeper into the middle of the 12-item list (`Sample Mod 7`).
    // Center-Anchored Scrolling (`vertical: "center"`) must anchor the focused row near the
    // vertical midpoint of the ScrollArea viewport instead of pinning it to the bottom edge.
    for _ in 0..6 {
        send_pad(&mut app, NavAction::Down)?;
    }
    tick_ms(&mut app, 450)?;

    let mid_ring = white_focus_ring_bounds(app.screen())
        .ok_or("middle MarketListRow must illuminate a `#FFFFFF` focus ring")?;
    let viewport_center_y = scroll_bounds.origin.y.0 + scroll_bounds.size.height.0 * 0.5;
    let ring_center_y = mid_ring.origin.y.0 + mid_ring.size.height.0 * 0.5;
    assert!(
        (ring_center_y - viewport_center_y).abs() <= 48.0,
        "Focused mid-list row center ({ring_center_y:.1}) must stay centered near ScrollArea midpoint ({viewport_center_y:.1}); ring={mid_ring:?}, scroll={scroll_bounds:?}"
    );
    assert!(
        mid_ring.origin.y.0 >= scroll_bounds.origin.y.0
            && mid_ring.origin.y.0 + mid_ring.size.height.0
                <= scroll_bounds.origin.y.0 + scroll_bounds.size.height.0 + 1.0,
        "Centered row focus ring must sit completely within ScrollArea viewport bounds"
    );

    // Step 3: Pressing Down past the last item must stop at the bottom edge (no wrap-around to top).
    for _ in 0..10 {
        send_pad(&mut app, NavAction::Down)?;
    }
    tick_ms(&mut app, 250)?;
    let bottom_ring =
        white_focus_ring_bounds(app.screen()).ok_or("bottom MarketListRow must remain focused")?;
    send_pad(&mut app, NavAction::Down)?;
    tick_ms(&mut app, 120)?;
    let after_extra_down = white_focus_ring_bounds(app.screen())
        .ok_or("focus must stay on bottom row after extra Down")?;
    assert!(
        (after_extra_down.origin.y.0 - bottom_ring.origin.y.0).abs() <= 2.0,
        "Pressing Down at the bottom of the list must NOT wrap around to the top (before={:.1}, after={:.1})",
        bottom_ring.origin.y.0,
        after_extra_down.origin.y.0
    );

    Ok(())
}

struct GatedMarketProvider {
    gate_open: AtomicBool,
    gate: Notify,
    search_calls: AtomicUsize,
}

impl GatedMarketProvider {
    fn open_gate(&self) {
        self.gate_open.store(true, Ordering::SeqCst);
        self.gate.notify_waiters();
    }

    fn close_gate(&self) {
        self.gate_open.store(false, Ordering::SeqCst);
    }
}

#[async_trait]
impl MarketplaceProvider for GatedMarketProvider {
    fn provider_id(&self) -> &'static str {
        "modrinth"
    }

    async fn list_categories(&self, cancel: CancellationToken) -> OreResult<Vec<MarketCategory>> {
        StubMarketplaceProvider.list_categories(cancel).await
    }

    async fn search(
        &self,
        query: &MarketSearchQuery,
        cancel: CancellationToken,
    ) -> OreResult<MarketSearchResult> {
        self.search_calls.fetch_add(1, Ordering::SeqCst);
        while !self.gate_open.load(Ordering::SeqCst) {
            self.gate.notified().await;
        }
        StubMarketplaceProvider.search(query, cancel).await
    }

    async fn get_project(
        &self,
        id_or_slug: &str,
        cancel: CancellationToken,
    ) -> OreResult<MarketProjectDetail> {
        StubMarketplaceProvider
            .get_project(id_or_slug, cancel)
            .await
    }

    async fn list_versions(
        &self,
        id_or_slug: &str,
        loaders: &[String],
        game_versions: &[String],
        cancel: CancellationToken,
    ) -> OreResult<Vec<MarketProjectVersion>> {
        StubMarketplaceProvider
            .list_versions(id_or_slug, loaders, game_versions, cancel)
            .await
    }

    async fn get_projects_batch(
        &self,
        ids: &[String],
        cancel: CancellationToken,
    ) -> OreResult<Vec<MarketProjectSummary>> {
        StubMarketplaceProvider
            .get_projects_batch(ids, cancel)
            .await
    }

    async fn lookup_version_by_sha1(
        &self,
        sha1: &str,
        cancel: CancellationToken,
    ) -> OreResult<Option<MarketProjectVersion>> {
        StubMarketplaceProvider
            .lookup_version_by_sha1(sha1, cancel)
            .await
    }
}

#[test]
fn downloads_page_shows_skeleton_on_miss_and_switches_cached_tabs_instantly() -> TestResult {
    let _session = acquire_session()?;
    let provider = Arc::new(GatedMarketProvider {
        gate_open: AtomicBool::new(false),
        gate: Notify::new(),
        search_calls: AtomicUsize::new(0),
    });
    ore_nsh_bridge::set_market_provider_for_test(Some(provider.clone()))?;

    let mut app = start_desktop_app()?;
    app.press("text:下载")?;
    app.settle();

    // While initial network fetch is gated in flight, OreUI Skeleton list must appear immediately.
    let initial_skeleton = app.screen().layout("label:正在加载资源列表骨架屏")?;
    assert!(
        initial_skeleton.is_some(),
        "DownloadsPage must immediately show MarketListSkeleton while initial fetch is pending; calls={}, texts={:?}",
        provider.search_calls.load(Ordering::SeqCst),
        app.screen().texts()
    );

    // Release gate so initial `模组` list resolves and replaces skeleton.
    provider.open_gate();
    assert!(
        wait_for_text_contains(&mut app, "Iris Shaders", 40, 25),
        "Initial mod list should replace skeleton once resolved"
    );
    assert!(
        app.screen()
            .layout("label:正在加载资源列表骨架屏")?
            .is_none(),
        "Skeleton must disappear once live items are rendered"
    );

    // Advance manual clock past the 80ms sibling prefetch timer so `光影包` & `材质包` warm into cache.
    tick_ms(&mut app, 150)?;
    for _ in 0..30 {
        app.settle();
        if provider.search_calls.load(Ordering::SeqCst) >= 3 {
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }

    let calls_before_switch = provider.search_calls.load(Ordering::SeqCst);

    // Close gate so ANY uncached network call would block: proves cached tab switches are 100% instant.
    provider.close_gate();
    app.press("text:光影包")?;
    app.settle();
    assert!(
        app.screen()
            .layout("label:正在加载资源列表骨架屏")?
            .is_none()
            && app
                .screen()
                .texts()
                .iter()
                .any(|t| t.contains("Complementary Reimagined")),
        "Switching to prefetched `光影包` must render immediately with zero skeleton flash; texts={:?}",
        app.screen().texts()
    );

    app.press("text:模组")?;
    app.settle();
    assert!(
        app.screen()
            .layout("label:正在加载资源列表骨架屏")?
            .is_none()
            && app.screen().texts().iter().any(|t| t.contains("Sodium")),
        "Switching back to cached `模组` must render immediately with zero skeleton flash"
    );
    assert_eq!(
        provider.search_calls.load(Ordering::SeqCst),
        calls_before_switch,
        "Cached tab switches must not issue redundant marketplace search requests"
    );

    // Changing to an uncached sort filter must immediately show the skeleton instead of freezing stale rows.
    app.press("text:下载量优先")?;
    app.settle();
    app.press("text:最近更新")?;
    app.settle();
    assert!(
        app.screen()
            .layout("label:正在加载资源列表骨架屏")?
            .is_some(),
        "Switching to an uncached filter must immediately show MarketListSkeleton"
    );

    provider.open_gate();
    Ok(())
}

struct StubCurseForgeProvider;

#[async_trait]
impl MarketplaceProvider for StubCurseForgeProvider {
    fn provider_id(&self) -> &'static str {
        "curseforge"
    }

    async fn list_categories(&self, _cancel: CancellationToken) -> OreResult<Vec<MarketCategory>> {
        Ok(vec![
            MarketCategory {
                provider_id: "406".to_owned(),
                canonical_key: "worldgen".to_owned(),
                kind: MarketContentKind::Mod,
                group: "categories".to_owned(),
                fallback_label: "World Gen".to_owned(),
            },
            MarketCategory {
                provider_id: "421".to_owned(),
                canonical_key: "library".to_owned(),
                kind: MarketContentKind::Mod,
                group: "categories".to_owned(),
                fallback_label: "API and Library".to_owned(),
            },
        ])
    }

    async fn search(
        &self,
        query: &MarketSearchQuery,
        _cancel: CancellationToken,
    ) -> OreResult<MarketSearchResult> {
        let hit = MarketProjectSummary {
            id: "238222".to_owned(),
            slug: "jei".to_owned(),
            title: "Just Enough Items (CurseForge)".to_owned(),
            description: "Item and recipe viewing mod from CurseForge.".to_owned(),
            author: "mezz".to_owned(),
            icon_url: None,
            kind: query.kind,
            categories: vec!["utility".to_owned()],
            loaders: vec!["neoforge".to_owned(), "forge".to_owned()],
            game_versions: vec!["1.21.4".to_owned()],
            environment: MarketEnvironment::Both,
            downloads: 290_000_000,
            follows: 42_000,
            date_modified: "2026-12-10T00:00:00Z".to_owned(),
        };
        Ok(MarketSearchResult {
            hits: vec![hit],
            offset: query.offset,
            limit: query.limit,
            total_hits: 1,
        })
    }

    async fn get_project(
        &self,
        _id_or_slug: &str,
        _cancel: CancellationToken,
    ) -> OreResult<MarketProjectDetail> {
        Ok(MarketProjectDetail {
            id: "238222".to_owned(),
            slug: "jei".to_owned(),
            title: "Just Enough Items (CurseForge)".to_owned(),
            description: "Item and recipe viewing mod from CurseForge.".to_owned(),
            body: "<p>View <b>recipes</b> &amp; items easily.</p><ul><li>Fast search</li></ul>"
                .to_owned(),
            author: "mezz".to_owned(),
            icon_url: None,
            kind: MarketContentKind::Mod,
            categories: vec!["utility".to_owned()],
            loaders: vec!["neoforge".to_owned(), "forge".to_owned()],
            game_versions: vec!["1.21.4".to_owned()],
            environment: MarketEnvironment::Both,
            downloads: 290_000_000,
            follows: 42_000,
            updated_at: "2026-12-10T00:00:00Z".to_owned(),
            published_at: "2020-01-01T00:00:00Z".to_owned(),
            license_id: None,
            source_url: None,
            issues_url: None,
            wiki_url: None,
            gallery: Vec::new(),
        })
    }

    async fn list_versions(
        &self,
        _id_or_slug: &str,
        _loaders: &[String],
        _game_versions: &[String],
        _cancel: CancellationToken,
    ) -> OreResult<Vec<MarketProjectVersion>> {
        Ok(vec![MarketProjectVersion {
            id: "5846810".to_owned(),
            project_id: "238222".to_owned(),
            name: "jei-1.21.4-neoforge-19.21.0.jar".to_owned(),
            version_number: "19.21.0".to_owned(),
            version_type: "release".to_owned(),
            date_published: "2026-12-10T00:00:00Z".to_owned(),
            downloads: 500_000,
            loaders: vec!["neoforge".to_owned()],
            game_versions: vec!["1.21.4".to_owned()],
            files: vec![MarketVersionFile {
                url: "https://edge.forgecdn.net/files/5846/810/jei.jar".to_owned(),
                filename: "jei-1.21.4-neoforge-19.21.0.jar".to_owned(),
                primary: true,
                size: 1_200_000,
                sha1: None,
                sha512: None,
                fallback_webpage_url: None,
            }],
            dependencies: Vec::new(),
        }])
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
}

#[test]
fn downloads_page_switches_between_modrinth_and_curseforge_providers_via_gamepad() -> TestResult {
    let _session = acquire_session()?;
    ore_nsh_bridge::set_market_providers_for_test(Some(vec![
        Arc::new(StubMarketplaceProvider),
        Arc::new(StubCurseForgeProvider),
    ]))?;

    let mut app = start_desktop_app()?;
    app.press("text:下载")?;
    app.settle();
    assert!(
        wait_for_text_contains(&mut app, "Iris Shaders", 40, 25),
        "Default provider (Modrinth) should load Sodium and Iris Shaders"
    );

    // Multi-provider mode must expose the `资源平台` Select showing `Modrinth`.
    assert!(
        app.screen().layout("label:资源平台")?.is_some(),
        "DownloadsPage must show `资源平台` Select when both Modrinth and CurseForge are registered"
    );

    // Wake focus on `模组` -> Right x3 moves across `光影包` -> `材质包` -> `资源平台` Select.
    send_pad(&mut app, NavAction::Down)?;
    for _ in 0..3 {
        send_pad(&mut app, NavAction::Right)?;
    }
    send_pad(&mut app, NavAction::Confirm)?;
    tick_ms(&mut app, 80)?;
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("CurseForge")),
        "Opening `资源平台` Select via gamepad must list `CurseForge`; texts={:?}",
        app.screen().texts()
    );

    // Move Down to `CurseForge` and Confirm -> switches live catalog to CurseForge.
    send_pad(&mut app, NavAction::Down)?;
    send_pad(&mut app, NavAction::Confirm)?;
    assert!(
        wait_for_text_contains(&mut app, "Just Enough Items (CurseForge)", 40, 25),
        "Switching provider to CurseForge must reload catalog with CurseForge results; texts={:?}",
        app.screen().texts()
    );

    // Move Down to the CurseForge row and Confirm -> opens detail page showing cleaned HTML body & CurseForge source.
    send_pad(&mut app, NavAction::Down)?;
    send_pad(&mut app, NavAction::Confirm)?;
    assert!(
        wait_for_text_contains(&mut app, "View recipes & items easily.", 40, 25),
        "CurseForge detail page must decode HTML entities and strip tags cleanly; texts={:?}",
        app.screen().texts()
    );
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("CurseForge")),
        "Detail sidebar must display active provider `CurseForge`"
    );

    Ok(())
}

#[test]
fn downloads_page_tab_switch_resets_scroll_to_top_and_detail_return_restores_position() -> TestResult
{
    let _session = acquire_session()?;
    ore_nsh_bridge::set_market_provider_for_test(Some(Arc::new(StubMarketplaceProvider)))?;

    let mut app = start_desktop_app()?;
    app.press("text:下载")?;
    app.settle();
    assert!(
        wait_for_text_contains(&mut app, "Sample Mod 8", 40, 25),
        "Stub marketplace list should render 12 scrollable mod rows"
    );

    let scroll_bounds = app
        .screen()
        .layout("label:模组市场列表")?
        .ok_or("missing ScrollArea `label:模组市场列表`")?
        .bounds;

    // 1. Scroll deep into the `模组` list so `Sodium` moves far above the viewport top
    //    and `Sample Mod 8` sits centered in the visible viewport.
    send_pad(&mut app, NavAction::Down)?;
    for _ in 0..8 {
        send_pad(&mut app, NavAction::Down)?;
    }
    tick_ms(&mut app, 450)?;

    let sodium_before_detail = app
        .screen()
        .layout("text:Sodium")?
        .ok_or("missing `text:Sodium` layout")?
        .bounds;
    let mod8_before_detail = app
        .screen()
        .layout("text:Sample Mod 8")?
        .ok_or("missing `text:Sample Mod 8` layout")?
        .bounds;
    assert!(
        sodium_before_detail.origin.y.0 < scroll_bounds.origin.y.0 - 150.0,
        "Expected `Sodium` ({:.1}) to be scrolled well above ScrollArea top ({:.1}) before entering detail",
        sodium_before_detail.origin.y.0,
        scroll_bounds.origin.y.0
    );

    // 2. Click `Sample Mod 8` with mouse (pointer mode: focus manager will NOT re-focus/reveal
    //    any row on return, so `ScrollArea` restoration is exercised end-to-end).
    app.press("text:Sample Mod 8")?;
    app.settle();
    assert!(
        wait_for_text_contains(&mut app, "项目简介", 40, 25),
        "Clicking `Sample Mod 8` must open MarketDetailPage; texts={:?}",
        app.screen().texts()
    );

    // Return to marketplace list via `返回市场`.
    app.press("text:返回市场")?;
    app.settle();
    tick_ms(&mut app, 200)?;
    assert!(
        wait_for_text_contains(&mut app, "Sample Mod 8", 40, 25),
        "Clicking `返回市场` must return to DownloadsPage list"
    );

    let sodium_after_detail = app
        .screen()
        .layout("text:Sodium")?
        .ok_or("missing `text:Sodium` layout after returning from detail")?
        .bounds;
    let mod8_after_detail = app
        .screen()
        .layout("text:Sample Mod 8")?
        .ok_or("missing `text:Sample Mod 8` layout after returning from detail")?
        .bounds;
    assert!(
        sodium_after_detail.origin.y.0 < scroll_bounds.origin.y.0 - 150.0,
        "Returning from detail page must restore scroll position instead of jumping to top (sodium_y={:.1}, scroll_top={:.1})",
        sodium_after_detail.origin.y.0,
        scroll_bounds.origin.y.0
    );
    assert!(
        (mod8_after_detail.origin.y.0 - mod8_before_detail.origin.y.0).abs() <= 8.0,
        "Returning from detail page must keep `Sample Mod 8` at its previous vertical position (before={:.1}, after={:.1})",
        mod8_before_detail.origin.y.0,
        mod8_after_detail.origin.y.0
    );

    // 3. While still scrolled far down in `模组`, switch resource type to `光影包` (which also has
    //    10 scrollable rows). The list MUST reset to the top so `Complementary Reimagined` is first.
    app.press("text:光影包")?;
    app.settle();
    assert!(
        wait_for_text_contains(&mut app, "Complementary Reimagined", 40, 25),
        "Switching to `光影包` must load shader list"
    );
    tick_ms(&mut app, 200)?;

    let shader_first = app
        .screen()
        .layout("text:Complementary Reimagined")?
        .ok_or("missing `text:Complementary Reimagined` layout")?
        .bounds;
    assert!(
        shader_first.origin.y.0 >= scroll_bounds.origin.y.0
            && shader_first.origin.y.0 <= scroll_bounds.origin.y.0 + 48.0,
        "Switching resource type to `光影包` must reset ScrollArea to top (first_shader_y={:.1}, scroll_top={:.1})",
        shader_first.origin.y.0,
        scroll_bounds.origin.y.0
    );

    // 4. Scroll down in `光影包` too, then switch back to `模组` -> MUST reset `模组` to the top (`Sodium`).
    send_pad(&mut app, NavAction::Down)?;
    for _ in 0..7 {
        send_pad(&mut app, NavAction::Down)?;
    }
    tick_ms(&mut app, 450)?;

    app.press("text:模组")?;
    app.settle();
    assert!(
        wait_for_text_contains(&mut app, "Sodium", 40, 25),
        "Switching back to `模组` must load mod list"
    );
    tick_ms(&mut app, 200)?;

    let sodium_after_tab_switch = app
        .screen()
        .layout("text:Sodium")?
        .ok_or("missing `text:Sodium` layout after switching back to `模组`")?
        .bounds;
    assert!(
        sodium_after_tab_switch.origin.y.0 >= scroll_bounds.origin.y.0
            && sodium_after_tab_switch.origin.y.0 <= scroll_bounds.origin.y.0 + 48.0,
        "Switching resource type back to `模组` must reset ScrollArea to top (sodium_y={:.1}, scroll_top={:.1})",
        sodium_after_tab_switch.origin.y.0,
        scroll_bounds.origin.y.0
    );

    Ok(())
}

#[test]
fn android_landscape_market_detail_uses_scheme_a_flush_layout() -> TestResult {
    let _session = acquire_session()?;
    ore_nsh_bridge::set_market_provider_for_test(Some(Arc::new(StubMarketplaceProvider)))?;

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

    app.press("text:下载")?;
    app.settle();
    assert!(
        wait_for_text_contains(&mut app, "Sodium", 40, 25),
        "Downloads list must load stub projects on Android"
    );

    app.press("text:Sodium")?;
    app.settle();
    assert!(
        wait_for_text_contains(&mut app, "项目介绍", 40, 25),
        "Opening a project on Android must render Scheme A detail page"
    );

    // 1. Left navigation rail is hidden inside subpage; single-row ScreenHeader is visible.
    assert!(
        app.screen().layout("label:左侧主导航栏")?.is_none()
            && app.screen().layout("text:返回市场")?.is_some(),
        "Android MarketDetailPage must hide left Navigation Rail and show single-row ScreenHeader"
    );

    // 2. Left identity + CTA rail sits flush at x=0 (absorbing 44pt cutout inside),
    //    install CTA clears 44pt cutout, and right content scroll area docks seamlessly beside it.
    let left_rail = app
        .screen()
        .layout("label:项目身份与属性侧栏")?
        .ok_or("missing Android Scheme A left identity rail")?
        .bounds;
    let install_btn = press_bounds(&app, "text:下载安装")?;
    let content_scroll = app
        .screen()
        .layout("label:项目详情内容滚动区")?
        .ok_or("missing right detail content ScrollArea")?
        .bounds;

    assert!(
        left_rail.origin.x.0 <= 1.0 && left_rail.size.width.0 <= 296.0,
        "Left identity rail must dock flush on left edge and stay slim (<= 296pt incl. 44pt cutout), got {left_rail:?}"
    );
    assert!(
        install_btn.origin.x.0 >= 44.0
            && install_btn.origin.x.0 + install_btn.size.width.0
                <= left_rail.origin.x.0 + left_rail.size.width.0,
        "Primary install button must sit inside left rail clearing 44pt cutout, got {install_btn:?}"
    );
    let left_right = left_rail.origin.x.0 + left_rail.size.width.0;
    assert!(
        (content_scroll.origin.x.0 - left_right).abs() <= 4.0,
        "Right content ScrollArea must dock flush beside left rail (left_right={left_right:.1}, content_x={:.1})",
        content_scroll.origin.x.0
    );
    // Right content ScrollArea recovers nearly double the vertical room (>= 230pt out of 390pt).
    assert!(
        content_scroll.size.height.0 >= 230.0 && content_scroll.size.width.0 >= 500.0,
        "Scheme A right content ScrollArea must recover full vertical & horizontal room (>= 500x230pt), got {content_scroll:?}"
    );

    // 3. Switching to Versions (10 items > desktop 8-per-page cap) renders all versions directly
    //    via continuous touch scroll without a bottom pagination bar eating vertical space.
    app.press("text:版本列表 (10)")?;
    app.settle();
    let version_texts = app.screen().texts();
    assert!(
        app.screen().layout("text:上一页")?.is_none()
            && version_texts.contains(&"1.1.0")
            && version_texts.contains(&"1.10.0"),
        "Android Versions tab must render all 10 versions continuously without bottom pagination chrome"
    );

    Ok(())
}

#[test]
fn android_landscape_downloads_list_uses_scheme_a_toolbar_filter_drawer_and_compact_rows()
-> TestResult {
    let _session = acquire_session()?;
    ore_nsh_bridge::set_market_providers_for_test(Some(vec![
        Arc::new(StubMarketplaceProvider),
        Arc::new(StubCurseForgeProvider),
    ]))?;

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

    app.press("text:下载")?;
    app.settle();
    assert!(
        wait_for_text_contains(&mut app, "Sodium", 40, 25),
        "Android Downloads list must load stub marketplace items"
    );

    // 1. Single-row pinned toolbar sits flush beside left Navigation Rail, clears right 24pt cutout,
    //    never wraps to multiple rows (<= 60pt tall), and hides desktop inline dropdowns.
    let rail = app
        .screen()
        .layout("label:左侧主导航栏")?
        .ok_or("missing left Navigation Rail on Android Downloads list")?
        .bounds;
    let toolbar = app
        .screen()
        .layout("label:移动端资源市场工具栏")?
        .ok_or("missing mobile single-row marketplace toolbar")?
        .bounds;
    let search_btn = app
        .screen()
        .layout("label:搜索模组与资源")?
        .ok_or("missing search button in mobile toolbar")?
        .bounds;
    let scroll_bounds = app
        .screen()
        .layout("label:模组市场列表")?
        .ok_or("missing marketplace ScrollArea on Android")?
        .bounds;

    let rail_right = rail.origin.x.0 + rail.size.width.0;
    assert!(
        (toolbar.origin.x.0 - rail_right).abs() <= 4.0,
        "Mobile toolbar must dock flush beside left Navigation Rail (rail_right={rail_right:.1}, toolbar_x={:.1})",
        toolbar.origin.x.0
    );
    assert!(
        toolbar.size.height.0 <= 60.0,
        "Default mobile toolbar must stay strictly single-row (<= 60pt), got {toolbar:?}"
    );
    assert!(
        search_btn.origin.x.0 + search_btn.size.width.0 <= 844.0 - 24.0 + 0.5,
        "Rightmost mobile toolbar button must clear right 24pt safe inset, got {search_btn:?}"
    );
    assert!(
        app.screen().layout("label:模组加载器")?.is_none()
            && app.screen().layout("label:排序方式")?.is_none(),
        "Desktop inline dropdown selects must be collapsed into the mobile Filter Drawer"
    );
    assert!(
        scroll_bounds.size.height.0 >= 320.0 && scroll_bounds.size.width.0 >= 700.0,
        "Mobile list ScrollArea must preserve >= 700x320pt visible area, got {scroll_bounds:?}"
    );

    // 2. Compact mobile row geometry: fused icon + loader strip is 52x70pt (vs 76x98pt desktop),
    //    and card height <= 96pt so 3.5+ rows fit on first screen.
    let frame = app
        .screen()
        .layout("label:Sodium 图标与加载器组合")?
        .ok_or("missing compact fused icon+loader frame for Sodium")?
        .bounds;
    let sodium_row = app
        .screen()
        .layout("label:查看项目 Sodium")?
        .ok_or("missing Sodium row bounds")?
        .bounds;
    assert!(
        (frame.size.width.0 - 52.0).abs() <= 0.5 && (frame.size.height.0 - 70.0).abs() <= 0.5,
        "Compact mobile fused icon+loader frame must be 52x70pt at 1.0x; got {frame:?}"
    );
    assert!(
        sodium_row.size.height.0 <= 96.0,
        "Compact mobile MarketListRow must stay <= 96pt tall for 3.5+ first-screen cards; got {sodium_row:?}"
    );

    // 3. Open mobile Filter Drawer via `筛选`, toggle `Fabric` + `最近更新`, apply ->
    //    toolbar shows `筛选 (2)` and removable active filter chips, and `清空` restores 1-row height.
    app.press("label:打开资源筛选")?;
    app.settle();
    tick_ms(&mut app, 150)?;
    assert!(
        app.screen().layout("label:资源筛选条件列表")?.is_some()
            && app
                .screen()
                .texts()
                .iter()
                .any(|t| t.contains("筛选与排序")),
        "Pressing `打开资源筛选` must open right-docked MarketFilterDrawer; texts={:?}",
        app.screen().texts()
    );

    app.press("text:Fabric")?;
    app.settle();
    app.press("text:最近更新")?;
    app.settle();
    app.press("text:应用筛选")?;
    app.settle();
    tick_ms(&mut app, 250)?;

    assert!(
        app.screen().layout("label:资源筛选条件列表")?.is_none()
            && !app
                .screen()
                .texts()
                .iter()
                .any(|t| t.contains("筛选与排序")),
        "Pressing `应用筛选` must close MarketFilterDrawer cleanly"
    );
    assert!(
        app.screen().texts().iter().any(|t| t.contains("筛选 (2)"))
            && app.screen().layout("label:已激活筛选条件栏")?.is_some(),
        "Applying 2 filters must update button to `筛选 (2)` and display active filter chips; texts={:?}",
        app.screen().texts()
    );

    // Clear all active filters via `清空`.
    app.press("label:清空全部筛选条件")?;
    app.settle();
    tick_ms(&mut app, 80)?;
    assert!(
        app.screen().layout("label:已激活筛选条件栏")?.is_none()
            && !app.screen().texts().iter().any(|t| t.contains("筛选 (2)")),
        "Pressing `清空` must clear active chips and restore default filter state"
    );

    // 4. Quick provider button cycles Modrinth -> CurseForge in 1 tap.
    app.press("label:切换资源平台")?;
    app.settle();
    assert!(
        wait_for_text_contains(&mut app, "Just Enough Items (CurseForge)", 40, 25),
        "Quick provider button on Android toolbar must switch live catalog to CurseForge; texts={:?}",
        app.screen().texts()
    );

    Ok(())
}

#[test]
fn android_landscape_create_instance_modpack_step_has_no_left_cutout_gap() -> TestResult {
    let _session = acquire_session()?;
    ore_nsh_bridge::set_market_provider_for_test(Some(Arc::new(StubMarketplaceProvider)))?;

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

    // Instances -> New Instance -> Browse Modpacks (`CreateInstanceFlow` -> `ModpackCreateView`)
    app.press("text:实例")?;
    app.settle();
    app.press("text:新建实例")?;
    app.settle();
    app.press("label:浏览整合包")?;
    app.settle();
    assert!(
        wait_for_text_contains(&mut app, "Fabulously Optimized", 40, 25),
        "Create Instance -> Modpack step must load stub modpack list on Android; texts={:?}",
        app.screen().texts()
    );

    // 1. Both mobile modpack toolbar and list ScrollArea must span edge-to-edge (x=0..844)
    //    without a blank `44pt` cutout gap on the left edge.
    let toolbar = app
        .screen()
        .layout("label:移动端整合包工具栏")?
        .ok_or("missing mobile modpack toolbar")?
        .bounds;
    let scroll = app
        .screen()
        .layout("label:整合包市场列表")?
        .ok_or("missing modpack list ScrollArea")?
        .bounds;
    let row = app
        .screen()
        .layout("label:查看项目 Fabulously Optimized")?
        .ok_or("missing Fabulously Optimized modpack row")?
        .bounds;

    assert!(
        toolbar.origin.x.0 <= 1.0 && toolbar.size.width.0 >= 843.0,
        "Mobile modpack toolbar must run flush edge-to-edge (no blank left cutout gap), got {toolbar:?}"
    );
    assert!(
        scroll.origin.x.0 <= 1.0 && scroll.size.width.0 >= 843.0,
        "Mobile modpack ScrollArea must run flush edge-to-edge (no blank left cutout gap), got {scroll:?}"
    );
    // 2. Inner modpack card must clear the 44pt cutout once (not double-padded to ~96pt+).
    assert!(
        row.origin.x.0 >= 44.0 && row.origin.x.0 <= 60.0,
        "Inner modpack card must clear 44pt left cutout exactly once (44..=60pt), got {row:?}"
    );

    Ok(())
}
