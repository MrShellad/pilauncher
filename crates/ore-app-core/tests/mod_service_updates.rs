//! Integration tests verifying Modrinth-inspired `ModService` optimizations:
//! 1. Single-call batch SHA-1 lookup (`lookup_versions_by_sha1_batch`) for mod hydration;
//! 2. Batch update detection (`check_updates_by_sha1_batch`), 30-min cache reuse, and same-SHA-1
//!    false-positive suppression;
//! 3. Single & bulk update application that downloads new JARs, removes superseded JARs,
//!    preserves `.jar.disabled` status on disabled mods, and updates SQLite dependency records.

use std::collections::HashMap;
use std::error::Error;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

use async_trait::async_trait;
use chrono::Utc;
use ore_app_core::paths::AppPaths;
use ore_app_core::services::mod_service::ModService;
use ore_domain::{
    DownloadSettings, EditionInstanceConfig, GameEdition, InstalledModDependencyEdge,
    InstalledModRecord, Instance, InstanceStatus, JavaInstanceConfig, MarketCategory,
    MarketContentKind, MarketDependencyKind, MarketEnvironment, MarketProjectDetail,
    MarketProjectSummary, MarketProjectVersion, MarketSearchQuery, MarketSearchResult,
    MarketVersionDependency, MarketVersionFile, ModLoaderKind, OreError, OreResult,
};
use ore_edition_java::inspect_mod_jar_blocking;
use ore_ports::{
    ConnectivityProbeReport, ConnectivityProbeRequest, DownloadJob, DownloadOptions, DownloadPlan,
    DownloadReport, Downloader, FetchRequest, FetchResponse, InstanceRepository,
    MarketplaceProvider, MetaCacheEntry, MetaCacheRepository, ModDependencyRepository,
    ProgressCallback,
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

fn build_jar_bytes(
    mod_id: &str,
    display_name: &str,
    version: &str,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut cursor);
        let opts = zip::write::SimpleFileOptions::default();
        writer.start_file("META-INF/neoforge.mods.toml", opts)?;
        write!(
            writer,
            r#"
[[mods]]
modId="{mod_id}"
displayName="{display_name}"
version="{version}"
"#
        )?;
        writer.finish()?;
    }
    Ok(cursor.into_inner())
}

fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut f = File::create(path)?;
    f.write_all(bytes)?;
    Ok(())
}

struct SingleInstanceRepo(Instance);

#[async_trait]
impl InstanceRepository for SingleInstanceRepo {
    async fn list(&self) -> OreResult<Vec<Instance>> {
        Ok(vec![self.0.clone()])
    }
    async fn get(&self, id: Uuid) -> OreResult<Option<Instance>> {
        Ok((self.0.id == id).then(|| self.0.clone()))
    }
    async fn upsert(&self, _instance: &Instance) -> OreResult<()> {
        Ok(())
    }
    async fn update_status(&self, _id: Uuid, _status: InstanceStatus) -> OreResult<()> {
        Ok(())
    }
    async fn add_play_time(
        &self,
        _id: Uuid,
        _delta_secs: u64,
        _played_at: chrono::DateTime<Utc>,
    ) -> OreResult<()> {
        Ok(())
    }
    async fn delete(&self, _id: Uuid) -> OreResult<bool> {
        Ok(false)
    }
}

struct MemMetaCache(Mutex<HashMap<String, MetaCacheEntry>>);

#[async_trait]
impl MetaCacheRepository for MemMetaCache {
    async fn get(&self, cache_key: &str) -> OreResult<Option<MetaCacheEntry>> {
        Ok(self
            .0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(cache_key)
            .cloned())
    }
    async fn put(&self, entry: &MetaCacheEntry) -> OreResult<()> {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(entry.cache_key.clone(), entry.clone());
        Ok(())
    }
    async fn count(&self) -> OreResult<u64> {
        Ok(self.0.lock().unwrap_or_else(|e| e.into_inner()).len() as u64)
    }
    async fn clear(&self) -> OreResult<u64> {
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let len = g.len() as u64;
        g.clear();
        Ok(len)
    }
}

