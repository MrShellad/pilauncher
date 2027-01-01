//! UI-agnostic application orchestration layer (**L3**).
//!
//! `ore-app-core` coordinates repositories, edition runtimes, diagnostics, and
//! domain use cases with zero dependency on NSH or any GUI toolkit.

pub mod bootstrap;
pub mod paths;
pub mod platform;
pub mod services;
pub mod settings_store;
pub mod system_memory;

pub use bootstrap::{AppContext, DiagnosticReportExportOutcome, is_msa_client_configured};
pub use ore_ports::{
    ConnectivityProbeEntry, ConnectivityProbeReport, ConnectivityProbeRequest,
    ConnectivityProbeScope, GameExitOutcome, GameLogLine, GameLogStream, InstanceReadinessReport,
    LoaderVersionEntry, LoaderVersionsCatalog,
};
pub use paths::AppPaths;
pub use services::{
    AccountService, AccountSkinAsset, AppearanceSettingsPatch, AudioService, AudioSettingsPatch,
    BackdropService, BackdropSettingsPatch, CacheCleanupOutcome, ContentPackService,
    DATA_ROOT_POINTER_FILE, DiagnosticsSettingsPatch, DownloadService, DownloadSettingsPatch,
    ExportExtraDirInput, ExportInstanceRequest, ExternalInstanceImportRequest, GameDefaultsPatch,
    GeneralSettingsPatch, InMemoryAppSecretStore, InputSettingsPatch, InstanceRuntimeSnapshot,
    InstanceService, InstanceThemeService, JavaAutoMatchOutcome, JavaService, JavaSlotTestOutcome,
    LaunchSessionSummary, LocalPackImportRequest, LogBundleExportOutcome, MC_ASSET_PANORAMA_PREFIX,
    MC_PANORAMA_PREFIX, MarketplaceService, MicrosoftLoginPhase, MicrosoftLoginSnapshot,
    ModService, PANORAMA_FACE_NAMES, PANORAMA_OVERLAY_NAME, PackTransferService,
    PipackAuthoringAssetInput, ScreenshotService, SettingsService, StorageDirectoryKind,
    StoragePathSummary, StorageService, StorageStatsSnapshot, TaskHandle, TaskService, TaskSpec,
    TaskStepSpec, VersionService, WARDROBE_CAPE_NONE_ID, WARDROBE_SKIN_BUILTIN_ALEX_ID,
    WARDROBE_SKIN_BUILTIN_STEVE_ID, WARDROBE_SKIN_ONLINE_ID, WardrobeCapeEntry, WardrobeSkinEntry,
    WardrobeSnapshot, is_supported_screenshot_ext, local_path_to_file_uri, parse_image_dimensions,
    parse_minecraft_filename_timestamp_ms, read_configured_data_root, resolve_effective_data_root,
    toggled_mod_file_name, toggled_pack_entry_name, validate_mod_file_name,
    validate_offline_username, validate_pack_entry_name, validate_pack_zip_name,
    validate_screenshot_file_name,
};
pub use settings_store::{InMemorySettingsRepository, JsonFileSettingsRepository};
pub use system_memory::detect_host_memory_budget;
