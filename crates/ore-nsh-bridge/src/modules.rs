//! NSH `#[module]` surfaces exposed under `"ore/launcher"`.

use nsh_core::prelude::*;
use ore_app_core::{
    AppearanceSettingsPatch, AudioSettingsPatch, BackdropSettingsPatch, ConnectivityProbeRequest,
    ConnectivityProbeScope, DiagnosticsSettingsPatch, DownloadSettingsPatch, GameDefaultsPatch,
    GeneralSettingsPatch, InputSettingsPatch, StorageDirectoryKind, detect_host_memory_budget,
    resolve_msa_client_id,
};
use ore_domain::{
    AfterLaunchAction, BackdropMode, BigScreenMode, ContentPackKind, CreateInstanceSpec,
    DefaultStartPage, DirectionRepeatSpeed, GameEdition, GamepadButtonLayout, GamepadGlyphStyle,
    GcPreset, HostMemoryBudget, InputLegendMode, InputRoutingMode, InstancesSortMode,
    InstancesViewMode, JavaDownloadProvider, LogLevel, MarketContentKind, MarketSearchQuery,
    MarketSortOrder, MirrorSourceMode, ModLoaderKind, MusicSourceKind, PanoramaSourceKind,
    ProxyMode, Redacted, ThemeMode, UiFontPreset, UpdateInstanceSpec, parse_env_vars,
    parse_jvm_args,
};
use ore_input::{OreInputService, detect_steam_os_env};
use ore_ports::InputSource;
use uuid::Uuid;

use crate::dto::{
    AccountDto, AccountSkinAssetDto, AudioStateDto, BackdropStateDto, CacheCleanupResultDto,
    ConnectivityProbeDto, CreateInstanceInputDto, DiagnosticReportExportDto, HostMemoryBudgetDto,
    InputPollStateDto, InstalledModDependencyEdgeDto, InstalledModDto, InstalledModRecordDto,
    InstalledPackDto, InstanceDto, InstanceModDependencyGraphDto, InstanceReadinessDto,
    InstanceRuntimeStateDto, InstanceScreenshotDto, JavaAutoMatchResultDto, JavaRuntimeDto,
    JavaTestResultDto, LaunchResultDto, LauncherLogEntryDto, LoaderVersionsDto, LogBundleExportDto,
    MarketCategoryDto, MarketInstallResultDto, MarketProjectDetailDto, MarketSearchInputDto,
    MarketSearchResultDto, MicrosoftLoginStatusDto, ModUpdateApplyDto, ModUpdateCheckDto,
    ModpackInstallResultDto, PlatformSummaryDto, PlaySessionDto, ScreenshotDeleteOutcomeDto,
    ScreenshotExportOutcomeDto, SettingsDto, StorageStatsDto, StorageSummaryDto, TaskDto,
    UpdateAppearanceInputDto, UpdateAudioConfigInputDto, UpdateBackdropConfigInputDto,
    UpdateDiagnosticsSettingsInputDto, UpdateDownloadSettingsInputDto, UpdateGameDefaultsInputDto,
    UpdateGeneralSettingsInputDto, UpdateInputSettingsInputDto, UpdateInstanceInputDto,
    VersionCatalogDto, WardrobeSnapshotDto, XboxFriendDto,
};
use crate::runtime::{block_on_core, get_or_init_context, spawn_on_core};

const APP_DATA_DIR_NAME: &str = "OreLauncher";
static HOST_MEMORY_OVERRIDE: std::sync::RwLock<Option<(u64, u64)>> = std::sync::RwLock::new(None);
static SHARED_INPUT_SERVICE: std::sync::OnceLock<std::sync::Arc<OreInputService>> =
    std::sync::OnceLock::new();

pub(crate) fn set_host_memory_override(override_bytes: Option<(u64, u64)>) {
    if let Ok(mut guard) = HOST_MEMORY_OVERRIDE.write() {
        *guard = override_bytes;
    }
}

fn current_host_memory_budget() -> HostMemoryBudget {
    if let Ok(guard) = HOST_MEMORY_OVERRIDE.read()
        && let Some((total_bytes, available_bytes)) = *guard
    {
        return HostMemoryBudget::from_bytes(total_bytes, available_bytes);
    }
    detect_host_memory_budget()
}

pub(crate) fn shared_input_service() -> std::sync::Arc<OreInputService> {
    SHARED_INPUT_SERVICE
        .get_or_init(|| {
            let spawn_hw = !cfg!(test)
                && std::env::var("ORE_HEADLESS_INPUT")
                    .map(|v| v.trim() != "1")
                    .unwrap_or(true)
                && host_data_root().is_some();
            std::sync::Arc::new(OreInputService::start(
                ore_input::InputConfig::default(),
                detect_steam_os_env(),
                spawn_hw,
            ))
        })
        .clone()
}

fn normalize_host_data_root(path: std::path::PathBuf) -> std::path::PathBuf {
    #[cfg(not(target_os = "android"))]
    if let Some(name) = path.file_name().and_then(|n| n.to_str())
        && (name.eq_ignore_ascii_case("default")
            || name.eq_ignore_ascii_case("org.orelauncher.app"))
    {
        return path.with_file_name(APP_DATA_DIR_NAME);
    }
    path
}

fn host_data_root() -> Option<std::path::PathBuf> {
    nsh_core::data_dir().map(normalize_host_data_root)
}

/// Application bootstrap and host platform inspection module.
#[module]
pub struct LauncherApp;

#[module]
impl LauncherApp {
    /// Returns host platform, architecture, Steam Deck / Gamescope detection, and MSA client status.
    pub fn platform_summary() -> PlatformSummaryDto {
        let msa_client_configured = resolve_msa_client_id().is_some();
        let steam_env = detect_steam_os_env();
        let force_onboarding = std::env::var("ORE_FORCE_ONBOARDING")
            .ok()
            .map(|raw| {
                matches!(
                    raw.trim().to_ascii_lowercase().as_str(),
                    "1" | "true" | "yes" | "on"
                )
            })
            .unwrap_or(false);

        PlatformSummaryDto {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            os: std::env::consts::OS.to_owned(),
            arch: std::env::consts::ARCH.to_owned(),
            is_steam_deck: steam_env.is_steam_deck_or_gamescope(),
            is_gamescope_session: steam_env.is_gamescope_session,
            msa_client_configured,
            force_onboarding,
        }
    }

    /// Reads the host OS's actual physical RAM and current available memory, returning
    /// safe JVM `-Xmx` / `-Xms` allocation bounds with OS & occupancy headroom reserved.
    pub fn host_memory() -> HostMemoryBudgetDto {
        HostMemoryBudgetDto::from(current_host_memory_budget())
    }

    /// Registers the embedded Fusion Pixel 12px Proportional font with NSH's native text renderer
    /// and returns its exact registered `fontFamily` name for TSX `style={{ fontFamily }}`.
    pub async fn register_pixel_font() -> Result<String, String> {
        let bytes = crate::embedded_fonts::pixel_font_bytes().await?;
        nsh_core::prelude::register_font(bytes)
            .await
            .map_err(|err| format!("failed to register pixel font: {err}"))
    }

    /// Registers the embedded OPPO Sans 4.0 font (`OPPOSans4.ttf`) with NSH's native text
    /// renderer and returns its exact registered `fontFamily` name.
    pub async fn register_oppo_font() -> Result<String, String> {
        let bytes = crate::embedded_fonts::oppo_font_bytes().await?;
        nsh_core::prelude::register_font(bytes)
            .await
            .map_err(|err| format!("failed to register OPPO Sans font: {err}"))
    }
}

/// Instance CRUD and lifecycle bridge module.
#[module]
pub struct LauncherInstances;