struct MemModDeps {
    records: Mutex<Vec<InstalledModRecord>>,
    edges: Mutex<Vec<InstalledModDependencyEdge>>,
}

#[async_trait]
impl ModDependencyRepository for MemModDeps {
    async fn upsert_mod_with_dependencies(
        &self,
        record: &InstalledModRecord,
        dependencies: &[InstalledModDependencyEdge],
    ) -> OreResult<()> {
        let mut recs = self.records.lock().unwrap_or_else(|e| e.into_inner());
        recs.retain(|r| {
            !(r.instance_id == record.instance_id && r.project_id == record.project_id)
        });
        recs.push(record.clone());
        let mut eds = self.edges.lock().unwrap_or_else(|e| e.into_inner());
        eds.retain(|e| !(e.instance_id == record.instance_id && e.project_id == record.project_id));
        eds.extend(dependencies.iter().cloned());
        Ok(())
    }
    async fn list_mods(&self, instance_id: Uuid) -> OreResult<Vec<InstalledModRecord>> {
        Ok(self
            .records
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|r| r.instance_id == instance_id)
            .cloned()
            .collect())
    }
    async fn list_dependencies(
        &self,
        instance_id: Uuid,
    ) -> OreResult<Vec<InstalledModDependencyEdge>> {
        Ok(self
            .edges
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|e| e.instance_id == instance_id)
            .cloned()
            .collect())
    }
    async fn rename_mod_file(
        &self,
        instance_id: Uuid,
        old_file_name: &str,
        new_file_name: &str,
    ) -> OreResult<()> {
        let mut recs = self.records.lock().unwrap_or_else(|e| e.into_inner());
        for r in recs.iter_mut() {
            if r.instance_id == instance_id && r.file_name == old_file_name {
                r.file_name = new_file_name.to_owned();
            }
        }
        Ok(())
    }
    async fn delete_by_file_name(&self, instance_id: Uuid, file_name: &str) -> OreResult<bool> {
        let mut recs = self.records.lock().unwrap_or_else(|e| e.into_inner());
        let before = recs.len();
        recs.retain(|r| !(r.instance_id == instance_id && r.file_name == file_name));
        Ok(recs.len() != before)
    }
}

struct StubDownloader {
    url_payloads: HashMap<String, Vec<u8>>,
}

#[async_trait]
impl Downloader for StubDownloader {
    async fn download_batch(
        &self,
        jobs: Vec<DownloadJob>,
        _options: DownloadOptions,
        _cancel: CancellationToken,
        _on_progress: Option<ProgressCallback>,
    ) -> OreResult<DownloadReport> {
        let mut downloaded_files = 0;
        for job in jobs {
            let bytes = self.url_payloads.get(&job.url).ok_or_else(|| {
                OreError::Validation(format!("unexpected test download url: {}", job.url))
            })?;
            if let Some(parent) = job.dest_path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|err| OreError::Validation(format!("mkdir failed: {err}")))?;
            }
            std::fs::write(&job.dest_path, bytes)
                .map_err(|err| OreError::Validation(format!("write failed: {err}")))?;
            downloaded_files += 1;
        }
        Ok(DownloadReport {
            downloaded_files,
            ..DownloadReport::default()
        })
    }
    async fn download_plan(
        &self,
        _plan: DownloadPlan,
        _cancel: CancellationToken,
        _on_progress: Option<ProgressCallback>,
    ) -> OreResult<DownloadReport> {
        Ok(DownloadReport::default())
    }
    async fn fetch_bytes(
        &self,
        request: FetchRequest,
        _cancel: CancellationToken,
    ) -> OreResult<FetchResponse> {
        Ok(FetchResponse {
            resolved_url: request.url,
            status: 404,
            etag: None,
            content_type: None,
            body: Vec::new(),
        })
    }
    fn reconfigure(&self, _settings: &DownloadSettings) -> OreResult<()> {
        Ok(())
    }
    async fn probe_connectivity(
        &self,
        _settings: &DownloadSettings,
        _request: ConnectivityProbeRequest,
        _cancel: CancellationToken,
    ) -> OreResult<ConnectivityProbeReport> {
        Err(OreError::Validation("unused".to_owned()))
    }
}

