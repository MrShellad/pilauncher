//! HTTP client implementing [`ore_ports::MarketplaceProvider`] against the official
//! CurseForge Core API v1 (`https://api.curseforge.com/v1`), routed through OreLauncher's
//! universal [`Downloader`] for proxy, retry, and rate-limit compliance.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use async_trait::async_trait;
use ore_domain::{
    MarketCategory, MarketContentKind, MarketDependencyKind, MarketEnvironment, MarketGalleryImage,
    MarketProjectDetail, MarketProjectSummary, MarketProjectVersion, MarketSearchQuery,
    MarketSearchResult, MarketVersionDependency, MarketVersionFile, NetworkError, OreError,
    OreResult, Redacted, ResourceKind, canonicalize_category_key, humanize_category_label,
    select_best_version,
};
use ore_ports::{Downloader, FetchRequest, MarketBatchFileInfo, MarketplaceProvider};
use serde::de::DeserializeOwned;
use tokio_util::sync::CancellationToken;
use tracing::{debug, warn};
use url::Url;

use crate::models::{
    CfCategory, CfDataResponse, CfFile, CfFingerprintMatchesResult, CfMod, CfSearchResponse,
};
use crate::{
    CURSEFORGE_CLASS_MODPACKS, CURSEFORGE_CLASS_MODS, CURSEFORGE_CLASS_RESOURCE_PACKS,
    CURSEFORGE_CLASS_SHADERS, CURSEFORGE_MINECRAFT_GAME_ID, build_search_url, cf_loader_id_to_slug,
    class_id_to_content_kind, loader_slug_to_cf_id,
};

/// Official CurseForge Core API v1 base URL.
pub const CURSEFORGE_API_V1_BASE: &str = "https://api.curseforge.com/v1";

const USER_AGENT: &str = concat!(
    "PiLauncher/",
    env!("CARGO_PKG_VERSION"),
    " (GPL-3.0-only; +https://github.com/MrShellad/pilauncher)"
);

/// CurseForge Core API v1 implementation of [`MarketplaceProvider`].
pub struct CurseForgeMarketClient {
    downloader: Arc<dyn Downloader>,
    base_url: String,
    api_key: Redacted<String>,
}

impl CurseForgeMarketClient {
    /// Creates a new [`CurseForgeMarketClient`] targeting the official CurseForge Core API v1.
    pub fn new(downloader: Arc<dyn Downloader>, api_key: Redacted<String>) -> Self {
        Self::with_base_url(downloader, CURSEFORGE_API_V1_BASE, api_key)
    }

    /// Creates a client targeting a custom base URL (useful for tests or approved proxies).
    pub fn with_base_url(
        downloader: Arc<dyn Downloader>,
        base_url: impl Into<String>,
        api_key: Redacted<String>,
    ) -> Self {
        Self {
            downloader,
            base_url: base_url.into().trim_end_matches('/').to_owned(),
            api_key,
        }
    }

