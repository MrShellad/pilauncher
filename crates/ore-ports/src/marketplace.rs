//! Hexagonal content marketplace provider port (**L1**).
//!
//! Decouples `ore-app-core` from concrete content platforms (Modrinth, CurseForge,
//! or custom self-hosted mirrors).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use ore_domain::{
    MarketCategory, MarketContentKind, MarketProjectDetail, MarketProjectSummary,
    MarketProjectVersion, MarketSearchQuery, MarketSearchResult, MarketVersionFile, ModLoaderKind,
    OreResult,
};
use tokio_util::sync::CancellationToken;

/// Resolved file artifact returned by batch file ID lookups (used for CurseForge modpack manifests).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketBatchFileInfo {
    /// Upstream numeric file ID.
    pub file_id: u64,
    /// Parent upstream project ID string.
    pub project_id: String,
    /// Inferred content kind (`Mod`, `ResourcePack`, `Shader`, etc.) when available.
    pub content_kind: MarketContentKind,
    /// Downloadable file metadata (or restricted file with `fallback_webpage_url`).
    pub file: MarketVersionFile,
}

/// Remote content marketplace discovery & version resolution adapter.
#[async_trait]
pub trait MarketplaceProvider: Send + Sync {
    /// Stable lowercase provider identifier (e.g. `"modrinth"`, `"curseforge"`).
    fn provider_id(&self) -> &'static str;

    /// Fetches the dynamic category taxonomy exposed by this content platform.
    async fn list_categories(&self, cancel: CancellationToken) -> OreResult<Vec<MarketCategory>>;

    /// Searches projects matching filters, free-text query, sort order, and pagination.
    async fn search(
        &self,
        query: &MarketSearchQuery,
        cancel: CancellationToken,
    ) -> OreResult<MarketSearchResult>;

    /// Fetches full details (description, Markdown body, gallery, author) for a project ID or slug.
    async fn get_project(
        &self,
        id_or_slug: &str,
        cancel: CancellationToken,
    ) -> OreResult<MarketProjectDetail>;

    /// Lists published versions of a project, optionally narrowed by loader slugs and Minecraft versions.
    async fn list_versions(
        &self,
        id_or_slug: &str,
        loaders: &[String],
        game_versions: &[String],
        cancel: CancellationToken,
    ) -> OreResult<Vec<MarketProjectVersion>>;

    /// Fetches compact project summaries for a batch of project IDs (e.g., to hydrate dependency names).
    async fn get_projects_batch(
        &self,
        ids: &[String],
        cancel: CancellationToken,
    ) -> OreResult<Vec<MarketProjectSummary>>;

    /// Resolves a local archive's SHA-1 digest to its upstream project version metadata.
    ///
    /// Returns `Ok(None)` when the hash is not registered on the marketplace (HTTP 404).
    async fn lookup_version_by_sha1(
        &self,
        sha1: &str,
        cancel: CancellationToken,
    ) -> OreResult<Option<MarketProjectVersion>>;

    /// Batch-resolves multiple local archive SHA-1 digests to their upstream version metadata
    /// in a single API round-trip (Modrinth `POST /v2/version_files`).
    ///
    /// Map keys are normalized lowercase SHA-1 hex strings.
    async fn lookup_versions_by_sha1_batch(
        &self,
        hashes: &[String],
        cancel: CancellationToken,
    ) -> OreResult<HashMap<String, MarketProjectVersion>> {
        let mut out = HashMap::new();
        for hash in hashes {
            let lower = hash.trim().to_ascii_lowercase();
            if lower.len() != 40 || out.contains_key(&lower) {
                continue;
            }
            if let Ok(Some(ver)) = self.lookup_version_by_sha1(&lower, cancel.clone()).await {
                out.insert(lower, ver);
            }
        }
        Ok(out)
    }

    /// Batch-checks latest compatible versions for multiple installed archive SHA-1 digests
    /// given the target `loaders` and `game_versions` (Modrinth `POST /v2/version_files/update`).
    ///
    /// Map keys are normalized lowercase SHA-1 hex strings of the installed files.
    async fn check_updates_by_sha1_batch(
        &self,
        _hashes: &[String],
        _loaders: &[String],
        _game_versions: &[String],
        _cancel: CancellationToken,
    ) -> OreResult<HashMap<String, MarketProjectVersion>> {
        Ok(HashMap::new())
    }

