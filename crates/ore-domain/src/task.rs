//! Background task lifecycle, resource categorization, and throttled progress snapshot models.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::i18n::LocalizedText;

/// Semantic resource category routed through the universal download backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ResourceKind {
    /// Minecraft client JAR or version profile JSON.
    MinecraftClient,
    /// Minecraft / Maven library JAR dependency.
    MinecraftLibrary,
    /// Shared Mojang game asset object or asset index.
    MinecraftAsset,
    /// Platform-specific native dynamic library archive.
    NativeLibrary,
    /// Mod loader metadata, libraries, or installer (Fabric / Quilt / NeoForge / Forge).
    ModLoader,
    /// Mod JAR artifact (Modrinth / CurseForge / direct URL).
    Mod,
    /// Minecraft resource pack archive.
    ResourcePack,
    /// Minecraft shader pack archive.
    ShaderPack,
    /// Minecraft data pack archive.
    DataPack,
    /// Modpack bundle (`.mrpack` / CurseForge manifest).
    Modpack,
    /// Managed Java runtime archive or loose runtime files.
    JavaRuntime,
    /// Upstream JSON manifest or API metadata payload.
    Metadata,
    /// Generic binary or artwork download.
    #[default]
    Generic,
}

impl ResourceKind {
    /// Returns the canonical lowercase identifier for UI and diagnostics.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MinecraftClient => "minecraft_client",
            Self::MinecraftLibrary => "minecraft_library",
            Self::MinecraftAsset => "minecraft_asset",
            Self::NativeLibrary => "native_library",
            Self::ModLoader => "mod_loader",
            Self::Mod => "mod",
            Self::ResourcePack => "resource_pack",
            Self::ShaderPack => "shader_pack",
            Self::DataPack => "data_pack",
            Self::Modpack => "modpack",
            Self::JavaRuntime => "java_runtime",
            Self::Metadata => "metadata",
            Self::Generic => "generic",
        }
    }
}

/// High-level semantic category of a managed background task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TaskKind {
    /// Installing or completing a Minecraft game instance (client, libraries, assets, natives).
    InstallInstance,
    /// Resolving, downloading, extracting, and registering a managed Java runtime.
    InstallJava,
    /// Installing a mod loader (Fabric / Quilt / NeoForge / Forge) and running processors.
    InstallModLoader,
    /// Installing content items (mods, resource packs, shader packs, data packs, modpacks).
    InstallContent,
    /// Verifying and repairing local file integrity.
    VerifyIntegrity,
    /// Extracting an archive or importing a packaged bundle.
    ExtractArchive,
    /// Generic download batch.
    #[default]
    Download,
}

impl TaskKind {
    /// Returns the canonical lowercase identifier for DTO mapping and UI badges.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InstallInstance => "install_instance",
            Self::InstallJava => "install_java",
            Self::InstallModLoader => "install_mod_loader",
            Self::InstallContent => "install_content",
            Self::VerifyIntegrity => "verify_integrity",
            Self::ExtractArchive => "extract_archive",
            Self::Download => "download",
        }
    }
}

/// Coarse execution phase determining how task telemetry is rendered in UI.
///
/// For example, `Downloading` displays transfer speed/bytes/ETA, while `Verifying`,
/// `Extracting`, and `Installing` display discrete entry/step telemetry instead of `0 B/s`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TaskPhase {
    /// Waiting in queue for an execution slot.
    #[default]
    Queued,
    /// Resolving upstream metadata, manifests, or local environment prerequisites.
    Preparing,
    /// Actively transferring files over the network.
    Downloading,
    /// Verifying cryptographic hashes or file sizes.
    Verifying,
    /// Extracting ZIP / `.tar.gz` archives or native shared libraries.
    Extracting,
    /// Running installer processors, probing runtimes, or persisting configuration.
    Installing,
    /// Task completed cleanly.
    Completed,
    /// Task cancelled cleanly.
    Cancelled,
    /// Task failed with an error.
    Failed,
}

impl TaskPhase {
    /// Returns the canonical lowercase identifier for DTO mapping.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Preparing => "preparing",
            Self::Downloading => "downloading",
            Self::Verifying => "verifying",
            Self::Extracting => "extracting",
            Self::Installing => "installing",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
        }
    }
}

