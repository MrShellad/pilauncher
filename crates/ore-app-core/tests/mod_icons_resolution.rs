//! Integration tests verifying `ModIconResolver`:
//! 1. Online platform icons are resolved and downloaded FIRST (never using embedded JAR icons);
//! 2. Identical mods across different instances share ONE single cached icon file;
//! 3. Offline / network-error environments fall back cleanly to JAR-embedded icons.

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
use ore_app_core::services::mod_icons::ModIconResolver;
use ore_domain::{
    DownloadSettings, InstalledModDependencyEdge, InstalledModRecord, MarketCategory,
    MarketContentKind, MarketDependencyKind, MarketEnvironment, MarketProjectDetail,
    MarketProjectSummary, MarketProjectVersion, MarketSearchQuery, MarketSearchResult,
    MarketVersionDependency, NetworkError, OreError, OreResult,
};
use ore_edition_java::inspect_mod_jar_blocking;
use ore_ports::{
    ConnectivityProbeReport, ConnectivityProbeRequest, DownloadOptions, DownloadPlan,
    DownloadReport, Downloader, FetchRequest, FetchResponse, MarketplaceProvider, MetaCacheEntry,
    MetaCacheRepository, ModDependencyRepository, ProgressCallback,
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

// Valid 1x1 red PNG (represents remote Modrinth platform icon).
const PLATFORM_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D, 0xB0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
];

// Distinct valid JPEG header bytes (represents JAR-embedded fallback icon).
const EMBEDDED_JPG: &[u8] = &[
    0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x4A, 0x46, 0x49, 0x46, 0x00,
];

struct MemMetaCache(Mutex<HashMap<String, MetaCacheEntry>>);

impl MemMetaCache {
    fn new() -> Self {
        Self(Mutex::new(HashMap::new()))
    }
}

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

struct EmptyModDeps;

#[async_trait]
impl ModDependencyRepository for EmptyModDeps {
    async fn upsert_mod_with_dependencies(
        &self,
        _record: &InstalledModRecord,
        _dependencies: &[InstalledModDependencyEdge],
    ) -> OreResult<()> {
        Ok(())
    }

    async fn list_mods(&self, _instance_id: Uuid) -> OreResult<Vec<InstalledModRecord>> {
        Ok(Vec::new())
    }

    async fn list_dependencies(
        &self,
        _instance_id: Uuid,
    ) -> OreResult<Vec<InstalledModDependencyEdge>> {
        Ok(Vec::new())
    }

    async fn rename_mod_file(
        &self,
        _instance_id: Uuid,
        _old_file_name: &str,
        _new_file_name: &str,
    ) -> OreResult<()> {
        Ok(())
    }

    async fn delete_by_file_name(&self, _instance_id: Uuid, _file_name: &str) -> OreResult<bool> {
        Ok(false)
    }
}

struct MockMarket {
    online: bool,
    lookup_count: AtomicUsize,
    sha1_to_project: HashMap<String, String>,
    project_icons: HashMap<String, String>,
    project_titles: HashMap<String, String>,
    project_required_deps: HashMap<String, Vec<String>>,
}

#[async_trait]
impl MarketplaceProvider for MockMarket {
    fn provider_id(&self) -> &'static str {
        "mock"
    }

    async fn list_categories(&self, _cancel: CancellationToken) -> OreResult<Vec<MarketCategory>> {
        Ok(Vec::new())
    }

    async fn search(
        &self,
        _query: &MarketSearchQuery,
        _cancel: CancellationToken,
    ) -> OreResult<MarketSearchResult> {
        Err(OreError::Validation("unused".to_owned()))
    }

    async fn get_project(
        &self,
        _id_or_slug: &str,
        _cancel: CancellationToken,
    ) -> OreResult<MarketProjectDetail> {
        Err(OreError::Network(NetworkError::Transport {
            url: "https://api.modrinth.com/v2/project".to_owned(),
            attempts: 1,
            message: "offline".to_owned(),
        }))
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
        if !self.online {
            return Err(OreError::Network(NetworkError::Transport {
                url: "https://api.modrinth.com/v2/projects".to_owned(),
                attempts: 1,
                message: "offline".to_owned(),
            }));
        }
        Ok(ids
            .iter()
            .filter_map(|id| {
                let icon_url = self.project_icons.get(id).cloned();
                let title = self.project_titles.get(id).cloned();
                if icon_url.is_none() && title.is_none() {
                    return None;
                }
                Some(MarketProjectSummary {
                    id: id.clone(),
                    slug: id.to_ascii_lowercase(),
                    title: title.unwrap_or_else(|| id.clone()),
                    description: String::new(),
                    author: String::new(),
                    icon_url,
                    kind: MarketContentKind::Mod,
                    categories: Vec::new(),
                    loaders: Vec::new(),
                    game_versions: Vec::new(),
                    environment: MarketEnvironment::Client,
                    downloads: 0,
                    follows: 0,
                    date_modified: String::new(),
                })
            })
            .collect())
    }

    async fn lookup_version_by_sha1(
        &self,
        sha1: &str,
        _cancel: CancellationToken,
    ) -> OreResult<Option<MarketProjectVersion>> {
        if !self.online {
            return Err(OreError::Network(NetworkError::Transport {
                url: "https://api.modrinth.com/v2/version_file".to_owned(),
                attempts: 1,
                message: "offline".to_owned(),
            }));
        }
        self.lookup_count.fetch_add(1, Ordering::SeqCst);
        Ok(self.sha1_to_project.get(sha1).map(|pid| {
            let dependencies = self
                .project_required_deps
                .get(pid)
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|dep_id| MarketVersionDependency {
                    project_id: Some(dep_id),
                    version_id: None,
                    dependency_type: MarketDependencyKind::Required,
                    file_name: None,
                    project_title: None,
                })
                .collect();
            MarketProjectVersion {
                id: "ver-1".to_owned(),
                project_id: pid.clone(),
                name: "1.0".to_owned(),
                version_number: "1.0".to_owned(),
                version_type: "release".to_owned(),
                date_published: String::new(),
                downloads: 0,
                loaders: Vec::new(),
                game_versions: Vec::new(),
                files: Vec::new(),
                dependencies,
            }
        }))
    }
}

