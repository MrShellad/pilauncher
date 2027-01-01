//! Domain use-case services orchestrated strictly over `ore-ports` traits.

pub mod account_service;
pub mod audio_service;
pub mod backdrop_service;
pub mod download_service;
pub mod instance_service;
pub mod instance_theme_service;
pub mod java_service;
pub mod marketplace_service;
pub mod mod_icons;
mod mod_platform_cache;
pub mod mod_service;
mod modpack_installer;
pub mod pack_service;
pub mod pack_transfer_service;
pub mod screenshot_service;
pub mod settings_service;
pub mod storage_service;
pub mod task_service;
pub mod version_service;
pub mod wardrobe;

pub use account_service::{
    AccountService, AccountSkinAsset, MicrosoftLoginPhase, MicrosoftLoginSnapshot,
    validate_offline_username,
};
pub use audio_service::{AudioService, AudioSettingsPatch};
pub use backdrop_service::{
    BackdropService, BackdropSettingsPatch, MC_ASSET_PANORAMA_PREFIX, MC_PANORAMA_PREFIX,
    PANORAMA_FACE_NAMES, PANORAMA_OVERLAY_NAME,
};
pub use download_service::DownloadService;
pub use instance_service::{
    InstanceRuntimeSnapshot, InstanceService, LaunchSessionSummary, LogBundleExportOutcome,
};
pub use instance_theme_service::InstanceThemeService;
pub use java_service::{JavaAutoMatchOutcome, JavaService, JavaSlotTestOutcome};
pub use marketplace_service::MarketplaceService;
pub use mod_service::{ModService, toggled_mod_file_name, validate_mod_file_name};
pub use pack_service::{
    ContentPackService, toggled_pack_entry_name, validate_pack_entry_name, validate_pack_zip_name,
};
pub use pack_transfer_service::{
    ExportExtraDirInput, ExportInstanceRequest, ExternalInstanceImportRequest,
    LocalPackImportRequest, PackTransferService, PipackAuthoringAssetInput,
};
pub use screenshot_service::{
    ScreenshotService, is_supported_screenshot_ext, local_path_to_file_uri, parse_image_dimensions,
    parse_minecraft_filename_timestamp_ms, validate_screenshot_file_name,
};
pub use settings_service::{
    AppearanceSettingsPatch, DiagnosticsSettingsPatch, DownloadSettingsPatch, GameDefaultsPatch,
    GeneralSettingsPatch, InMemoryAppSecretStore, InputSettingsPatch, SECRET_KEY_PROXY_PASSWORD,
    SettingsService,
};
pub use storage_service::{
    CacheCleanupOutcome, DATA_ROOT_POINTER_FILE, StorageDirectoryKind, StoragePathSummary,
    StorageService, StorageStatsSnapshot, read_configured_data_root, resolve_effective_data_root,
};
pub use task_service::{TaskHandle, TaskService, TaskSpec, TaskStepSpec};
pub use version_service::VersionService;
pub use wardrobe::{
    WARDROBE_CAPE_NONE_ID, WARDROBE_SKIN_BUILTIN_ALEX_ID, WARDROBE_SKIN_BUILTIN_STEVE_ID,
    WARDROBE_SKIN_ONLINE_ID, WardrobeCapeEntry, WardrobeSkinEntry, WardrobeSnapshot,
};
