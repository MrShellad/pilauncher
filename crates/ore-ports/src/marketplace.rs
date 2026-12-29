//! Hexagonal content marketplace provider port (**L1**).
//!
//! Decouples `ore-app-core` from concrete content platforms (Modrinth, CurseForge,
//! or custom self-hosted mirrors).

use std::collections::HashMap;

use async_trait::async_trait;
use ore_domain::{
    MarketCategory, MarketContentKind, MarketProjectDetail, MarketProjectSummary,
    MarketProjectVersion, MarketSearchQuery, MarketSearchResult, MarketVersionFile, OreResult,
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
