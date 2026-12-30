//! Modrinth-style batch mod update checking & safe update application (**L3**).
//!
//! Adapted from Modrinth App (`packages/app-lib/src/state/instances/commands/check_content_updates.rs`,
//! `apply_content_update.rs`, and `state/cache.rs`, GNU GPL v3.0-only):
//! - Batch-checks all installed mod SHA-1 hashes in one `POST /v2/version_files/update` call;
//! - Guards against false-positive updates when the returned primary file SHA-1 equals the installed SHA-1;
//! - Caches update outcomes for 30 minutes in SQLite `meta_cache` (bypassable via `force_refresh`);
//! - Downloads updates atomically with checksum verification, preserves `.disabled` state,
//!   cleans up superseded files, and synchronizes SQLite dependency records.

use std::collections::{HashMap, HashSet};

use chrono::Utc;
use ore_domain::{
    Checksum, InstalledMod, InstalledModDependencyEdge, InstalledModRecord, LocalizedText,
    MarketContentKind, MarketDependencyKind, MarketProjectVersion, ModLoaderKind,
    ModUpdateApplyOutcome, ModUpdateCheckSummary, OreError, OreResult, ResourceKind, StorageError,
    TaskStage, select_primary_file, validate_artifact_filename,
};
use ore_ports::{DownloadJob, DownloadOptions};
use tokio_util::sync::CancellationToken;
use tracing::{debug, warn};
use uuid::Uuid;

use super::ModService;
use super::scanner::{file_stat_fingerprint, mod_stat_cache_key};
use crate::services::mod_platform_cache::{
    CachedModUpdateRecord, read_update_cache, write_update_cache,
};

impl ModService {
    /// Attaches fresh cached 30-minute update badges onto `mods` with zero network IO.
    pub(super) async fn attach_cached_updates(
        &self,
        loader: ModLoaderKind,
        game_version: &str,
        mods: &mut [InstalledMod],
    ) {
        if loader == ModLoaderKind::Vanilla || mods.is_empty() {
            return;
        }
        let loader_str = loader.as_str();
        for item in mods.iter_mut() {
            if item.sha1.len() != 40 {
                continue;
            }
            if let Some(cached) = read_update_cache(
                self.meta_cache.as_ref(),
                &item.sha1,
                loader_str,
                game_version,
            )
            .await
            {
                item.update_version_id = cached.update_version_id;
                item.update_version_number = cached.update_version_number;
            }
        }
    }