/// Execution state of an individual step inside a multi-stage task pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TaskStepState {
    /// Step has not started yet.
    #[default]
    Pending,
    /// Step is currently active.
    Running,
    /// Step finished cleanly.
    Completed,
    /// Step was bypassed (e.g., already cached or not applicable).
    Skipped,
    /// Step terminated with an error.
    Failed,
}

impl TaskStepState {
    /// Returns the canonical lowercase identifier for DTO mapping.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Skipped => "skipped",
            Self::Failed => "failed",
        }
    }
}

/// Snapshot of a single ordered step inside a composite task (e.g., Resolve -> Download -> Extract -> Register).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskStepSnapshot {
    /// Stable identifier within the parent task (e.g., `"resolve"`, `"download"`, `"extract"`, `"register"`).
    pub id: String,
    /// Compact human-readable step label (English fallback when `label_i18n` is set).
    pub label: String,
    /// Optional structured localization payload for [`Self::label`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_i18n: Option<LocalizedText>,
    /// Phase category of this step.
    pub phase: TaskPhase,
    /// Current step state.
    pub state: TaskStepState,
    /// Completed discrete units within this step (e.g., extracted entries or verified files).
    #[serde(default)]
    pub completed_units: u64,
    /// Total expected discrete units within this step (`0` when indeterminate or byte-driven).
    #[serde(default)]
    pub total_units: u64,
    /// Optional concise step detail (e.g., active file or error reason).
    #[serde(default)]
    pub detail: Option<String>,
    /// Optional structured localization payload for [`Self::detail`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail_i18n: Option<LocalizedText>,
}

/// High-level pipeline stage for downloads, deployments, and launches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStage {
    /// Waiting in the task queue for a worker slot.
    Queued,
    /// Fetching Mojang, loader, or mod platform metadata.
    FetchingMetadata,
    /// Probing local Java installations.
    ResolvingJava,
    /// Downloading a managed JRE archive or file set.
    DownloadingJava,
    /// Downloading required Maven library artifacts.
    DownloadingLibraries,
    /// Downloading shared game asset objects.
    DownloadingAssets,
    /// Downloading the Minecraft client JAR.
    DownloadingClient,
    /// Downloading mod loader libraries or installer artifacts.
    DownloadingModLoader,
    /// Running mod loader profile / processor installation steps.
    InstallingModLoader,
    /// Downloading mod artifacts.
    DownloadingMods,
    /// Downloading resource packs, shader packs, data packs, or modpacks.
    DownloadingResources,
    /// Extracting platform-specific native shared libraries.
    ExtractingNatives,
    /// Extracting downloaded archive payloads (JRE, modpack, etc.).
    ExtractingArchive,
    /// Verifying cryptographic integrity of installed artifacts.
    VerifyingIntegrity,
    /// Probing and registering installed runtime or instance configuration.
    RegisteringRuntime,
    /// Spawning and handshaking with the game process.
    Launching,
}

impl TaskStage {
    /// Returns the canonical lowercase identifier for DTO mapping.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::FetchingMetadata => "fetching_metadata",
            Self::ResolvingJava => "resolving_java",
            Self::DownloadingJava => "downloading_java",
            Self::DownloadingLibraries => "downloading_libraries",
            Self::DownloadingAssets => "downloading_assets",
            Self::DownloadingClient => "downloading_client",
            Self::DownloadingModLoader => "downloading_mod_loader",
            Self::InstallingModLoader => "installing_mod_loader",
            Self::DownloadingMods => "downloading_mods",
            Self::DownloadingResources => "downloading_resources",
            Self::ExtractingNatives => "extracting_natives",
            Self::ExtractingArchive => "extracting_archive",
            Self::VerifyingIntegrity => "verifying_integrity",
            Self::RegisteringRuntime => "registering_runtime",
            Self::Launching => "launching",
        }
    }

    /// Maps this fine-grained stage onto its coarse UI rendering [`TaskPhase`].
    pub const fn phase(self) -> TaskPhase {
        match self {
            Self::Queued => TaskPhase::Queued,
            Self::FetchingMetadata | Self::ResolvingJava => TaskPhase::Preparing,
            Self::DownloadingJava
            | Self::DownloadingLibraries
            | Self::DownloadingAssets
            | Self::DownloadingClient
            | Self::DownloadingModLoader
            | Self::DownloadingMods
            | Self::DownloadingResources => TaskPhase::Downloading,
            Self::VerifyingIntegrity => TaskPhase::Verifying,
            Self::ExtractingNatives | Self::ExtractingArchive => TaskPhase::Extracting,
            Self::InstallingModLoader | Self::RegisteringRuntime | Self::Launching => {
                TaskPhase::Installing
            }
        }
    }
}