    async fn fetch_json<T: DeserializeOwned>(
        &self,
        url: &str,
        cancel: CancellationToken,
    ) -> OreResult<T> {
        let req = FetchRequest::get(url, ResourceKind::Metadata)
            .with_header("User-Agent", USER_AGENT)
            .with_header("Accept", "application/json")
            .with_header("x-api-key", self.api_key.expose().clone());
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
                message: format!("failed to parse CurseForge API JSON: {err}"),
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
            OreError::Validation(format!("failed to encode CurseForge API payload: {err}"))
        })?;
        let req = FetchRequest::post_json(url, ResourceKind::Metadata, body)
            .with_header("User-Agent", USER_AGENT)
            .with_header("Accept", "application/json")
            .with_header("x-api-key", self.api_key.expose().clone());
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
                message: format!("failed to parse CurseForge API JSON: {err}"),
            })
        })
    }

    async fn resolve_mod_id(&self, id_or_slug: &str, cancel: CancellationToken) -> OreResult<u64> {
        let cleaned = id_or_slug.trim();
        if cleaned.is_empty() {
            return Err(OreError::Validation(
                "CurseForge project ID cannot be empty.".to_owned(),
            ));
        }
        if let Ok(id) = cleaned.parse::<u64>() {
            return Ok(id);
        }

        // Resolve slug via `/mods/search?gameId=432&slug=<slug>`.
        let base = format!("{}/mods/search", self.base_url);
        let mut url = Url::parse(&base)
            .map_err(|err| OreError::Validation(format!("invalid CurseForge search URL: {err}")))?;
        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair("gameId", &CURSEFORGE_MINECRAFT_GAME_ID.to_string());
            pairs.append_pair("slug", cleaned);
            pairs.append_pair("pageSize", "1");
        }
        let resp: CfSearchResponse = self.fetch_json(url.as_str(), cancel).await?;
        resp.data
            .into_iter()
            .next()
            .map(|m| m.id)
            .ok_or_else(|| OreError::NotFound {
                entity: "curseforge_project",
                id: cleaned.to_owned(),
            })
    }

    async fn fetch_categories_for_class(
        &self,
        class_id: u32,
        kind: MarketContentKind,
        cancel: CancellationToken,
    ) -> OreResult<Vec<MarketCategory>> {
        let url = format!(
            "{}/categories?gameId={CURSEFORGE_MINECRAFT_GAME_ID}&classId={class_id}",
            self.base_url
        );
        let resp: CfDataResponse<Vec<CfCategory>> = self.fetch_json(&url, cancel).await?;
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for cat in resp.data {
            if cat.is_class == Some(true) || !seen.insert(cat.id) {
                continue;
            }
            let slug_source = if !cat.slug.trim().is_empty() {
                cat.slug.as_str()
            } else {
                cat.name.as_str()
            };
            let canonical_key = canonicalize_category_key(slug_source);
            if canonical_key.is_empty() {
                continue;
            }
            let fallback_label = if !cat.name.trim().is_empty() {
                cat.name.trim().to_owned()
            } else {
                humanize_category_label(slug_source)
            };
            out.push(MarketCategory {
                provider_id: cat.id.to_string(),
                canonical_key,
                kind,
                group: "categories".to_owned(),
                fallback_label,
            });
        }
        Ok(out)
    }

    async fn fetch_description(&self, mod_id: u64, cancel: CancellationToken) -> String {
        let url = format!("{}/mods/{mod_id}/description", self.base_url);
        match self
            .fetch_json::<CfDataResponse<String>>(&url, cancel)
            .await
        {
            Ok(resp) => resp.data,
            Err(err) => {
                warn!(
                    mod_id,
                    error = %err,
                    "Failed to fetch CurseForge HTML description; falling back to empty body"
                );
                String::new()
            }
        }
    }

    async fn fetch_mods_by_ids(
        &self,
        mod_ids: &[u64],
        cancel: CancellationToken,
    ) -> OreResult<Vec<CfMod>> {
        let mut unique: Vec<u64> = Vec::new();
        let mut seen = HashSet::new();
        for &id in mod_ids {
            if id > 0 && seen.insert(id) {
                unique.push(id);
            }
        }
        if unique.is_empty() {
            return Ok(Vec::new());
        }

        let mut all = Vec::with_capacity(unique.len());
        let url = format!("{}/mods", self.base_url);
        for chunk in unique.chunks(50) {
            let payload = serde_json::json!({
                "modIds": chunk,
                "filterPcOnly": true,
            });
            let resp: CfDataResponse<Vec<CfMod>> =
                self.post_json(&url, &payload, cancel.clone()).await?;
            all.extend(resp.data);
        }
        Ok(all)
    }
}