    /// Batch-checks all installed mods in `instance_id` for compatible updates against
    /// the active marketplace provider (`POST /v2/version_files/update`).
    ///
    /// When `force_refresh` is `false`, fresh 30-minute SQLite cache entries are reused;
    /// when `true`, all installed hashes are re-checked live.
    pub async fn check_mod_updates(
        &self,
        instance_id: Uuid,
        force_refresh: bool,
    ) -> OreResult<ModUpdateCheckSummary> {
        let inst = self.load_instance(instance_id).await?;
        let mut mods = self.list_mods(instance_id).await?;
        if inst.loader_kind == ModLoaderKind::Vanilla || mods.is_empty() {
            return Ok(ModUpdateCheckSummary {
                checked_count: mods.len() as u32,
                updatable_count: 0,
                mods,
            });
        }

        let loader_str = inst.loader_kind.as_str();
        let mc_ver = inst.game_version.as_str();
        let mut uncached_indices = Vec::new();

        for (idx, item) in mods.iter_mut().enumerate() {
            if item.sha1.len() != 40 {
                continue;
            }
            if !force_refresh
                && let Some(cached) =
                    read_update_cache(self.meta_cache.as_ref(), &item.sha1, loader_str, mc_ver)
                        .await
            {
                item.update_version_id = cached.update_version_id;
                item.update_version_number = cached.update_version_number;
                continue;
            }
            uncached_indices.push(idx);
        }

        let (markets, network_allowed) = self.active_markets();
        if network_allowed && !markets.is_empty() && !uncached_indices.is_empty() {
            let loaders = vec![loader_str.to_owned()];
            let game_versions = vec![mc_ver.to_owned()];
            let cancel = CancellationToken::new();

            // 1. Batch SHA-1 update check (Modrinth & SHA-1 capable providers).
            let sha1_hashes: Vec<String> = uncached_indices
                .iter()
                .filter(|&&idx| {
                    mods[idx]
                        .provider
                        .as_deref()
                        .is_none_or(|p| !p.eq_ignore_ascii_case("curseforge"))
                })
                .map(|&idx| mods[idx].sha1.to_ascii_lowercase())
                .collect();

            let mut sha1_updates: HashMap<String, (String, MarketProjectVersion)> = HashMap::new();
            let mut sha1_call_succeeded = false;
            let mut last_err: Option<OreError> = None;

            if !sha1_hashes.is_empty() {
                for market in &markets {
                    if market.provider_id().eq_ignore_ascii_case("curseforge") {
                        continue;
                    }
                    match market
                        .check_updates_by_sha1_batch(
                            &sha1_hashes,
                            &loaders,
                            &game_versions,
                            cancel.clone(),
                        )
                        .await
                    {
                        Ok(batch) => {
                            sha1_call_succeeded = true;
                            let pid = market.provider_id().to_owned();
                            for (hash, ver) in batch {
                                sha1_updates.entry(hash).or_insert((pid.clone(), ver));
                            }
                        }
                        Err(err) => {
                            last_err = Some(err);
                        }
                    }
                }
            }

            // 2. Batch CurseForge Murmur2 fingerprint update check for CurseForge mods or
            //    unresolved hashes that carry a valid Murmur2 fingerprint.
            let fp_candidates: Vec<u32> = uncached_indices
                .iter()
                .filter_map(|&idx| {
                    let lower = mods[idx].sha1.to_ascii_lowercase();
                    if sha1_updates.contains_key(&lower) {
                        return None;
                    }
                    mods[idx].curseforge_fingerprint.filter(|&fp| fp != 0)
                })
                .collect();

            let mut fp_updates: HashMap<u32, (String, MarketProjectVersion)> = HashMap::new();
            let mut fp_call_succeeded = false;
            if !fp_candidates.is_empty() {
                for market in &markets {
                    match market
                        .check_updates_by_fingerprints_batch(
                            &fp_candidates,
                            &loaders,
                            &game_versions,
                            cancel.clone(),
                        )
                        .await
                    {
                        Ok(batch) => {
                            if !batch.is_empty()
                                || market.provider_id().eq_ignore_ascii_case("curseforge")
                            {
                                fp_call_succeeded = true;
                            }
                            let pid = market.provider_id().to_owned();
                            for (fp, ver) in batch {
                                fp_updates.entry(fp).or_insert((pid.clone(), ver));
                            }
                        }
                        Err(err) => {
                            if last_err.is_none() {
                                last_err = Some(err);
                            }
                        }
                    }
                }
            }

            if !sha1_call_succeeded
                && !fp_call_succeeded
                && let Some(err) = last_err
            {
                return Err(err);
            }

            for &idx in &uncached_indices {
                let installed_sha1 = mods[idx].sha1.to_ascii_lowercase();
                let current_vid = mods[idx].version_id.as_deref();
                let resolved_update = sha1_updates
                    .get(&installed_sha1)
                    .or_else(|| {
                        mods[idx]
                            .curseforge_fingerprint
                            .and_then(|fp| fp_updates.get(&fp))
                    })
                    .filter(|(_, ver)| is_genuine_update(ver, &installed_sha1, current_vid))
                    .cloned();

                let rec = match resolved_update {
                    Some((prov_id, ver)) => {
                        mods[idx].provider = Some(prov_id.clone());
                        mods[idx].update_version_id = Some(ver.id.clone());
                        mods[idx].update_version_number = Some(ver.version_number.clone());
                        CachedModUpdateRecord {
                            provider: Some(prov_id),
                            update_version_id: Some(ver.id.clone()),
                            update_version_number: Some(ver.version_number.clone()),
                            target_version: Some(ver),
                        }
                    }
                    None => {
                        mods[idx].update_version_id = None;
                        mods[idx].update_version_number = None;
                        CachedModUpdateRecord {
                            provider: mods[idx].provider.clone(),
                            update_version_id: None,
                            update_version_number: None,
                            target_version: None,
                        }
                    }
                };
                write_update_cache(
                    self.meta_cache.as_ref(),
                    &installed_sha1,
                    loader_str,
                    mc_ver,
                    &rec,
                )
                .await;
            }
        }

        let updatable_count = mods
            .iter()
            .filter(|m| m.update_version_id.is_some())
            .count() as u32;

        Ok(ModUpdateCheckSummary {
            checked_count: mods.len() as u32,
            updatable_count,
            mods,
        })
    }

