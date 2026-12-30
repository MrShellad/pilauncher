//! Pure domain models, value objects, credential redaction wrappers, and
//! structured errors for OreLauncher.
//!
//! This crate is **L0** in the architecture: it has zero IO, HTTP, SQL, OS, or
//! UI dependencies so every other crate can depend on it cheaply and cleanly.

pub mod account;
pub mod audio;
pub mod backdrop;
pub mod checksum;
pub mod edition;
pub mod error;
pub mod i18n;
pub mod instance;
pub mod java;
/// Content marketplace discovery, project detail, and version resolution domain models.
pub mod marketplace;
/// Pure host physical memory budget calculation for safe JVM heap limits.
pub mod memory;
/// Installed mod metadata domain types.
pub mod mod_entry;
/// Bidirectional modpack import/export IR and third-party launcher migration models.
pub mod pack_transfer;
/// Declarative `.pipack` visual theme, layered backdrop, HeroLogo, and HomePage layout models.
pub mod pipack_theme;
pub mod redacted;
/// Per-instance filesystem screenshot management domain types.
pub mod screenshot;
pub mod settings;
pub mod task;
pub mod version_catalog;

pub use account::{
    AccountSummary, AccountTokens, AuthProviderKind, AuthenticatedSession, DeviceCodeChallenge,
    MinecraftCapeInfo, MinecraftProfileCosmetics, SkinModelVariant, XboxFriend,
    XboxFriendsFetchOutcome, XboxPresenceState, offline_player_uuid,
};
pub use audio::{
    AudioBlockReason, AudioRuntimeSnapshot, AudioSettings, CURRENT_GAME_MUSIC_CONSENT_VERSION,
    DEFAULT_AUDIO_VOLUME, MusicPlaybackStatus, MusicSourceKind, MusicTrackInfo,
};
pub use backdrop::{
    BackdropMode, BackdropRuntimeSnapshot, BackdropSettings, CURRENT_GAME_PANORAMA_CONSENT_VERSION,
    DEFAULT_PANORAMA_BLUR, DEFAULT_PANORAMA_ROTATION_SPEED, DEFAULT_PARALLAX_STRENGTH,
    MAX_PANORAMA_ROTATION_SPEED, MC_ASSET_PANORAMA_PREFIX, MC_PANORAMA_PREFIX,
    MIN_PANORAMA_ROTATION_SPEED, PANORAMA_FACE_NAMES, PANORAMA_OVERLAY_NAME, PanoramaArchiveKind,
    PanoramaBlockReason, PanoramaPackInfo, PanoramaSourceKind, ResolvedPanoramaSource,
};
pub use checksum::{Checksum, HashAlgorithm};
pub use edition::{
    ANDROID_RENDERER_GL4ES, ANDROID_RENDERER_MOBILEGLUES, AndroidGamepadInGameMode,
    AndroidInstanceOverride, AndroidRendererId, AndroidRuntimeDefaults, AndroidTouchControlMode,
    BedrockInstanceConfig, DEFAULT_ANDROID_RESOLUTION_SCALE_PCT, EditionInstanceConfig,
    GameEdition, JavaInstanceConfig, MAX_ANDROID_RESOLUTION_SCALE_PCT,
    MIN_ANDROID_RESOLUTION_SCALE_PCT, ModLoaderKind, ResolvedAndroidLaunchConfig,
    clamp_android_resolution_scale_pct,
};
pub use error::{
    AudioError, AuthError, DownloadError, JavaError, LaunchError, NetworkError, OreError,
    OreResult, PackTransferError, StorageError,
};
pub use i18n::LocalizedText;
pub use instance::{CreateInstanceSpec, Instance, InstanceStatus, UpdateInstanceSpec};
pub use java::{
    CpuArch, JavaDownloadProvider, JavaRuntime, runtime_major_order, select_best_runtime,
    sort_runtimes,
};
pub use marketplace::{
    CurseForgeMurmur2Hasher, InstalledModDependencyEdge, InstalledModRecord, MarketCategory,
    MarketContentKind, MarketDependencyKind, MarketEnvironment, MarketGalleryImage,
    MarketInstallOutcome, MarketProjectDetail, MarketProjectSummary, MarketProjectVersion,
    MarketSearchQuery, MarketSearchResult, MarketSortOrder, MarketVersionDependency,
    MarketVersionFile, ModpackInstallOutcome, canonicalize_category_key,
    compute_curseforge_fingerprint, count_curseforge_normalized_bytes, humanize_category_label,
    is_curseforge_whitespace, sanitize_relative_path, select_best_version, select_primary_file,
    validate_artifact_filename,
};
pub use memory::{HARD_MAX_ALLOCATABLE_MB, HostMemoryBudget};
pub use mod_entry::{
    ContentPackKind, InstalledContentPack, InstalledMod, ModMetadataKind, ModPlatformDependency,
    ModUpdateApplyOutcome, ModUpdateCheckSummary,
};
pub use pack_transfer::{
    DetectedLauncherInstall, ExportFileNode, ExportPackFormat, ExportPreview, ExternalContentItem,
    ExternalContentKind, ExternalCopyFileSpec, ExternalCopyOptions, ExternalCopyPlan,
    ExternalInstanceSummary, ExternalLauncherKind, ImportInstanceOutcome, ImportWarning,
    ImportWarningKind, LocalPackFormat, PackExportSummary, PackExtractOutcome, PackExtractSpec,
    ParsedLocalPack, PipackThemePreviewSummary, PortableCurseForgeRef, PortableOverrideEntry,
    PortableOverrideSource, PortablePackSpec, PortableRemoteFile, PortableThemeAsset,
    RestrictedModDownload,
};
pub use pipack_theme::{
    DEFAULT_PIPACK_SCRIM_STRENGTH, MAX_PIPACK_HERO_MAX_WIDTH, MAX_PIPACK_HOME_LINKS,
    MAX_PIPACK_IMAGE_BYTES, MAX_PIPACK_IMAGE_DIM, MAX_PIPACK_PARALLAX_LAYERS,
    MAX_PIPACK_SCRIM_STRENGTH, MAX_PIPACK_THEME_TOTAL_BYTES, MIN_PIPACK_HERO_MAX_WIDTH,
    MIN_PIPACK_PARALLAX_LAYERS, MIN_PIPACK_SCRIM_STRENGTH, PIPACK_THEME_SCHEMA_VERSION,
    PipackAudioConfig, PipackBackdropConfig, PipackBackdropKind, PipackHeroAlign, PipackHeroConfig,
    PipackHomeLayoutConfig, PipackHomeLayoutPreset, PipackLinkItem, PipackLocalizedString,
    PipackPanoramaConfig, PipackParallaxConfig, PipackParallaxLayer, PipackSkin3dVisibility,
    PipackStaticImageConfig, PipackStatsVisibility, PipackThemeManifest, ResolvedInstanceBackdrop,
    ResolvedInstanceHero, ResolvedInstanceHomeLayout, ResolvedInstanceTheme, ResolvedParallaxLayer,
    ResolvedThemeLink,
};
pub use redacted::{Redacted, redact_sensitive_text};
pub use screenshot::{InstanceScreenshot, ScreenshotDeleteOutcome, ScreenshotExportOutcome};
pub use settings::{
    ALLOWED_LOG_RETENTION_DAYS, AfterLaunchAction, AppSettings, AppearanceSettings, BigScreenMode,
    DEFAULT_LOG_RETENTION_DAYS, DEFAULT_STICK_DEADZONE_PCT, DefaultStartPage, DiagnosticsSettings,
    DirectionRepeatSpeed, DownloadSettings, GamepadButtonLayout, GamepadGlyphStyle, GcPreset,
    GeneralSettings, InputLegendMode, InputModality, InputRoutingMode, InputSettings,
    InstancesSortMode, InstancesViewMode, JavaSettings, LaunchHooks, LogLevel,
    MAX_CONCURRENT_WRITES, MAX_DOWNLOAD_CONCURRENCY, MAX_STICK_DEADZONE_PCT, MIN_CONCURRENT_WRITES,
    MIN_DOWNLOAD_CONCURRENCY, MIN_STICK_DEADZONE_PCT, MirrorSourceMode, NavAction, ProxyMode,
    SteamOsEnvironment, ThemeMode, UiFontPreset, format_env_vars, parse_env_vars, parse_jvm_args,
};
pub use task::{
    ResourceKind, TaskKind, TaskPhase, TaskProgressSnapshot, TaskRunState, TaskStage,
    TaskStepSnapshot, TaskStepState,
};
pub use version_catalog::{VersionCatalog, VersionCatalogItem, VersionGroup};
