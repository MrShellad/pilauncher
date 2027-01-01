//! HTTP client implementing [`ore_ports::MarketplaceProvider`] against the public
//! Modrinth Labrinth v2 REST API (`https://api.modrinth.com/v2`), routed through
//! OreLauncher's universal [`Downloader`] for proxy, retry, and rate-limit compliance.
//!
//! Batch SHA-1 lookup (`POST /v2/version_files`) and batch update check
//! (`POST /v2/version_files/update`) patterns reference Modrinth App
//! (`packages/app-lib/src/state/cache.rs`, GNU GPL v3.0-only).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use async_trait::async_trait;
use ore_domain::{
    MarketCategory, MarketContentKind, MarketDependencyKind, MarketEnvironment, MarketGalleryImage,
    MarketProjectDetail, MarketProjectSummary, MarketProjectVersion, MarketSearchQuery,
    MarketSearchResult, MarketVersionDependency, MarketVersionFile, NetworkError, OreError,
    OreResult, ResourceKind, canonicalize_category_key, humanize_category_label,
};
use ore_ports::{Downloader, FetchRequest, MarketplaceProvider};
use serde::de::DeserializeOwned;
use tokio_util::sync::CancellationToken;
use tracing::{debug, warn};
use url::Url;

use crate::models::{
    ModrinthCategoryTag, ModrinthProjectResponse, ModrinthSearchHit, ModrinthSearchResponse,
    ModrinthTeamMember, ModrinthVersionResponse,
};
use crate::{build_search_url, split_loaders_and_categories};

/// Official public Modrinth Labrinth v2 API base URL.
pub const MODRINTH_API_V2_BASE: &str = "https://api.modrinth.com/v2";

const USER_AGENT: &str = concat!(
    "PiLauncher/",
    env!("CARGO_PKG_VERSION"),
    " (GPL-3.0-only; +https://github.com/MrShellad/pilauncher)"
);

/// Modrinth v2 implementation of [`MarketplaceProvider`].
pub struct ModrinthMarketClient {
    downloader: Arc<dyn Downloader>,
    base_url: String,
}

impl ModrinthMarketClient {
    /// Creates a new [`ModrinthMarketClient`] targeting the official public Modrinth v2 API.
    pub fn new(downloader: Arc<dyn Downloader>) -> Self {
        Self::with_base_url(downloader, MODRINTH_API_V2_BASE)
    }

    /// Creates a client targeting a custom base URL (useful for tests or mirrors).
    pub fn with_base_url(downloader: Arc<dyn Downloader>, base_url: impl Into<String>) -> Self {
        let base = base_url.into().trim_end_matches('/').to_owned();
        Self {
            downloader,
            base_url: base,
        }
    }

    async fn fetch_json<T: DeserializeOwned>(
        &self,
        url: &str,
        cancel: CancellationToken,
    ) -> OreResult<T> {
        let req = FetchRequest::get(url, ResourceKind::Metadata)
            .with_header("User-Agent", USER_AGENT)
            .with_header("Accept", "application/json");
        let resp = self.downloader.fetch_bytes(req, cancel).await?;
        if resp.status < 200 || resp.status >= 300 {
            return Err(OreError::Network(NetworkError::HttpStatus {
                url: resp.resolved_url,
                status: resp.status,
                message: String::from_utf8_lossy(&resp.body)
                    .chars()
                    .take(240)
                    .collect(),
            }));
        }
        serde_json::from_slice(&resp.body).map_err(|err| {
            OreError::Network(NetworkError::Transport {
                url: resp.resolved_url,
                attempts: 1,
                message: format!("failed to parse Modrinth API JSON: {err}"),
            })
        })
    }

    async fn post_json<T: DeserializeOwned>(
        &self,
        url: &str,
        payload: &serde_json::Value,
        cancel: CancellationToken,
    ) -> OreResult<T> {
        let body = serde_json::to_vec(payload).map_err(|err| {
            OreError::Validation(format!("failed to encode Modrinth API payload: {err}"))
        })?;
        let req = FetchRequest::post_json(url, ResourceKind::Metadata, body)
            .with_header("User-Agent", USER_AGENT)
            .with_header("Accept", "application/json");
        let resp = self.downloader.fetch_bytes(req, cancel).await?;
        if resp.status < 200 || resp.status >= 300 {
            return Err(OreError::Network(NetworkError::HttpStatus {
                url: resp.resolved_url,
                status: resp.status,
                message: String::from_utf8_lossy(&resp.body)
                    .chars()
                    .take(240)
                    .collect(),
            }));
        }
        serde_json::from_slice(&resp.body).map_err(|err| {
            OreError::Network(NetworkError::Transport {
                url: resp.resolved_url,
                attempts: 1,
                message: format!("failed to parse Modrinth API JSON: {err}"),
            })
        })
    }

