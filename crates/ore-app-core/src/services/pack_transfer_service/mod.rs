//! Unified local modpack import, third-party launcher migration, and `.pipack` / multi-format
//! export orchestration service (**L3**).

mod export;
mod import;

use std::path::PathBuf;
use std::sync::Arc;

use ore_domain::{
    ExportPackFormat, ExternalCopyOptions, ExternalLauncherKind, PipackThemeManifest,
};
use ore_event::EventBus;
use ore_ports::{
    ExternalLauncherAdapter, InstanceRepository, MarketplaceProvider, ModDependencyRepository,
    PackArchiveReader, PackArchiveWriter,
};
use uuid::Uuid;

use crate::paths::AppPaths;
use crate::services::{DownloadService, InstanceService, ModService, TaskService};

/// User request for importing a local modpack archive (`.pipack`, `.mrpack`, CurseForge, MultiMC, MCBBS).
#[derive(Debug, Clone)]
pub struct LocalPackImportRequest {
    /// Local path to the modpack archive.
    pub archive_path: PathBuf,
    /// Optional custom instance name (falls back to manifest name).
    pub instance_name: Option<String>,
    /// Optional custom folder slug under `instances/`.
    pub folder_name: Option<String>,
    /// Whether to extract and activate `.pipack` theme assets when present (default `true`).
    pub include_pipack_theme: bool,
}

/// User request for migrating a single instance from an external desktop launcher.
#[derive(Debug, Clone)]
pub struct ExternalInstanceImportRequest {
    /// Source external launcher family.
    pub launcher_kind: ExternalLauncherKind,
    /// Root launcher directory that was scanned.
    pub root_path: PathBuf,
    /// `source_id` returned by `scan_external_launcher`.
    pub source_id: String,
    /// Optional custom instance display name override.
    pub instance_name: Option<String>,
    /// Copy inclusion options (shared mods/saves for non-isolated `.minecraft`, saves, screenshots).
    pub copy_options: ExternalCopyOptions,
}

/// Local asset mapping provided by the `.pipack` visual theme editor during export.
#[derive(Debug, Clone)]
pub struct PipackAuthoringAssetInput {
    /// Destination path relative to `pipack/` (e.g. `"hero/logo.png"`, `"backdrop/layers/1.webp"`).
    pub relative_path: String,
    /// Local source file path on disk chosen by the author (never a Mojang JAR/asset pool path).
    pub source_path: PathBuf,
}

/// Extra user-selected directory to bundle into `overrides/<target_relative_dir>/` during export.
#[derive(Debug, Clone)]
pub struct ExportExtraDirInput {
    /// Absolute local folder path chosen by the user.
    pub source_dir: PathBuf,
    /// Relative destination folder name inside `overrides/` (e.g. `"custom_assets"`).
    pub target_relative_dir: String,
}

/// User request for exporting an existing instance into `.pipack` or a cross-launcher archive.
#[derive(Debug, Clone)]
pub struct ExportInstanceRequest {
    /// Source instance ID.
    pub instance_id: Uuid,
    /// Target export format (`.pipack`, `.mrpack`, CurseForge `.zip`, MultiMC `.zip`, MCBBS `.zip`).
    pub format: ExportPackFormat,
    /// Destination file path on disk.
    pub dest_path: PathBuf,
    /// Pack display name.
    pub pack_name: String,
    /// Pack version string (e.g. `"1.0.0"`).
    pub pack_version: String,
    /// Optional pack summary.
    pub summary: Option<String>,
    /// Optional author name.
    pub author: Option<String>,
    /// Selected top-level relative paths under `instances/<slug>/` to include.
    pub selected_paths: Vec<String>,
    /// Optional extra user-chosen directories bundled into `overrides/<target_relative_dir>/`.
    pub extra_dirs: Vec<ExportExtraDirInput>,
    /// Whether to resolve `mods/`/`resourcepacks/`/`shaderpacks/` against online platforms for lightweight manifests.
    pub resolve_remote_links: bool,
    /// Optional `.pipack` theme manifest to write into `pipack/theme.json` (only used for `ExportPackFormat::Pipack`).
    pub pipack_theme: Option<PipackThemeManifest>,
    /// Additional external theme assets chosen in the `.pipack` visual editor.
    pub pipack_assets: Vec<PipackAuthoringAssetInput>,
    /// Whether to carry forward existing `instances/<slug>/pipack/` files when exporting `.pipack`.
    pub include_existing_pipack_dir: bool,
}

/// Orchestrates bidirectional modpack import/export and read-only third-party launcher migration.
pub struct PackTransferService {
    reader: Arc<dyn PackArchiveReader>,
    writer: Arc<dyn PackArchiveWriter>,
    external_adapters: Vec<Arc<dyn ExternalLauncherAdapter>>,
    markets: Vec<Arc<dyn MarketplaceProvider>>,
    instance_repo: Arc<dyn InstanceRepository>,
    mod_deps: Arc<dyn ModDependencyRepository>,
    instance_service: Arc<InstanceService>,
    mod_service: Arc<ModService>,
    downloads: Arc<DownloadService>,
    tasks: Arc<TaskService>,
    events: EventBus,
    paths: AppPaths,
}

impl PackTransferService {
    /// Constructs a new [`PackTransferService`] from trait ports and core services.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        reader: Arc<dyn PackArchiveReader>,
        writer: Arc<dyn PackArchiveWriter>,
        external_adapters: Vec<Arc<dyn ExternalLauncherAdapter>>,
        markets: Vec<Arc<dyn MarketplaceProvider>>,
        instance_repo: Arc<dyn InstanceRepository>,
        mod_deps: Arc<dyn ModDependencyRepository>,
        instance_service: Arc<InstanceService>,
        mod_service: Arc<ModService>,
        downloads: Arc<DownloadService>,
        tasks: Arc<TaskService>,
        events: EventBus,
        paths: AppPaths,
    ) -> Self {
        Self {
            reader,
            writer,
            external_adapters,
            markets,
            instance_repo,
            mod_deps,
            instance_service,
            mod_service,
            downloads,
            tasks,
            events,
            paths,
        }
    }

    pub(crate) fn find_market(&self, provider_id: &str) -> Option<Arc<dyn MarketplaceProvider>> {
        self.markets
            .iter()
            .find(|m| m.provider_id().eq_ignore_ascii_case(provider_id))
            .cloned()
    }

    pub(crate) fn find_external_adapter(
        &self,
        kind: ExternalLauncherKind,
    ) -> Option<Arc<dyn ExternalLauncherAdapter>> {
        self.external_adapters
            .iter()
            .find(|a| a.kind() == kind)
            .cloned()
    }
}