#[async_trait]
impl MarketplaceProvider for CurseForgeMarketClient {
    fn provider_id(&self) -> &'static str {
        "curseforge"
    }

    async fn list_categories(&self, cancel: CancellationToken) -> OreResult<Vec<MarketCategory>> {
        debug!("Fetching dynamic CurseForge v1 category taxonomy across content classes");
        let (mods, shaders, rps, modpacks) = tokio::join!(
            self.fetch_categories_for_class(
                CURSEFORGE_CLASS_MODS,
                MarketContentKind::Mod,
                cancel.clone()
            ),
            self.fetch_categories_for_class(
                CURSEFORGE_CLASS_SHADERS,
                MarketContentKind::Shader,
                cancel.clone()
            ),
            self.fetch_categories_for_class(
                CURSEFORGE_CLASS_RESOURCE_PACKS,
                MarketContentKind::ResourcePack,
                cancel.clone()
            ),
            self.fetch_categories_for_class(
                CURSEFORGE_CLASS_MODPACKS,
                MarketContentKind::Modpack,
                cancel
            ),
        );

        let mut combined = Vec::new();
        let mut first_err: Option<OreError> = None;
        for res in [mods, shaders, rps, modpacks] {
            match res {
                Ok(list) => combined.extend(list),
                Err(err) => {
                    if first_err.is_none() {
                        first_err = Some(err);
                    }
                }
            }
        }
        if combined.is_empty()
            && let Some(err) = first_err
        {
            return Err(err);
        }
        Ok(combined)
    }

    async fn search(
        &self,
        query: &MarketSearchQuery,
        cancel: CancellationToken,
    ) -> OreResult<MarketSearchResult> {
        let url = build_search_url(&self.base_url, query)?;
        debug!(url = %url, "Searching CurseForge v1 catalog");
        let raw: CfSearchResponse = self.fetch_json(&url, cancel).await?;
        let hits = raw
            .data
            .into_iter()
            .map(map_mod_to_summary)
            .collect::<Vec<_>>();
        Ok(MarketSearchResult {
            hits,
            offset: raw.pagination.index,
            limit: raw.pagination.page_size,
            total_hits: raw.pagination.total_count,
        })
    }

    async fn get_project(
        &self,
        id_or_slug: &str,
        cancel: CancellationToken,
    ) -> OreResult<MarketProjectDetail> {
        let mod_id = self.resolve_mod_id(id_or_slug, cancel.clone()).await?;
        let mod_url = format!("{}/mods/{mod_id}", self.base_url);
        let (mod_res, body) = tokio::join!(
            self.fetch_json::<CfDataResponse<CfMod>>(&mod_url, cancel.clone()),
            self.fetch_description(mod_id, cancel),
        );
        let raw = mod_res?.data;
        Ok(map_mod_to_detail(raw, body))
    }

    async fn list_versions(
        &self,
        id_or_slug: &str,
        loaders: &[String],
        game_versions: &[String],
        cancel: CancellationToken,
    ) -> OreResult<Vec<MarketProjectVersion>> {
        let mod_id = self.resolve_mod_id(id_or_slug, cancel.clone()).await?;
        let base = format!("{}/mods/{mod_id}/files", self.base_url);
        let mut url = Url::parse(&base)
            .map_err(|err| OreError::Validation(format!("invalid CurseForge files URL: {err}")))?;
        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair("pageSize", "50");
            if game_versions.len() == 1
                && let Some(gv) = game_versions
                    .first()
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
            {
                pairs.append_pair("gameVersion", gv);
            }
            if loaders.len() == 1
                && let Some(loader_id) = loaders.first().and_then(|s| loader_slug_to_cf_id(s))
            {
                pairs.append_pair("modLoaderType", &loader_id.to_string());
            }
        }
        let resp: CfDataResponse<Vec<CfFile>> = self.fetch_json(url.as_str(), cancel).await?;
        Ok(resp
            .data
            .into_iter()
            .map(|file| map_cf_file_to_version(file, None))
            .collect())
    }

    async fn get_projects_batch(
        &self,
        ids: &[String],
        cancel: CancellationToken,
    ) -> OreResult<Vec<MarketProjectSummary>> {
        let parsed_ids: Vec<u64> = ids
            .iter()
            .filter_map(|raw| raw.trim().parse::<u64>().ok())
            .collect();
        let mods = self.fetch_mods_by_ids(&parsed_ids, cancel).await?;
        Ok(mods.into_iter().map(map_mod_to_summary).collect())
    }

    async fn lookup_version_by_sha1(
        &self,
        _sha1: &str,
        _cancel: CancellationToken,
    ) -> OreResult<Option<MarketProjectVersion>> {
        // CurseForge identifies files via Murmur2 32-bit fingerprints, not SHA-1.
        Ok(None)
    }

    async fn lookup_versions_by_fingerprints_batch(
        &self,
        fingerprints: &[u32],
        cancel: CancellationToken,
    ) -> OreResult<HashMap<u32, MarketProjectVersion>> {
        let unique: Vec<u32> = fingerprints
            .iter()
            .copied()
            .filter(|&fp| fp != 0)
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        if unique.is_empty() {
            return Ok(HashMap::new());
        }

        let url = format!(
            "{}/fingerprints/{CURSEFORGE_MINECRAFT_GAME_ID}",
            self.base_url
        );
        let mut out = HashMap::new();
        for chunk in unique.chunks(100) {
            let payload = serde_json::json!({ "fingerprints": chunk });
            let resp: CfDataResponse<CfFingerprintMatchesResult> =
                self.post_json(&url, &payload, cancel.clone()).await?;
            for m in resp.data.exact_matches {
                let fp = m.file.file_fingerprint;
                out.insert(fp, map_cf_file_to_version(m.file, None));
            }
        }
        Ok(out)
    }

    async fn check_updates_by_fingerprints_batch(
        &self,
        fingerprints: &[u32],
        loaders: &[String],
        game_versions: &[String],
        cancel: CancellationToken,
    ) -> OreResult<HashMap<u32, MarketProjectVersion>> {
        let unique: Vec<u32> = fingerprints
            .iter()
            .copied()
            .filter(|&fp| fp != 0)
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        if unique.is_empty() {
            return Ok(HashMap::new());
        }

        let want_loader = loaders.first().map(|s| s.trim()).filter(|s| !s.is_empty());
        let want_mc = game_versions
            .first()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty());

        let url = format!(
            "{}/fingerprints/{CURSEFORGE_MINECRAFT_GAME_ID}",
            self.base_url
        );
        let mut out = HashMap::new();

        for chunk in unique.chunks(100) {
            let payload = serde_json::json!({ "fingerprints": chunk });
            let resp: CfDataResponse<CfFingerprintMatchesResult> =
                self.post_json(&url, &payload, cancel.clone()).await?;

            for m in resp.data.exact_matches {
                let fp = m.file.file_fingerprint;
                let latest_mapped: Vec<MarketProjectVersion> = m
                    .latest_files
                    .into_iter()
                    .map(|f| map_cf_file_to_version(f, None))
                    .collect();

                // Fast path: check `latestFiles` bundled inside the fingerprint response.
                let exact_in_latest = latest_mapped.iter().any(|v| {
                    let mc_ok = want_mc
                        .map(|mc| v.game_versions.iter().any(|gv| gv == mc))
                        .unwrap_or(true);
                    let loader_ok = want_loader
                        .map(|wl| v.loaders.iter().any(|l| l.eq_ignore_ascii_case(wl)))
                        .unwrap_or(true);
                    mc_ok && loader_ok
                });

                let chosen = if exact_in_latest {
                    select_best_version(&latest_mapped, want_loader, want_mc, want_loader.is_some())
                        .cloned()
                } else {
                    // Fallback: query filtered project files for older MC versions not in `latestFiles`.
                    let mod_id_str = m.id.to_string();
                    match self
                        .list_versions(&mod_id_str, loaders, game_versions, cancel.clone())
                        .await
                    {
                        Ok(vers) => {
                            select_best_version(&vers, want_loader, want_mc, want_loader.is_some())
                                .cloned()
                        }
                        Err(_) => None,
                    }
                };

                if let Some(best) = chosen {
                    // Ensure exact game version match so we never recommend an incompatible MC version.
                    let mc_matches = want_mc
                        .map(|mc| best.game_versions.iter().any(|gv| gv == mc))
                        .unwrap_or(true);
                    if mc_matches {
                        out.insert(fp, best);
                    }
                }
            }
        }

        Ok(out)
    }

    async fn get_files_batch(
        &self,
        file_ids: &[u64],
        cancel: CancellationToken,
    ) -> OreResult<HashMap<u64, MarketBatchFileInfo>> {
        let mut unique: Vec<u64> = Vec::new();
        let mut seen = HashSet::new();
        for &id in file_ids {
            if id > 0 && seen.insert(id) {
                unique.push(id);
            }
        }
        if unique.is_empty() {
            return Ok(HashMap::new());
        }

        let url = format!("{}/mods/files", self.base_url);
        let mut raw_files: Vec<CfFile> = Vec::with_capacity(unique.len());
        for chunk in unique.chunks(50) {
            let payload = serde_json::json!({ "fileIds": chunk });
            let resp: CfDataResponse<Vec<CfFile>> =
                self.post_json(&url, &payload, cancel.clone()).await?;
            raw_files.extend(resp.data);
        }

        // Hydrate parent mod classId & websiteUrl in one batch so resource packs / shaders
        // inside a CurseForge modpack route to the right subdirectory and restricted files
        // get accurate official download page links.
        let mod_ids: Vec<u64> = raw_files.iter().map(|f| f.mod_id).collect();
        let mut mod_meta: HashMap<u64, (MarketContentKind, Option<String>)> = HashMap::new();
        if let Ok(mods) = self.fetch_mods_by_ids(&mod_ids, cancel).await {
            for m in mods {
                let kind = class_id_to_content_kind(m.class_id.unwrap_or(CURSEFORGE_CLASS_MODS));
                let web_url = m.links.and_then(|l| l.website_url);
                mod_meta.insert(m.id, (kind, web_url));
            }
        }

        let mut out = HashMap::with_capacity(raw_files.len());
        for raw in raw_files {
            let file_id = raw.id;
            let mod_id = raw.mod_id;
            let (kind, website_url) = mod_meta
                .get(&mod_id)
                .cloned()
                .unwrap_or((MarketContentKind::Mod, None));
            let file = map_cf_file_artifact(&raw, website_url.as_deref());
            out.insert(
                file_id,
                MarketBatchFileInfo {
                    file_id,
                    project_id: mod_id.to_string(),
                    content_kind: kind,
                    file,
                },
            );
        }
        Ok(out)
    }
}