/// Current execution status of a background task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "message", rename_all = "snake_case")]
pub enum TaskRunState {
    /// Task is queued and awaiting execution.
    Queued,
    /// Task is actively progressing.
    Running,
    /// Task is temporarily paused and can be resumed.
    Paused,
    /// Task finished successfully.
    Completed,
    /// Task was cancelled cleanly.
    Cancelled,
    /// Task terminated with a sanitized error description.
    Failed(String),
}

impl TaskRunState {
    /// Returns a compact lowercase status tag suitable for DTOs.
    pub const fn kind_str(&self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
            Self::Failed(_) => "failed",
        }
    }

    /// Returns the optional sanitized failure message if in [`TaskRunState::Failed`].
    pub fn error_message(&self) -> Option<&str> {
        match self {
            Self::Failed(msg) => Some(msg.as_str()),
            _ => None,
        }
    }

    /// Returns `true` when this task has reached a terminal state.
    pub const fn is_terminal(&self) -> bool {
        matches!(self, Self::Completed | Self::Cancelled | Self::Failed(_))
    }
}

/// Throttled snapshot pushed across the NSH bridge for progress bars and task drawers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskProgressSnapshot {
    /// Unique task identifier.
    pub task_id: Uuid,
    /// Associated instance, if applicable.
    pub instance_id: Option<Uuid>,
    /// Human-readable title for display (English fallback when `title_i18n` is set).
    pub title: String,
    /// Optional structured localization payload for [`Self::title`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_i18n: Option<LocalizedText>,
    /// High-level business category of this managed task.
    #[serde(default)]
    pub task_kind: TaskKind,
    /// Primary resource category served by this task.
    #[serde(default)]
    pub resource_kind: ResourceKind,
    /// Coarse lifecycle phase driving UI telemetry presentation.
    #[serde(default)]
    pub phase: TaskPhase,
    /// Current pipeline stage.
    pub stage: TaskStage,
    /// Zero-based index of the currently active step inside [`Self::steps`].
    #[serde(default)]
    pub current_step_index: u32,
    /// Ordered step pipeline snapshots (e.g., Resolve -> Download -> Verify & Extract -> Register).
    #[serde(default)]
    pub steps: Vec<TaskStepSnapshot>,
    /// Concise human-readable status detail for non-transfer phases or completion summaries.
    #[serde(default)]
    pub status_message: Option<String>,
    /// Optional structured localization payload for [`Self::status_message`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_i18n: Option<LocalizedText>,
    /// Completed discrete items (e.g., files or extracted archive entries).
    pub completed_items: u64,
    /// Total discrete items (`0` when indeterminate).
    pub total_items: u64,
    /// Failed discrete items (enables partial retry in UI).
    #[serde(default)]
    pub failed_items: u64,
    /// Downloaded bytes so far.
    pub downloaded_bytes: u64,
    /// Total expected bytes (`0` when indeterminate).
    pub total_bytes: u64,
    /// Smoothed transfer speed in bytes/second (only meaningful during [`TaskPhase::Downloading`]).
    pub speed_bytes_per_sec: u64,
    /// Estimated remaining seconds when total bytes and speed are known.
    #[serde(default)]
    pub eta_secs: Option<u64>,
    /// Label of the currently active file or artifact, if helpful for display.
    #[serde(default)]
    pub active_file: Option<String>,
    /// Whether the user can cancel this task safely.
    pub cancellable: bool,
    /// Current terminal or active run state.
    pub state: TaskRunState,
}