struct MockUpdateMarket {
    lookup_map: HashMap<String, MarketProjectVersion>,
    update_map: HashMap<String, MarketProjectVersion>,
    batch_lookup_calls: AtomicUsize,
    batch_update_calls: AtomicUsize,
}

#[async_trait]
impl MarketplaceProvider for MockUpdateMarket {
    fn provider_id(&self) -> &'static str {
        "modrinth"
    }
    async fn list_categories(&self, _cancel: CancellationToken) -> OreResult<Vec<MarketCategory>> {
        Ok(Vec::new())
    }
    async fn search(
        &self,
        _query: &MarketSearchQuery,
        _cancel: CancellationToken,
    ) -> OreResult<MarketSearchResult> {
        Ok(MarketSearchResult {
            hits: Vec::new(),
            offset: 0,
            limit: 20,
            total_hits: 0,
        })
    }
    async fn get_project(
        &self,
        id_or_slug: &str,
        _cancel: CancellationToken,
    ) -> OreResult<MarketProjectDetail> {
        Err(OreError::NotFound {
            entity: "project",
            id: id_or_slug.to_owned(),
        })
    }
    async fn list_versions(
        &self,
        _id_or_slug: &str,
        _loaders: &[String],
        _game_versions: &[String],
        _cancel: CancellationToken,
    ) -> OreResult<Vec<MarketProjectVersion>> {
        Ok(Vec::new())
    }
    async fn get_projects_batch(
        &self,
        ids: &[String],
        _cancel: CancellationToken,
    ) -> OreResult<Vec<MarketProjectSummary>> {
        Ok(ids
            .iter()
            .map(|id| MarketProjectSummary {
                id: id.clone(),
                slug: id.to_ascii_lowercase(),
                title: format!("Project {id}"),
                description: String::new(),
                author: String::new(),
                icon_url: None,
                kind: MarketContentKind::Mod,
                categories: Vec::new(),
                loaders: vec!["neoforge".to_owned()],
                game_versions: vec!["1.21.4".to_owned()],
                environment: MarketEnvironment::Client,
                downloads: 100,
                follows: 10,
                date_modified: String::new(),
            })
            .collect())
    }
    async fn lookup_version_by_sha1(
        &self,
        _sha1: &str,
        _cancel: CancellationToken,
    ) -> OreResult<Option<MarketProjectVersion>> {
        Ok(None)
    }
    async fn lookup_versions_by_sha1_batch(
        &self,
        hashes: &[String],
        _cancel: CancellationToken,
    ) -> OreResult<HashMap<String, MarketProjectVersion>> {
        self.batch_lookup_calls.fetch_add(1, Ordering::SeqCst);
        let mut out = HashMap::new();
        for h in hashes {
            let lower = h.to_ascii_lowercase();
            if let Some(v) = self.lookup_map.get(&lower) {
                out.insert(lower, v.clone());
            }
        }
        Ok(out)
    }
    async fn check_updates_by_sha1_batch(
        &self,
        hashes: &[String],
        _loaders: &[String],
        _game_versions: &[String],
        _cancel: CancellationToken,
    ) -> OreResult<HashMap<String, MarketProjectVersion>> {
        self.batch_update_calls.fetch_add(1, Ordering::SeqCst);
        let mut out = HashMap::new();
        for h in hashes {
            let lower = h.to_ascii_lowercase();
            if let Some(v) = self.update_map.get(&lower) {
                out.insert(lower, v.clone());
            }
        }
        Ok(out)
    }
}