    /// Downloads and installs the latest compatible update for a single mod file in `instance_id`,
    /// preserving `.disabled` status, removing the superseded JAR, and updating SQLite metadata.
    pub async fn update_mod(&self, instance_id: Uuid, file_name: &str) -> OreResult<InstalledMod> {
        super::validate_mod_file_name(file_name)?;
        let inst = self.load_instance(instance_id).await?;
        if inst.loader_kind == ModLoaderKind::Vanilla {
            return Err(OreError::Validation(
                "Vanilla instances do not support mod updates.".to_owned(),
            ));
        }
        let mods_dir = self.ensure_mods_dir(instance_id).await?;
        let current_list = self.list_mods(instance_id).await?;
        let current = current_list
            .into_iter()
            .find(|m| m.file_name == file_name)
            .ok_or_else(|| OreError::NotFound {
                entity: "mod",
                id: file_name.to_owned(),
            })?;

        let (target_provider, target_version) = self
            .resolve_target_update_version(&inst, &current)
            .await?
            .ok_or_else(|| {
                OreError::Validation(format!(
                    "Mod \"{}\" is already on the latest compatible version.",
                    current.name
                ))
            })?;

        let lock = self.instance_lock(instance_id);
        let _guard = lock.lock().await;
        self.apply_single_mod_update_locked(
            &inst,
            &mods_dir,
            &current,
            &target_provider,
            &target_version,
        )
        .await
    }

    /// Batch-updates every updatable mod in `instance_id`, collecting per-mod errors without
    /// aborting sibling updates.
    pub async fn update_all_mods(&self, instance_id: Uuid) -> OreResult<ModUpdateApplyOutcome> {
        let inst = self.load_instance(instance_id).await?;
        if inst.loader_kind == ModLoaderKind::Vanilla {
            return Ok(ModUpdateApplyOutcome::default());
        }
        let checked = self.check_mod_updates(instance_id, true).await?;
        let updatable: Vec<InstalledMod> = checked
            .mods
            .into_iter()
            .filter(|m| m.update_version_id.is_some())
            .collect();
        if updatable.is_empty() {
            return Ok(ModUpdateApplyOutcome::default());
        }

        let mods_dir = self.ensure_mods_dir(instance_id).await?;
        let lock = self.instance_lock(instance_id);
        let _guard = lock.lock().await;

        let mut outcome = ModUpdateApplyOutcome::default();
        for item in updatable {
            match self.resolve_target_update_version(&inst, &item).await {
                Ok(Some((target_provider, target_ver))) => {
                    match self
                        .apply_single_mod_update_locked(
                            &inst,
                            &mods_dir,
                            &item,
                            &target_provider,
                            &target_ver,
                        )
                        .await
                    {
                        Ok(updated) => {
                            outcome.updated_count += 1;
                            outcome.updated_mods.push(updated);
                        }
                        Err(err) => {
                            warn!(
                                mod_name = %item.name,
                                error = %err,
                                "Failed to apply mod update during bulk update"
                            );
                            outcome.failed_count += 1;
                            outcome.errors.push(format!("{}：{}", item.name, err));
                        }
                    }
                }
                Ok(None) => {}
                Err(err) => {
                    outcome.failed_count += 1;
                    outcome.errors.push(format!("{}：{}", item.name, err));
                }
            }
        }
        Ok(outcome)
    }