    /// Batch-resolves local archive CurseForge Murmur2 32-bit fingerprints to their upstream
    /// version metadata (CurseForge `POST /v1/fingerprints/432`).
    async fn lookup_versions_by_fingerprints_batch(
        &self,
        _fingerprints: &[u32],
        _cancel: CancellationToken,
    ) -> OreResult<HashMap<u32, MarketProjectVersion>> {
        Ok(HashMap::new())
    }

    /// Batch-checks latest compatible versions for multiple installed archive Murmur2 fingerprints
    /// given the target `loaders` and `game_versions`.
    async fn check_updates_by_fingerprints_batch(
        &self,
        _fingerprints: &[u32],
        _loaders: &[String],
        _game_versions: &[String],
        _cancel: CancellationToken,
    ) -> OreResult<HashMap<u32, MarketProjectVersion>> {
        Ok(HashMap::new())
    }

    /// Batch-resolves numeric file IDs to downloadable file metadata (CurseForge `POST /v1/mods/files`),
    /// primarily used when hydrating CurseForge modpack `manifest.json` file references.
    async fn get_files_batch(
        &self,
        _file_ids: &[u64],
        _cancel: CancellationToken,
    ) -> OreResult<HashMap<u64, MarketBatchFileInfo>> {
        Ok(HashMap::new())
    }
}

/// Direct downloadable client file parsed from a modpack manifest (e.g. Modrinth `.mrpack`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModpackFileSpec {
    /// Sanitized instance-relative destination path (e.g. `mods/sodium.jar`).
    pub relative_path: PathBuf,
    /// Candidate download URLs (first is primary, remainder are fallbacks).
    pub downloads: Vec<String>,
    /// Expected file size in bytes (`0` when unspecified).
    pub file_size: u64,
    /// Optional SHA-1 hex digest.
    pub sha1: Option<String>,
    /// Optional SHA-512 hex digest.
    pub sha512: Option<String>,
}

/// Deferred numeric file reference requiring upstream hydration via
/// [`MarketplaceProvider::get_files_batch`] (e.g. CurseForge `manifest.json`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModpackDeferredFileRef {
    /// Upstream project ID.
    pub project_id: u64,
    /// Upstream file ID.
    pub file_id: u64,
    /// Whether this entry is required for installation.
    pub required: bool,
}

/// Normalized modpack archive descriptor produced by a [`ModpackFormatAdapter`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedModpackArchive {
    /// Stable format identifier matching [`ModpackFormatAdapter::format_id`].
    pub format_id: &'static str,
    /// Display name declared inside the modpack manifest.
    pub name: String,
    /// Required Minecraft version ID (e.g. `"1.21.4"`).
    pub game_version: String,
    /// Required mod loader family.
    pub loader_kind: ModLoaderKind,
    /// Optional exact mod loader version string.
    pub loader_version: Option<String>,
    /// Optional overrides subdirectory name inside the archive (e.g. `"overrides"`).
    pub overrides_dir: Option<String>,
    /// Direct downloadable client files (already carrying URLs and hashes).
    pub direct_files: Vec<ModpackFileSpec>,
    /// Deferred file IDs needing batch resolution through the active [`MarketplaceProvider`].
    pub deferred_files: Vec<ModpackDeferredFileRef>,
}

/// Pluggable modpack archive format handler (**L1**), implemented independently by
/// `ore-market-modrinth` (`.mrpack`) and `ore-market-curseforge` (`.zip`) and injected
/// as a registry list into `ore-app-core` at bootstrap.
pub trait ModpackFormatAdapter: Send + Sync {
    /// Stable lowercase format identifier (e.g. `"mrpack"`, `"curseforge_zip"`).
    fn format_id(&self) -> &'static str;

    /// Returns `true` when `archive_path` contains this format's manifest (blocking IO).
    fn matches_archive(&self, archive_path: &Path) -> bool;

    /// Parses the archive's manifest into a normalized [`ParsedModpackArchive`] (blocking IO).
    fn parse_archive(&self, archive_path: &Path) -> OreResult<ParsedModpackArchive>;

    /// Safely extracts override files into `dest_dir`, checking `cancel` per entry (blocking IO).
    fn extract_overrides(
        &self,
        archive_path: &Path,
        overrides_dir: Option<&str>,
        dest_dir: &Path,
        cancel: &CancellationToken,
    ) -> OreResult<u64>;
}
