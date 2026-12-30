//! Per-instance local mod management use-case service (**L3**).
//!
//! Architecture inspired by Modrinth App (`packages/app-lib/src/state/instances/commands/`:
//! `sync_content_files.rs`, `check_content_updates.rs`, `apply_content_update.rs`,
//! GNU GPL v3.0-only):
//! - Two-tier `(normalized_name, size, mtime_ns)` stat cache so repeat scans & `.jar <-> .jar.disabled`
//!   toggles incur zero re-hashing and zero ZIP re-parsing;
//! - Per-instance async content lock preventing concurrent toggle / delete / update races;
//! - Batch Modrinth `POST /v2/version_files` metadata hydration & `POST /v2/version_files/update`
//!   update detection with 30-minute TTL caching and atomic single/bulk updates.

mod scanner;
mod updates;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use ore_domain::{
    InstalledMod, InstalledModDependencyEdge, InstalledModRecord, Instance, OreError, OreResult,
    StorageError,
};
use ore_ports::{
    ContentArchiveInspector, Downloader, InstanceRepository, MarketplaceProvider,
    MetaCacheRepository, ModDependencyRepository,
};
use parking_lot::{Mutex as SyncMutex, RwLock};
use uuid::Uuid;

use self::scanner::{file_stat_fingerprint, mod_stat_cache_key, scan_mods_dir_cached_blocking};
use crate::paths::AppPaths;
use crate::services::mod_icons::ModIconResolver;
use crate::services::mod_platform_cache::{read_instance_stat_cache, write_instance_stat_cache};

/// Validates that `file_name` is a single safe `.jar` or `.jar.disabled` filename
/// with zero path separators or traversal segments.
pub fn validate_mod_file_name(file_name: &str) -> OreResult<()> {
    let trimmed = file_name.trim();
    if trimmed.is_empty()
        || trimmed != file_name
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.starts_with('.')
    {
        return Err(OreError::Validation(format!(
            "Invalid mod file name: {file_name}"
        )));
    }
    if !(trimmed.ends_with(".jar") || trimmed.ends_with(".jar.disabled")) {
        return Err(OreError::Validation(format!(
            "Only .jar or .jar.disabled mod files are supported: {file_name}"
        )));
    }
    Ok(())
}

/// Computes the toggled filename between `.jar` (enabled) and `.jar.disabled` (disabled).
pub fn toggled_mod_file_name(file_name: &str, enabled: bool) -> OreResult<String> {
    validate_mod_file_name(file_name)?;
    let base = file_name
        .strip_suffix(".jar.disabled")
        .or_else(|| file_name.strip_suffix(".jar"))
        .ok_or_else(|| OreError::Validation(format!("Invalid mod file name: {file_name}")))?;
    if enabled {
        Ok(format!("{base}.jar"))
    } else {
        Ok(format!("{base}.jar.disabled"))
    }
}

type MarketProviderList = Vec<Arc<dyn MarketplaceProvider>>;

/// Orchestrates cached local mod scanning, instant toggling, importing, deletion,
/// and multi-platform (Modrinth SHA-1 + CurseForge Murmur2) batch update checking & application.
pub struct ModService {
    instances: Arc<dyn InstanceRepository>,
    mod_deps: Arc<dyn ModDependencyRepository>,
    meta_cache: Arc<dyn MetaCacheRepository>,
    markets: MarketProviderList,
    downloader: Arc<dyn Downloader>,
    inspector: Arc<dyn ContentArchiveInspector>,
    icons: ModIconResolver,
    paths: AppPaths,
    allow_platform_network: bool,
    markets_override: Arc<RwLock<Option<MarketProviderList>>>,
    stat_cache: Arc<RwLock<HashMap<Uuid, HashMap<String, InstalledMod>>>>,
    instance_locks: Arc<SyncMutex<HashMap<Uuid, Arc<tokio::sync::Mutex<()>>>>>,
}