#[module]
impl LauncherInstances {
    /// Lists all persisted instances from SQLite.
    pub fn list() -> Result<Vec<InstanceDto>, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx.instances.list().await.map_err(|err| err.to_string())?;
            Ok(list.iter().map(InstanceDto::from).collect())
        })
    }

    /// Creates a new Java Edition draft instance (Vanilla or Mod Loader slot) and persists it to SQLite.
    pub fn create_java(input: CreateInstanceInputDto) -> Result<InstanceDto, String> {
        let loader_kind = match input.loader_kind.as_deref() {
            None | Some("") => ModLoaderKind::Vanilla,
            Some(raw) => ModLoaderKind::parse_str(raw)
                .ok_or_else(|| format!("unsupported mod loader: {raw}"))?,
        };
        let loader_version = if loader_kind == ModLoaderKind::Vanilla {
            None
        } else {
            input
                .loader_version
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let created = ctx
                .instances
                .create(CreateInstanceSpec {
                    name: input.name,
                    folder_name: input.folder_name,
                    edition: GameEdition::Java,
                    game_version: input.game_version,
                    loader_kind,
                    loader_version,
                    icon_ref: None,
                })
                .await
                .map_err(|err| err.to_string())?;
            Ok(InstanceDto::from(&created))
        })
    }

    /// Updates an existing Java Edition instance's display name or environment settings in SQLite.
    pub fn update_java(input: UpdateInstanceInputDto) -> Result<InstanceDto, String> {
        let uuid =
            Uuid::parse_str(&input.id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let mem_budget = current_host_memory_budget();
        let clamped_mem = input.memory_max_mb.map(|mb| mem_budget.clamp_max_mb(mb));
        let memory_max_mb = match input.use_global_memory {
            Some(true) => Some(None),
            Some(false) => Some(clamped_mem),
            None => clamped_mem.map(Some),
        };
        let (java_override_path, extra_jvm_args, wrapper_command) = match input.use_global_java_env
        {
            Some(true) => (Some(None), Some(Vec::new()), Some(None)),
            _ => (
                input.java_override_path.map(|raw| {
                    let trimmed = raw.trim();
                    if trimmed.is_empty() {
                        None
                    } else {
                        Some(std::path::PathBuf::from(trimmed))
                    }
                }),
                input.extra_jvm_args.map(|raw| {
                    raw.split_whitespace()
                        .map(str::to_owned)
                        .collect::<Vec<String>>()
                }),
                input.wrapper_command.map(|raw| {
                    let trimmed = raw.trim();
                    if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_owned())
                    }
                }),
            ),
        };
        let (window_width, window_height, fullscreen) = match input.use_global_window {
            Some(true) => (Some(None), Some(None), Some(None)),
            _ => (
                input.window_width.map(|w| (w > 0).then_some(w)),
                input.window_height.map(|h| (h > 0).then_some(h)),
                input.fullscreen.map(Some),
            ),
        };

        let spec = UpdateInstanceSpec {
            name: input.name,
            memory_max_mb,
            java_override_path,
            extra_jvm_args,
            window_width,
            window_height,
            fullscreen,
            wrapper_command,
        };
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .instances
                .update(uuid, spec)
                .await
                .map_err(|err| err.to_string())?;
            Ok(InstanceDto::from(&updated))
        })
    }

    /// Deletes an instance by UUID string.
    pub fn remove(id: String) -> Result<bool, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.instances
                .delete(uuid)
                .await
                .map_err(|err| err.to_string())
        })
    }

    /// Starts asynchronous Vanilla download & deployment (or integrity repair) for `id`,
    /// returning the managed Task Manager UUID immediately.
    pub async fn deploy(id: String, auto_install_java: Option<bool>) -> Result<String, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let auto_java = auto_install_java.unwrap_or(true);
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let task_id = ctx
                .instances
                .deploy(uuid, auto_java)
                .await
                .map_err(|err| err.to_string())?;
            Ok(task_id.to_string())
        })
        .await
    }

    /// Requests cancellation of an active deployment for `id`.
    /// For newly created instances that have never completed deployment, cancelling safely
    /// deletes the incomplete instance directory, uncommitted version files, `.part` files,
    /// and SQLite record so zero unusable residue remains.
    pub fn cancel_deploy(id: String) -> Result<bool, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            Ok(ctx.instances.cancel_deploy(uuid))
        })
    }

    /// Performs fast offline file & Java readiness verification for `id`.
    pub async fn verify(id: String) -> Result<InstanceReadinessDto, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let report = ctx
                .instances
                .verify(uuid)
                .await
                .map_err(|err| err.to_string())?;
            Ok(InstanceReadinessDto::from(&report))
        })
        .await
    }

    /// Ensures the isolated instance folder `instances/<slug>/` exists and opens it in the host OS file manager.
    pub async fn open_dir(id: String) -> Result<String, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        let target = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.instances
                .ensure_instance_dir(uuid)
                .await
                .map_err(|err| err.to_string())
        })
        .await?;

        nsh_core::element::open_path(target.clone())
            .await
            .map_err(|err| format!("无法打开实例目录 {}: {err}", target.display()))?;

        Ok(target.display().to_string())
    }

    /// Launches a deployed Java Vanilla instance using the currently active signed-in account
    /// (Microsoft Official with silent token refresh), with process supervision and live logs.
    pub async fn launch(id: String) -> Result<LaunchResultDto, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let launched = ctx
                .instances
                .launch(uuid)
                .await
                .map_err(|err| err.to_string())?;
            Ok(LaunchResultDto::from(&launched))
        })
        .await
    }

    /// Requests termination of a currently running game instance.
    pub fn stop(id: String) -> Result<bool, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.instances
                .stop_running(uuid)
                .map_err(|err| err.to_string())
        })
    }

    /// Returns the live status, PID, recent sanitized logs, and latest exit/crash diagnostics.
    pub fn runtime_state(
        id: String,
        limit: Option<u32>,
    ) -> Result<InstanceRuntimeStateDto, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let max_lines = limit.unwrap_or(500) as usize;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .instances
                .runtime_snapshot(uuid, max_lines)
                .await
                .map_err(|err| err.to_string())?;
            Ok(InstanceRuntimeStateDto::from(&snap))
        })
    }

    /// Lists recent persisted play sessions for `id` (newest first, default up to `365`).
    pub fn play_sessions(id: String, limit: Option<u32>) -> Result<Vec<PlaySessionDto>, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let max_rows = limit.unwrap_or(365);
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let sessions = ctx
                .instances
                .list_play_sessions(uuid, max_rows)
                .await
                .map_err(|err| err.to_string())?;
            Ok(sessions.iter().map(PlaySessionDto::from).collect())
        })
    }

    /// Clears the in-memory live console log ring buffer for `id`.
    pub fn clear_logs(id: String) -> Result<bool, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            Ok(ctx.instances.clear_logs(uuid))
        })
    }

    /// Exports a guaranteed-redacted diagnostic `.zip` bundle (console logs, `latest.log`,
    /// recent crash reports, mod list, and instance summary) directly to the user's Desktop.
    pub async fn export_log_bundle(id: String) -> Result<LogBundleExportDto, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let dest_override = if ctx.storage.path_summary().is_ephemeral {
                Some(ctx.paths.root.join("desktop-export"))
            } else {
                None
            };
            let outcome = ctx
                .instances
                .export_log_bundle(uuid, dest_override)
                .await
                .map_err(|err| err.to_string())?;
            Ok(LogBundleExportDto::from(&outcome))
        })
        .await
    }
}

/// Account metadata & Microsoft Official OAuth 2.0 Device Code authentication bridge module.
#[module]
pub struct LauncherAccounts;

#[module]
impl LauncherAccounts {
    /// Lists all persisted accounts (non-sensitive summaries only).
    pub fn list() -> Result<Vec<AccountDto>, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx.accounts.list().await.map_err(|err| err.to_string())?;
            Ok(list.iter().map(AccountDto::from).collect())
        })
    }

    /// Initiates a Microsoft Official OAuth 2.0 Device Code sign-in flow and starts background polling.
    pub async fn start_microsoft_login() -> Result<MicrosoftLoginStatusDto, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snapshot = ctx
                .accounts
                .start_microsoft_device_login()
                .await
                .map_err(|err| err.to_string())?;
            Ok(MicrosoftLoginStatusDto::from(&snapshot))
        })
        .await
    }

    /// Returns the latest snapshot of the active or most recent Microsoft Device Code sign-in flow.
    pub fn login_status() -> Result<MicrosoftLoginStatusDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snapshot = ctx.accounts.microsoft_login_status();
            Ok(MicrosoftLoginStatusDto::from(&snapshot))
        })
    }

    /// Cancels any active Microsoft Device Code login attempt and resets status to `idle`.
    pub fn cancel_login() -> Result<bool, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            Ok(ctx.accounts.cancel_microsoft_login())
        })
    }

    /// Clears a finished (`succeeded` / `failed` / `cancelled`) login banner back to `idle`.
    pub fn reset_login_status() -> Result<(), String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.accounts.reset_login_status();
            Ok(())
        })
    }

    /// Opens the official Microsoft verification URL in the host OS default browser.
    pub async fn open_verification_url(url: String) -> Result<bool, String> {
        Ok(nsh_core::element::open_url(url).await)
    }

    /// Copies the Microsoft Device Code onto the host OS clipboard.
    pub async fn copy_user_code(code: String) -> Result<bool, String> {
        let outcome = nsh_core::element::set_clipboard_text(code).await;
        Ok(!matches!(
            outcome,
            nsh_core::element::ClipboardWrite::Failed
        ))
    }

    /// Downloads and caches a crisp 128×128 Minecraft player head PNG for `mc_uuid`,
    /// returning a local `file://` URI suitable for `<Image src={...} />`.
    pub async fn avatar_uri(mc_uuid: String) -> Result<Option<String>, String> {
        let parsed =
            Uuid::parse_str(&mc_uuid).map_err(|err| format!("invalid Minecraft UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            Ok(ctx.accounts.resolve_avatar_uri(parsed).await)
        })
        .await
    }

    /// Resolves and caches a player's full Minecraft skin PNG, optional cape PNG, and
    /// Classic/Slim arm model metadata for the `"ore.skin3d"` GPU renderer.
    pub async fn skin_asset(
        mc_uuid: String,
        fallback_skin_url: Option<String>,
    ) -> Result<AccountSkinAssetDto, String> {
        let parsed =
            Uuid::parse_str(&mc_uuid).map_err(|err| format!("invalid Minecraft UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let asset = ctx
                .accounts
                .resolve_skin_asset(parsed, fallback_skin_url.as_deref())
                .await;
            Ok(AccountSkinAssetDto::from(&asset))
        })
        .await
    }

    /// Returns locally cached Wardrobe metadata and textures immediately (zero network IO)
    /// so opening the Wardrobe subpage reuses HomePage's skin/cape on frame 0 without a spinner.
    pub fn cached_wardrobe() -> Result<WardrobeSnapshotDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snapshot = ctx
                .accounts
                .cached_wardrobe()
                .await
                .map_err(|err| err.to_string())?;
            Ok(WardrobeSnapshotDto::from(&snapshot))
        })
    }

    /// Loads the active account's full Wardrobe (official skins + local wardrobe + owned capes)
    /// for previewing without modifying Mojang server state.
    pub async fn load_wardrobe(force_refresh: Option<bool>) -> Result<WardrobeSnapshotDto, String> {
        let force = force_refresh.unwrap_or(false);
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snapshot = ctx
                .accounts
                .load_wardrobe(force)
                .await
                .map_err(|err| err.to_string())?;
            Ok(WardrobeSnapshotDto::from(&snapshot))
        })
        .await
    }

    /// Explicitly persists the previewed skin and cape selection to Mojang Services
    /// (for official Microsoft accounts) or local wardrobe preferences (for offline/unsigned mode).
    /// Classic/Slim arm geometry is determined authoritatively on the backend from skin pixels.
    pub async fn save_wardrobe(
        skin_id: String,
        cape_id: String,
    ) -> Result<WardrobeSnapshotDto, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snapshot = ctx
                .accounts
                .save_wardrobe_selection(&skin_id, &cape_id)
                .await
                .map_err(|err| err.to_string())?;
            Ok(WardrobeSnapshotDto::from(&snapshot))
        })
        .await
    }

    /// Opens the OS file chooser to import a local `.png` Minecraft skin into the wardrobe
    /// (automatically detecting Classic vs Slim geometry from the PNG pixels).
    pub async fn pick_and_import_skin() -> Result<Option<WardrobeSnapshotDto>, String> {
        let picked = nsh_core::prelude::file_dialog()
            .title("导入本地皮肤 (.png)")
            .button_label("导入皮肤")
            .filter(nsh_core::file_dialog::FileFilter::new(
                "Minecraft Skin PNG",
                ["png"],
            ))
            .open_file()
            .await?;
        let Some(chosen) = picked else {
            return Ok(None);
        };
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snapshot = ctx
                .accounts
                .import_local_wardrobe_skin(&chosen, None)
                .await
                .map_err(|err| err.to_string())?;
            Ok(Some(WardrobeSnapshotDto::from(&snapshot)))
        })
        .await
    }

    /// Removes a locally imported skin card from the wardrobe.
    pub async fn delete_wardrobe_skin(skin_id: String) -> Result<WardrobeSnapshotDto, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snapshot = ctx
                .accounts
                .delete_local_wardrobe_skin(&skin_id)
                .await
                .map_err(|err| err.to_string())?;
            Ok(WardrobeSnapshotDto::from(&snapshot))
        })
        .await
    }

    /// Switches the active account and returns the updated account list.
    pub fn set_active(id: String) -> Result<Vec<AccountDto>, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid account UUID: {err}"))?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.accounts
                .set_active(uuid)
                .await
                .map_err(|err| err.to_string())?;
            let list = ctx.accounts.list().await.map_err(|err| err.to_string())?;
            Ok(list.iter().map(AccountDto::from).collect())
        })
    }

    /// Logs out a saved account (deleting encrypted tokens and metadata) and returns the updated list.
    pub fn logout(id: String) -> Result<Vec<AccountDto>, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid account UUID: {err}"))?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let _ = ctx
                .accounts
                .remove(uuid)
                .await
                .map_err(|err| err.to_string())?;
            let list = ctx.accounts.list().await.map_err(|err| err.to_string())?;
            Ok(list.iter().map(AccountDto::from).collect())
        })
    }

    /// Returns locally cached Xbox Live friends immediately (memory or SQLite `meta_cache`)
    /// without network IO so the drawer opens with zero blank flash.
    pub fn cached_xbox_friends() -> Result<Vec<XboxFriendDto>, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx
                .accounts
                .cached_xbox_friends()
                .await
                .map_err(|err| err.to_string())?;
            Ok(list.iter().map(XboxFriendDto::from).collect())
        })
    }

    /// Asynchronously fetches the active Microsoft account's Xbox Live social friends list.
    pub async fn xbox_friends(force_refresh: Option<bool>) -> Result<Vec<XboxFriendDto>, String> {
        let force = force_refresh.unwrap_or(false);
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx
                .accounts
                .list_xbox_friends(force)
                .await
                .map_err(|err| err.to_string())?;
            Ok(list.iter().map(XboxFriendDto::from).collect())
        })
        .await
    }

    /// Asynchronously downloads and caches an Xbox Live friend's gamerpic to local disk,
    /// returning a `file://` URI for `<Image src={...} />`.
    pub async fn friend_avatar_uri(xuid: String, url: String) -> Result<Option<String>, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            Ok(ctx.accounts.resolve_friend_avatar_uri(&xuid, &url).await)
        })
        .await
    }
}

