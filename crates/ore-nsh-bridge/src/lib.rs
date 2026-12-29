//! NSH 0.11 native module bridge (**L4**) exporting `"ore/launcher"` to TSX.
//!
//! This is the **only** backend crate permitted to depend on `nsh-core`. All domain
//! logic lives in `ore-app-core` and is mapped here into minimal `JsObject` DTOs.

pub mod dto;
mod embedded_fonts;
pub mod modules;
mod panorama;
mod runtime;
mod skin3d;

use nsh_core::prelude::*;
use nsh_gpu::GpuRegistry;

pub use dto::{
    AccountDto, AccountSkinAssetDto, AudioStateDto, BackdropStateDto, CacheCleanupResultDto,
    ConnectivityProbeDto, ConnectivityProbeEntryDto, CreateInstanceInputDto,
    DiagnosticReportExportDto, GameLogLineDto, HostMemoryBudgetDto, InputPollStateDto,
    InstalledModDependencyEdgeDto, InstalledModDto, InstalledModRecordDto, InstalledPackDto,
    InstanceDto, InstanceModDependencyGraphDto, InstanceReadinessDto, InstanceRuntimeStateDto,
    InstanceScreenshotDto, JavaAutoMatchResultDto, JavaRuntimeDto, JavaTestResultDto,
    LaunchResultDto, LauncherLogEntryDto, LoaderVersionItemDto, LoaderVersionsDto,
    LogBundleExportDto, MarketCategoryDto, MarketGalleryImageDto, MarketInstallResultDto,
    MarketProjectDetailDto, MarketProjectSummaryDto, MarketProjectVersionDto, MarketSearchInputDto,
    MarketSearchResultDto, MarketVersionDependencyDto, MicrosoftLoginStatusDto, ModDependencyDto,
    ModUpdateApplyDto, ModUpdateCheckDto, ModpackInstallResultDto, PanoramaPackDto,
    PlatformSummaryDto, PlaySessionDto, ScreenshotDeleteOutcomeDto, ScreenshotExportOutcomeDto,
    SettingsDto, StorageStatsDto, StorageSummaryDto, TaskDto, TaskStepDto,
    UpdateAppearanceInputDto, UpdateAudioConfigInputDto, UpdateBackdropConfigInputDto,
    UpdateDiagnosticsSettingsInputDto, UpdateDownloadSettingsInputDto, UpdateGameDefaultsInputDto,
    UpdateGeneralSettingsInputDto, UpdateInputSettingsInputDto, UpdateInstanceInputDto,
    VersionCatalogDto, VersionGroupDto, VersionItemDto, WardrobeCapeDto, WardrobeSkinDto,
    WardrobeSnapshotDto, XboxFriendDto,
};
pub use modules::{
    LauncherAccounts, LauncherApp, LauncherAudio, LauncherBackdrop, LauncherDiagnostics,
    LauncherDownloads, LauncherInput, LauncherInstances, LauncherJava, LauncherMarket,
    LauncherMods, LauncherPacks, LauncherScreenshots, LauncherSettings, LauncherStorage,
    LauncherTasks, LauncherVersions,
};

/// Generates exact TypeScript declarations (`.d.ts`) for `"ore/launcher"` from the Rust SSOT.
#[cfg(feature = "declarations")]
pub fn typescript_declarations() -> String {
    format!(
        "// Generated from ore-nsh-bridge Rust SSOT — do not edit manually.\n{}",
        nsh_core::element::declarations(&registry(), &[])
    )
}

/// Test-only helper overriding the physical & available RAM readings returned by
/// [`LauncherApp::host_memory`] so headless UI tests can deterministically verify
/// low-RAM, high-RAM, and heavy-occupancy reservation behavior.
#[doc(hidden)]
pub fn set_host_memory_override_for_test(override_bytes: Option<(u64, u64)>) {
    modules::set_host_memory_override(override_bytes);
}

