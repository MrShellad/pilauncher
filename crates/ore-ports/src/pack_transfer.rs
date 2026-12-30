//! Hexagonal ports for bidirectional modpack archive transfer, `.pipack` theme IO,
//! and read-only external launcher migration (**L1**).

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use ore_domain::{
    DetectedLauncherInstall, ExportPackFormat, ExternalCopyOptions, ExternalCopyPlan,
    ExternalInstanceSummary, ExternalLauncherKind, OreResult, PackExportSummary,
    PackExtractOutcome, PackExtractSpec, ParsedLocalPack, PortablePackSpec,
};
use tokio_util::sync::CancellationToken;

/// Progress callback invoked during blocking archive extraction or packing:
/// `(completed_units, total_units, active_label)`.
pub type TransferProgressCallback = Arc<dyn Fn(u64, u64, &str) + Send + Sync>;

/// Inspects and safely extracts local modpack archives (`.pipack`, `.mrpack`, CurseForge, MultiMC, MCBBS).
#[async_trait]
pub trait PackArchiveReader: Send + Sync {
    /// Detects the format and parses the archive manifest & optional `.pipack` theme preview.
    async fn inspect(&self, archive_path: &Path) -> OreResult<ParsedLocalPack>;

    /// Safely extracts overrides and optional `pipack/` theme assets into `instance_dir`.
    async fn extract_payload(
        &self,
        archive_path: &Path,
        spec: &PackExtractSpec,
        instance_dir: &Path,
        cancel: CancellationToken,
        on_progress: Option<TransferProgressCallback>,
    ) -> OreResult<PackExtractOutcome>;
}

/// Serializes a canonical [`PortablePackSpec`] into a target archive format with atomic `.part` writes.
#[async_trait]
pub trait PackArchiveWriter: Send + Sync {
    /// Writes `spec` into `dest_path` using `format`, honoring `cancel` and cleaning temporary files on error.
    async fn write_archive(
        &self,
        format: ExportPackFormat,
        spec: &PortablePackSpec,
        dest_path: &Path,
        cancel: CancellationToken,
        on_progress: Option<TransferProgressCallback>,
    ) -> OreResult<PackExportSummary>;
}

/// Read-only adapter for detecting, scanning, and planning safe migrations from a third-party launcher.
#[async_trait]
pub trait ExternalLauncherAdapter: Send + Sync {
    /// External launcher family implemented by this adapter.
    fn kind(&self) -> ExternalLauncherKind;

    /// Detects default installations on the host OS (including Steam Deck Flatpak paths on Linux).
    async fn detect_default_installs(&self) -> Vec<DetectedLauncherInstall>;

    /// Validates `root_dir` and lists all importable instances inside it.
    async fn scan_instances(&self, root_dir: &Path) -> OreResult<Vec<ExternalInstanceSummary>>;

    /// Plans whitelisted files to copy from `instance` while strictly filtering credentials and caches.
    async fn plan_copy(
        &self,
        instance: &ExternalInstanceSummary,
        options: &ExternalCopyOptions,
    ) -> OreResult<ExternalCopyPlan>;
}