/// Global settings bridge module backed by SQLite.
#[module]
pub struct LauncherSettings;

#[module]
impl LauncherSettings {
    /// Loads current application settings and synchronizes live `ore-input` runtime tuning.
    pub fn load() -> Result<SettingsDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let settings = ctx.settings.load().await.map_err(|err| err.to_string())?;
            let input_svc = shared_input_service();
            let effective_routing = if settings.input.enable_gamepad {
                settings.input.routing_mode
            } else {
                InputRoutingMode::KeyboardSteamInput
            };
            input_svc.set_routing_mode(effective_routing);
            input_svc.set_tuning(
                settings.input.button_layout,
                settings.input.stick_deadzone_pct,
                settings.input.repeat_speed,
            );
            Ok(SettingsDto::from(&settings))
        })
    }

    /// Applies an atomic partial patch to general launcher behavior, locale, version filters,
    /// and runtime/crash feedback preferences, persisting immediately to `settings.json`.
    pub fn update_general(input: UpdateGeneralSettingsInputDto) -> Result<SettingsDto, String> {
        let default_start_page = match input.default_start_page {
            Some(raw) => Some(
                DefaultStartPage::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported default_start_page: {raw}"))?,
            ),
            None => None,
        };
        let after_launch_action = match input.after_launch_action {
            Some(raw) => Some(
                AfterLaunchAction::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported after_launch_action: {raw}"))?,
            ),
            None => None,
        };
        let instances_view_mode = match input.instances_view_mode {
            Some(raw) => Some(
                InstancesViewMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported instances_view_mode: {raw}"))?,
            ),
            None => None,
        };
        let instances_sort_mode = match input.instances_sort_mode {
            Some(raw) => Some(
                InstancesSortMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported instances_sort_mode: {raw}"))?,
            ),
            None => None,
        };
        let patch = GeneralSettingsPatch {
            locale: input.locale,
            default_start_page,
            after_launch_action,
            instances_view_mode,
            instances_sort_mode,
            show_snapshots: input.show_snapshots,
            show_old_versions: input.show_old_versions,
            open_log_on_launch: input.open_log_on_launch,
            open_crash_report_on_crash: input.open_crash_report_on_crash,
            legal_accepted_version: input.legal_accepted_version,
            legal_accepted_at_ms: input.legal_accepted_at_ms.map(|ts| (ts > 0).then_some(ts)),
            onboarding_completed: input.onboarding_completed,
            onboarding_version: input.onboarding_version,
        };
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .settings
                .update_general_settings(patch)
                .await
                .map_err(|err| err.to_string())?;
            Ok(SettingsDto::from(&updated))
        })
    }

    /// Updates `ui_scale` and persists it to `settings.json`.
    pub fn set_ui_scale(ui_scale: f64) -> Result<SettingsDto, String> {
        Self::update_appearance(UpdateAppearanceInputDto {
            ui_scale: Some(ui_scale),
            ..UpdateAppearanceInputDto::default()
        })
    }

    /// Applies an atomic partial patch to appearance, UI font, home visuals, and accessibility
    /// settings and persists them to `settings.json`.
    pub fn update_appearance(input: UpdateAppearanceInputDto) -> Result<SettingsDto, String> {
        let theme = match input.theme {
            Some(raw) => Some(
                ThemeMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported theme mode: {raw}"))?,
            ),
            None => None,
        };
        let big_screen_mode = match input.big_screen_mode {
            Some(raw) => Some(
                BigScreenMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported big_screen_mode: {raw}"))?,
            ),
            None => None,
        };
        let ui_font_preset = match input.ui_font_preset {
            Some(raw) => Some(
                UiFontPreset::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported ui_font_preset: {raw}"))?,
            ),
            None => None,
        };
        let backdrop_mode = match input.backdrop_mode {
            Some(raw) => Some(
                BackdropMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported backdrop_mode: {raw}"))?,
            ),
            None => None,
        };
        let patch = AppearanceSettingsPatch {
            theme,
            ui_scale: input.ui_scale.map(|s| s as f32),
            big_screen_mode,
            ui_font_preset,
            show_home_skin_3d: input.show_home_skin_3d,
            backdrop_mode,
            high_contrast: input.high_contrast,
            reduced_motion: input.reduced_motion,
        };
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .settings
                .update_appearance_settings(patch)
                .await
                .map_err(|err| err.to_string())?;
            Ok(SettingsDto::from(&updated))
        })
    }

    /// Applies an atomic partial patch to controller, routing strategy, and `InputLegend` settings,
    /// persisting immediately to `settings.json` and updating the live `ore-input` backend.
    pub fn update_input(input: UpdateInputSettingsInputDto) -> Result<SettingsDto, String> {
        let routing_mode = match input.routing_mode {
            Some(raw) => Some(
                InputRoutingMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported input routing_mode: {raw}"))?,
            ),
            None => None,
        };
        let button_layout = match input.button_layout {
            Some(raw) => Some(
                GamepadButtonLayout::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported input button_layout: {raw}"))?,
            ),
            None => None,
        };
        let stick_deadzone_pct = match input.stick_deadzone_pct {
            Some(pct) => {
                let bounded = u8::try_from(pct)
                    .map_err(|_| format!("stick_deadzone_pct out of range (15..=60): {pct}"))?;
                Some(bounded)
            }
            None => None,
        };
        let repeat_speed = match input.repeat_speed {
            Some(raw) => Some(
                DirectionRepeatSpeed::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported input repeat_speed: {raw}"))?,
            ),
            None => None,
        };
        let legend_mode = match input.legend_mode {
            Some(raw) => Some(
                InputLegendMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported input legend_mode: {raw}"))?,
            ),
            None => input.show_input_legend.map(|show| {
                if show {
                    InputLegendMode::Auto
                } else {
                    InputLegendMode::Hidden
                }
            }),
        };
        let glyph_override = match input.glyph_override {
            Some(raw) => {
                let trimmed = raw.trim();
                if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
                    Some(None)
                } else {
                    Some(Some(GamepadGlyphStyle::parse_str(trimmed).ok_or_else(
                        || format!("unsupported glyph_override: {raw}"),
                    )?))
                }
            }
            None => None,
        };
        let patch = InputSettingsPatch {
            enable_gamepad: input.enable_gamepad,
            routing_mode,
            button_layout,
            stick_deadzone_pct,
            repeat_speed,
            legend_mode,
            glyph_override,
        };
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .settings
                .update_input_settings(patch)
                .await
                .map_err(|err| err.to_string())?;
            let input_svc = shared_input_service();
            let effective_routing = if updated.input.enable_gamepad {
                updated.input.routing_mode
            } else {
                InputRoutingMode::KeyboardSteamInput
            };
            input_svc.set_routing_mode(effective_routing);
            input_svc.set_tuning(
                updated.input.button_layout,
                updated.input.stick_deadzone_pct,
                updated.input.repeat_speed,
            );
            Ok(SettingsDto::from(&updated))
        })
    }

    /// Updates global `default_memory_max_mb` (used by newly deployed instances) and persists to `settings.json`.
    pub fn set_default_memory_max_mb(memory_max_mb: u32) -> Result<SettingsDto, String> {
        Self::update_game_defaults(UpdateGameDefaultsInputDto {
            default_memory_max_mb: Some(memory_max_mb),
            ..UpdateGameDefaultsInputDto::default()
        })
    }

    /// Applies an atomic partial patch to default Java Edition game configuration and persists to `settings.json`.
    pub fn update_game_defaults(input: UpdateGameDefaultsInputDto) -> Result<SettingsDto, String> {
        let default_gc_preset = match input.default_gc_preset {
            Some(raw) => Some(
                GcPreset::parse_str(&raw).ok_or_else(|| format!("unsupported GC preset: {raw}"))?,
            ),
            None => None,
        };
        let mem_budget = current_host_memory_budget();
        let default_memory_max_mb = input
            .default_memory_max_mb
            .map(|mb| mb.clamp(512, mem_budget.max_allocatable_mb));
        let default_memory_min_mb = input
            .default_memory_min_mb
            .map(|mb| mb.clamp(256, mem_budget.max_allocatable_mb));
        let patch = GameDefaultsPatch {
            default_memory_max_mb,
            default_memory_min_mb,
            auto_download_jre: input.auto_download_jre,
            default_fullscreen: input.default_fullscreen,
            default_window_width: input.default_window_width.map(|w| (w > 0).then_some(w)),
            default_window_height: input.default_window_height.map(|h| (h > 0).then_some(h)),
            enable_gamemode: input.enable_gamemode,
            enable_mangohud: input.enable_mangohud,
            default_gc_preset,
            default_jvm_args: input.default_jvm_args.map(|raw| parse_jvm_args(&raw)),
            default_env_vars: input.default_env_vars.map(|raw| parse_env_vars(&raw)),
            default_pre_launch_hook: input.default_pre_launch_hook.map(Some),
            default_wrapper_command: input.default_wrapper_command.map(Some),
            default_post_exit_hook: input.default_post_exit_hook.map(Some),
        };
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .settings
                .update_game_defaults(patch)
                .await
                .map_err(|err| err.to_string())?;
            Ok(SettingsDto::from(&updated))
        })
    }

    /// Resets default Java Edition game configuration to recommended defaults while keeping Java paths.
    pub fn reset_game_defaults() -> Result<SettingsDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .settings
                .reset_game_defaults()
                .await
                .map_err(|err| err.to_string())?;
            Ok(SettingsDto::from(&updated))
        })
    }

    /// Atomically updates diagnostics log level, log retention period, and Alpha developer mode,
    /// hot-reloading the live tracing verbosity filter and pruning expired logs immediately.
    pub fn update_diagnostics(
        input: UpdateDiagnosticsSettingsInputDto,
    ) -> Result<SettingsDto, String> {
        let log_level = match input.log_level {
            Some(raw) => Some(
                LogLevel::parse_str(&raw).ok_or_else(|| format!("unsupported log level: {raw}"))?,
            ),
            None => None,
        };
        let log_retention_days = match input.log_retention_days {
            Some(d) => Some(
                u16::try_from(d).map_err(|_| format!("invalid log retention days value: {d}"))?,
            ),
            None => None,
        };
        let patch = DiagnosticsSettingsPatch {
            log_level,
            log_retention_days,
            developer_mode: input.developer_mode,
        };
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .update_diagnostics_settings(patch)
                .await
                .map_err(|err| err.to_string())?;
            Ok(SettingsDto::from(&updated))
        })
    }

    /// Resets all launcher settings back to factory defaults, hot-reconfigures live download,
    /// audio, backdrop, tracing, and input subsystems, and returns the fresh `SettingsDto`.
    pub fn reset_all() -> Result<SettingsDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let defaults = ctx
                .reset_all_settings()
                .await
                .map_err(|err| err.to_string())?;
            let input_svc = shared_input_service();
            input_svc.set_routing_mode(defaults.input.routing_mode);
            input_svc.set_tuning(
                defaults.input.button_layout,
                defaults.input.stick_deadzone_pct,
                defaults.input.repeat_speed,
            );
            Ok(SettingsDto::from(&defaults))
        })
    }

    /// Atomically updates download mirror, concurrency, retries, and proxy settings
    /// (persisting optional proxy password encrypted in SQLite) and hot-reconfigures the download engine.
    pub fn update_download_settings(
        input: UpdateDownloadSettingsInputDto,
    ) -> Result<SettingsDto, String> {
        let mirror_mode = match input.mirror_mode {
            Some(raw) => Some(
                MirrorSourceMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported mirror source mode: {raw}"))?,
            ),
            None => None,
        };
        let proxy_mode = match input.proxy_mode {
            Some(raw) => Some(
                ProxyMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported proxy mode: {raw}"))?,
            ),
            None => None,
        };
        let proxy_port = match input.proxy_port {
            Some(0) => Some(None),
            Some(p) if p <= u32::from(u16::MAX) => Some(Some(p as u16)),
            Some(p) => return Err(format!("proxy_port out of range 1..=65535: {p}")),
            None => None,
        };
        let proxy_password = if input.clear_proxy_password == Some(true) {
            Some(None)
        } else {
            input.proxy_password.map(|pw| {
                if pw.is_empty() {
                    None
                } else {
                    Some(Redacted::new(pw))
                }
            })
        };

        let patch = DownloadSettingsPatch {
            mirror_mode,
            custom_mirror_url: input.custom_mirror_url.map(Some),
            max_concurrency: input.max_concurrency,
            max_concurrent_writes: input.max_concurrent_writes,
            max_retries: input.max_retries,
            proxy_mode,
            proxy_host: input.proxy_host.map(Some),
            proxy_port,
            proxy_username: input.proxy_username.map(Some),
            proxy_password,
        };
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .update_download_settings(patch)
                .await
                .map_err(|err| err.to_string())?;
            Ok(SettingsDto::from(&updated))
        })
    }
}

