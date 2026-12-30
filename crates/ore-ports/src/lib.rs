//! Hexagonal port traits (**L1**) decoupling `ore-app-core` from concrete
//! authentication, storage, download, Java, game edition, and input adapters.

pub mod audio;
pub mod auth;
pub mod backdrop;
pub mod content;
pub mod download;
pub mod edition;
pub mod input;
pub mod java;
pub mod marketplace;
pub mod minecraft;
pub mod pack_transfer;
pub mod storage;

pub use audio::{AudioPlaybackBackend, AudioTrackEntry, MusicCatalogScanner, MusicCatalogSource};
pub use auth::{AuthProvider, SecretStore};
pub use backdrop::PanoramaCatalogSource;
pub use content::ContentArchiveInspector;
pub use download::{
    ConnectivityProbeEntry, ConnectivityProbeReport, ConnectivityProbeRequest,
    ConnectivityProbeScope, ContentItemSpec, DownloadJob, DownloadOptions, DownloadPlan,
    DownloadReport, DownloadStagePlan, Downloader, FailedDownloadItem, FetchRequest, FetchResponse,
    MirrorProvider, ModLoaderPlanRequest, ModLoaderPlanner, PostDownloadAction, ProgressCallback,
};
pub use edition::{
    AndroidRendererCatalog, AndroidRendererDescriptor, EditionRuntime, GameExitOutcome,
    GameLogCallback, GameLogLine, GameLogStream, GameVersionEntry, HeadlessJavaOutcome,
    HeadlessJavaRequest, InstanceFilesystemGuard, JavaHeadlessRunner, JavaProcessSpawner,
    LaunchCommandSpec, LaunchRequest, RunningGameHandle,
};
pub use input::InputSource;
pub use java::JavaManager;
pub use marketplace::{
    MarketBatchFileInfo, MarketplaceProvider, ModpackDeferredFileRef, ModpackFileSpec,
    ModpackFormatAdapter, ParsedModpackArchive,
};
pub use minecraft::{
    DeploymentFileCategory, InstallerExtractionSpec, InstanceReadinessReport, JavaBinaryResolver,
    JavaDeploymentPlan, JavaLaunchMetadata, JavaMetadataSource, LegacyAssetSpec,
    LoaderProcessorSpec, LoaderVersionEntry, LoaderVersionsCatalog, NativeExtractionSpec,
    VanillaPoolDownloadPlan, VerifiedFileSpec, VersionCatalogSource, java_profile_id,
};
pub use pack_transfer::{
    ExternalLauncherAdapter, PackArchiveReader, PackArchiveWriter, TransferProgressCallback,
};
pub use storage::{
    AccountRepository, AppSecretStore, InstanceRepository, JavaRepository, MetaCacheEntry,
    MetaCacheRepository, ModDependencyRepository, PlaySessionRecord, PlaySessionRepository,
    SettingsRepository,
};