    async fn fetch_primary_author(&self, id_or_slug: &str, cancel: CancellationToken) -> String {
        let encoded = encode_path_segment(id_or_slug);
        let url = format!("{}/project/{encoded}/members", self.base_url);
        match self
            .fetch_json::<Vec<ModrinthTeamMember>>(&url, cancel)
            .await
        {
            Ok(mut members) => {
                members.sort_by_key(|m| {
                    let owner_priority = if m.role.eq_ignore_ascii_case("owner") {
                        0
                    } else {
                        1
                    };
                    (owner_priority, m.ordering)
                });
                members
                    .into_iter()
                    .map(|m| m.user.username)
                    .find(|name| !name.trim().is_empty())
                    .unwrap_or_default()
            }
            Err(err) => {
                warn!(
                    project = %id_or_slug,
                    error = %err,
                    "Failed to fetch Modrinth project members; falling back to empty author"
                );
                String::new()
            }
        }
    }
}

#[async_trait]
impl MarketplaceProvider for ModrinthMarketClient {
    fn provider_id(&self) -> &'static str {
        "modrinth"
    }

    async fn list_categories(&self, cancel: CancellationToken) -> OreResult<Vec<MarketCategory>> {
        let url = format!("{}/tag/category", self.base_url);
        debug!(url = %url, "Fetching dynamic Modrinth v2 category taxonomy");
        let raw: Vec<ModrinthCategoryTag> = self.fetch_json(&url, cancel).await?;
        let mut out = Vec::new();
        for tag in raw {
            let Some(kind) = MarketContentKind::parse_str(&tag.project_type) else {
                continue;
            };
            let provider_id = tag.name.trim().to_owned();
            if provider_id.is_empty() {
                continue;
            }
            let canonical_key = canonicalize_category_key(&provider_id);
            let fallback_label = humanize_category_label(&provider_id);
            out.push(MarketCategory {
                provider_id,
                canonical_key,
                kind,
                group: tag.header.trim().to_ascii_lowercase(),
                fallback_label,
            });
        }
        Ok(out)
    }

    async fn search(
        &self,
        query: &MarketSearchQuery,
        cancel: CancellationToken,
    ) -> OreResult<MarketSearchResult> {
        let url = build_search_url(&self.base_url, query)?;
        debug!(url = %url, "Searching Modrinth v2 catalog");
        let raw: ModrinthSearchResponse = self.fetch_json(&url, cancel).await?;
        let hits = raw.hits.into_iter().map(map_search_hit).collect::<Vec<_>>();
        Ok(MarketSearchResult {
            hits,
            offset: raw.offset,
            limit: raw.limit,
            total_hits: raw.total_hits,
        })
    }

    async fn get_project(
        &self,
        id_or_slug: &str,
        cancel: CancellationToken,
    ) -> OreResult<MarketProjectDetail> {
        let cleaned = id_or_slug.trim();
        if cleaned.is_empty() {
            return Err(OreError::Validation(
                "Project ID cannot be empty.".to_owned(),
            ));
        }
        let encoded = encode_path_segment(cleaned);
        let project_url = format!("{}/project/{encoded}", self.base_url);
        let (project_res, author) = tokio::join!(
            self.fetch_json::<ModrinthProjectResponse>(&project_url, cancel.clone()),
            self.fetch_primary_author(cleaned, cancel),
        );
        let raw = project_res?;
        Ok(map_project_detail(raw, author))
    }

    async fn list_versions(
        &self,
        id_or_slug: &str,
        loaders: &[String],
        game_versions: &[String],
        cancel: CancellationToken,
    ) -> OreResult<Vec<MarketProjectVersion>> {
        let cleaned = id_or_slug.trim();
        if cleaned.is_empty() {
            return Err(OreError::Validation(
                "Project ID cannot be empty.".to_owned(),
            ));
        }
        let encoded = encode_path_segment(cleaned);
        let base = format!("{}/project/{encoded}/version", self.base_url);
        let mut url = Url::parse(&base)
            .map_err(|err| OreError::Validation(format!("invalid Modrinth versions URL: {err}")))?;
        {
            let mut pairs = url.query_pairs_mut();
            let clean_loaders: Vec<&str> = loaders
                .iter()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .collect();
            if !clean_loaders.is_empty()
                && let Ok(json) = serde_json::to_string(&clean_loaders)
            {
                pairs.append_pair("loaders", &json);
            }
            let clean_versions: Vec<&str> = game_versions
                .iter()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .collect();
            if !clean_versions.is_empty()
                && let Ok(json) = serde_json::to_string(&clean_versions)
            {
                pairs.append_pair("game_versions", &json);
            }
        }
        let raw: Vec<ModrinthVersionResponse> = self.fetch_json(url.as_str(), cancel).await?;
        Ok(raw.into_iter().map(map_version).collect())
    }

    async fn get_projects_batch(
        &self,
        ids: &[String],
        cancel: CancellationToken,
    ) -> OreResult<Vec<MarketProjectSummary>> {
        let unique: Vec<&str> = ids
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .take(50)
            .collect();
        if unique.is_empty() {
            return Ok(Vec::new());
        }
        let base = format!("{}/projects", self.base_url);
        let mut url = Url::parse(&base).map_err(|err| {
            OreError::Validation(format!("invalid Modrinth projects batch URL: {err}"))
        })?;
        let ids_json = serde_json::to_string(&unique)
            .map_err(|err| OreError::Validation(format!("failed to encode ids: {err}")))?;
        url.query_pairs_mut().append_pair("ids", &ids_json);

        let raw: Vec<ModrinthProjectResponse> = self.fetch_json(url.as_str(), cancel).await?;
        Ok(raw.into_iter().map(map_project_to_summary).collect())
    }

    async fn lookup_version_by_sha1(
        &self,
        sha1: &str,
        cancel: CancellationToken,
    ) -> OreResult<Option<MarketProjectVersion>> {
        let cleaned = sha1.trim().to_ascii_lowercase();
        if cleaned.len() != 40 || !cleaned.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Ok(None);
        }
        let url = format!("{}/version_file/{cleaned}?algorithm=sha1", self.base_url);
        let req = FetchRequest::get(&url, ResourceKind::Metadata)
            .with_header("User-Agent", USER_AGENT)
            .with_header("Accept", "application/json");
        let resp = self.downloader.fetch_bytes(req, cancel).await?;
        if resp.status == 404 {
            return Ok(None);
        }
        if resp.status < 200 || resp.status >= 300 {
            return Err(OreError::Network(NetworkError::HttpStatus {
                url: resp.resolved_url,
                status: resp.status,
                message: String::from_utf8_lossy(&resp.body)
                    .chars()
                    .take(240)
                    .collect(),
            }));
        }
        let raw: ModrinthVersionResponse = serde_json::from_slice(&resp.body).map_err(|err| {
            OreError::Network(NetworkError::Transport {
                url: resp.resolved_url,
                attempts: 1,
                message: format!("failed to parse Modrinth version_file JSON: {err}"),
            })
        })?;
        Ok(Some(map_version(raw)))
    }

    async fn lookup_versions_by_sha1_batch(
        &self,
        hashes: &[String],
        cancel: CancellationToken,
    ) -> OreResult<HashMap<String, MarketProjectVersion>> {
        let valid = dedup_valid_sha1s(hashes);
        if valid.is_empty() {
            return Ok(HashMap::new());
        }
        let url = format!("{}/version_files", self.base_url);
        let mut out = HashMap::with_capacity(valid.len());
        for chunk in valid.chunks(200) {
            let payload = serde_json::json!({
                "algorithm": "sha1",
                "hashes": chunk,
            });
            let batch: HashMap<String, ModrinthVersionResponse> =
                self.post_json(&url, &payload, cancel.clone()).await?;
            for (hash, ver) in batch {
                out.insert(hash.to_ascii_lowercase(), map_version(ver));
            }
        }
        Ok(out)
    }

    async fn check_updates_by_sha1_batch(
        &self,
        hashes: &[String],
        loaders: &[String],
        game_versions: &[String],
        cancel: CancellationToken,
    ) -> OreResult<HashMap<String, MarketProjectVersion>> {
        let valid = dedup_valid_sha1s(hashes);
        if valid.is_empty() {
            return Ok(HashMap::new());
        }
        let clean_loaders: Vec<String> = loaders
            .iter()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        let clean_versions: Vec<String> = game_versions
            .iter()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect();
        if clean_loaders.is_empty() || clean_versions.is_empty() {
            return Ok(HashMap::new());
        }

        let url = format!("{}/version_files/update", self.base_url);
        let mut out = HashMap::with_capacity(valid.len());
        for chunk in valid.chunks(200) {
            let payload = serde_json::json!({
                "algorithm": "sha1",
                "hashes": chunk,
                "loaders": clean_loaders,
                "game_versions": clean_versions,
            });
            let batch: HashMap<String, ModrinthVersionResponse> =
                self.post_json(&url, &payload, cancel.clone()).await?;
            for (hash, ver) in batch {
                out.insert(hash.to_ascii_lowercase(), map_version(ver));
            }
        }
        Ok(out)
    }
}