    async fn resolve_target_update_version(
        &self,
        inst: &ore_domain::Instance,
        current: &InstalledMod,
    ) -> OreResult<Option<(String, MarketProjectVersion)>> {
        let loader_str = inst.loader_kind.as_str();
        let mc_ver = inst.game_version.as_str();
        let lower_sha1 = current.sha1.to_ascii_lowercase();

        if let Some(cached) =
            read_update_cache(self.meta_cache.as_ref(), &lower_sha1, loader_str, mc_ver).await
            && let Some(ver) = cached.target_version
            && is_genuine_update(&ver, &lower_sha1, current.version_id.as_deref())
        {
            let prov = cached
                .provider
                .or_else(|| current.provider.clone())
                .unwrap_or_else(|| "modrinth".to_owned());
            return Ok(Some((prov, ver)));
        }

        let (markets, network_allowed) = self.active_markets();
        if !network_allowed || markets.is_empty() {
            return Ok(None);
        }

        let loaders = [loader_str.to_owned()];
        let game_versions = [mc_ver.to_owned()];
        let cancel = CancellationToken::new();

        if lower_sha1.len() == 40
            && current
                .provider
                .as_deref()
                .is_none_or(|p| !p.eq_ignore_ascii_case("curseforge"))
        {
            for market in &markets {
                if market.provider_id().eq_ignore_ascii_case("curseforge") {
                    continue;
                }
                if let Ok(batch) = market
                    .check_updates_by_sha1_batch(
                        std::slice::from_ref(&lower_sha1),
                        &loaders,
                        &game_versions,
                        cancel.clone(),
                    )
                    .await
                    && let Some(ver) = batch
                        .get(&lower_sha1)
                        .filter(|v| {
                            is_genuine_update(v, &lower_sha1, current.version_id.as_deref())
                        })
                        .cloned()
                {
                    return Ok(Some((market.provider_id().to_owned(), ver)));
                }
            }
        }

        if let Some(fp) = current.curseforge_fingerprint.filter(|&fp| fp != 0) {
            for market in &markets {
                if let Ok(batch) = market
                    .check_updates_by_fingerprints_batch(
                        std::slice::from_ref(&fp),
                        &loaders,
                        &game_versions,
                        cancel.clone(),
                    )
                    .await
                    && let Some(ver) = batch
                        .get(&fp)
                        .filter(|v| {
                            is_genuine_update(v, &lower_sha1, current.version_id.as_deref())
                        })
                        .cloned()
                {
                    return Ok(Some((market.provider_id().to_owned(), ver)));
                }
            }
        }

        Ok(None)
    }