struct MockDownloader {
    online: bool,
    fetch_count: AtomicUsize,
}

#[async_trait]
impl Downloader for MockDownloader {
    async fn download_plan(
        &self,
        _plan: DownloadPlan,
        _cancel: CancellationToken,
        _on_progress: Option<ProgressCallback>,
    ) -> OreResult<DownloadReport> {
        Ok(DownloadReport::default())
    }

    async fn download_batch(
        &self,
        _jobs: Vec<ore_ports::DownloadJob>,
        _options: DownloadOptions,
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
        if !self.online {
            return Err(OreError::Network(NetworkError::Transport {
                url: request.url,
                attempts: 1,
                message: "offline".to_owned(),
            }));
        }
        self.fetch_count.fetch_add(1, Ordering::SeqCst);
        Ok(FetchResponse {
            resolved_url: request.url,
            status: 200,
            etag: None,
            content_type: Some("image/png".to_owned()),
            body: PLATFORM_PNG.to_vec(),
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

fn write_jar_with_embedded_jpg(path: &Path, version: &str) -> Result<(), Box<dyn Error>> {
    let mut zip = zip::ZipWriter::new(File::create(path)?);
    let opts = zip::write::SimpleFileOptions::default();
    zip.start_file("META-INF/neoforge.mods.toml", opts)?;
    zip.write_all(
        format!(
            "[[mods]]\nmodId=\"sodium\"\ndisplayName=\"Sodium\"\nversion=\"{version}\"\niconFile=\"sodium-icon.jpg\"\n[[dependencies.sodium]]\nmodId=\"fake_jar_dep\"\ntype=\"required\"\n"
        )
        .as_bytes(),
    )?;
    zip.start_file("sodium-icon.jpg", opts)?;
    zip.write_all(EMBEDDED_JPG)?;
    zip.finish()?;
    Ok(())
}

#[tokio::test]
async fn prefers_platform_icon_deduplicates_across_instances_and_falls_back_offline()
-> Result<(), Box<dyn Error>> {
    let root = std::env::temp_dir().join(format!("ore-mod-icon-resolver-{}", Uuid::new_v4()));
    let inst_a_mods = root.join("instances/a/mods");
    let inst_b_mods = root.join("instances/b/mods");
    let cache_dir = root.join("cache/mod-icons");
    std::fs::create_dir_all(&inst_a_mods)?;
    std::fs::create_dir_all(&inst_b_mods)?;

    let jar_a = inst_a_mods.join("sodium-1.21.4.jar");
    let jar_b = inst_b_mods.join("sodium-26.4.1.jar");
    write_jar_with_embedded_jpg(&jar_a, "0.6.5")?;
    write_jar_with_embedded_jpg(&jar_b, "0.9.4")?;

    let mut mods_a = vec![inspect_mod_jar_blocking(&jar_a, None)?];
    let mut mods_b = vec![inspect_mod_jar_blocking(&jar_b, None)?];
    assert!(mods_a[0].icon_cache_path.is_none());
    assert!(
        mods_a[0].required_deps.is_empty(),
        "JAR-internal dependency declarations must NEVER be trusted"
    );
    assert_ne!(mods_a[0].sha1, mods_b[0].sha1);

    let meta_cache = Arc::new(MemMetaCache::new());
    let downloader = Arc::new(MockDownloader {
        online: true,
        fetch_count: AtomicUsize::new(0),
    });
    let market = Arc::new(MockMarket {
        online: true,
        lookup_count: AtomicUsize::new(0),
        sha1_to_project: HashMap::from([
            (mods_a[0].sha1.clone(), "AANobbMI".to_owned()),
            (mods_b[0].sha1.clone(), "AANobbMI".to_owned()),
        ]),
        project_icons: HashMap::from([(
            "AANobbMI".to_owned(),
            "https://cdn.modrinth.com/data/AANobbMI/icon.png".to_owned(),
        )]),
        project_titles: HashMap::from([
            ("AANobbMI".to_owned(), "Sodium".to_owned()),
            ("P7dR8mSH".to_owned(), "Fabric API".to_owned()),
        ]),
        project_required_deps: HashMap::from([(
            "AANobbMI".to_owned(),
            vec!["P7dR8mSH".to_owned()],
        )]),
    });

    let resolver = ModIconResolver::new(
        Arc::new(EmptyModDeps),
        meta_cache.clone(),
        vec![market.clone()],
        downloader.clone(),
        Arc::new(ore_edition_java::JavaContentArchiveInspector),
        cache_dir.clone(),
        true,
    );

    // Instance A downloads platform PNG & resolves platform dependencies (ignoring `fake_jar_dep`).
    resolver
        .resolve_icons(Uuid::new_v4(), &inst_a_mods, &mut mods_a)
        .await;
    let path_a = mods_a[0]
        .icon_cache_path
        .as_deref()
        .ok_or("expected platform icon path for instance A")?;
    assert!(
        path_a.ends_with(".png"),
        "online mode must use downloaded platform PNG instead of embedded JPG, got {path_a}"
    );
    assert_eq!(mods_a[0].project_id.as_deref(), Some("AANobbMI"));
    assert_eq!(mods_a[0].required_deps.len(), 1);
    assert_eq!(mods_a[0].required_deps[0].project_id, "P7dR8mSH");
    assert_eq!(mods_a[0].required_deps[0].title, "Fabric API");
    assert_eq!(downloader.fetch_count.load(Ordering::SeqCst), 1);
    assert_eq!(market.lookup_count.load(Ordering::SeqCst), 1);

    // Re-resolving Instance A hits SQLite cache with ZERO additional network calls.
    let mut mods_a_repeat = vec![inspect_mod_jar_blocking(&jar_a, None)?];
    resolver
        .resolve_icons(Uuid::new_v4(), &inst_a_mods, &mut mods_a_repeat)
        .await;
    assert_eq!(
        market.lookup_count.load(Ordering::SeqCst),
        1,
        "cached SHA-1 must NOT trigger redundant platform lookup"
    );
    assert_eq!(mods_a_repeat[0].required_deps.len(), 1);
    assert_eq!(mods_a_repeat[0].required_deps[0].title, "Fabric API");

    // Instance B has a different MC version JAR of the same mod -> reuses ONE cached icon with 0 extra downloads.
    resolver
        .resolve_icons(Uuid::new_v4(), &inst_b_mods, &mut mods_b)
        .await;
    assert_eq!(mods_a[0].icon_cache_path, mods_b[0].icon_cache_path);
    assert_eq!(
        downloader.fetch_count.load(Ordering::SeqCst),
        1,
        "second instance with same mod platform icon URL must reuse cached file without re-downloading"
    );
    assert_eq!(std::fs::read_dir(&cache_dir)?.count(), 1);

    // Offline scenario on fresh cache falls back cleanly to JAR-embedded JPG.
    let offline_cache = root.join("cache/offline-mod-icons");
    let mut mods_offline = vec![inspect_mod_jar_blocking(&jar_a, None)?];
    let offline_resolver = ModIconResolver::new(
        Arc::new(EmptyModDeps),
        Arc::new(MemMetaCache::new()),
        vec![Arc::new(MockMarket {
            online: false,
            lookup_count: AtomicUsize::new(0),
            sha1_to_project: HashMap::new(),
            project_icons: HashMap::new(),
            project_titles: HashMap::new(),
            project_required_deps: HashMap::new(),
        })],
        Arc::new(MockDownloader {
            online: false,
            fetch_count: AtomicUsize::new(0),
        }),
        Arc::new(ore_edition_java::JavaContentArchiveInspector),
        offline_cache,
        true,
    );
    offline_resolver
        .resolve_icons(Uuid::new_v4(), &inst_a_mods, &mut mods_offline)
        .await;
    let offline_path = mods_offline[0]
        .icon_cache_path
        .as_deref()
        .ok_or("offline mode must fall back to JAR-embedded icon")?;
    assert!(
        offline_path.ends_with(".jpg"),
        "offline fallback must extract embedded JPG icon, got {offline_path}"
    );

    let _ = std::fs::remove_dir_all(&root);
    Ok(())
}