/// Test-only helper to inject a [`ore_domain::TaskProgressSnapshot`] into the bridge's
/// shared [`ore_app_core::TaskService`] for headless UI verification.
#[doc(hidden)]
pub fn record_task_snapshot_for_test(
    snapshot: ore_domain::TaskProgressSnapshot,
) -> Result<(), String> {
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        ctx.tasks.record_snapshot(snapshot);
        Ok(())
    })
}

/// Test-only helper to clear finished tasks from the bridge's shared [`ore_app_core::TaskService`].
#[doc(hidden)]
pub fn clear_finished_tasks_for_test() -> Result<u32, String> {
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        Ok(ctx.tasks.clear_finished())
    })
}

/// Test-only helper to transition an instance's persisted status in the bridge's shared context
/// for headless UI verification (e.g. testing the `Installing` overlay without real network IO).
#[doc(hidden)]
pub fn set_instance_status_for_test(
    id: uuid::Uuid,
    status: ore_domain::InstanceStatus,
) -> Result<(), String> {
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        ctx.instances
            .set_status_for_test(id, status)
            .await
            .map_err(|err| err.to_string())
    })
}

/// Test-only helper to override an instance's timestamps (`created_at`, `last_played_at` in
/// Unix seconds) and accumulated `total_play_secs` for deterministic sorting verification.
#[doc(hidden)]
pub fn set_instance_play_stats_for_test(
    id: uuid::Uuid,
    created_at_secs: i64,
    last_played_at_secs: Option<i64>,
    total_play_secs: u64,
) -> Result<(), String> {
    let created_at = chrono::DateTime::from_timestamp(created_at_secs, 0)
        .ok_or_else(|| format!("invalid created_at_secs: {created_at_secs}"))?;
    let last_played_at = match last_played_at_secs {
        Some(secs) => Some(
            chrono::DateTime::from_timestamp(secs, 0)
                .ok_or_else(|| format!("invalid last_played_at_secs: {secs}"))?,
        ),
        None => None,
    };
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        ctx.instances
            .set_play_stats_for_test(id, created_at, last_played_at, total_play_secs)
            .await
            .map_err(|err| err.to_string())
    })
}

/// Test-only helper inserting a completed play session into SQLite for Overview calendar tests.
#[doc(hidden)]
pub fn seed_play_session_for_test(
    instance_id: uuid::Uuid,
    started_at_secs: i64,
    duration_secs: u64,
    exit_code: Option<i32>,
    crash_summary: Option<String>,
) -> Result<(), String> {
    let started_at = chrono::DateTime::from_timestamp(started_at_secs, 0)
        .ok_or_else(|| format!("invalid started_at_secs: {started_at_secs}"))?;
    let ended_at = chrono::DateTime::from_timestamp(started_at_secs + duration_secs as i64, 0);
    let session = ore_ports::PlaySessionRecord {
        id: uuid::Uuid::new_v4(),
        instance_id,
        account_id: None,
        started_at,
        ended_at,
        duration_secs,
        exit_code,
        crash_summary,
    };
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        ctx.instances
            .seed_play_session_for_test(session)
            .await
            .map_err(|err| err.to_string())
    })
}

/// Test-only helper to seed a saved Microsoft account in the bridge's shared in-memory context
/// for headless UI verification of multi-account cards, switching, and logout without network IO.
#[doc(hidden)]
pub fn seed_account_for_test(username: &str) -> Result<AccountDto, String> {
    let name = username.to_owned();
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        let created = ctx
            .accounts
            .seed_microsoft_for_test(&name)
            .await
            .map_err(|err| err.to_string())?;
        Ok(AccountDto::from(&created))
    })
}

/// Test-only helper to seed an offline account in the bridge's shared in-memory context
/// for headless UI verification of the black-bg white-text `离线玩家` badge.
#[doc(hidden)]
pub fn seed_offline_account_for_test(username: &str) -> Result<AccountDto, String> {
    let name = username.to_owned();
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        let created = ctx
            .accounts
            .create_offline(&name)
            .await
            .map_err(|err| err.to_string())?;
        Ok(AccountDto::from(&created))
    })
}