impl ModService {
    /// Creates a new [`ModService`] backed by the given repositories, ordered marketplace providers,
    /// universal downloader, and directory layout.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        instances: Arc<dyn InstanceRepository>,
        mod_deps: Arc<dyn ModDependencyRepository>,
        meta_cache: Arc<dyn MetaCacheRepository>,
        markets: Vec<Arc<dyn MarketplaceProvider>>,
        downloader: Arc<dyn Downloader>,
        inspector: Arc<dyn ContentArchiveInspector>,
        paths: AppPaths,
        allow_platform_network: bool,
    ) -> Self {
        let icons = ModIconResolver::new(
            mod_deps.clone(),
            meta_cache.clone(),
            markets.clone(),
            downloader.clone(),
            inspector.clone(),
            paths.cache_dir.join("mod-icons"),
            allow_platform_network,
        );
        Self {
            instances,
            mod_deps,
            meta_cache,
            markets,
            downloader,
            inspector,
            icons,
            paths,
            allow_platform_network,
            markets_override: Arc::new(RwLock::new(None)),
            stat_cache: Arc::new(RwLock::new(HashMap::new())),
            instance_locks: Arc::new(SyncMutex::new(HashMap::new())),
        }
    }

    /// Test-only hook overriding the marketplace provider with a single stub for deterministic offline update checks.
    #[doc(hidden)]
    pub fn set_market_override_for_test(&self, provider: Option<Arc<dyn MarketplaceProvider>>) {
        *self.markets_override.write() = provider.map(|p| vec![p]);
    }

    /// Test-only hook overriding all marketplace providers (e.g. Modrinth + CurseForge).
    #[doc(hidden)]
    pub fn set_markets_override_for_test(
        &self,
        providers: Option<Vec<Arc<dyn MarketplaceProvider>>>,
    ) {
        *self.markets_override.write() = providers;
    }

    /// Test-only hook clearing in-memory file stat caches between isolated sessions.
    #[doc(hidden)]
    pub fn clear_stat_cache_for_test(&self) {
        self.stat_cache.write().clear();
    }

    pub(super) fn active_markets(&self) -> (Vec<Arc<dyn MarketplaceProvider>>, bool) {
        if let Some(ov) = self.markets_override.read().clone() {
            (ov, true)
        } else {
            (self.markets.clone(), self.allow_platform_network)
        }
    }

    pub(super) fn resolve_market_by_id(
        &self,
        provider_id: Option<&str>,
    ) -> Option<Arc<dyn MarketplaceProvider>> {
        let (markets, _) = self.active_markets();
        if let Some(pid) = provider_id.map(str::trim).filter(|s| !s.is_empty())
            && let Some(found) = markets
                .iter()
                .find(|m| m.provider_id().eq_ignore_ascii_case(pid))
        {
            return Some(found.clone());
        }
        markets.into_iter().next()
    }

    pub(super) fn instance_lock(&self, instance_id: Uuid) -> Arc<tokio::sync::Mutex<()>> {
        let mut guard = self.instance_locks.lock();
        guard
            .entry(instance_id)
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
            .clone()
    }

    pub(super) async fn load_instance(&self, instance_id: Uuid) -> OreResult<Instance> {
        self.instances
            .get(instance_id)
            .await?
            .ok_or_else(|| OreError::NotFound {
                entity: "instance",
                id: instance_id.to_string(),
            })
    }

    /// Returns persisted marketplace mod records and directed dependency edges from SQLite.
    pub async fn list_recorded_dependencies(
        &self,
        instance_id: Uuid,
    ) -> OreResult<(Vec<InstalledModRecord>, Vec<InstalledModDependencyEdge>)> {
        let records = self.mod_deps.list_mods(instance_id).await?;
        let edges = self.mod_deps.list_dependencies(instance_id).await?;
        Ok((records, edges))
    }

    /// Test-only helper seeding platform mod records and dependency edges into SQLite.
    #[doc(hidden)]
    pub async fn record_platform_dependencies_for_test(
        &self,
        record: &InstalledModRecord,
        edges: &[InstalledModDependencyEdge],
    ) -> OreResult<()> {
        self.mod_deps
            .upsert_mod_with_dependencies(record, edges)
            .await
    }

    async fn resolve_mods_dir(&self, instance_id: Uuid) -> OreResult<PathBuf> {
        let inst = self.load_instance(instance_id).await?;
        Ok(self.paths.instance_dir(&inst.slug).join("mods"))
    }

    /// Ensures `instances/<slug>/mods/` exists and returns its path.
    pub async fn ensure_mods_dir(&self, instance_id: Uuid) -> OreResult<PathBuf> {
        let dir = self.resolve_mods_dir(instance_id).await?;
        tokio::fs::create_dir_all(&dir).await.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: dir.clone(),
                message: err.to_string(),
            })
        })?;
        Ok(dir)
    }

    async fn load_or_hydrate_stat_cache(&self, instance_id: Uuid) -> HashMap<String, InstalledMod> {
        if let Some(cached) = self.stat_cache.read().get(&instance_id) {
            return cached.clone();
        }
        let persisted = read_instance_stat_cache(self.meta_cache.as_ref(), instance_id).await;
        self.stat_cache
            .write()
            .insert(instance_id, persisted.clone());
        persisted
    }

    async fn persist_stat_cache(&self, instance_id: Uuid, next: HashMap<String, InstalledMod>) {
        write_instance_stat_cache(self.meta_cache.as_ref(), instance_id, &next).await;
        self.stat_cache.write().insert(instance_id, next);
    }

    pub(super) async fn replace_stat_cache_entry(
        &self,
        instance_id: Uuid,
        removed_file_name: &str,
        new_key: String,
        entry: InstalledMod,
    ) {
        let old_norm = removed_file_name.trim_end_matches(".disabled");
        let mut cache = self.load_or_hydrate_stat_cache(instance_id).await;
        cache.retain(|_, v| v.file_name.trim_end_matches(".disabled") != old_norm);
        cache.insert(new_key, entry);
        self.persist_stat_cache(instance_id, cache).await;
    }

    /// Scans `instances/<slug>/mods/` using Modrinth-style `(normalized_name, size, mtime_ns)`
    /// stat caching + parallel JAR parsing for uncached files, hydrates platform dependencies/icons
    /// in a single batch call, and attaches any fresh cached update hints.
    pub async fn list_mods(&self, instance_id: Uuid) -> OreResult<Vec<InstalledMod>> {
        let inst = self.load_instance(instance_id).await?;
        let mods_dir = self.paths.instance_dir(&inst.slug).join("mods");
        let existing_cache = self.load_or_hydrate_stat_cache(instance_id).await;
        let mods_dir_scan = mods_dir.clone();
        let mods_dir_err = mods_dir.clone();

        let inspector = self.inspector.clone();
        let scan = tokio::task::spawn_blocking(move || {
            scan_mods_dir_cached_blocking(&mods_dir_scan, &existing_cache, inspector.as_ref())
        })
        .await
        .map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: mods_dir_err,
                message: format!("mod scan worker failed: {err}"),
            })
        })??;

        let mut mods = scan.mods;
        if scan.parsed_count > 0 {
            tracing::debug!(
                instance_id = %instance_id,
                parsed = scan.parsed_count,
                total = mods.len(),
                "Parsed uncached mod JAR archives into stat cache"
            );
        }
        if scan.cache_changed {
            self.persist_stat_cache(instance_id, scan.next_cache).await;
        }

        self.icons
            .resolve_icons(instance_id, &mods_dir, &mut mods)
            .await;
        self.attach_cached_updates(inst.loader_kind, &inst.game_version, &mut mods)
            .await;
        Ok(mods)
    }

    /// Toggles a mod between enabled (`*.jar`) and disabled (`*.jar.disabled`) via atomic rename.
    ///
    /// Reuses the toggle-invariant `(normalized_name, size, mtime_ns)` stat cache so toggling
    /// incurs zero re-hashing and zero ZIP re-parsing.
    pub async fn set_mod_enabled(
        &self,
        instance_id: Uuid,
        file_name: &str,
        enabled: bool,
    ) -> OreResult<InstalledMod> {
        let target_name = toggled_mod_file_name(file_name, enabled)?;
        let inst = self.load_instance(instance_id).await?;
        let mods_dir = self.paths.instance_dir(&inst.slug).join("mods");
        let lock = self.instance_lock(instance_id);
        let _guard = lock.lock().await;

        let src = mods_dir.join(file_name);
        let dst = mods_dir.join(&target_name);

        if !tokio::fs::try_exists(&src).await.unwrap_or(false) {
            return Err(OreError::NotFound {
                entity: "mod",
                id: file_name.to_owned(),
            });
        }

        if src != dst {
            if tokio::fs::try_exists(&dst).await.unwrap_or(false) {
                return Err(OreError::Validation(format!(
                    "Target file already exists; cannot toggle state: {target_name}"
                )));
            }
            tokio::fs::rename(&src, &dst).await.map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: dst.clone(),
                    message: err.to_string(),
                })
            })?;
            let _ = self
                .mod_deps
                .rename_mod_file(instance_id, file_name, &target_name)
                .await;
        }

        // Fast path: stat cache key strips `.disabled`, so rename hits 100% with zero disk hash/ZIP parse.
        let mut entry = if let Some((size_bytes, mtime_ns)) = file_stat_fingerprint(&dst) {
            let key = mod_stat_cache_key(&target_name, size_bytes, mtime_ns);
            let mut cache = self.load_or_hydrate_stat_cache(instance_id).await;
            if let Some(cached) = cache.get_mut(&key) {
                cached.file_name = target_name.clone();
                cached.enabled = enabled;
                let cloned = cached.clone();
                self.stat_cache.write().insert(instance_id, cache);
                Some(cloned)
            } else {
                None
            }
        } else {
            None
        };

        if entry.is_none() {
            let dst_err = dst.clone();
            let dst_parse = dst.clone();
            let inspector = self.inspector.clone();
            let parsed =
                tokio::task::spawn_blocking(move || inspector.inspect_mod_jar(&dst_parse, None))
                    .await
                    .map_err(|err| {
                        OreError::Storage(StorageError::Io {
                            path: dst_err,
                            message: format!("mod inspect worker failed: {err}"),
                        })
                    })??;
            if let Some((size_bytes, mtime_ns)) = file_stat_fingerprint(&dst) {
                let key = mod_stat_cache_key(&target_name, size_bytes, mtime_ns);
                self.replace_stat_cache_entry(instance_id, file_name, key, parsed.clone())
                    .await;
            }
            entry = Some(parsed);
        }

        let mut item = entry.ok_or(OreError::NotFound {
            entity: "mod",
            id: target_name,
        })?;
        self.icons
            .resolve_icons(instance_id, &mods_dir, std::slice::from_mut(&mut item))
            .await;
        self.attach_cached_updates(
            inst.loader_kind,
            &inst.game_version,
            std::slice::from_mut(&mut item),
        )
        .await;
        Ok(item)
    }

    /// Deletes a mod archive from `instances/<slug>/mods/` and evicts its stat cache entry.
    pub async fn delete_mod(&self, instance_id: Uuid, file_name: &str) -> OreResult<bool> {
        validate_mod_file_name(file_name)?;
        let mods_dir = self.resolve_mods_dir(instance_id).await?;
        let lock = self.instance_lock(instance_id);
        let _guard = lock.lock().await;

        let target = mods_dir.join(file_name);
        if !tokio::fs::try_exists(&target).await.unwrap_or(false) {
            return Ok(false);
        }
        tokio::fs::remove_file(&target).await.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: target.clone(),
                message: err.to_string(),
            })
        })?;
        let _ = self
            .mod_deps
            .delete_by_file_name(instance_id, file_name)
            .await;

        let norm = file_name.trim_end_matches(".disabled");
        let mut cache = self.load_or_hydrate_stat_cache(instance_id).await;
        let before = cache.len();
        cache.retain(|_, v| v.file_name.trim_end_matches(".disabled") != norm);
        if cache.len() != before {
            self.persist_stat_cache(instance_id, cache).await;
        }
        Ok(true)
    }

    /// Atomically copies one or more local `.jar` files into `instances/<slug>/mods/`.
    pub async fn import_mods(
        &self,
        instance_id: Uuid,
        source_paths: &[PathBuf],
    ) -> OreResult<Vec<InstalledMod>> {
        let inst = self.load_instance(instance_id).await?;
        let mods_dir = self.ensure_mods_dir(instance_id).await?;
        let lock = self.instance_lock(instance_id);
        let _guard = lock.lock().await;

        let mut imported = Vec::new();
        let mut cache = self.load_or_hydrate_stat_cache(instance_id).await;

        for source in source_paths {
            let raw_name = source.file_name().and_then(|n| n.to_str()).ok_or_else(|| {
                OreError::Validation(format!("Invalid source file path: {}", source.display()))
            })?;
            validate_mod_file_name(raw_name)?;

            let target = mods_dir.join(raw_name);
            let tmp = mods_dir.join(format!("{raw_name}.part.{}", Uuid::new_v4()));
            tokio::fs::copy(source, &tmp).await.map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: tmp.clone(),
                    message: err.to_string(),
                })
            })?;
            tokio::fs::rename(&tmp, &target).await.map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: target.clone(),
                    message: err.to_string(),
                })
            })?;

            let target_clone = target.clone();
            let target_err = target.clone();
            let inspector = self.inspector.clone();
            let entry =
                tokio::task::spawn_blocking(move || inspector.inspect_mod_jar(&target_clone, None))
                    .await
                    .map_err(|err| {
                        OreError::Storage(StorageError::Io {
                            path: target_err,
                            message: format!("mod inspect worker failed: {err}"),
                        })
                    })??;
            if let Some((size_bytes, mtime_ns)) = file_stat_fingerprint(&target) {
                let key = mod_stat_cache_key(raw_name, size_bytes, mtime_ns);
                cache.insert(key, entry.clone());
            }
            imported.push(entry);
        }

        if !imported.is_empty() {
            self.persist_stat_cache(instance_id, cache).await;
        }
        self.icons
            .resolve_icons(instance_id, &mods_dir, &mut imported)
            .await;
        self.attach_cached_updates(inst.loader_kind, &inst.game_version, &mut imported)
            .await;
        Ok(imported)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::fs::File;
    use std::io::Write;

    use ore_domain::{MarketProjectVersion, MarketVersionFile};

    use super::scanner::scan_mods_dir_cached_blocking;
    use super::updates::is_genuine_update;
    use super::*;

    fn write_test_jar(path: &std::path::Path, mod_id: &str, version: &str) -> std::io::Result<()> {
        let mut writer = zip::ZipWriter::new(File::create(path)?);
        let opts = zip::write::SimpleFileOptions::default();
        writer.start_file("fabric.mod.json", opts)?;
        write!(
            writer,
            r#"{{"id":"{mod_id}","name":"{mod_id}","version":"{version}"}}"#
        )?;
        writer.finish()?;
        Ok(())
    }

    #[test]
    fn validates_and_toggles_mod_filenames_safely() -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(
            toggled_mod_file_name("sodium-0.6.5.jar", false)?,
            "sodium-0.6.5.jar.disabled"
        );
        assert_eq!(
            toggled_mod_file_name("sodium-0.6.5.jar.disabled", true)?,
            "sodium-0.6.5.jar"
        );
        assert!(validate_mod_file_name("../evil.jar").is_err());
        assert!(validate_mod_file_name("readme.txt").is_err());
        Ok(())
    }

    #[test]
    fn stat_cache_avoids_reparsing_on_repeat_scan_and_toggle()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("ore-mod-stat-cache-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir)?;
        let jar_path = dir.join("sodium-0.6.5.jar");
        write_test_jar(&jar_path, "sodium", "0.6.5")?;

        let inspector = ore_edition_java::JavaContentArchiveInspector;
        let first = scan_mods_dir_cached_blocking(&dir, &HashMap::new(), &inspector)?;
        assert_eq!(first.parsed_count, 1);
        assert_eq!(first.mods.len(), 1);
        assert!(first.mods[0].enabled);

        // Repeat scan must hit 100% cache with zero JAR parses.
        let second = scan_mods_dir_cached_blocking(&dir, &first.next_cache, &inspector)?;
        assert_eq!(second.parsed_count, 0);
        assert_eq!(second.mods[0].sha1, first.mods[0].sha1);

        // Renaming `.jar -> .jar.disabled` must still hit 100% cache with zero JAR parses!
        let disabled_path = dir.join("sodium-0.6.5.jar.disabled");
        std::fs::rename(&jar_path, &disabled_path)?;
        let third = scan_mods_dir_cached_blocking(&dir, &second.next_cache, &inspector)?;
        assert_eq!(third.parsed_count, 0);
        assert!(!third.mods[0].enabled);
        assert_eq!(third.mods[0].file_name, "sodium-0.6.5.jar.disabled");
        assert_eq!(third.mods[0].sha1, first.mods[0].sha1);

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn update_guard_ignores_same_version_and_same_sha1_false_positives() {
        let make_ver = |id: &str, sha1: &str| MarketProjectVersion {
            id: id.to_owned(),
            project_id: "AANobbMI".to_owned(),
            name: "Sodium".to_owned(),
            version_number: "0.6.13".to_owned(),
            version_type: "release".to_owned(),
            date_published: "2026-01-01T00:00:00Z".to_owned(),
            downloads: 100,
            loaders: vec!["neoforge".to_owned()],
            game_versions: vec!["1.21.4".to_owned()],
            files: vec![MarketVersionFile {
                url: "https://cdn.example/sodium.jar".to_owned(),
                filename: "sodium-0.6.13.jar".to_owned(),
                primary: true,
                size: 1024,
                sha1: Some(sha1.to_owned()),
                sha512: None,
                fallback_webpage_url: None,
            }],
            dependencies: Vec::new(),
        };

        let same_vid = make_ver("ver-1", "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
        assert!(!is_genuine_update(
            &same_vid,
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            Some("ver-1")
        ));

        let same_hash = make_ver("ver-2", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        assert!(!is_genuine_update(
            &same_hash,
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            Some("ver-1")
        ));

        let genuine = make_ver("ver-2", "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
        assert!(is_genuine_update(
            &genuine,
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            Some("ver-1")
        ));
    }
}