/// Global multi-stage background Task Manager bridge module.
#[module]
pub struct LauncherTasks;

#[module]
impl LauncherTasks {
    /// Lists all active, queued, and recent multi-stage tasks from the unified Task Manager.
    pub fn list() -> Result<Vec<TaskDto>, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx.tasks.list_tasks();
            Ok(list.iter().map(TaskDto::from).collect())
        })
    }

    /// Requests cancellation of an active or queued task.
    pub fn cancel(task_id: String) -> Result<bool, String> {
        let uuid = Uuid::parse_str(&task_id).map_err(|err| format!("invalid task UUID: {err}"))?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            Ok(ctx.tasks.cancel_task(uuid))
        })
    }

    /// Retries only the failed download items of a previously failed task, returning the new task UUID.
    pub fn retry(task_id: String) -> Result<String, String> {
        let uuid = Uuid::parse_str(&task_id).map_err(|err| format!("invalid task UUID: {err}"))?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let next_id = ctx
                .downloads
                .retry_failed_task(uuid)
                .map_err(|err| err.to_string())?;
            Ok(next_id.to_string())
        })
    }

    /// Clears completed, cancelled, and failed tasks from the Task Manager list.
    pub fn clear_finished() -> Result<u32, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            Ok(ctx.tasks.clear_finished())
        })
    }
}

/// Universal download actions, connectivity probe, and cache maintenance bridge module.
#[module]
pub struct LauncherDownloads;

#[module]
impl LauncherDownloads {
    /// Enqueues a full Minecraft Vanilla download (Client JAR + Libraries + Assets) and returns its task UUID.
    pub async fn start_vanilla_download(version_id: String) -> Result<String, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let task_id = ctx
                .versions
                .submit_vanilla_download(&version_id, None)
                .map_err(|err| err.to_string())?;
            Ok(task_id.to_string())
        })
        .await
    }

    /// Asynchronously probes DNS resolution, proxy channel, official/mirror sources, and CDN edges
    /// under current network/proxy settings. Optional `scope` (`"all"` | `"dns"` | `"meta"` | `"cdn"` | `"proxy"`)
    /// and `target_id` allow targeted category or single-node re-testing.
    pub async fn probe_connectivity(
        scope: Option<String>,
        target_id: Option<String>,
    ) -> Result<ConnectivityProbeDto, String> {
        let parsed_scope = match scope.as_deref() {
            None => ConnectivityProbeScope::All,
            Some(raw) => ConnectivityProbeScope::parse_str(raw)
                .ok_or_else(|| format!("unsupported connectivity probe scope: {raw}"))?,
        };
        let request = ConnectivityProbeRequest {
            scope: parsed_scope,
            target_id: target_id
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
        };
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let report = ctx
                .probe_download_connectivity(request)
                .await
                .map_err(|err| err.to_string())?;
            Ok(ConnectivityProbeDto::from(&report))
        })
        .await
    }

    /// Asynchronously clears temporary `.part` and multi-part chunk staging files, returning bytes freed.
    pub async fn clear_temp_cache() -> Result<u64, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.downloads
                .clear_temp_cache()
                .await
                .map_err(|err| err.to_string())
        })
        .await
    }
}

/// Diagnostics and sanitized report export bridge module.
#[module]
pub struct LauncherDiagnostics;

#[module]
impl LauncherDiagnostics {
    /// Builds a guaranteed-redacted diagnostic report string.
    pub fn build_report() -> Result<String, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.build_diagnostic_report()
                .await
                .map_err(|err| err.to_string())
        })
    }

    /// Copies a diagnostic report or log transcript to the OS clipboard after enforcing redaction.
    pub async fn copy_report(content: String) -> Result<bool, String> {
        let sanitized = ore_diagnostics::redact_sensitive_text(&content);
        let outcome = nsh_core::element::set_clipboard_text(sanitized).await;
        Ok(!matches!(
            outcome,
            nsh_core::element::ClipboardWrite::Failed
        ))
    }

    /// Atomically exports a guaranteed-redacted diagnostic report `.txt` file to the user's
    /// Desktop (or an explicit `dest_dir` override).
    pub async fn export_report(
        dest_dir: Option<String>,
    ) -> Result<DiagnosticReportExportDto, String> {
        let root = host_data_root();
        let override_dir = dest_dir
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .map(std::path::PathBuf::from);
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let outcome = ctx
                .export_diagnostic_report(override_dir)
                .await
                .map_err(|err| err.to_string())?;
            Ok(DiagnosticReportExportDto::from(&outcome))
        })
        .await
    }

    /// Returns up to `limit` newest sanitized live launcher log entries.
    pub fn recent_logs(limit: Option<u32>) -> Result<Vec<LauncherLogEntryDto>, String> {
        let cap = limit.unwrap_or(200).clamp(1, 1000) as usize;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let entries = ctx.recent_launcher_logs(cap);
            Ok(entries.iter().map(LauncherLogEntryDto::from).collect())
        })
    }

    /// Clears the in-memory live launcher log ring buffers.
    pub fn clear_logs() -> Result<bool, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            Ok(ctx.clear_launcher_logs())
        })
    }

    /// Returns the canonical `THIRD_PARTY_NOTICES.md` license & attribution document embedded at compile time.
    pub fn third_party_notices() -> Result<String, String> {
        Ok(include_str!("../../../THIRD_PARTY_NOTICES.md").to_owned())
    }
}