/// Test-only helper to seed cached Xbox Live friends for an account in headless UI tests.
#[doc(hidden)]
pub fn seed_xbox_friends_for_test(
    account_id: uuid::Uuid,
    friends: Vec<ore_domain::XboxFriend>,
) -> Result<(), String> {
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        ctx.accounts.seed_xbox_friends_for_test(account_id, friends);
        Ok(())
    })
}

/// Test-only helper to inject an active Microsoft Device Code challenge into the shared login
/// session so headless UI tests can verify the QR Code + auto-copy modal without network IO.
#[doc(hidden)]
pub fn seed_login_challenge_for_test(
    user_code: &str,
    verification_uri: &str,
) -> Result<MicrosoftLoginStatusDto, String> {
    let code = user_code.to_owned();
    let uri = verification_uri.to_owned();
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        ctx.accounts.seed_login_challenge_for_test(&code, &uri);
        Ok(MicrosoftLoginStatusDto::from(
            &ctx.accounts.microsoft_login_status(),
        ))
    })
}

/// Test-only helper seeding official Minecraft cosmetics (skins + owned capes) in headless UI tests.
#[doc(hidden)]
pub fn seed_wardrobe_cosmetics_for_test(
    mc_uuid: uuid::Uuid,
    cosmetics: ore_domain::MinecraftProfileCosmetics,
) -> Result<(), String> {
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        ctx.accounts
            .seed_wardrobe_cosmetics_for_test(mc_uuid, cosmetics)
            .await;
        Ok(())
    })
}

/// Test-only helper to seed a cached [`ore_app_core::LoaderVersionsCatalog`] in SQLite
/// `meta_cache` so headless UI tests verify real `LauncherVersions.loaderVersions` wiring
/// deterministically without relying on live network latency.
#[doc(hidden)]
pub fn seed_loader_versions_for_test(
    catalog: ore_app_core::LoaderVersionsCatalog,
) -> Result<(), String> {
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        ore_app_core::VersionService::seed_loader_versions_for_test(
            ctx.meta_cache_repo.as_ref(),
            catalog,
        )
        .await
        .map_err(|err| err.to_string())
    })
}

/// Test-only helper seeding a persisted marketplace mod record and its platform dependency edges
/// into SQLite for headless UI tests (since JAR-internal dependencies are never trusted).
#[doc(hidden)]
pub fn seed_mod_platform_deps_for_test(
    record: ore_domain::InstalledModRecord,
    edges: Vec<ore_domain::InstalledModDependencyEdge>,
) -> Result<(), String> {
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        ctx.mods
            .record_platform_dependencies_for_test(&record, &edges)
            .await
            .map_err(|err| err.to_string())
    })
}

/// Test-only helper returning the ensured `instances/<slug>/mods/` path for headless UI tests.
#[doc(hidden)]
pub fn ensure_mods_dir_for_test(instance_id: uuid::Uuid) -> Result<std::path::PathBuf, String> {
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        ctx.mods
            .ensure_mods_dir(instance_id)
            .await
            .map_err(|err| err.to_string())
    })
}

/// Test-only helper scanning local mods synchronously for headless UI tests (to read real SHA-1s).
#[doc(hidden)]
pub fn list_mods_for_test(instance_id: uuid::Uuid) -> Result<Vec<InstalledModDto>, String> {
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        let mods = ctx
            .mods
            .list_mods(instance_id)
            .await
            .map_err(|err| err.to_string())?;
        Ok(mods.iter().map(InstalledModDto::from).collect())
    })
}

/// Test-only helper returning the ensured `instances/<slug>/<resourcepacks|shaderpacks>/` path.
#[doc(hidden)]
pub fn ensure_packs_dir_for_test(
    instance_id: uuid::Uuid,
    kind: &str,
) -> Result<std::path::PathBuf, String> {
    let parsed = ore_domain::ContentPackKind::parse_str(kind)
        .ok_or_else(|| format!("unsupported pack kind: {kind}"))?;
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        ctx.packs
            .ensure_packs_dir(instance_id, parsed)
            .await
            .map_err(|err| err.to_string())
    })
}