fn extract_loaders_and_versions(game_versions: &[String]) -> (Vec<String>, Vec<String>) {
    let mut loaders = Vec::new();
    let mut mc_versions = Vec::new();
    for raw in game_versions {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        match lower.as_str() {
            "fabric" | "neoforge" | "forge" | "quilt" => {
                if !loaders.contains(&lower) {
                    loaders.push(lower);
                }
            }
            "client" | "server" | "java 8" | "java 17" | "java 21" => {}
            _ => {
                if trimmed.chars().next().is_some_and(|c| c.is_ascii_digit())
                    && !mc_versions.iter().any(|v| v == trimmed)
                {
                    mc_versions.push(trimmed.to_owned());
                }
            }
        }
    }
    (loaders, mc_versions)
}

fn infer_environment(game_versions: &[String]) -> MarketEnvironment {
    let has_client = game_versions
        .iter()
        .any(|s| s.eq_ignore_ascii_case("client"));
    let has_server = game_versions
        .iter()
        .any(|s| s.eq_ignore_ascii_case("server"));
    match (has_client, has_server) {
        (true, false) => MarketEnvironment::Client,
        (false, true) => MarketEnvironment::Server,
        _ => MarketEnvironment::Both,
    }
}

fn extract_mod_loaders_and_versions(raw: &CfMod) -> (Vec<String>, Vec<String>, MarketEnvironment) {
    let mut loaders = Vec::new();
    let mut versions = Vec::new();
    let mut all_tags = Vec::new();

    for idx in &raw.latest_files_indexes {
        if let Some(slug) = idx.mod_loader.and_then(cf_loader_id_to_slug)
            && !loaders.iter().any(|l| l == slug)
        {
            loaders.push(slug.to_owned());
        }
        let gv = idx.game_version.trim();
        if !gv.is_empty() && !versions.iter().any(|v| v == gv) {
            versions.push(gv.to_owned());
        }
    }

    for file in &raw.latest_files {
        all_tags.extend(file.game_versions.iter().cloned());
        let (fl, fv) = extract_loaders_and_versions(&file.game_versions);
        for l in fl {
            if !loaders.contains(&l) {
                loaders.push(l);
            }
        }
        for v in fv {
            if !versions.contains(&v) {
                versions.push(v);
            }
        }
    }

    let env = infer_environment(&all_tags);
    (loaders, versions, env)
}