    async fn apply_single_mod_update_locked(
        &self,
        inst: &ore_domain::Instance,
        mods_dir: &std::path::Path,
        current: &InstalledMod,
        provider_id: &str,
        target_version: &MarketProjectVersion,
    ) -> OreResult<InstalledMod> {
        let primary = select_primary_file(target_version).ok_or_else(|| {
            OreError::Validation(format!(
                "New version {} of mod \"{}\" is missing a downloadable primary file.",
                target_version.version_number, current.name
            ))
        })?;
        if primary.url.trim().is_empty() {
            let link_hint = primary
                .fallback_webpage_url
                .as_deref()
                .map(|url| format!("Please download and replace it manually from: {url}"))
                .unwrap_or_else(|| {
                    "Please download and replace it manually from the official platform website."
                        .to_owned()
                });
            return Err(OreError::Validation(format!(
                "Version {} of mod \"{}\" has disabled third-party downloads. {link_hint}",
                target_version.version_number, current.name
            )));
        }
        let safe_filename = validate_artifact_filename(&primary.filename)?;
        let active_target_path = mods_dir.join(&safe_filename);

        let mut checksums = Vec::new();
        if let Some(ref s512) = primary.sha512 {
            checksums.push(Checksum::sha512(s512));
        }
        if let Some(ref s1) = primary.sha1 {
            checksums.push(Checksum::sha1(s1));
        }

        let mut job = DownloadJob::new(
            format!("mod-update-{}", target_version.id),
            ResourceKind::Mod,
            primary.url.clone(),
            active_target_path.clone(),
        )
        .with_checksums(checksums);
        if primary.size > 0 {
            job = job.with_size(primary.size);
        }

        let update_title_loc = LocalizedText::new(
            "tasks.title.update_mod",
            format!(
                "Update Mod {} {}",
                current.name, target_version.version_number
            ),
        )
        .with_param("name", current.name.clone())
        .with_param("version", target_version.version_number.clone());
        let options = DownloadOptions {
            instance_id: Some(inst.id),
            title: update_title_loc.fallback.clone(),
            title_i18n: Some(update_title_loc),
            resource_kind: ResourceKind::Mod,
            stage: TaskStage::DownloadingResources,
            fail_fast: true,
            ..DownloadOptions::default()
        };
        let report = self
            .downloader
            .download_batch(vec![job], options, CancellationToken::new(), None)
            .await?;
        if let Some(failed) = report.failed_jobs.first() {
            return Err(OreError::Validation(format!(
                "Failed to download mod update: {}",
                failed.error
            )));
        }

        // Preserve disabled status exactly like Modrinth `apply_content_update.rs`.
        let final_file_name = if !current.enabled {
            format!("{safe_filename}.disabled")
        } else {
            safe_filename.clone()
        };
        let final_path = mods_dir.join(&final_file_name);
        if final_path != active_target_path {
            if tokio::fs::try_exists(&final_path).await.unwrap_or(false) {
                let _ = tokio::fs::remove_file(&final_path).await;
            }
            tokio::fs::rename(&active_target_path, &final_path)
                .await
                .map_err(|err| {
                    OreError::Storage(StorageError::Io {
                        path: final_path.clone(),
                        message: err.to_string(),
                    })
                })?;
        }

        // Remove superseded JAR when filename changed.
        if final_file_name != current.file_name {
            let old_path = mods_dir.join(&current.file_name);
            if tokio::fs::try_exists(&old_path).await.unwrap_or(false)
                && let Err(err) = tokio::fs::remove_file(&old_path).await
            {
                debug!(path = %old_path.display(), error = %err, "Failed to clean up superseded mod JAR");
            }
            let _ = self
                .mod_deps
                .delete_by_file_name(inst.id, &current.file_name)
                .await;
        }

        // Persist updated platform record & required dependencies into SQLite.
        self.record_updated_mod_metadata(
            inst.id,
            current,
            provider_id,
            target_version,
            &final_file_name,
        )
        .await;

        // Parse the newly installed archive once and refresh stat + update caches.
        let parse_path = final_path.clone();
        let err_path = final_path.clone();
        let inspector = self.inspector.clone();
        let mut entry =
            tokio::task::spawn_blocking(move || inspector.inspect_mod_jar(&parse_path, None))
                .await
                .map_err(|err| {
                    OreError::Storage(StorageError::Io {
                        path: err_path,
                        message: format!("mod inspect worker failed: {err}"),
                    })
                })??;
        entry.provider = Some(provider_id.to_owned());
        entry.project_id = Some(target_version.project_id.clone());
        entry.version_id = Some(target_version.id.clone());
        if !target_version.version_number.trim().is_empty()
            && (entry.version == "unknown" || entry.version.is_empty())
        {
            entry.version = target_version.version_number.clone();
        }

        self.icons
            .resolve_icons(inst.id, mods_dir, std::slice::from_mut(&mut entry))
            .await;
        entry.update_version_id = None;
        entry.update_version_number = None;

        // Mark both old and new SHA-1 update cache entries as up-to-date.
        let clean_update = CachedModUpdateRecord {
            provider: Some(provider_id.to_owned()),
            update_version_id: None,
            update_version_number: None,
            target_version: None,
        };
        let loader_str = inst.loader_kind.as_str();
        write_update_cache(
            self.meta_cache.as_ref(),
            &entry.sha1,
            loader_str,
            &inst.game_version,
            &clean_update,
        )
        .await;

        // Refresh in-memory + SQLite stat cache in-place.
        if let Some((size_bytes, mtime_ns)) = file_stat_fingerprint(&final_path) {
            let new_key = mod_stat_cache_key(&final_file_name, size_bytes, mtime_ns);
            self.replace_stat_cache_entry(inst.id, &current.file_name, new_key, entry.clone())
                .await;
        }

        Ok(entry)
    }