/// Test-only helper appending sanitized log lines into an instance's live console ring buffer.
#[doc(hidden)]
pub fn seed_instance_logs_for_test(
    instance_id: uuid::Uuid,
    lines: Vec<(ore_app_core::GameLogStream, String)>,
) -> Result<(), String> {
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        ctx.instances.append_logs_for_test(instance_id, lines);
        Ok(())
    })
}

/// Test-only helper recording an exit/crash outcome for an instance in headless UI tests.
#[doc(hidden)]
pub fn record_instance_exit_for_test(
    instance_id: uuid::Uuid,
    exit_code: Option<i32>,
    crash_summary: Option<String>,
) -> Result<(), String> {
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        ctx.instances
            .record_exit_for_test(instance_id, exit_code, crash_summary);
        Ok(())
    })
}

/// Test-only helper to remove all temporary files under the bridge's in-memory root
/// so sibling storage tests observe a clean 0 B workspace.
#[doc(hidden)]
pub fn cleanup_ephemeral_files_for_test() -> Result<(), String> {
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        ctx.mods.clear_stat_cache_for_test();
        let root = ctx.paths.root.clone();
        if root.exists() {
            let _ = tokio::fs::remove_dir_all(&root).await;
        }
        Ok(())
    })
}

/// Test-only helper seeding two local Mojang Java main menu `.ogg` asset objects under
/// the bridge's in-memory `assets/` directory and triggering a catalog rescan.
#[doc(hidden)]
pub fn seed_local_game_menu_music_for_test() -> Result<u32, String> {
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        let indexes = ctx.paths.assets_dir.join("indexes");
        let objects = ctx.paths.assets_dir.join("objects");
        tokio::fs::create_dir_all(&indexes)
            .await
            .map_err(|err| err.to_string())?;

        let h1 = "aa11223344556677889900aabbccddeeff001122";
        let h2 = "bb223344556677889900aabbccddeeff00112233";
        let payload = b"OggS-headless-test-menu-music";
        for h in [h1, h2] {
            let dir = objects.join(&h[..2]);
            tokio::fs::create_dir_all(&dir)
                .await
                .map_err(|err| err.to_string())?;
            tokio::fs::write(dir.join(h), payload)
                .await
                .map_err(|err| err.to_string())?;
        }

        let size = payload.len();
        tokio::fs::write(
            indexes.join("24.json"),
            format!(
                r#"{{
                    "objects": {{
                        "minecraft/sounds/music/menu/menu1.ogg": {{ "hash": "{h1}", "size": {size} }},
                        "minecraft/sounds/music/menu/menu2.ogg": {{ "hash": "{h2}", "size": {size} }}
                    }}
                }}"#
            ),
        )
        .await
        .map_err(|err| err.to_string())?;

        let snap = ctx
            .audio
            .rescan_catalogs()
            .await
            .map_err(|err| err.to_string())?;
        Ok(snap.local_game_menu_track_count as u32)
    })
}

/// Test-only helper seeding a synthetic Minecraft Java client JAR containing 6 valid
/// `panorama_0..5.png` files under `<data_root>/versions/<version_id>/<version_id>.jar`.
#[doc(hidden)]
pub fn seed_installed_panorama_jar_for_test(version_id: &str) -> Result<(), String> {
    use std::io::Write;
    let ver = version_id.to_owned();
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        let jar_path = ctx.paths.versions_dir.join(&ver).join(format!("{ver}.jar"));
        if let Some(parent) = jar_path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|err| err.to_string())?;
        }
        let mut png_bytes = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png_bytes, 16, 16);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header().map_err(|err| err.to_string())?;
            writer
                .write_image_data(&[180u8; 16 * 16 * 4])
                .map_err(|err| err.to_string())?;
        }
        let file = std::fs::File::create(&jar_path).map_err(|err| err.to_string())?;
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        for face in ore_app_core::PANORAMA_FACE_NAMES {
            zip.start_file(format!("{}{face}", ore_app_core::MC_PANORAMA_PREFIX), opts)
                .map_err(|err| err.to_string())?;
            zip.write_all(&png_bytes).map_err(|err| err.to_string())?;
        }
        zip.finish().map_err(|err| err.to_string())?;
        Ok(())
    })
}