fn map_mod_categories(cats: &[CfCategory]) -> Vec<String> {
    let mut out = Vec::new();
    for cat in cats {
        if cat.is_class == Some(true) {
            continue;
        }
        let raw = if !cat.slug.trim().is_empty() {
            cat.slug.as_str()
        } else {
            cat.name.as_str()
        };
        let key = canonicalize_category_key(raw);
        if !key.is_empty() && !out.contains(&key) {
            out.push(key);
        }
    }
    out
}

fn map_mod_to_summary(raw: CfMod) -> MarketProjectSummary {
    let kind = class_id_to_content_kind(raw.class_id.unwrap_or(CURSEFORGE_CLASS_MODS));
    let categories = map_mod_categories(&raw.categories);
    let (loaders, game_versions, environment) = extract_mod_loaders_and_versions(&raw);
    let author = raw
        .authors
        .first()
        .map(|a| a.name.trim().to_owned())
        .unwrap_or_default();
    let icon_url = raw
        .logo
        .and_then(|l| l.thumbnail_url.or(l.url))
        .filter(|u| !u.trim().is_empty());
    let date_modified = if !raw.date_modified.trim().is_empty() {
        raw.date_modified
    } else {
        raw.date_released
    };

    MarketProjectSummary {
        id: raw.id.to_string(),
        slug: raw.slug,
        title: raw.name,
        description: raw.summary,
        author,
        icon_url,
        kind,
        categories,
        loaders,
        game_versions,
        environment,
        downloads: raw.download_count,
        follows: raw.thumbs_up_count,
        date_modified,
    }
}

