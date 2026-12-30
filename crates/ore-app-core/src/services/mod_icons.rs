//! Multi-platform, content-addressed mod & pack metadata/icon resolver (**L3**).
//!
//! Batch SHA-1 hydration (Modrinth `POST /v2/version_files`) + CurseForge Murmur2
//! fingerprint hydration (`POST /v1/fingerprints/432`) + project summary batching.
//! Cache strategy inspired by Modrinth App (`packages/app-lib/src/state/cache.rs`,
//! GNU GPL v3.0-only).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ore_domain::{
    InstalledContentPack, InstalledMod, InstalledModDependencyEdge, InstalledModRecord,
    MarketDependencyKind, ModPlatformDependency, ResourceKind,
};
use ore_ports::{
    ContentArchiveInspector, Downloader, FetchRequest, MarketplaceProvider, MetaCacheRepository,
    ModDependencyRepository,
};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;
use tracing::debug;
use uuid::Uuid;

use crate::services::mod_platform_cache::{
    CachedModPlatformRecord, CachedPlatformDep, read_platform_cache, read_url_icon_cache,
    write_platform_cache, write_url_icon_cache,
};

const PLATFORM_LOOKUP_TIMEOUT: Duration = Duration::from_secs(8);
const MAX_CONCURRENT_LOOKUPS: usize = 6;

struct LookupTarget {
    idx: usize,
    sha1: String,
    fingerprint: Option<u32>,
    file_name: String,
    slug_hint: String,
    collect_deps: bool,
}

struct PlatformBatchOutcome {
    provider: String,
    project_id: String,
    version_id: Option<String>,
    version_number: Option<String>,
    icon_path: Option<String>,
    required_deps: Vec<ModPlatformDependency>,
}

/// Resolves platform provider, dependencies, version IDs, and deduplicated shared icons across all instances.
#[derive(Clone)]
pub struct ModIconResolver {
    mod_deps: Arc<dyn ModDependencyRepository>,
    meta_cache: Arc<dyn MetaCacheRepository>,
    providers: Vec<Arc<dyn MarketplaceProvider>>,
    downloader: Arc<dyn Downloader>,
    inspector: Arc<dyn ContentArchiveInspector>,
    icon_cache_dir: PathBuf,
    allow_platform_network: bool,
}

impl ModIconResolver {
    /// Creates a new [`ModIconResolver`] backed by one or more ordered [`MarketplaceProvider`]s.
    pub fn new(
        mod_deps: Arc<dyn ModDependencyRepository>,
        meta_cache: Arc<dyn MetaCacheRepository>,
        providers: Vec<Arc<dyn MarketplaceProvider>>,
        downloader: Arc<dyn Downloader>,
        inspector: Arc<dyn ContentArchiveInspector>,
        icon_cache_dir: PathBuf,
        allow_platform_network: bool,
    ) -> Self {
        Self {
            mod_deps,
            meta_cache,
            providers,
            downloader,
            inspector,
            icon_cache_dir,
            allow_platform_network,
        }
    }

    fn provider_by_id(&self, id: &str) -> Option<Arc<dyn MarketplaceProvider>> {
        self.providers
            .iter()
            .find(|p| p.provider_id().eq_ignore_ascii_case(id))
            .cloned()
    }

