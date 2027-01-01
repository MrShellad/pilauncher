//! Type-safe `JsObject` DTOs crossing the NSH Rust <-> TSX boundary, organized by domain.

mod accounts;
mod app;
mod instances;
mod java;
mod market;
mod media;
mod mods_packs;
mod pack_transfer;
mod settings;
mod storage;
mod tasks;
mod versions;

pub use accounts::{
    AccountDto, AccountSkinAssetDto, MicrosoftLoginStatusDto, WardrobeCapeDto, WardrobeSkinDto,
    WardrobeSnapshotDto, XboxFriendDto,
};
pub use app::{
    GyroParallaxDto, HostMemoryBudgetDto, InputPollStateDto, LocalizedParamDto, LocalizedTextDto,
    PlatformSummaryDto,
};
pub use instances::{
    CreateInstanceInputDto, GameLogLineDto, InstanceDto, InstanceReadinessDto,
    InstanceRuntimeStateDto, JavaInstanceConfigDto, LaunchResultDto, LogBundleExportDto,
    PlaySessionDto, UpdateInstanceInputDto, UpdateJavaInstanceConfigDto,
};
pub use java::{JavaAutoMatchResultDto, JavaRuntimeDto, JavaTestResultDto};
pub use market::{
    MarketCategoryDto, MarketGalleryImageDto, MarketInstallResultDto, MarketProjectDetailDto,
    MarketProjectSummaryDto, MarketProjectVersionDto, MarketSearchInputDto, MarketSearchResultDto,
    MarketVersionDependencyDto, ModpackInstallResultDto,
};
pub use media::{
    AudioStateDto, BackdropStateDto, InstanceScreenshotDto, PanoramaPackDto,
    ScreenshotDeleteOutcomeDto, ScreenshotExportOutcomeDto, UpdateAudioConfigInputDto,
    UpdateBackdropConfigInputDto,
};
pub use mods_packs::{
    InstalledModDependencyEdgeDto, InstalledModDto, InstalledModRecordDto, InstalledPackDto,
    InstanceModDependencyGraphDto, ModDependencyDto, ModUpdateApplyDto, ModUpdateCheckDto,
};
pub use pack_transfer::{
    DetectedLauncherInstallDto, ExportExtraDirInputDto, ExportExtraDirPreviewDto,
    ExportFileNodeDto, ExportInstanceInputDto, ExportPackResultDto, ExportPreviewDto,
    ExternalContentItemDto, ExternalInstanceSummaryDto, ImportExternalInstanceInputDto,
    ImportInstanceResultDto, ImportLocalPackInputDto, ImportWarningDto, LocalPackPreviewDto,
    PipackParallaxLayerInputDto, PipackThemeAuthoringDto, PipackThemePreviewDto,
    ResolvedInstanceBackdropDto, ResolvedInstanceHeroDto, ResolvedInstanceHomeLayoutDto,
    ResolvedInstanceThemeDto, ResolvedParallaxLayerDto, ResolvedThemeLinkDto,
    RestrictedModDownloadDto,
};
pub use settings::{
    AndroidRendererDto, DiagnosticReportExportDto, LauncherLogEntryDto, SettingsDto,
    UpdateAppearanceInputDto, UpdateDiagnosticsSettingsInputDto, UpdateDownloadSettingsInputDto,
    UpdateGameDefaultsInputDto, UpdateGeneralSettingsInputDto, UpdateInputSettingsInputDto,
};
pub use storage::{CacheCleanupResultDto, StorageStatsDto, StorageSummaryDto};
pub use tasks::{ConnectivityProbeDto, ConnectivityProbeEntryDto, TaskDto, TaskStepDto};
pub use versions::{
    LoaderVersionItemDto, LoaderVersionsDto, VersionCatalogDto, VersionGroupDto, VersionItemDto,
};