/// Official Mojang version catalog & Minecraft Wiki Key Artwork bridge module.
#[module]
pub struct LauncherVersions;

#[module]
impl LauncherVersions {
    /// Returns the immediately available grouped version catalog from SQLite cache or fallback
    /// without blocking on network IO.
    pub fn cached_catalog() -> Result<VersionCatalogDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let catalog = ctx
                .versions
                .cached_catalog()
                .await
                .map_err(|err| err.to_string())?;
            Ok(VersionCatalogDto::from(&catalog))
        })
    }

    /// Asynchronously fetches (or ETag-revalidates) Mojang's live `version_manifest_v2.json`
    /// on the Tokio worker pool and returns all grouped versions.
    pub async fn refresh_catalog(force_refresh: bool) -> Result<VersionCatalogDto, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let catalog = ctx
                .versions
                .refresh_catalog(force_refresh)
                .await
                .map_err(|err| err.to_string())?;
            Ok(VersionCatalogDto::from(&catalog))
        })
        .await
    }

    /// Asynchronously downloads and caches the Minecraft Wiki Key Artwork thumbnail for `group_id`,
    /// returning a local `file://` URI (or HTTPS fallback) for `<Image src={...} />`.
    pub async fn artwork_uri(group_id: String) -> Result<Option<String>, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            Ok(ctx.versions.resolve_artwork_uri(&group_id).await)
        })
        .await
    }

    /// Asynchronously queries available mod loader versions (`"fabric"`, `"quilt"`, `"neoforge"`,
    /// `"forge"`) for `game_version` via SQLite cache + upstream APIs (mirror & proxy aware).
    pub async fn loader_versions(
        game_version: String,
        loader_kind: String,
        force_refresh: Option<bool>,
    ) -> Result<LoaderVersionsDto, String> {
        let parsed = ModLoaderKind::parse_str(&loader_kind)
            .ok_or_else(|| format!("unsupported mod loader: {loader_kind}"))?;
        let force = force_refresh.unwrap_or(false);
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let catalog = ctx
                .versions
                .list_loader_versions(&game_version, parsed, force)
                .await
                .map_err(|err| err.to_string())?;
            Ok(LoaderVersionsDto::from(&catalog))
        })
        .await
    }
}

/// Java runtime discovery, probing, managed downloads, and per-major bindings bridge module.
#[module]
pub struct LauncherJava;

#[module]
impl LauncherJava {
    /// Lists all cached system and launcher-managed Java runtimes from SQLite.
    pub fn list() -> Result<Vec<JavaRuntimeDto>, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx
                .java
                .list_cached()
                .await
                .map_err(|err| err.to_string())?;
            Ok(list.iter().map(JavaRuntimeDto::from).collect())
        })
    }

    /// Asynchronously scans the host system and launcher managed directory on Tokio,
    /// updates SQLite cache, and returns the fresh runtime list.
    pub async fn scan() -> Result<Vec<JavaRuntimeDto>, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx
                .java
                .scan_and_sync()
                .await
                .map_err(|err| err.to_string())?;
            Ok(list.iter().map(JavaRuntimeDto::from).collect())
        })
        .await
    }

    /// Asynchronously scans host & managed Java runtimes, auto-matches the best runtime
    /// for each default slot (`8`, `17`, `21`, `25`), persists the matched paths to
    /// `settings.json`, and returns both the runtime list and updated settings snapshot.
    pub async fn auto_match() -> Result<JavaAutoMatchResultDto, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let outcome = ctx
                .java
                .auto_match_slots()
                .await
                .map_err(|err| err.to_string())?;
            Ok(JavaAutoMatchResultDto::from(&outcome))
        })
        .await
    }

    /// Asynchronously probes a Java binary (explicit path, bound path, or auto-matched
    /// runtime for `expected_major`) and returns version/vendor/arch verification metadata.
    pub async fn inspect_slot(
        expected_major: u32,
        path: Option<String>,
    ) -> Result<JavaTestResultDto, String> {
        let explicit = path
            .map(|p| p.trim().to_owned())
            .filter(|p| !p.is_empty())
            .map(std::path::PathBuf::from);
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let outcome = ctx
                .java
                .test_slot(expected_major, explicit.as_deref())
                .await
                .map_err(|err| err.to_string())?;
            Ok(JavaTestResultDto::from(&outcome))
        })
        .await
    }

    /// Asynchronously downloads, verifies, extracts, and probes a launcher-managed JRE
    /// from the requested upstream `provider` (`"adoptium"` | `"mojang"` | `"zulu"`).
    pub async fn download_managed(major: u32, provider: String) -> Result<JavaRuntimeDto, String> {
        let parsed_provider = JavaDownloadProvider::parse_str(&provider)
            .ok_or_else(|| format!("unsupported Java download provider: {provider}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let runtime = ctx
                .java
                .download_managed(major, parsed_provider)
                .await
                .map_err(|err| err.to_string())?;
            Ok(JavaRuntimeDto::from(&runtime))
        })
        .await
    }

    /// Persists or clears a per-major Java path binding (`8`, `17`, `21`, `25`) in `settings.json`.
    pub fn set_major_path(major: u32, path: Option<String>) -> Result<SettingsDto, String> {
        let cleaned = path
            .map(|p| p.trim().to_owned())
            .filter(|p| !p.is_empty())
            .map(std::path::PathBuf::from);
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .java
                .set_major_binding(major, cleaned)
                .await
                .map_err(|err| err.to_string())?;
            Ok(SettingsDto::from(&updated))
        })
    }

    /// Opens the host OS native file chooser to pick a local `java` / `javaw.exe` binary.
    pub async fn pick_binary_file() -> Result<Option<String>, String> {
        let mut dialog = nsh_core::prelude::file_dialog()
            .title("选择 Java 可执行文件")
            .button_label("选择");
        #[cfg(target_os = "windows")]
        {
            dialog = dialog.filter(nsh_core::file_dialog::FileFilter::new(
                "Java Executable",
                ["exe"],
            ));
        }
        let picked = dialog.open_file().await?;
        Ok(picked.map(|p| p.display().to_string()))
    }
}

/// Local storage telemetry, custom data-root selection, OS folder opening, and cache maintenance.
#[module]
pub struct LauncherStorage;

#[module]
impl LauncherStorage {
    /// Returns fast synchronous active/default/configured data root paths without traversing disk.
    pub fn summary() -> Result<StorageSummaryDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let info = ctx.storage.path_summary();
            Ok(StorageSummaryDto::from(&info))
        })
    }

    /// Asynchronously measures disk usage across instances, shared pools, managed Java, cache, and logs.
    pub async fn stats() -> Result<StorageStatsDto, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snapshot = ctx
                .storage
                .compute_stats()
                .await
                .map_err(|err| err.to_string())?;
            Ok(StorageStatsDto::from(&snapshot))
        })
        .await
    }

    /// Ensures the requested launcher directory (`"root"`, `"instances"`, `"shared_pools"`,
    /// `"libraries"`, `"versions"`, `"java"`, `"cache"`, `"logs"`) exists and opens it in the
    /// host OS file manager.
    pub async fn open_dir(kind: String) -> Result<String, String> {
        let parsed = StorageDirectoryKind::parse_str(&kind)
            .ok_or_else(|| format!("unsupported storage directory kind: {kind}"))?;
        let root = host_data_root();
        let target = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.storage
                .ensure_directory(parsed)
                .await
                .map_err(|err| err.to_string())
        })
        .await?;

        nsh_core::element::open_path(target.clone())
            .await
            .map_err(|err| format!("无法打开目录 {}: {err}", target.display()))?;

        Ok(target.display().to_string())
    }

    /// Opens the native OS folder chooser to select a new launcher data root directory, validates
    /// write access, persists `data_root.json`, and returns updated storage stats (`None` if cancelled).
    pub async fn pick_data_root() -> Result<Option<StorageStatsDto>, String> {
        let picked = nsh_core::prelude::file_dialog()
            .title("选择启动器数据根目录")
            .button_label("设为数据目录")
            .open_folder()
            .await?;
        let Some(chosen) = picked else {
            return Ok(None);
        };
        let root = host_data_root();
        let updated = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snapshot = ctx
                .storage
                .set_custom_data_root(Some(chosen))
                .await
                .map_err(|err| err.to_string())?;
            Ok(StorageStatsDto::from(&snapshot))
        })
        .await?;
        Ok(Some(updated))
    }

    /// Persists an explicit custom data root path (or clears it back to default when `None` / empty)
    /// and returns updated storage statistics.
    pub async fn set_data_root(path: Option<String>) -> Result<StorageStatsDto, String> {
        let cleaned = path
            .map(|p| p.trim().to_owned())
            .filter(|p| !p.is_empty())
            .map(std::path::PathBuf::from);
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snapshot = ctx
                .storage
                .set_custom_data_root(cleaned)
                .await
                .map_err(|err| err.to_string())?;
            Ok(StorageStatsDto::from(&snapshot))
        })
        .await
    }

    /// Copies a path string onto the host OS clipboard (used on Android and desktop convenience actions).
    pub async fn copy_path(path: String) -> Result<bool, String> {
        let outcome = nsh_core::element::set_clipboard_text(path).await;
        Ok(!matches!(
            outcome,
            nsh_core::element::ClipboardWrite::Failed
        ))
    }

    /// Purges temporary download `.part` files, cached artwork under `cache/`, and SQLite
    /// `meta_cache` entries, returning freed bytes, deleted counts, and refreshed disk statistics.
    pub async fn clear_cache() -> Result<CacheCleanupResultDto, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let cleaned = ctx
                .storage
                .clear_caches()
                .await
                .map_err(|err| err.to_string())?;
            let stats = ctx
                .storage
                .compute_stats()
                .await
                .map_err(|err| err.to_string())?;
            Ok(CacheCleanupResultDto {
                freed_bytes: cleaned.freed_bytes,
                removed_files: cleaned.removed_files,
                cleared_meta_entries: cleaned.cleared_meta_entries,
                stats: StorageStatsDto::from(&stats),
            })
        })
        .await
    }
}