#[tokio::test]
async fn batch_hydrates_checks_caches_and_applies_updates_preserving_disabled_state()
-> Result<(), Box<dyn Error>> {
    let root = std::env::temp_dir().join(format!("ore-mod-updates-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(root.clone());
    let inst_id = Uuid::new_v4();
    let now = Utc::now();
    let instance = Instance {
        id: inst_id,
        slug: "test-neoforge".to_owned(),
        name: "Test NeoForge".to_owned(),
        edition: GameEdition::Java,
        game_version: "1.21.4".to_owned(),
        loader_kind: ModLoaderKind::NeoForge,
        loader_version: Some("21.4.123-beta".to_owned()),
        icon_ref: None,
        status: InstanceStatus::Ready,
        edition_config: EditionInstanceConfig::Java(JavaInstanceConfig::default()),
        total_play_secs: 0,
        last_played_at: None,
        created_at: now,
        updated_at: now,
    };
    let mods_dir = paths.instance_dir(&instance.slug).join("mods");
    std::fs::create_dir_all(&mods_dir)?;

    let sodium_old_path = mods_dir.join("sodium-0.6.5.jar");
    let iris_old_path = mods_dir.join("iris-1.8.4.jar.disabled");
    write_bytes(
        &sodium_old_path,
        &build_jar_bytes("sodium", "Sodium", "0.6.5")?,
    )?;
    write_bytes(
        &iris_old_path,
        &build_jar_bytes("iris", "Iris Shaders", "1.8.4")?,
    )?;

    let sodium_old = inspect_mod_jar_blocking(&sodium_old_path, None)?;
    let iris_old = inspect_mod_jar_blocking(&iris_old_path, None)?;

    let sodium_new_bytes = build_jar_bytes("sodium", "Sodium", "0.6.13")?;
    let iris_new_bytes = build_jar_bytes("iris", "Iris Shaders", "1.8.9")?;
    let tmp_s = root.join("tmp-s.jar");
    let tmp_i = root.join("tmp-i.jar");
    write_bytes(&tmp_s, &sodium_new_bytes)?;
    write_bytes(&tmp_i, &iris_new_bytes)?;
    let sodium_new_sha1 = inspect_mod_jar_blocking(&tmp_s, None)?.sha1;
    let iris_new_sha1 = inspect_mod_jar_blocking(&tmp_i, None)?.sha1;

    let mut lookup_map = HashMap::new();
    lookup_map.insert(
        sodium_old.sha1.clone(),
        MarketProjectVersion {
            id: "ver-sodium-old".to_owned(),
            project_id: "AANobbMI".to_owned(),
            name: "Sodium 0.6.5".to_owned(),
            version_number: "0.6.5".to_owned(),
            version_type: "release".to_owned(),
            date_published: "2026-01-01T00:00:00Z".to_owned(),
            downloads: 1000,
            loaders: vec!["neoforge".to_owned()],
            game_versions: vec!["1.21.4".to_owned()],
            files: Vec::new(),
            dependencies: Vec::new(),
        },
    );
    lookup_map.insert(
        iris_old.sha1.clone(),
        MarketProjectVersion {
            id: "ver-iris-old".to_owned(),
            project_id: "YL57xq9U".to_owned(),
            name: "Iris 1.8.4".to_owned(),
            version_number: "1.8.4".to_owned(),
            version_type: "release".to_owned(),
            date_published: "2026-01-01T00:00:00Z".to_owned(),
            downloads: 1000,
            loaders: vec!["neoforge".to_owned()],
            game_versions: vec!["1.21.4".to_owned()],
            files: Vec::new(),
            dependencies: Vec::new(),
        },
    );

    let mut update_map = HashMap::new();
    update_map.insert(
        sodium_old.sha1.clone(),
        MarketProjectVersion {
            id: "ver-sodium-new".to_owned(),
            project_id: "AANobbMI".to_owned(),
            name: "Sodium 0.6.13".to_owned(),
            version_number: "0.6.13".to_owned(),
            version_type: "release".to_owned(),
            date_published: "2026-02-01T00:00:00Z".to_owned(),
            downloads: 2000,
            loaders: vec!["neoforge".to_owned()],
            game_versions: vec!["1.21.4".to_owned()],
            files: vec![MarketVersionFile {
                url: "https://cdn.example/sodium-0.6.13.jar".to_owned(),
                filename: "sodium-0.6.13.jar".to_owned(),
                primary: true,
                size: sodium_new_bytes.len() as u64,
                sha1: Some(sodium_new_sha1),
                sha512: None,
                fallback_webpage_url: None,
            }],
            dependencies: Vec::new(),
        },
    );
    update_map.insert(
        iris_old.sha1.clone(),
        MarketProjectVersion {
            id: "ver-iris-new".to_owned(),
            project_id: "YL57xq9U".to_owned(),
            name: "Iris 1.8.9".to_owned(),
            version_number: "1.8.9".to_owned(),
            version_type: "release".to_owned(),
            date_published: "2026-02-01T00:00:00Z".to_owned(),
            downloads: 2000,
            loaders: vec!["neoforge".to_owned()],
            game_versions: vec!["1.21.4".to_owned()],
            files: vec![MarketVersionFile {
                url: "https://cdn.example/iris-1.8.9.jar".to_owned(),
                filename: "iris-1.8.9.jar".to_owned(),
                primary: true,
                size: iris_new_bytes.len() as u64,
                sha1: Some(iris_new_sha1),
                sha512: None,
                fallback_webpage_url: None,
            }],
            dependencies: vec![MarketVersionDependency {
                project_id: Some("AANobbMI".to_owned()),
                version_id: None,
                dependency_type: MarketDependencyKind::Required,
                file_name: None,
                project_title: Some("Sodium".to_owned()),
            }],
        },
    );

    let market = Arc::new(MockUpdateMarket {
        lookup_map,
        update_map,
        batch_lookup_calls: AtomicUsize::new(0),
        batch_update_calls: AtomicUsize::new(0),
    });
    let mut url_payloads = HashMap::new();
    url_payloads.insert(
        "https://cdn.example/sodium-0.6.13.jar".to_owned(),
        sodium_new_bytes,
    );
    url_payloads.insert(
        "https://cdn.example/iris-1.8.9.jar".to_owned(),
        iris_new_bytes,
    );

    let mod_deps = Arc::new(MemModDeps {
        records: Mutex::new(Vec::new()),
        edges: Mutex::new(Vec::new()),
    });
    let service = ModService::new(
        Arc::new(SingleInstanceRepo(instance)),
        mod_deps.clone(),
        Arc::new(MemMetaCache(Mutex::new(HashMap::new()))),
        vec![market.clone()],
        Arc::new(StubDownloader { url_payloads }),
        Arc::new(ore_edition_java::JavaContentArchiveInspector),
        paths,
        true,
    );

    // 1. Initial list hydrates BOTH mods in ONE batch `POST /v2/version_files` call.
    let listed = service.list_mods(inst_id).await?;
    assert_eq!(listed.len(), 2);
    assert_eq!(market.batch_lookup_calls.load(Ordering::SeqCst), 1);

    // 2. Batch update check hits ONE `POST /v2/version_files/update` call and caches 30m.
    let checked = service.check_mod_updates(inst_id, false).await?;
    assert_eq!(checked.checked_count, 2);
    assert_eq!(checked.updatable_count, 2);
    assert_eq!(market.batch_update_calls.load(Ordering::SeqCst), 1);

    // Non-forced repeat check reuses 30-min cache with 0 network calls.
    let cached_check = service.check_mod_updates(inst_id, false).await?;
    assert_eq!(cached_check.updatable_count, 2);
    assert_eq!(market.batch_update_calls.load(Ordering::SeqCst), 1);

    // 3. Bulk update upgrades enabled Sodium -> `.jar` AND disabled Iris -> `.jar.disabled`,
    //    deletes superseded old JARs, and writes updated SQLite records + dependencies.
    let applied = service.update_all_mods(inst_id).await?;
    assert_eq!(applied.updated_count, 2);
    assert_eq!(applied.failed_count, 0);
    assert!(!sodium_old_path.exists());
    assert!(!iris_old_path.exists());
    assert!(mods_dir.join("sodium-0.6.13.jar").is_file());
    assert!(mods_dir.join("iris-1.8.9.jar.disabled").is_file());

    let after = service.list_mods(inst_id).await?;
    let sodium_after = after
        .iter()
        .find(|m| m.mod_id == "sodium")
        .ok_or("missing upgraded sodium")?;
    let iris_after = after
        .iter()
        .find(|m| m.mod_id == "iris")
        .ok_or("missing upgraded iris")?;
    assert_eq!(sodium_after.version, "0.6.13");
    assert!(sodium_after.enabled);
    assert!(sodium_after.update_version_id.is_none());
    assert_eq!(iris_after.version, "1.8.9");
    assert!(!iris_after.enabled);
    assert!(iris_after.update_version_id.is_none());

    let (recs, edges) = service.list_recorded_dependencies(inst_id).await?;
    assert_eq!(recs.len(), 2);
    assert!(
        edges
            .iter()
            .any(|e| e.project_id == "YL57xq9U" && e.dep_project_id == "AANobbMI")
    );

    let _ = std::fs::remove_dir_all(&root);
    Ok(())
}

struct MockCurseForgeMarket {
    fp_lookup: HashMap<u32, MarketProjectVersion>,
    fp_updates: HashMap<u32, MarketProjectVersion>,
    fp_lookup_calls: AtomicUsize,
    fp_update_calls: AtomicUsize,
}

#[async_trait]
impl MarketplaceProvider for MockCurseForgeMarket {
    fn provider_id(&self) -> &'static str {
        "curseforge"
    }

    async fn list_categories(&self, _cancel: CancellationToken) -> OreResult<Vec<MarketCategory>> {
        Ok(Vec::new())
    }

    async fn search(
        &self,
        _query: &MarketSearchQuery,
        _cancel: CancellationToken,
    ) -> OreResult<MarketSearchResult> {
        Ok(MarketSearchResult {
            hits: Vec::new(),
            offset: 0,
            limit: 20,
            total_hits: 0,
        })
    }

    async fn get_project(
        &self,
        id_or_slug: &str,
        _cancel: CancellationToken,
    ) -> OreResult<MarketProjectDetail> {
        Err(OreError::NotFound {
            entity: "curseforge_project",
            id: id_or_slug.to_owned(),
        })
    }

    async fn list_versions(
        &self,
        _id_or_slug: &str,
        _loaders: &[String],
        _game_versions: &[String],
        _cancel: CancellationToken,
    ) -> OreResult<Vec<MarketProjectVersion>> {
        Ok(Vec::new())
    }

    async fn get_projects_batch(
        &self,
        ids: &[String],
        _cancel: CancellationToken,
    ) -> OreResult<Vec<MarketProjectSummary>> {
        Ok(ids
            .iter()
            .map(|id| MarketProjectSummary {
                id: id.clone(),
                slug: format!("cf-{id}"),
                title: format!("CF Mod {id}"),
                description: String::new(),
                author: "cf-author".to_owned(),
                icon_url: None,
                kind: MarketContentKind::Mod,
                categories: Vec::new(),
                loaders: vec!["neoforge".to_owned()],
                game_versions: vec!["1.21.4".to_owned()],
                environment: MarketEnvironment::Both,
                downloads: 5000,
                follows: 100,
                date_modified: "2026-02-01T00:00:00Z".to_owned(),
            })
            .collect())
    }

    async fn lookup_version_by_sha1(
        &self,
        _sha1: &str,
        _cancel: CancellationToken,
    ) -> OreResult<Option<MarketProjectVersion>> {
        Ok(None)
    }

    async fn lookup_versions_by_fingerprints_batch(
        &self,
        fingerprints: &[u32],
        _cancel: CancellationToken,
    ) -> OreResult<HashMap<u32, MarketProjectVersion>> {
        self.fp_lookup_calls.fetch_add(1, Ordering::SeqCst);
        let mut out = HashMap::new();
        for &fp in fingerprints {
            if let Some(ver) = self.fp_lookup.get(&fp) {
                out.insert(fp, ver.clone());
            }
        }
        Ok(out)
    }

    async fn check_updates_by_fingerprints_batch(
        &self,
        fingerprints: &[u32],
        _loaders: &[String],
        _game_versions: &[String],
        _cancel: CancellationToken,
    ) -> OreResult<HashMap<u32, MarketProjectVersion>> {
        self.fp_update_calls.fetch_add(1, Ordering::SeqCst);
        let mut out = HashMap::new();
        for &fp in fingerprints {
            if let Some(ver) = self.fp_updates.get(&fp) {
                out.insert(fp, ver.clone());
            }
        }
        Ok(out)
    }
}

#[tokio::test]
async fn curseforge_murmur2_fingerprint_hydrates_and_updates_mods() -> Result<(), Box<dyn Error>> {
    let root = std::env::temp_dir().join(format!("ore-cf-mod-updates-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(&root);
    let inst_id = Uuid::new_v4();
    let instance = Instance {
        id: inst_id,
        slug: "cf-test-pack".to_owned(),
        name: "CurseForge 测试服".to_owned(),
        edition: GameEdition::Java,
        game_version: "1.21.4".to_owned(),
        loader_kind: ModLoaderKind::NeoForge,
        loader_version: Some("21.4.100".to_owned()),
        icon_ref: None,
        status: InstanceStatus::Ready,
        edition_config: EditionInstanceConfig::Java(JavaInstanceConfig::default()),
        total_play_secs: 0,
        last_played_at: None,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    };

    let mods_dir = paths.instance_dir(&instance.slug).join("mods");
    std::fs::create_dir_all(&mods_dir)?;

    let jei_old_bytes = build_jar_bytes("jei", "JEI", "19.20.0")?;
    let jei_old_path = mods_dir.join("jei-19.20.0.jar");
    File::create(&jei_old_path)?.write_all(&jei_old_bytes)?;
    let jei_old = inspect_mod_jar_blocking(&jei_old_path, None)?;
    let jei_fp = jei_old
        .curseforge_fingerprint
        .ok_or("expected Murmur2 fingerprint on local JAR")?;

    let jei_new_bytes = build_jar_bytes("jei", "JEI", "19.21.0")?;
    let tmp_new = root.join("jei-new.jar");
    File::create(&tmp_new)?.write_all(&jei_new_bytes)?;
    let jei_new_sha1 = inspect_mod_jar_blocking(&tmp_new, None)?.sha1;

    // Empty Modrinth provider + CurseForge provider that resolves via Murmur2 fingerprint.
    let empty_modrinth = Arc::new(MockUpdateMarket {
        lookup_map: HashMap::new(),
        update_map: HashMap::new(),
        batch_lookup_calls: AtomicUsize::new(0),
        batch_update_calls: AtomicUsize::new(0),
    });

    let mut fp_lookup = HashMap::new();
    fp_lookup.insert(
        jei_fp,
        MarketProjectVersion {
            id: "5800001".to_owned(),
            project_id: "238222".to_owned(),
            name: "jei-19.20.0.jar".to_owned(),
            version_number: "19.20.0".to_owned(),
            version_type: "release".to_owned(),
            date_published: "2026-01-01T00:00:00Z".to_owned(),
            downloads: 5000,
            loaders: vec!["neoforge".to_owned()],
            game_versions: vec!["1.21.4".to_owned()],
            files: Vec::new(),
            dependencies: Vec::new(),
        },
    );

    let mut fp_updates = HashMap::new();
    fp_updates.insert(
        jei_fp,
        MarketProjectVersion {
            id: "5800099".to_owned(),
            project_id: "238222".to_owned(),
            name: "jei-19.21.0.jar".to_owned(),
            version_number: "19.21.0".to_owned(),
            version_type: "release".to_owned(),
            date_published: "2026-02-01T00:00:00Z".to_owned(),
            downloads: 9000,
            loaders: vec!["neoforge".to_owned()],
            game_versions: vec!["1.21.4".to_owned()],
            files: vec![MarketVersionFile {
                url: "https://edge.forgecdn.net/files/5800/99/jei-19.21.0.jar".to_owned(),
                filename: "jei-19.21.0.jar".to_owned(),
                primary: true,
                size: jei_new_bytes.len() as u64,
                sha1: Some(jei_new_sha1),
                sha512: None,
                fallback_webpage_url: None,
            }],
            dependencies: Vec::new(),
        },
    );

    let cf_market = Arc::new(MockCurseForgeMarket {
        fp_lookup,
        fp_updates,
        fp_lookup_calls: AtomicUsize::new(0),
        fp_update_calls: AtomicUsize::new(0),
    });

    let mut url_payloads = HashMap::new();
    url_payloads.insert(
        "https://edge.forgecdn.net/files/5800/99/jei-19.21.0.jar".to_owned(),
        jei_new_bytes,
    );

    let mod_deps = Arc::new(MemModDeps {
        records: Mutex::new(Vec::new()),
        edges: Mutex::new(Vec::new()),
    });
    let service = ModService::new(
        Arc::new(SingleInstanceRepo(instance)),
        mod_deps,
        Arc::new(MemMetaCache(Mutex::new(HashMap::new()))),
        vec![empty_modrinth, cf_market.clone()],
        Arc::new(StubDownloader { url_payloads }),
        Arc::new(ore_edition_java::JavaContentArchiveInspector),
        paths,
        true,
    );

    // 1. Modrinth SHA-1 misses -> falls back cleanly to CurseForge Murmur2 batch fingerprint lookup.
    let listed = service.list_mods(inst_id).await?;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].provider.as_deref(), Some("curseforge"));
    assert_eq!(listed[0].project_id.as_deref(), Some("238222"));
    assert_eq!(cf_market.fp_lookup_calls.load(Ordering::SeqCst), 1);

    // 2. Batch update check routes CurseForge mod through `check_updates_by_fingerprints_batch`.
    let checked = service.check_mod_updates(inst_id, false).await?;
    assert_eq!(checked.updatable_count, 1);
    assert_eq!(
        checked.mods[0].update_version_number.as_deref(),
        Some("19.21.0")
    );
    assert_eq!(cf_market.fp_update_calls.load(Ordering::SeqCst), 1);

    // 3. Apply update replaces JAR and records `provider = "curseforge"` in SQLite.
    let updated = service.update_mod(inst_id, "jei-19.20.0.jar").await?;
    assert_eq!(updated.version, "19.21.0");
    assert_eq!(updated.provider.as_deref(), Some("curseforge"));
    assert!(!jei_old_path.exists());
    assert!(mods_dir.join("jei-19.21.0.jar").is_file());

    let (recs, _) = service.list_recorded_dependencies(inst_id).await?;
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].provider, "curseforge");

    let _ = std::fs::remove_dir_all(&root);
    Ok(())
}