fn dedup_valid_sha1s(hashes: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in hashes {
        let lower = raw.trim().to_ascii_lowercase();
        if lower.len() == 40
            && lower.bytes().all(|b| b.is_ascii_hexdigit())
            && seen.insert(lower.clone())
        {
            out.push(lower);
        }
    }
    out
}

fn encode_path_segment(segment: &str) -> String {
    url::form_urlencoded::byte_serialize(segment.as_bytes()).collect()
}

fn clean_opt_url(url: Option<String>) -> Option<String> {
    url.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

fn map_search_hit(hit: ModrinthSearchHit) -> MarketProjectSummary {
    let kind = MarketContentKind::parse_str(&hit.project_type).unwrap_or(MarketContentKind::Mod);
    let (loaders, categories) =
        split_loaders_and_categories(&hit.categories, &hit.display_categories);
    let mut game_versions = hit.versions;
    game_versions.reverse();
    MarketProjectSummary {
        id: hit.project_id,
        slug: hit.slug,
        title: hit.title,
        description: hit.description,
        author: hit.author,
        icon_url: clean_opt_url(hit.icon_url),
        kind,
        categories,
        loaders,
        game_versions,
        environment: MarketEnvironment::from_sides(&hit.client_side, &hit.server_side),
        downloads: hit.downloads,
        follows: hit.follows,
        date_modified: hit.date_modified,
    }
}

fn map_project_detail(raw: ModrinthProjectResponse, author: String) -> MarketProjectDetail {
    let kind = MarketContentKind::parse_str(&raw.project_type).unwrap_or(MarketContentKind::Mod);
    let mut all_cats = raw.categories;
    all_cats.extend(raw.additional_categories);
    let (inferred_loaders, categories) = split_loaders_and_categories(&all_cats, &[]);
    let loaders = if raw.loaders.is_empty() {
        inferred_loaders
    } else {
        raw.loaders
            .into_iter()
            .map(|l| l.trim().to_ascii_lowercase())
            .filter(|l| !l.is_empty())
            .collect()
    };
    let mut game_versions = raw.game_versions;
    game_versions.reverse();

    MarketProjectDetail {
        id: raw.id,
        slug: raw.slug,
        title: raw.title,
        description: raw.description,
        body: raw.body,
        author,
        icon_url: clean_opt_url(raw.icon_url),
        kind,
        categories,
        loaders,
        game_versions,
        environment: MarketEnvironment::from_sides(&raw.client_side, &raw.server_side),
        downloads: raw.downloads,
        follows: raw.followers,
        updated_at: raw.updated,
        published_at: raw.published,
        license_id: raw.license.map(|l| l.id).filter(|id| !id.trim().is_empty()),
        source_url: clean_opt_url(raw.source_url),
        issues_url: clean_opt_url(raw.issues_url),
        wiki_url: clean_opt_url(raw.wiki_url),
        gallery: raw
            .gallery
            .into_iter()
            .filter(|g| !g.url.trim().is_empty())
            .map(|g| MarketGalleryImage {
                url: g.url,
                title: g.title,
                description: g.description,
                featured: g.featured,
            })
            .collect(),
    }
}

fn map_project_to_summary(raw: ModrinthProjectResponse) -> MarketProjectSummary {
    let detail = map_project_detail(raw, String::new());
    MarketProjectSummary {
        id: detail.id,
        slug: detail.slug,
        title: detail.title,
        description: detail.description,
        author: detail.author,
        icon_url: detail.icon_url,
        kind: detail.kind,
        categories: detail.categories,
        loaders: detail.loaders,
        game_versions: detail.game_versions,
        environment: detail.environment,
        downloads: detail.downloads,
        follows: detail.follows,
        date_modified: detail.updated_at,
    }
}

fn map_version(raw: ModrinthVersionResponse) -> MarketProjectVersion {
    MarketProjectVersion {
        id: raw.id,
        project_id: raw.project_id,
        name: raw.name,
        version_number: raw.version_number,
        version_type: raw.version_type,
        date_published: raw.date_published,
        downloads: raw.downloads,
        loaders: raw
            .loaders
            .into_iter()
            .map(|l| l.trim().to_ascii_lowercase())
            .filter(|l| !l.is_empty())
            .collect(),
        game_versions: raw.game_versions,
        files: raw
            .files
            .into_iter()
            .map(|f| MarketVersionFile {
                url: f.url,
                filename: f.filename,
                primary: f.primary,
                size: f.size,
                sha1: f.hashes.as_ref().and_then(|h| h.sha1.clone()),
                sha512: f.hashes.and_then(|h| h.sha512),
                fallback_webpage_url: None,
            })
            .collect(),
        dependencies: raw
            .dependencies
            .into_iter()
            .map(|d| MarketVersionDependency {
                project_id: d.project_id,
                version_id: d.version_id,
                dependency_type: MarketDependencyKind::parse_str(&d.dependency_type),
                file_name: d.file_name,
                project_title: None,
            })
            .collect(),
    }
}