/// Per-instance local mod management (`mods/` scanning, toggle, import, delete, open folder).
#[module]
pub struct LauncherMods;

#[module]
impl LauncherMods {
    /// Scans `instances/<slug>/mods/` and returns parsed mod metadata sorted with enabled mods first.
    pub async fn list(instance_id: String) -> Result<Vec<InstalledModDto>, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx
                .mods
                .list_mods(uuid)
                .await
                .map_err(|err| err.to_string())?;
            Ok(list.iter().map(InstalledModDto::from).collect())
        })
        .await
    }

    /// Toggles a mod between enabled (`.jar`) and disabled (`.jar.disabled`).
    pub async fn set_enabled(
        instance_id: String,
        file_name: String,
        enabled: bool,
    ) -> Result<InstalledModDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .mods
                .set_mod_enabled(uuid, &file_name, enabled)
                .await
                .map_err(|err| err.to_string())?;
            Ok(InstalledModDto::from(&updated))
        })
        .await
    }

    /// Permanently removes a mod archive from `instances/<slug>/mods/`.
    pub async fn delete_mod(instance_id: String, file_name: String) -> Result<bool, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.mods
                .delete_mod(uuid, &file_name)
                .await
                .map_err(|err| err.to_string())
        })
        .await
    }

    /// Opens the host OS file chooser to select a local `.jar` mod and copies it atomically into `mods/`.
    pub async fn pick_and_import(instance_id: String) -> Result<Vec<InstalledModDto>, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let picked = nsh_core::prelude::file_dialog()
            .title("导入本地模组 (.jar)")
            .button_label("导入")
            .filter(nsh_core::file_dialog::FileFilter::new(
                "Minecraft Mod Archive",
                ["jar"],
            ))
            .open_file()
            .await?;
        let Some(chosen) = picked else {
            return Ok(Vec::new());
        };
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let imported = ctx
                .mods
                .import_mods(uuid, &[chosen])
                .await
                .map_err(|err| err.to_string())?;
            Ok(imported.iter().map(InstalledModDto::from).collect())
        })
        .await
    }

    /// Ensures `instances/<slug>/mods/` exists and opens it in the host OS file manager.
    pub async fn open_dir(instance_id: String) -> Result<String, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        let target = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.mods
                .ensure_mods_dir(uuid)
                .await
                .map_err(|err| err.to_string())
        })
        .await?;

        nsh_core::element::open_path(target.clone())
            .await
            .map_err(|err| format!("无法打开模组目录 {}: {err}", target.display()))?;
        Ok(target.display().to_string())
    }

    /// Returns persisted marketplace mod records and directed dependency edges from SQLite
    /// for mod management inspection (orphan detection, dependent warnings, etc.).
    pub async fn dependency_graph(
        instance_id: String,
    ) -> Result<InstanceModDependencyGraphDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let (records, edges) = ctx
                .mods
                .list_recorded_dependencies(uuid)
                .await
                .map_err(|err| err.to_string())?;
            Ok(InstanceModDependencyGraphDto {
                records: records.iter().map(InstalledModRecordDto::from).collect(),
                edges: edges
                    .iter()
                    .map(InstalledModDependencyEdgeDto::from)
                    .collect(),
            })
        })
        .await
    }

    /// Batch-checks all installed mods in `instance_id` for compatible updates against
    /// Modrinth `POST /v2/version_files/update` (reuses 30-minute cache unless `force_refresh` is `true`).
    pub async fn check_updates(
        instance_id: String,
        force_refresh: Option<bool>,
    ) -> Result<ModUpdateCheckDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let force = force_refresh.unwrap_or(false);
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let summary = ctx
                .mods
                .check_mod_updates(uuid, force)
                .await
                .map_err(|err| err.to_string())?;
            Ok(ModUpdateCheckDto::from(&summary))
        })
        .await
    }

    /// Downloads and installs the latest compatible update for a single mod file, preserving
    /// `.disabled` status and returning the refreshed `InstalledModDto` for in-place UI update.
    pub async fn update_mod(
        instance_id: String,
        file_name: String,
    ) -> Result<InstalledModDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .mods
                .update_mod(uuid, &file_name)
                .await
                .map_err(|err| err.to_string())?;
            Ok(InstalledModDto::from(&updated))
        })
        .await
    }

    /// Batch-updates every updatable mod in `instance_id` and returns upgraded entries + any errors.
    pub async fn update_all(instance_id: String) -> Result<ModUpdateApplyDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let outcome = ctx
                .mods
                .update_all_mods(uuid)
                .await
                .map_err(|err| err.to_string())?;
            Ok(ModUpdateApplyDto::from(&outcome))
        })
        .await
    }
}

/// Multi-platform content marketplace search, dynamic category, detail, and installer bridge.
#[module]
pub struct LauncherMarket;

#[module]
impl LauncherMarket {
    /// Lists registered marketplace provider IDs (e.g. `["modrinth"]`).
    pub fn providers() -> Result<Vec<String>, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            Ok(ctx.market.registered_providers())
        })
    }

    /// Fetches dynamic content categories from the active marketplace provider
    /// (cached in SQLite `meta_cache` for 24h; zero hardcoded UI category lists).
    pub async fn categories(
        kind: Option<String>,
        provider: Option<String>,
        force_refresh: Option<bool>,
    ) -> Result<Vec<MarketCategoryDto>, String> {
        let parsed_kind = kind.as_deref().and_then(MarketContentKind::parse_str);
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx
                .market
                .list_categories(
                    provider.as_deref(),
                    parsed_kind,
                    force_refresh.unwrap_or(false),
                )
                .await
                .map_err(|err| err.to_string())?;
            Ok(list.iter().map(MarketCategoryDto::from).collect())
        })
        .await
    }

    /// Searches the live marketplace catalog using active proxy/network settings.
    pub async fn search(input: MarketSearchInputDto) -> Result<MarketSearchResultDto, String> {
        let provider = input.provider;
        let kind = MarketContentKind::parse_str(&input.kind).unwrap_or(MarketContentKind::Mod);
        let sort = input
            .sort
            .as_deref()
            .and_then(MarketSortOrder::parse_str)
            .unwrap_or(MarketSortOrder::Downloads);
        let query = MarketSearchQuery {
            query: input.query.unwrap_or_default(),
            kind,
            loader: input
                .loader
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            game_version: input
                .game_version
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            category: input
                .category
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            sort,
            offset: input.offset.unwrap_or(0),
            limit: input.limit.unwrap_or(20).clamp(1, 50),
        };
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let result = ctx
                .market
                .search(provider.as_deref(), &query)
                .await
                .map_err(|err| err.to_string())?;
            Ok(MarketSearchResultDto::from(&result))
        })
        .await
    }

    /// Fetches full project detail, Markdown body, gallery, versions, and hydrated dependency titles.
    pub async fn detail(
        id_or_slug: String,
        provider: Option<String>,
    ) -> Result<MarketProjectDetailDto, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let (detail, versions) = ctx
                .market
                .get_project_detail(provider.as_deref(), &id_or_slug)
                .await
                .map_err(|err| err.to_string())?;
            Ok(MarketProjectDetailDto::from_parts(&detail, &versions))
        })
        .await
    }

    /// Resolves the latest compatible version (or explicit `version_id`) + required mod dependencies
    /// for `instance_id`, persists the dependency graph to SQLite, and enqueues verified downloads.
    pub async fn install_to_instance(
        project_id: String,
        instance_id: String,
        version_id: Option<String>,
        preferred_game_version: Option<String>,
        provider: Option<String>,
    ) -> Result<MarketInstallResultDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let outcome = ctx
                .market
                .install_to_instance(
                    provider.as_deref(),
                    &project_id,
                    uuid,
                    version_id.as_deref(),
                    preferred_game_version.as_deref(),
                )
                .await
                .map_err(|err| err.to_string())?;
            Ok(MarketInstallResultDto::from(&outcome))
        })
        .await
    }

    /// Downloads & parses a `.mrpack` modpack, creates a brand-new Minecraft instance matching the
    /// pack's declared game version & mod loader, and enqueues background installation & deploy.
    pub async fn install_modpack_as_instance(
        project_id: String,
        version_id: Option<String>,
        instance_name: Option<String>,
        folder_name: Option<String>,
        provider: Option<String>,
    ) -> Result<ModpackInstallResultDto, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let outcome = ctx
                .market
                .install_modpack_as_instance(
                    provider.as_deref(),
                    &project_id,
                    version_id.as_deref(),
                    instance_name.as_deref(),
                    folder_name.as_deref(),
                )
                .await
                .map_err(|err| err.to_string())?;
            Ok(ModpackInstallResultDto::from(&outcome))
        })
        .await
    }
}

/// Per-instance Resource Pack (`resourcepacks/`) & Shader Pack (`shaderpacks/`) management module.
#[module]
pub struct LauncherPacks;