    /// Populates platform `provider`, `project_id`, `version_id`, platform `required_deps`, and
    /// platform-first `icon_cache_path` for every mod in `mods`, falling back to JAR-embedded icons
    /// ONLY when offline or unavailable on all registered platforms.
    pub async fn resolve_icons(
        &self,
        instance_id: Uuid,
        mods_dir: &Path,
        mods: &mut [InstalledMod],
    ) {
        if mods.is_empty() {
            return;
        }

        let (records, edges) = self.load_recorded_graph(instance_id).await;
        let known_records = build_known_record_map(&records);
        let recorded_deps = build_recorded_deps_map(&edges);

        // Apply recorded SQLite platform provider, project IDs, version IDs & required dependency edges immediately.
        for item in mods.iter_mut() {
            if let Some(rec) = known_records
                .get(&item.sha1.to_ascii_lowercase())
                .or_else(|| known_records.get(&item.file_name))
            {
                if !rec.provider.trim().is_empty() {
                    item.provider = Some(rec.provider.clone());
                }
                item.project_id = Some(rec.project_id.clone());
                if !rec.version_id.trim().is_empty() {
                    item.version_id = Some(rec.version_id.clone());
                }
                if let Some(deps) = recorded_deps.get(&rec.project_id) {
                    item.required_deps = deps.clone();
                }
            }
        }

        let mut needs_platform = Vec::new();
        let mut fallback_cached: HashMap<usize, String> = HashMap::new();

        for (idx, item) in mods.iter_mut().enumerate() {
            if let Some((rec, is_fresh_negative)) =
                read_platform_cache(self.meta_cache.as_ref(), &item.sha1).await
            {
                if item.provider.is_none() {
                    item.provider = rec.provider.clone();
                }
                if item.project_id.is_none() {
                    item.project_id = rec.project_id.clone();
                }
                if item.version_id.is_none() {
                    item.version_id = rec.version_id.clone();
                }
                if item.required_deps.is_empty() && !rec.required_deps.is_empty() {
                    item.required_deps = rec
                        .required_deps
                        .iter()
                        .map(ModPlatformDependency::from)
                        .collect();
                }
                let disk_icon = rec
                    .cache_file
                    .as_deref()
                    .map(|f| self.icon_cache_dir.join(f))
                    .filter(|p| p.is_file())
                    .map(|p| p.display().to_string());

                if rec.source == "platform" {
                    if let Some(path) = disk_icon {
                        item.icon_cache_path = Some(path);
                        continue;
                    }
                } else if is_fresh_negative {
                    if let Some(path) = disk_icon {
                        item.icon_cache_path = Some(path);
                    }
                    continue;
                } else if let Some(path) = disk_icon {
                    fallback_cached.insert(idx, path);
                }
            }
            needs_platform.push(idx);
        }

        if self.allow_platform_network && !self.providers.is_empty() && !needs_platform.is_empty() {
            let targets: Vec<LookupTarget> = needs_platform
                .iter()
                .map(|&idx| LookupTarget {
                    idx,
                    sha1: mods[idx].sha1.clone(),
                    fingerprint: mods[idx].curseforge_fingerprint,
                    file_name: mods[idx].file_name.clone(),
                    slug_hint: mods[idx].mod_id.clone(),
                    collect_deps: true,
                })
                .collect();
            let resolved = tokio::time::timeout(
                PLATFORM_LOOKUP_TIMEOUT,
                self.fetch_platform_batch(&targets, &known_records),
            )
            .await
            .ok()
            .unwrap_or_default();

            for (idx, outcome) in resolved {
                mods[idx].provider = Some(outcome.provider);
                mods[idx].project_id = Some(outcome.project_id);
                if outcome.version_id.is_some() {
                    mods[idx].version_id = outcome.version_id;
                }
                if (mods[idx].version == "unknown" || mods[idx].version.is_empty())
                    && let Some(ver_num) = outcome.version_number
                    && !ver_num.trim().is_empty()
                {
                    mods[idx].version = ver_num;
                }
                if !outcome.required_deps.is_empty() {
                    mods[idx].required_deps = outcome.required_deps;
                }
                if let Some(path) = outcome.icon_path {
                    mods[idx].icon_cache_path = Some(path);
                }
            }
        }

        // Offline / platform-unavailable icon fallback (NEVER populates dependencies from JAR).
        for idx in needs_platform {
            if mods[idx].icon_cache_path.is_some() {
                continue;
            }
            if let Some(existing_embedded) = fallback_cached.remove(&idx) {
                mods[idx].icon_cache_path = Some(existing_embedded);
                continue;
            }
            let jar_path = mods_dir.join(&mods[idx].file_name);
            let cache_dir = self.icon_cache_dir.clone();
            let inspector = self.inspector.clone();
            let extracted = tokio::task::spawn_blocking(move || {
                inspector.extract_mod_jar_icon(&jar_path, &cache_dir)
            })
            .await
            .ok()
            .flatten();

            if let Some(cached_path) = extracted {
                let file_name = Path::new(&cached_path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(ToOwned::to_owned);
                write_platform_cache(
                    self.meta_cache.as_ref(),
                    &mods[idx].sha1,
                    &CachedModPlatformRecord {
                        source: "embedded".to_owned(),
                        provider: mods[idx].provider.clone(),
                        project_id: mods[idx].project_id.clone(),
                        version_id: mods[idx].version_id.clone(),
                        version_number: Some(mods[idx].version.clone()),
                        project_slug: None,
                        icon_url: None,
                        cache_file: file_name,
                        required_deps: mods[idx]
                            .required_deps
                            .iter()
                            .map(CachedPlatformDep::from)
                            .collect(),
                    },
                )
                .await;
                mods[idx].icon_cache_path = Some(cached_path);
            }
        }
    }

    /// Populates `icon_cache_path` (and marketplace provider/title/version when recorded) for
    /// resource packs and shader packs using the exact same multi-platform batch cache.
    pub async fn resolve_pack_icons(
        &self,
        instance_id: Uuid,
        packs_dir: &Path,
        packs: &mut [InstalledContentPack],
    ) {
        if packs.is_empty() {
            return;
        }

        let (records, _) = self.load_recorded_graph(instance_id).await;
        let known_records = build_known_record_map(&records);

        for pack in packs.iter_mut() {
            let matched = records.iter().find(|r| {
                r.file_name == pack.file_name
                    || (!pack.sha1.is_empty()
                        && r.file_sha1
                            .as_deref()
                            .is_some_and(|h| h.eq_ignore_ascii_case(&pack.sha1)))
            });
            if let Some(rec) = matched {
                if !rec.provider.trim().is_empty() {
                    pack.provider = Some(rec.provider.clone());
                }
                if !rec.project_title.trim().is_empty() {
                    pack.name = rec.project_title.clone();
                }
                if !rec.version_number.trim().is_empty() {
                    pack.version = Some(rec.version_number.clone());
                }
            }
        }

        let mut needs_platform = Vec::new();
        let mut fallback_cached: HashMap<usize, String> = HashMap::new();

        for (idx, item) in packs.iter_mut().enumerate() {
            if !item.sha1.is_empty()
                && let Some((rec, is_fresh_negative)) =
                    read_platform_cache(self.meta_cache.as_ref(), &item.sha1).await
            {
                if item.provider.is_none() {
                    item.provider = rec.provider.clone();
                }
                let disk_icon = rec
                    .cache_file
                    .as_deref()
                    .map(|f| self.icon_cache_dir.join(f))
                    .filter(|p| p.is_file())
                    .map(|p| p.display().to_string());
                if rec.source == "platform" {
                    if let Some(path) = disk_icon {
                        item.icon_cache_path = Some(path);
                        continue;
                    }
                } else if is_fresh_negative {
                    if let Some(path) = disk_icon {
                        item.icon_cache_path = Some(path);
                    }
                    continue;
                } else if let Some(path) = disk_icon {
                    fallback_cached.insert(idx, path);
                }
            }
            if !item.sha1.is_empty() {
                needs_platform.push(idx);
            }
        }

        if self.allow_platform_network && !self.providers.is_empty() && !needs_platform.is_empty() {
            let targets: Vec<LookupTarget> = needs_platform
                .iter()
                .map(|&idx| LookupTarget {
                    idx,
                    sha1: packs[idx].sha1.clone(),
                    fingerprint: packs[idx].curseforge_fingerprint,
                    file_name: packs[idx].file_name.clone(),
                    slug_hint: String::new(),
                    collect_deps: false,
                })
                .collect();
            let resolved = tokio::time::timeout(
                PLATFORM_LOOKUP_TIMEOUT,
                self.fetch_platform_batch(&targets, &known_records),
            )
            .await
            .ok()
            .unwrap_or_default();
            for (idx, outcome) in resolved {
                packs[idx].provider = Some(outcome.provider);
                if let Some(path) = outcome.icon_path {
                    packs[idx].icon_cache_path = Some(path);
                }
            }
        }

        for (idx, pack) in packs.iter_mut().enumerate() {
            if pack.icon_cache_path.is_some() {
                continue;
            }
            if let Some(existing_embedded) = fallback_cached.remove(&idx) {
                pack.icon_cache_path = Some(existing_embedded);
                continue;
            }
            let pack_path = packs_dir.join(&pack.file_name);
            let cache_dir = self.icon_cache_dir.clone();
            let inspector = self.inspector.clone();
            let extracted = tokio::task::spawn_blocking(move || {
                inspector.extract_pack_icon(&pack_path, &cache_dir)
            })
            .await
            .ok()
            .flatten();

            if let Some(cached_path) = extracted {
                if !pack.sha1.is_empty() {
                    let file_name = Path::new(&cached_path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .map(ToOwned::to_owned);
                    write_platform_cache(
                        self.meta_cache.as_ref(),
                        &pack.sha1,
                        &CachedModPlatformRecord {
                            source: "embedded".to_owned(),
                            provider: pack.provider.clone(),
                            project_id: None,
                            version_id: None,
                            version_number: pack.version.clone(),
                            project_slug: None,
                            icon_url: None,
                            cache_file: file_name,
                            required_deps: Vec::new(),
                        },
                    )
                    .await;
                }
                pack.icon_cache_path = Some(cached_path);
            }
        }
    }

    async fn load_recorded_graph(
        &self,
        instance_id: Uuid,
    ) -> (Vec<InstalledModRecord>, Vec<InstalledModDependencyEdge>) {
        let records = self
            .mod_deps
            .list_mods(instance_id)
            .await
            .unwrap_or_default();
        let edges = self
            .mod_deps
            .list_dependencies(instance_id)
            .await
            .unwrap_or_default();
        (records, edges)
    }

    async fn fetch_platform_batch(
        &self,
        targets: &[LookupTarget],
        known_records: &HashMap<String, InstalledModRecord>,
    ) -> HashMap<usize, PlatformBatchOutcome> {
        let cancel = CancellationToken::new();
        let mut idx_to_provider: HashMap<usize, String> = HashMap::new();
        let mut idx_to_project: HashMap<usize, String> = HashMap::new();
        let mut idx_to_version_id: HashMap<usize, String> = HashMap::new();
        let mut idx_to_version_num: HashMap<usize, String> = HashMap::new();
        let mut idx_to_icon_url: HashMap<usize, String> = HashMap::new();
        let mut idx_to_dep_ids: HashMap<usize, Vec<String>> = HashMap::new();
        let mut not_found_sha1s: Vec<String> = Vec::new();
        let mut idx_to_sha1: HashMap<usize, String> = HashMap::new();

        // 1. Apply known SQLite records for non-dependency pack targets immediately.
        let mut hashes_to_batch = Vec::new();
        for target in targets {
            idx_to_sha1.insert(target.idx, target.sha1.clone());
            let known = known_records
                .get(&target.sha1.to_ascii_lowercase())
                .or_else(|| known_records.get(&target.file_name));
            if let Some(rec) = known
                && !target.collect_deps
            {
                let prov = if rec.provider.trim().is_empty() {
                    self.providers
                        .first()
                        .map(|p| p.provider_id().to_owned())
                        .unwrap_or_else(|| "modrinth".to_owned())
                } else {
                    rec.provider.clone()
                };
                idx_to_provider.insert(target.idx, prov);
                idx_to_project.insert(target.idx, rec.project_id.clone());
                if !rec.version_id.trim().is_empty() {
                    idx_to_version_id.insert(target.idx, rec.version_id.clone());
                }
                continue;
            }
            if target.sha1.len() == 40 {
                hashes_to_batch.push(target.sha1.to_ascii_lowercase());
            }
        }

        // 2. Batch SHA-1 lookup across SHA-1 capable providers (Modrinth).
        let mut any_network_succeeded = false;
        let mut sha1_hits: HashMap<String, (String, ore_domain::MarketProjectVersion)> =
            HashMap::new();
        if !hashes_to_batch.is_empty() {
            for provider in &self.providers {
                if provider.provider_id().eq_ignore_ascii_case("curseforge") {
                    continue;
                }
                match provider
                    .lookup_versions_by_sha1_batch(&hashes_to_batch, cancel.clone())
                    .await
                {
                    Ok(map) => {
                        any_network_succeeded = true;
                        let pid = provider.provider_id().to_owned();
                        for (hash, ver) in map {
                            sha1_hits.entry(hash).or_insert((pid.clone(), ver));
                        }
                    }
                    Err(err) => {
                        debug!(
                            provider = provider.provider_id(),
                            error = %err,
                            "Batch SHA-1 lookup unavailable"
                        );
                    }
                }
            }
        }

        // Apply SHA-1 hits first.
        let mut remaining_fingerprints: Vec<u32> = Vec::new();
        for target in targets {
            if idx_to_project.contains_key(&target.idx) {
                continue;
            }
            let lower_sha1 = target.sha1.to_ascii_lowercase();
            if let Some((prov, ver)) = sha1_hits.get(&lower_sha1) {
                record_version_match(
                    target,
                    prov,
                    ver,
                    &mut idx_to_provider,
                    &mut idx_to_project,
                    &mut idx_to_version_id,
                    &mut idx_to_version_num,
                    &mut idx_to_dep_ids,
                );
            } else if let Some(fp) = target.fingerprint
                && fp != 0
            {
                remaining_fingerprints.push(fp);
            }
        }

        // 3. Batch Murmur2 fingerprint lookup for unresolved files (CurseForge).
        let mut fp_hits: HashMap<u32, (String, ore_domain::MarketProjectVersion)> = HashMap::new();
        if !remaining_fingerprints.is_empty() {
            for provider in &self.providers {
                match provider
                    .lookup_versions_by_fingerprints_batch(&remaining_fingerprints, cancel.clone())
                    .await
                {
                    Ok(map) => {
                        if !map.is_empty() {
                            any_network_succeeded = true;
                        }
                        let pid = provider.provider_id().to_owned();
                        for (fp, ver) in map {
                            fp_hits.entry(fp).or_insert((pid.clone(), ver));
                        }
                    }
                    Err(err) => {
                        debug!(
                            provider = provider.provider_id(),
                            error = %err,
                            "Batch Murmur2 fingerprint lookup unavailable"
                        );
                    }
                }
            }
        }

        // 4. Apply fingerprint hits; fall back to SQLite records or Modrinth slug lookup.
        let mut slug_fallback_targets = Vec::new();
        let slug_provider = self
            .provider_by_id("modrinth")
            .or_else(|| self.providers.first().cloned());

        for target in targets {
            if idx_to_project.contains_key(&target.idx) {
                continue;
            }
            if let Some(fp) = target.fingerprint
                && let Some((prov, ver)) = fp_hits.get(&fp)
            {
                record_version_match(
                    target,
                    prov,
                    ver,
                    &mut idx_to_provider,
                    &mut idx_to_project,
                    &mut idx_to_version_id,
                    &mut idx_to_version_num,
                    &mut idx_to_dep_ids,
                );
                continue;
            }

            let lower_sha1 = target.sha1.to_ascii_lowercase();
            if let Some(rec) = known_records
                .get(&lower_sha1)
                .or_else(|| known_records.get(&target.file_name))
            {
                let prov = if rec.provider.trim().is_empty() {
                    self.providers
                        .first()
                        .map(|p| p.provider_id().to_owned())
                        .unwrap_or_else(|| "modrinth".to_owned())
                } else {
                    rec.provider.clone()
                };
                idx_to_provider.insert(target.idx, prov);
                idx_to_project.insert(target.idx, rec.project_id.clone());
                if !rec.version_id.trim().is_empty() {
                    idx_to_version_id.insert(target.idx, rec.version_id.clone());
                }
                continue;
            }

            if any_network_succeeded {
                let slug = target.slug_hint.trim();
                if !slug.is_empty() && !slug.contains(char::is_whitespace) {
                    slug_fallback_targets.push((target.idx, lower_sha1, slug.to_owned()));
                } else if !lower_sha1.is_empty() {
                    not_found_sha1s.push(lower_sha1);
                }
            }
        }

        if let Some(market) = slug_provider
            && !slug_fallback_targets.is_empty()
        {
            let sem = Arc::new(Semaphore::new(MAX_CONCURRENT_LOOKUPS));
            let mut handles = Vec::with_capacity(slug_fallback_targets.len());
            let prov_id = market.provider_id().to_owned();
            for (idx, sha1, slug) in slug_fallback_targets {
                let market = market.clone();
                let sem = sem.clone();
                let cancel = cancel.clone();
                handles.push(tokio::spawn(async move {
                    let Ok(_permit) = sem.acquire_owned().await else {
                        return (idx, sha1, None, None);
                    };
                    match market.get_project(&slug, cancel).await {
                        Ok(detail) => (idx, sha1, Some(detail.id), detail.icon_url),
                        Err(_) => (idx, sha1, None, None),
                    }
                }));
            }
            for handle in handles {
                if let Ok((idx, sha1, maybe_pid, maybe_url)) = handle.await {
                    if let Some(pid) = maybe_pid {
                        idx_to_provider.insert(idx, prov_id.clone());
                        idx_to_project.insert(idx, pid);
                        if let Some(url) = maybe_url {
                            idx_to_icon_url.insert(idx, url);
                        }
                    } else if !sha1.is_empty() {
                        not_found_sha1s.push(sha1);
                    }
                }
            }
        }

        for sha1 in not_found_sha1s {
            write_platform_cache(
                self.meta_cache.as_ref(),
                &sha1,
                &CachedModPlatformRecord {
                    source: "not_found".to_owned(),
                    provider: None,
                    project_id: None,
                    version_id: None,
                    version_number: None,
                    project_slug: None,
                    icon_url: None,
                    cache_file: None,
                    required_deps: Vec::new(),
                },
            )
            .await;
        }

        // 5. Hydrate icons & required dependency titles grouped by provider ID.
        let mut provider_batch_pids: HashMap<String, HashSet<String>> = HashMap::new();
        for (&idx, pid) in &idx_to_project {
            let prov = idx_to_provider
                .get(&idx)
                .cloned()
                .unwrap_or_else(|| "modrinth".to_owned());
            if !idx_to_icon_url.contains_key(&idx) {
                provider_batch_pids
                    .entry(prov.clone())
                    .or_default()
                    .insert(pid.clone());
            }
            if let Some(deps) = idx_to_dep_ids.get(&idx) {
                for dep_pid in deps {
                    provider_batch_pids
                        .entry(prov.clone())
                        .or_default()
                        .insert(dep_pid.clone());
                }
            }
        }

        let mut pid_to_summary: HashMap<(String, String), (String, String, Option<String>)> =
            HashMap::new();
        for (prov, pids) in provider_batch_pids {
            let Some(market) = self.provider_by_id(&prov) else {
                continue;
            };
            let ids: Vec<String> = pids.into_iter().collect();
            for chunk in ids.chunks(50) {
                if let Ok(summaries) = market.get_projects_batch(chunk, cancel.clone()).await {
                    for s in summaries {
                        pid_to_summary.insert((prov.clone(), s.id), (s.slug, s.title, s.icon_url));
                    }
                }
            }
        }

        for (&idx, pid) in &idx_to_project {
            let prov = idx_to_provider
                .get(&idx)
                .cloned()
                .unwrap_or_else(|| "modrinth".to_owned());
            if !idx_to_icon_url.contains_key(&idx)
                && let Some((_, _, Some(url))) = pid_to_summary.get(&(prov, pid.clone()))
            {
                idx_to_icon_url.insert(idx, url.clone());
            }
        }

        let url_to_file = self.download_unique_icons(&idx_to_icon_url, cancel).await;

        let mut outcomes = HashMap::new();
        for (&idx, pid) in &idx_to_project {
            let prov = idx_to_provider
                .get(&idx)
                .cloned()
                .unwrap_or_else(|| "modrinth".to_owned());
            let project_slug = pid_to_summary
                .get(&(prov.clone(), pid.clone()))
                .map(|(slug, _, _)| slug.clone());
            let icon_url = idx_to_icon_url.get(&idx).cloned();
            let cache_file = icon_url
                .as_deref()
                .and_then(|u| url_to_file.get(u))
                .cloned();
            let icon_path = cache_file
                .as_deref()
                .map(|f| self.icon_cache_dir.join(f))
                .filter(|p| p.is_file())
                .map(|p| p.display().to_string());
            let version_id = idx_to_version_id.get(&idx).cloned();
            let version_number = idx_to_version_num.get(&idx).cloned();

            let required_deps: Vec<ModPlatformDependency> = idx_to_dep_ids
                .get(&idx)
                .map(|dep_ids| {
                    let mut seen = HashSet::new();
                    dep_ids
                        .iter()
                        .filter(|d| !d.eq_ignore_ascii_case(pid) && seen.insert((*d).clone()))
                        .map(|dep_pid| {
                            if let Some((slug, title, _)) =
                                pid_to_summary.get(&(prov.clone(), dep_pid.clone()))
                            {
                                ModPlatformDependency {
                                    project_id: dep_pid.clone(),
                                    slug: Some(slug.clone()),
                                    title: if title.trim().is_empty() {
                                        dep_pid.clone()
                                    } else {
                                        title.clone()
                                    },
                                }
                            } else {
                                ModPlatformDependency {
                                    project_id: dep_pid.clone(),
                                    slug: None,
                                    title: dep_pid.clone(),
                                }
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();

            if let Some(sha1) = idx_to_sha1.get(&idx) {
                write_platform_cache(
                    self.meta_cache.as_ref(),
                    sha1,
                    &CachedModPlatformRecord {
                        source: "platform".to_owned(),
                        provider: Some(prov.clone()),
                        project_id: Some(pid.clone()),
                        version_id: version_id.clone(),
                        version_number: version_number.clone(),
                        project_slug,
                        icon_url,
                        cache_file,
                        required_deps: required_deps.iter().map(CachedPlatformDep::from).collect(),
                    },
                )
                .await;
            }

            outcomes.insert(
                idx,
                PlatformBatchOutcome {
                    provider: prov,
                    project_id: pid.clone(),
                    version_id,
                    version_number,
                    icon_path,
                    required_deps,
                },
            );
        }

        outcomes
    }

    async fn download_unique_icons(
        &self,
        idx_to_icon_url: &HashMap<usize, String>,
        cancel: CancellationToken,
    ) -> HashMap<String, String> {
        let unique_urls: Vec<String> = idx_to_icon_url
            .values()
            .cloned()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let mut url_to_file: HashMap<String, String> = HashMap::new();
        let mut urls_to_fetch: Vec<String> = Vec::new();

        for url in unique_urls {
            if let Some(file_name) = read_url_icon_cache(self.meta_cache.as_ref(), &url).await
                && self.icon_cache_dir.join(&file_name).is_file()
            {
                url_to_file.insert(url, file_name);
            } else {
                urls_to_fetch.push(url);
            }
        }

        if urls_to_fetch.is_empty() {
            return url_to_file;
        }

        let sem = Arc::new(Semaphore::new(MAX_CONCURRENT_LOOKUPS));
        let mut handles = Vec::with_capacity(urls_to_fetch.len());
        for url in urls_to_fetch {
            let downloader = self.downloader.clone();
            let cache_dir = self.icon_cache_dir.clone();
            let inspector = self.inspector.clone();
            let sem = sem.clone();
            let cancel = cancel.clone();
            handles.push(tokio::spawn(async move {
                let Ok(_permit) = sem.acquire_owned().await else {
                    return (url, None);
                };
                let req = FetchRequest::get(&url, ResourceKind::Metadata);
                let Ok(resp) = downloader.fetch_bytes(req, cancel).await else {
                    return (url, None);
                };
                if resp.status < 200 || resp.status >= 300 || resp.body.is_empty() {
                    return (url, None);
                }
                let bytes = resp.body;
                let saved = tokio::task::spawn_blocking(move || {
                    inspector.cache_icon_bytes(&cache_dir, &bytes)
                })
                .await
                .ok()
                .flatten();
                let file_name = saved.and_then(|p| {
                    Path::new(&p)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .map(ToOwned::to_owned)
                });
                (url, file_name)
            }));
        }

        for handle in handles {
            if let Ok((url, Some(file_name))) = handle.await {
                write_url_icon_cache(self.meta_cache.as_ref(), &url, &file_name).await;
                url_to_file.insert(url, file_name);
            }
        }
        url_to_file
    }
}

#[allow(clippy::too_many_arguments)]
fn record_version_match(
    target: &LookupTarget,
    provider_id: &str,
    ver: &ore_domain::MarketProjectVersion,
    idx_to_provider: &mut HashMap<usize, String>,
    idx_to_project: &mut HashMap<usize, String>,
    idx_to_version_id: &mut HashMap<usize, String>,
    idx_to_version_num: &mut HashMap<usize, String>,
    idx_to_dep_ids: &mut HashMap<usize, Vec<String>>,
) {
    idx_to_provider.insert(target.idx, provider_id.to_owned());
    idx_to_project.insert(target.idx, ver.project_id.clone());
    idx_to_version_id.insert(target.idx, ver.id.clone());
    if !ver.version_number.trim().is_empty() {
        idx_to_version_num.insert(target.idx, ver.version_number.clone());
    }
    if target.collect_deps {
        let dep_ids: Vec<String> = ver
            .dependencies
            .iter()
            .filter(|d| d.dependency_type == MarketDependencyKind::Required)
            .filter_map(|d| d.project_id.clone())
            .filter(|id| !id.trim().is_empty())
            .collect();
        if !dep_ids.is_empty() {
            idx_to_dep_ids.insert(target.idx, dep_ids);
        }
    }
}

fn build_known_record_map(records: &[InstalledModRecord]) -> HashMap<String, InstalledModRecord> {
    let mut map = HashMap::new();
    for rec in records {
        if let Some(sha1) = rec.file_sha1.as_deref().filter(|s| !s.is_empty()) {
            map.insert(sha1.to_ascii_lowercase(), rec.clone());
        }
        map.insert(rec.file_name.clone(), rec.clone());
    }
    map
}

fn build_recorded_deps_map(
    edges: &[InstalledModDependencyEdge],
) -> HashMap<String, Vec<ModPlatformDependency>> {
    let mut map: HashMap<String, Vec<ModPlatformDependency>> = HashMap::new();
    for edge in edges {
        if edge.dependency_type != MarketDependencyKind::Required {
            continue;
        }
        let list = map.entry(edge.project_id.clone()).or_default();
        if list
            .iter()
            .any(|d| d.project_id.eq_ignore_ascii_case(&edge.dep_project_id))
        {
            continue;
        }
        let title = edge
            .dep_project_title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&edge.dep_project_id)
            .to_owned();
        list.push(ModPlatformDependency {
            project_id: edge.dep_project_id.clone(),
            slug: None,
            title,
        });
    }
    map
}