fn map_mod_to_detail(raw: CfMod, body: String) -> MarketProjectDetail {
    let kind = class_id_to_content_kind(raw.class_id.unwrap_or(CURSEFORGE_CLASS_MODS));
    let categories = map_mod_categories(&raw.categories);
    let (loaders, game_versions, environment) = extract_mod_loaders_and_versions(&raw);
    let author = raw
        .authors
        .first()
        .map(|a| a.name.trim().to_owned())
        .unwrap_or_default();
    let icon_url = raw
        .logo
        .and_then(|l| l.thumbnail_url.or(l.url))
        .filter(|u| !u.trim().is_empty());
    let gallery = raw
        .screenshots
        .into_iter()
        .filter_map(|shot| {
            let url = shot.url.or(shot.thumbnail_url)?;
            if url.trim().is_empty() {
                return None;
            }
            Some(MarketGalleryImage {
                url,
                title: shot.title.filter(|s| !s.trim().is_empty()),
                description: shot.description.filter(|s| !s.trim().is_empty()),
                featured: false,
            })
        })
        .collect();
    let links = raw.links;

    MarketProjectDetail {
        id: raw.id.to_string(),
        slug: raw.slug,
        title: raw.name,
        description: raw.summary,
        body,
        author,
        icon_url,
        kind,
        categories,
        loaders,
        game_versions,
        environment,
        downloads: raw.download_count,
        follows: raw.thumbs_up_count,
        updated_at: raw.date_modified,
        published_at: raw.date_created,
        license_id: None,
        source_url: links
            .as_ref()
            .and_then(|l| l.source_url.clone())
            .filter(|s| !s.trim().is_empty()),
        issues_url: links
            .as_ref()
            .and_then(|l| l.issues_url.clone())
            .filter(|s| !s.trim().is_empty()),
        wiki_url: links
            .as_ref()
            .and_then(|l| l.wiki_url.clone())
            .or_else(|| links.as_ref().and_then(|l| l.website_url.clone()))
            .filter(|s| !s.trim().is_empty()),
        gallery,
    }
}

fn map_cf_file_artifact(raw: &CfFile, website_url: Option<&str>) -> MarketVersionFile {
    let sha1 = raw
        .hashes
        .iter()
        .find(|h| h.algo == 1 && !h.value.trim().is_empty())
        .map(|h| h.value.trim().to_ascii_lowercase());
    let direct_url = raw
        .download_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_default();
    let fallback_webpage_url = if direct_url.is_empty() {
        let base = website_url
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!("{}/files/{}", s.trim_end_matches('/'), raw.id))
            .unwrap_or_else(|| {
                format!(
                    "https://www.curseforge.com/projects/{}/files/{}",
                    raw.mod_id, raw.id
                )
            });
        Some(base)
    } else {
        None
    };

    MarketVersionFile {
        url: direct_url,
        filename: raw.file_name.clone(),
        primary: true,
        size: raw.file_length,
        sha1,
        sha512: None,
        fallback_webpage_url,
    }
}