#[module]
impl LauncherPacks {
    /// Scans `resourcepacks/` or `shaderpacks/` and returns parsed entries with platform-first icons.
    pub async fn list(instance_id: String, kind: String) -> Result<Vec<InstalledPackDto>, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let parsed_kind = ContentPackKind::parse_str(&kind)
            .ok_or_else(|| format!("unsupported pack kind: {kind}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx
                .packs
                .list_packs(uuid, parsed_kind)
                .await
                .map_err(|err| err.to_string())?;
            Ok(list.iter().map(InstalledPackDto::from).collect())
        })
        .await
    }

    /// Toggles a resource pack or shader pack between enabled and `.disabled`.
    pub async fn set_enabled(
        instance_id: String,
        kind: String,
        file_name: String,
        enabled: bool,
    ) -> Result<InstalledPackDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let parsed_kind = ContentPackKind::parse_str(&kind)
            .ok_or_else(|| format!("unsupported pack kind: {kind}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .packs
                .set_pack_enabled(uuid, parsed_kind, &file_name, enabled)
                .await
                .map_err(|err| err.to_string())?;
            Ok(InstalledPackDto::from(&updated))
        })
        .await
    }

    /// Permanently deletes a resource pack or shader pack from the instance directory.
    pub async fn delete_pack(
        instance_id: String,
        kind: String,
        file_name: String,
    ) -> Result<bool, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let parsed_kind = ContentPackKind::parse_str(&kind)
            .ok_or_else(|| format!("unsupported pack kind: {kind}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.packs
                .delete_pack(uuid, parsed_kind, &file_name)
                .await
                .map_err(|err| err.to_string())
        })
        .await
    }

    /// Opens the host OS file chooser to pick a local `.zip` pack and atomically imports it.
    pub async fn pick_and_import(
        instance_id: String,
        kind: String,
    ) -> Result<Vec<InstalledPackDto>, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let parsed_kind = ContentPackKind::parse_str(&kind)
            .ok_or_else(|| format!("unsupported pack kind: {kind}"))?;
        let title = match parsed_kind {
            ContentPackKind::ResourcePack => "导入本地资源包 (.zip)",
            ContentPackKind::ShaderPack => "导入本地光影包 (.zip)",
        };
        let picked = nsh_core::prelude::file_dialog()
            .title(title)
            .button_label("导入")
            .filter(nsh_core::file_dialog::FileFilter::new(
                "Minecraft Pack Archive",
                ["zip"],
            ))
            .open_file()
            .await?;
        let Some(chosen) = picked else {
            return Ok(Vec::new());
        };
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let imported = ctx
                .packs
                .import_packs(uuid, parsed_kind, &[chosen])
                .await
                .map_err(|err| err.to_string())?;
            Ok(imported.iter().map(InstalledPackDto::from).collect())
        })
        .await
    }

    /// Ensures `resourcepacks/` or `shaderpacks/` exists and opens it in the host OS file manager.
    pub async fn open_dir(instance_id: String, kind: String) -> Result<String, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let parsed_kind = ContentPackKind::parse_str(&kind)
            .ok_or_else(|| format!("unsupported pack kind: {kind}"))?;
        let root = host_data_root();
        let target = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.packs
                .ensure_packs_dir(uuid, parsed_kind)
                .await
                .map_err(|err| err.to_string())
        })
        .await?;

        nsh_core::element::open_path(target.clone())
            .await
            .map_err(|err| format!("无法打开目录 {}: {err}", target.display()))?;
        Ok(target.display().to_string())
    }
}

/// Launcher background audio controls, compliance consent gates, and custom music folder selection.
#[module]
pub struct LauncherAudio;

#[module]
impl LauncherAudio {
    /// Returns the current sanitized background audio runtime state.
    pub fn state() -> Result<AudioStateDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx.audio.state().await.map_err(|err| err.to_string())?;
            Ok(AudioStateDto::from(&snap))
        })
    }

    /// Asynchronously rescans local Minecraft Java main menu assets and any custom folder.
    pub async fn rescan() -> Result<AudioStateDto, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .audio
                .rescan_catalogs()
                .await
                .map_err(|err| err.to_string())?;
            Ok(AudioStateDto::from(&snap))
        })
        .await
    }

    /// Records explicit user consent for read-only local official main menu music and enables playback.
    pub fn grant_consent_and_enable() -> Result<AudioStateDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .audio
                .grant_game_music_consent_and_enable()
                .await
                .map_err(|err| err.to_string())?;
            Ok(AudioStateDto::from(&snap))
        })
    }

    /// Revokes previously granted official game music consent and immediately stops playback.
    pub fn revoke_consent() -> Result<AudioStateDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .audio
                .revoke_game_music_consent()
                .await
                .map_err(|err| err.to_string())?;
            Ok(AudioStateDto::from(&snap))
        })
    }

    /// Updates background audio source, custom folder path, volume, or game auto-mute toggle.
    pub fn update_config(input: UpdateAudioConfigInputDto) -> Result<AudioStateDto, String> {
        let source = match input.source {
            Some(raw) => Some(
                MusicSourceKind::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported music source: {raw}"))?,
            ),
            None => None,
        };
        let custom_folder_path = input.custom_folder_path.map(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(std::path::PathBuf::from(trimmed))
            }
        });
        let patch = AudioSettingsPatch {
            source,
            custom_folder_path,
            volume: input.volume.map(|v| v as f32),
            pause_when_game_running: input.pause_when_game_running,
        };
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .audio
                .update_config(patch)
                .await
                .map_err(|err| err.to_string())?;
            Ok(AudioStateDto::from(&snap))
        })
    }

    /// Immediately updates the live playback volume without writing `settings.json` or querying
    /// SQLite, used for lag-free interactive volume slider dragging before persisting on release.
    pub fn set_live_volume(volume: f64) -> Result<(), String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.audio.set_live_volume(volume as f32);
            Ok(())
        })
    }

    /// Opens the native OS folder chooser to select a custom local music directory (`None` if cancelled).
    pub async fn pick_custom_folder() -> Result<Option<AudioStateDto>, String> {
        let picked = nsh_core::prelude::file_dialog()
            .title("选择自定义背景音乐目录")
            .button_label("选择此目录")
            .open_folder()
            .await?;
        let Some(chosen) = picked else {
            return Ok(None);
        };
        let root = host_data_root();
        let snap = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .audio
                .update_config(AudioSettingsPatch {
                    source: Some(MusicSourceKind::CustomFolder),
                    custom_folder_path: Some(Some(chosen)),
                    ..Default::default()
                })
                .await
                .map_err(|err| err.to_string())?;
            Ok(AudioStateDto::from(&snap))
        })
        .await?;
        Ok(Some(snap))
    }

    /// Toggles between playing and paused states for the active music source.
    pub fn toggle_play_pause() -> Result<AudioStateDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .audio
                .toggle_play_pause()
                .await
                .map_err(|err| err.to_string())?;
            Ok(AudioStateDto::from(&snap))
        })
    }

    /// Advances to the next track in the active music queue.
    pub fn next_track() -> Result<AudioStateDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .audio
                .next_track()
                .await
                .map_err(|err| err.to_string())?;
            Ok(AudioStateDto::from(&snap))
        })
    }

    /// Steps back to the previous track in the active music queue.
    pub fn prev_track() -> Result<AudioStateDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .audio
                .prev_track()
                .await
                .map_err(|err| err.to_string())?;
            Ok(AudioStateDto::from(&snap))
        })
    }
}

fn parse_optional_instance_uuid(raw: Option<String>) -> Result<Option<Uuid>, String> {
    let Some(trimmed) = raw.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    Uuid::parse_str(trimmed)
        .map(Some)
        .map_err(|err| format!("invalid instance UUID `{trimmed}`: {err}"))
}

/// Layered backdrop & read-only Minecraft 3D panorama bridge module with MSA + consent gates.
#[module]
pub struct LauncherBackdrop;