    async fn record_updated_mod_metadata(
        &self,
        instance_id: Uuid,
        current: &InstalledMod,
        provider_id: &str,
        target_version: &MarketProjectVersion,
        final_file_name: &str,
    ) {
        let (_, network_allowed) = self.active_markets();
        let market = self.resolve_market_by_id(Some(provider_id));
        let resolved_provider = market
            .as_ref()
            .map(|m| m.provider_id().to_owned())
            .unwrap_or_else(|| provider_id.to_owned());
        let primary = select_primary_file(target_version);
        let record = InstalledModRecord {
            instance_id,
            provider: resolved_provider.clone(),
            project_id: target_version.project_id.clone(),
            project_slug: current.mod_id.clone(),
            project_title: current.name.clone(),
            content_kind: MarketContentKind::Mod,
            version_id: target_version.id.clone(),
            version_number: target_version.version_number.clone(),
            file_name: final_file_name.to_owned(),
            file_sha1: primary.and_then(|f| f.sha1.clone()),
            file_sha512: primary.and_then(|f| f.sha512.clone()),
            installed_as_dep: false,
            installed_at: Utc::now().to_rfc3339(),
        };

        let mut dep_ids = Vec::new();
        let mut seen = HashSet::new();
        for dep in &target_version.dependencies {
            if dep.dependency_type == MarketDependencyKind::Required
                && let Some(ref pid) = dep.project_id
                && !pid.eq_ignore_ascii_case(&target_version.project_id)
                && seen.insert(pid.clone())
            {
                dep_ids.push(pid.clone());
            }
        }

        let mut titles: HashMap<String, String> = HashMap::new();
        if network_allowed
            && !dep_ids.is_empty()
            && let Some(ref m) = market
            && let Ok(summaries) = m
                .get_projects_batch(&dep_ids, CancellationToken::new())
                .await
        {
            for s in summaries {
                titles.insert(s.id, s.title);
            }
        }

        let edges: Vec<InstalledModDependencyEdge> = target_version
            .dependencies
            .iter()
            .filter_map(|dep| {
                let dep_pid = dep.project_id.as_ref()?;
                if dep_pid.eq_ignore_ascii_case(&target_version.project_id) {
                    return None;
                }
                Some(InstalledModDependencyEdge {
                    instance_id,
                    provider: resolved_provider.clone(),
                    project_id: target_version.project_id.clone(),
                    dep_project_id: dep_pid.clone(),
                    dep_version_id: dep.version_id.clone(),
                    dep_project_title: dep
                        .project_title
                        .clone()
                        .or_else(|| titles.get(dep_pid).cloned()),
                    dep_file_name: dep.file_name.clone(),
                    dependency_type: dep.dependency_type,
                })
            })
            .collect();

        let _ = self
            .mod_deps
            .upsert_mod_with_dependencies(&record, &edges)
            .await;
    }
}

/// Modrinth's anti-false-positive update guard (`packages/app-lib/src/state/cache.rs`):
/// an upstream version counts as a real update only when BOTH its version ID differs from
/// the installed version ID AND its primary file SHA-1 differs from the installed archive SHA-1.
pub(crate) fn is_genuine_update(
    candidate: &MarketProjectVersion,
    installed_sha1: &str,
    installed_version_id: Option<&str>,
) -> bool {
    if installed_version_id.is_some_and(|vid| vid == candidate.id) {
        return false;
    }
    let Some(primary) = select_primary_file(candidate) else {
        return false;
    };
    if primary
        .sha1
        .as_deref()
        .is_some_and(|h| h.eq_ignore_ascii_case(installed_sha1))
    {
        return false;
    }
    true
}