fn map_cf_file_to_version(raw: CfFile, website_url: Option<&str>) -> MarketProjectVersion {
    let (loaders, game_versions) = extract_loaders_and_versions(&raw.game_versions);
    let version_type = match raw.release_type {
        1 => "release",
        2 => "beta",
        3 => "alpha",
        _ => "release",
    }
    .to_owned();
    let file = map_cf_file_artifact(&raw, website_url);
    let version_number = if !raw.display_name.trim().is_empty() {
        raw.display_name.trim().to_owned()
    } else {
        raw.file_name.trim().to_owned()
    };

    let dependencies = raw
        .dependencies
        .into_iter()
        .filter(|d| d.mod_id > 0)
        .map(|d| {
            let dependency_type = match d.relation_type {
                3 => MarketDependencyKind::Required,
                2 | 4 => MarketDependencyKind::Optional,
                5 => MarketDependencyKind::Incompatible,
                1 | 6 => MarketDependencyKind::Embedded,
                _ => MarketDependencyKind::Optional,
            };
            MarketVersionDependency {
                project_id: Some(d.mod_id.to_string()),
                version_id: None,
                dependency_type,
                file_name: None,
                project_title: None,
            }
        })
        .collect();

    MarketProjectVersion {
        id: raw.id.to_string(),
        project_id: raw.mod_id.to_string(),
        name: raw.display_name,
        version_number,
        version_type,
        date_published: raw.file_date,
        downloads: raw.download_count,
        loaders,
        game_versions,
        files: vec![file],
        dependencies,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{CfFileDependency, CfFileHash};

    #[test]
    fn maps_restricted_curseforge_file_without_bypassing_distribution_policy() {
        let raw = CfFile {
            id: 5846810,
            mod_id: 238222,
            display_name: "jei-1.21.1-neoforge-19.21.0.247.jar".to_owned(),
            file_name: "jei-1.21.1-neoforge-19.21.0.247.jar".to_owned(),
            release_type: 1,
            file_date: "2025-01-10T00:00:00Z".to_owned(),
            file_length: 1_234_567,
            download_count: 999,
            download_url: None,
            game_versions: vec![
                "1.21.1".to_owned(),
                "NeoForge".to_owned(),
                "Client".to_owned(),
            ],
            hashes: vec![
                CfFileHash {
                    value: "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".to_owned(),
                    algo: 1,
                },
                CfFileHash {
                    value: "ignored_md5".to_owned(),
                    algo: 2,
                },
            ],
            dependencies: vec![
                CfFileDependency {
                    mod_id: 306612,
                    relation_type: 3,
                },
                CfFileDependency {
                    mod_id: 999999,
                    relation_type: 2,
                },
            ],
            file_fingerprint: 123456789,
        };

        let ver = map_cf_file_to_version(
            raw,
            Some("https://www.curseforge.com/minecraft/mc-mods/jei"),
        );
        assert_eq!(ver.id, "5846810");
        assert_eq!(ver.project_id, "238222");
        assert_eq!(ver.version_type, "release");
        assert_eq!(ver.loaders, vec!["neoforge"]);
        assert_eq!(ver.game_versions, vec!["1.21.1"]);
        assert_eq!(ver.files.len(), 1);
        assert!(ver.files[0].url.is_empty());
        assert_eq!(
            ver.files[0].fallback_webpage_url.as_deref(),
            Some("https://www.curseforge.com/minecraft/mc-mods/jei/files/5846810")
        );
        assert_eq!(
            ver.files[0].sha1.as_deref(),
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        );
        assert_eq!(ver.dependencies.len(), 2);
        assert_eq!(
            ver.dependencies[0].dependency_type,
            MarketDependencyKind::Required
        );
        assert_eq!(
            ver.dependencies[1].dependency_type,
            MarketDependencyKind::Optional
        );
    }
}