#[module]
impl LauncherBackdrop {
    /// Returns the live backdrop & panorama runtime snapshot for the optional selected instance.
    pub fn state(selected_instance_id: Option<String>) -> Result<BackdropStateDto, String> {
        let instance_id = parse_optional_instance_uuid(selected_instance_id)?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .backdrop
                .state(instance_id)
                .await
                .map_err(|err| err.to_string())?;
            Ok(BackdropStateDto::from(&snap))
        })
    }

    /// Asynchronously rescans local Minecraft version JARs, resource packs, and custom paths.
    pub async fn rescan(selected_instance_id: Option<String>) -> Result<BackdropStateDto, String> {
        let instance_id = parse_optional_instance_uuid(selected_instance_id)?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .backdrop
                .state(instance_id)
                .await
                .map_err(|err| err.to_string())?;
            Ok(BackdropStateDto::from(&snap))
        })
        .await
    }

    /// Records explicit user consent for read-only local official Minecraft panorama assets.
    pub fn grant_consent(selected_instance_id: Option<String>) -> Result<BackdropStateDto, String> {
        let instance_id = parse_optional_instance_uuid(selected_instance_id)?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .backdrop
                .grant_game_panorama_consent(instance_id)
                .await
                .map_err(|err| err.to_string())?;
            Ok(BackdropStateDto::from(&snap))
        })
    }

    /// Revokes previously granted official game panorama consent immediately.
    pub fn revoke_consent(
        selected_instance_id: Option<String>,
    ) -> Result<BackdropStateDto, String> {
        let instance_id = parse_optional_instance_uuid(selected_instance_id)?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .backdrop
                .revoke_game_panorama_consent(instance_id)
                .await
                .map_err(|err| err.to_string())?;
            Ok(BackdropStateDto::from(&snap))
        })
    }

    /// Atomically updates backdrop mode, panorama source, blur, spin speed, or parallax tuning.
    pub fn update_config(
        input: UpdateBackdropConfigInputDto,
        selected_instance_id: Option<String>,
    ) -> Result<BackdropStateDto, String> {
        let instance_id = parse_optional_instance_uuid(selected_instance_id)?;
        let mode = match input.mode {
            Some(raw) => Some(
                BackdropMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported backdrop mode: {raw}"))?,
            ),
            None => None,
        };
        let panorama_source = match input.panorama_source {
            Some(raw) => Some(
                PanoramaSourceKind::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported panorama source: {raw}"))?,
            ),
            None => None,
        };
        let panorama_version_id = input.panorama_version_id.map(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_owned())
            }
        });
        let panorama_custom_path = input.panorama_custom_path.map(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(std::path::PathBuf::from(trimmed))
            }
        });
        let custom_wallpaper_path = input.custom_wallpaper_path.map(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(std::path::PathBuf::from(trimmed))
            }
        });
        let patch = BackdropSettingsPatch {
            mode,
            panorama_source,
            panorama_version_id,
            panorama_custom_path,
            custom_wallpaper_path,
            panorama_use_resource_pack: input.panorama_use_resource_pack,
            panorama_rotation_speed: input.panorama_rotation_speed.map(|v| v as f32),
            panorama_blur: input.panorama_blur.map(|v| v as f32),
            parallax_enabled: input.parallax_enabled,
            parallax_strength: input.parallax_strength.map(|v| v as f32),
        };
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .backdrop
                .update_config(patch, instance_id)
                .await
                .map_err(|err| err.to_string())?;
            Ok(BackdropStateDto::from(&snap))
        })
    }

    /// Opens the native OS folder picker to choose a local panorama folder (`None` if cancelled).
    pub async fn pick_custom_folder(
        selected_instance_id: Option<String>,
    ) -> Result<Option<BackdropStateDto>, String> {
        let instance_id = parse_optional_instance_uuid(selected_instance_id)?;
        let picked = nsh_core::prelude::file_dialog()
            .title("选择自定义全景目录（含 panorama_0..5.png）")
            .button_label("选择此目录")
            .open_folder()
            .await?;
        let Some(chosen) = picked else {
            return Ok(None);
        };
        let root = host_data_root();
        let snap = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .backdrop
                .update_config(
                    BackdropSettingsPatch {
                        mode: Some(BackdropMode::Panorama),
                        panorama_source: Some(PanoramaSourceKind::CustomPath),
                        panorama_custom_path: Some(Some(chosen)),
                        ..Default::default()
                    },
                    instance_id,
                )
                .await
                .map_err(|err| err.to_string())?;
            Ok(BackdropStateDto::from(&snap))
        })
        .await?;
        Ok(Some(snap))
    }

    /// Opens the native OS file picker to choose a `.zip` / `.jar` resource pack containing panorama PNGs.
    pub async fn pick_custom_archive(
        selected_instance_id: Option<String>,
    ) -> Result<Option<BackdropStateDto>, String> {
        let instance_id = parse_optional_instance_uuid(selected_instance_id)?;
        let picked = nsh_core::prelude::file_dialog()
            .title("选择自定义全景材质包（.zip / .jar）")
            .button_label("选择此压缩包")
            .filter(nsh_core::file_dialog::FileFilter::new(
                "Minecraft 资源包 / 压缩包",
                ["zip", "jar"],
            ))
            .open_file()
            .await?;
        let Some(chosen) = picked else {
            return Ok(None);
        };
        let root = host_data_root();
        let snap = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .backdrop
                .update_config(
                    BackdropSettingsPatch {
                        mode: Some(BackdropMode::Panorama),
                        panorama_source: Some(PanoramaSourceKind::CustomPath),
                        panorama_custom_path: Some(Some(chosen)),
                        ..Default::default()
                    },
                    instance_id,
                )
                .await
                .map_err(|err| err.to_string())?;
            Ok(BackdropStateDto::from(&snap))
        })
        .await?;
        Ok(Some(snap))
    }

    /// Opens the native OS image file picker to choose a local wallpaper image (`None` if cancelled).
    pub async fn pick_custom_wallpaper(
        selected_instance_id: Option<String>,
    ) -> Result<Option<BackdropStateDto>, String> {
        let instance_id = parse_optional_instance_uuid(selected_instance_id)?;
        let picked = nsh_core::prelude::file_dialog()
            .title("选择自定义壁纸图片")
            .button_label("设为壁纸")
            .filter(nsh_core::file_dialog::FileFilter::new(
                "图片文件（PNG / JPG / WebP）",
                ["png", "jpg", "jpeg", "webp"],
            ))
            .open_file()
            .await?;
        let Some(chosen) = picked else {
            return Ok(None);
        };
        let root = host_data_root();
        let snap = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .backdrop
                .update_config(
                    BackdropSettingsPatch {
                        mode: Some(BackdropMode::CustomImage),
                        custom_wallpaper_path: Some(Some(chosen)),
                        ..Default::default()
                    },
                    instance_id,
                )
                .await
                .map_err(|err| err.to_string())?;
            Ok(BackdropStateDto::from(&snap))
        })
        .await?;
        Ok(Some(snap))
    }
}

/// Native gamepad ingestion, game-running mute gate, and SteamOS virtual keyboard bridge module.
#[module]
pub struct LauncherInput;

#[module]
impl LauncherInput {
    /// Drains queued semantic gamepad navigation actions and returns live modality/controller state
    /// in a single throttled bridge snapshot.
    pub fn poll_state() -> InputPollStateDto {
        let svc = shared_input_service();
        let modality = svc.current_modality();
        let actions: Vec<String> = svc
            .drain_actions()
            .into_iter()
            .map(|a| a.as_str().to_owned())
            .collect();
        let glyph_style = modality
            .glyph_style()
            .unwrap_or_else(|| {
                if svc.steam_os_environment().is_steam_deck_or_gamescope() {
                    GamepadGlyphStyle::SteamDeck
                } else {
                    GamepadGlyphStyle::Xbox
                }
            })
            .as_str()
            .to_owned();

        InputPollStateDto {
            modality: modality.kind_str().to_owned(),
            glyph_style,
            connected_gamepad: svc.connected_gamepad_name(),
            is_suspended: svc.is_suspended(),
            routing_mode: svc.routing_mode().as_str().to_owned(),
            actions,
        }
    }

    /// Suspends or resumes native gamepad polling (called automatically while Minecraft runs
    /// or the launcher window loses focus).
    pub fn set_suspended(suspended: bool) {
        shared_input_service().set_suspended(suspended);
    }

    /// Switches input routing strategy at runtime (`"auto"` | `"gamepad_only"` | `"keyboard_steam_input"`).
    pub fn set_routing_mode(mode: String) -> Result<String, String> {
        let parsed = InputRoutingMode::parse_str(&mode)
            .ok_or_else(|| format!("unsupported input routing mode: {mode}"))?;
        shared_input_service().set_routing_mode(parsed);
        Ok(parsed.as_str().to_owned())
    }

    /// Requests the SteamOS Gaming Mode virtual keyboard (`steam://open/keyboard`) when running
    /// inside a Gamescope session; returns `false` cleanly on all other platforms.
    pub fn open_virtual_keyboard() -> bool {
        #[cfg(target_os = "linux")]
        {
            if shared_input_service()
                .steam_os_environment()
                .is_gamescope_session
            {
                return std::process::Command::new("xdg-open")
                    .arg("steam://open/keyboard")
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                    .is_ok();
            }
        }
        false
    }
}

/// Per-instance filesystem screenshot management module (`instances/<slug>/screenshots/`).
#[module]
pub struct LauncherScreenshots;

#[module]
impl LauncherScreenshots {
    /// Scans `instances/<slug>/screenshots/` and returns entries sorted newest-first.
    pub async fn list(instance_id: String) -> Result<Vec<InstanceScreenshotDto>, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let items = ctx
                .screenshots
                .list_screenshots(uuid)
                .await
                .map_err(|err| err.to_string())?;
            Ok(items.iter().map(InstanceScreenshotDto::from).collect())
        })
        .await
    }

    /// Ensures `instances/<slug>/screenshots/` exists and opens it in the host file manager.
    pub async fn open_dir(instance_id: String) -> Result<String, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        let target = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.screenshots
                .ensure_screenshots_dir(uuid)
                .await
                .map_err(|err| err.to_string())
        })
        .await?;

        nsh_core::element::open_path(target.clone())
            .await
            .map_err(|err| format!("无法打开截图目录：{err}"))?;
        Ok(target.display().to_string())
    }

    /// Highlights a specific screenshot file in the host OS file manager.
    pub async fn reveal_file(instance_id: String, file_name: String) -> Result<String, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        let target = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.screenshots
                .resolve_screenshot_path(uuid, &file_name)
                .await
                .map_err(|err| err.to_string())
        })
        .await?;

        nsh_core::element::reveal_path(target.clone())
            .await
            .map_err(|err| format!("无法在文件夹中定位截图：{err}"))?;
        Ok(target.display().to_string())
    }

    /// Copies the screenshot image into the system clipboard (no-op on platforms without image clipboard).
    pub async fn copy_to_clipboard(instance_id: String, file_name: String) -> Result<bool, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        let data_uri = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.screenshots
                .read_screenshot_data_uri(uuid, &file_name)
                .await
                .map_err(|err| err.to_string())
        })
        .await?;

        nsh_core::element::set_clipboard_image(data_uri);
        Ok(true)
    }

    /// Exports one or more screenshots atomically to the user's Desktop.
    pub async fn export_to_desktop(
        instance_id: String,
        file_names: Vec<String>,
    ) -> Result<ScreenshotExportOutcomeDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let outcome = ctx
                .screenshots
                .export_screenshots_to_desktop(uuid, &file_names, None)
                .await
                .map_err(|err| err.to_string())?;
            Ok(ScreenshotExportOutcomeDto::from(&outcome))
        })
        .await
    }

    /// Permanently deletes one or more screenshots from `instances/<slug>/screenshots/`.
    pub async fn delete_many(
        instance_id: String,
        file_names: Vec<String>,
    ) -> Result<ScreenshotDeleteOutcomeDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let outcome = ctx
                .screenshots
                .delete_screenshots(uuid, &file_names)
                .await
                .map_err(|err| err.to_string())?;
            Ok(ScreenshotDeleteOutcomeDto::from(&outcome))
        })
        .await
    }

    /// Sets the specified screenshot as OreLauncher's active custom static wallpaper immediately.
    pub async fn set_as_wallpaper(
        instance_id: String,
        file_name: String,
        selected_instance_id: Option<String>,
    ) -> Result<BackdropStateDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let selected_uuid = parse_optional_instance_uuid(selected_instance_id)?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .screenshots
                .set_as_launcher_wallpaper(uuid, &file_name, selected_uuid)
                .await
                .map_err(|err| err.to_string())?;
            Ok(BackdropStateDto::from(&snap))
        })
        .await
    }
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use std::path::PathBuf;

    use super::normalize_host_data_root;

    #[test]
    fn rewrites_default_and_bundle_id_data_dirs_to_orelauncher() {
        assert_eq!(
            normalize_host_data_root(PathBuf::from(r"C:\Users\Alice\AppData\Roaming\default")),
            PathBuf::from(r"C:\Users\Alice\AppData\Roaming\OreLauncher")
        );
        assert_eq!(
            normalize_host_data_root(PathBuf::from(
                r"C:\Users\Alice\AppData\Roaming\org.orelauncher.app"
            )),
            PathBuf::from(r"C:\Users\Alice\AppData\Roaming\OreLauncher")
        );
        assert_eq!(
            normalize_host_data_root(PathBuf::from(r"D:\Games\MyMcData")),
            PathBuf::from(r"D:\Games\MyMcData")
        );
    }
}