/// Test-only helper injecting a deterministic offline [`ore_ports::MarketplaceProvider`] stub
/// for headless UI tests (pass `None` to restore live registered providers).
#[doc(hidden)]
pub fn set_market_provider_for_test(
    provider: Option<std::sync::Arc<dyn ore_ports::MarketplaceProvider>>,
) -> Result<(), String> {
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        ctx.market.set_provider_override_for_test(provider.clone());
        ctx.mods.set_market_override_for_test(provider);
        Ok(())
    })
}

/// Test-only helper injecting multiple deterministic offline [`ore_ports::MarketplaceProvider`]
/// stubs (e.g. Modrinth + CurseForge) for multi-provider headless UI regression tests.
#[doc(hidden)]
pub fn set_market_providers_for_test(
    providers: Option<Vec<std::sync::Arc<dyn ore_ports::MarketplaceProvider>>>,
) -> Result<(), String> {
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        ctx.market
            .set_providers_override_for_test(providers.clone());
        ctx.mods.set_markets_override_for_test(providers);
        Ok(())
    })
}

/// Test-only helper injecting a synthetic native gamepad [`ore_domain::NavAction`] into the
/// shared [`ore_input::OreInputService`] to verify full Rust -> Bridge -> TSX gamepad navigation.
#[doc(hidden)]
pub fn inject_gamepad_action_for_test(
    action: ore_domain::NavAction,
    glyphs: ore_domain::GamepadGlyphStyle,
    controller_name: Option<String>,
) {
    modules::shared_input_service().inject_gamepad_action(action, glyphs, controller_name);
}

/// Test-only helper resetting the shared [`ore_input::OreInputService`] between headless tests.
#[doc(hidden)]
pub fn reset_input_service_for_test() {
    use ore_ports::InputSource;
    let svc = modules::shared_input_service();
    svc.set_suspended(false);
    svc.set_routing_mode(ore_domain::InputRoutingMode::Auto);
    svc.set_tuning(
        ore_domain::GamepadButtonLayout::Standard,
        ore_domain::DEFAULT_STICK_DEADZONE_PCT,
        ore_domain::DirectionRepeatSpeed::Normal,
    );
    let _ = svc.drain_actions();
}

/// Test-only helper inspecting the live [`ore_input::InputConfig`] applied on the shared input service.
#[doc(hidden)]
pub fn current_input_config_for_test() -> ore_input::InputConfig {
    modules::shared_input_service().current_config()
}

/// Test-only helper ensuring `instances/<slug>/screenshots/` exists and returning its path.
#[doc(hidden)]
pub fn ensure_screenshots_dir_for_test(
    instance_id: uuid::Uuid,
) -> Result<std::path::PathBuf, String> {
    runtime::block_on_core(async move {
        let ctx = runtime::get_or_init_context(None).await?;
        ctx.screenshots
            .ensure_screenshots_dir(instance_id)
            .await
            .map_err(|err| err.to_string())
    })
}

/// The OreLauncher NSH native module imported in TSX as `import { ... } from "ore/launcher"`.
#[native_module("ore/launcher")]
fn native(registry: &mut Registry) {
    registry
        .module::<LauncherApp>()
        .module::<LauncherInput>()
        .module::<LauncherInstances>()
        .module::<LauncherMods>()
        .module::<LauncherPacks>()
        .module::<LauncherScreenshots>()
        .module::<LauncherMarket>()
        .module::<LauncherAccounts>()
        .module::<LauncherSettings>()
        .module::<LauncherAudio>()
        .module::<LauncherBackdrop>()
        .module::<LauncherDiagnostics>()
        .module::<LauncherTasks>()
        .module::<LauncherDownloads>()
        .module::<LauncherVersions>()
        .module::<LauncherJava>()
        .module::<LauncherStorage>()
        .gpu_renderer("ore.skin3d", skin3d::Skin3DRenderer::default)
        .gpu_renderer("ore.panorama", panorama::PanoramaRenderer::default);
}
