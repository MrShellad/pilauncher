//! Local storage inspection, custom data-root bootstrap pointer, safe directory
//! preparation, and combined temporary-file + metadata cache cleanup (**L3**).

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use ore_domain::{OreError, OreResult, StorageError};
use ore_ports::MetaCacheRepository;

use crate::paths::AppPaths;

/// Bootstrap pointer file stored under the host default data directory to redirect
/// the launcher's active data root on next startup without mid-session DB corruption.
pub const DATA_ROOT_POINTER_FILE: &str = "data_root.json";

const WRITE_PROBE_FILE: &str = ".orelauncher_write_probe";

/// Logical launcher-managed directory targets exposed for quick-open actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageDirectoryKind {
    /// Active application data root (`<root>`).
    Root,
    /// Isolated per-instance game directories (`<root>/instances`).
    Instances,
    /// Shared Mojang assets pool (`<root>/assets`).
    SharedPools,
    /// Shared Maven libraries pool (`<root>/libraries`).
    Libraries,
    /// Shared version manifests & client JARs (`<root>/versions`).
    Versions,
    /// Launcher-managed Java runtimes (`<root>/runtime/java`).
    ManagedJava,
    /// Download & artwork cache (`<root>/cache`).
    Cache,
    /// Launcher logs (`<root>/logs`).
    Logs,
}

impl StorageDirectoryKind {
    /// Parses a bridge string identifier into a [`StorageDirectoryKind`].
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "root" | "data_root" => Some(Self::Root),
            "instances" => Some(Self::Instances),
            "shared_pools" | "assets" => Some(Self::SharedPools),
            "libraries" => Some(Self::Libraries),
            "versions" => Some(Self::Versions),
            "java" | "managed_java" => Some(Self::ManagedJava),
            "cache" => Some(Self::Cache),
            "logs" => Some(Self::Logs),
            _ => None,
        }
    }

    /// Resolves the concrete path under `paths`.
    pub fn resolve_path(self, paths: &AppPaths) -> &Path {
        match self {
            Self::Root => &paths.root,
            Self::Instances => &paths.instances_dir,
            Self::SharedPools => &paths.assets_dir,
            Self::Libraries => &paths.libraries_dir,
            Self::Versions => &paths.versions_dir,
            Self::ManagedJava => &paths.java_runtime_dir,
            Self::Cache => &paths.cache_dir,
            Self::Logs => &paths.logs_dir,
        }
    }
}

/// Fast synchronous summary of data-root paths without walking the filesystem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoragePathSummary {
    /// Currently active data root loaded for this session.
    pub active_root: PathBuf,
    /// Host OS default application data root.
    pub default_root: PathBuf,
    /// Custom root recorded in `data_root.json`, if any (`None` = default).
    pub configured_root: Option<PathBuf>,
    /// Whether the configured next-boot root differs from `active_root`.
    pub restart_required: bool,
    /// Whether this context runs in ephemeral in-memory mode (e.g., headless tests).
    pub is_ephemeral: bool,
}

/// Asynchronous disk usage breakdown across all launcher-managed directories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageStatsSnapshot {
    /// Currently active data root loaded for this session.
    pub active_root: PathBuf,
    /// Host OS default application data root.
    pub default_root: PathBuf,
    /// Custom root recorded in `data_root.json`, if any (`None` = default).
    pub configured_root: Option<PathBuf>,
    /// Whether the configured next-boot root differs from `active_root`.
    pub restart_required: bool,
    /// Whether this context runs in ephemeral in-memory mode (e.g., headless tests).
    pub is_ephemeral: bool,
    /// Total bytes inside `instances/`.
    pub instances_bytes: u64,
    /// Number of immediate instance subdirectories inside `instances/`.
    pub instances_count: u32,
    /// Combined bytes across `assets/`, `libraries/`, and `versions/`.
    pub shared_pools_bytes: u64,
    /// Total bytes inside `assets/`.
    pub assets_bytes: u64,
    /// Total bytes inside `libraries/`.
    pub libraries_bytes: u64,
    /// Total bytes inside `versions/`.
    pub versions_bytes: u64,
    /// Total bytes inside `runtime/java/`.
    pub managed_java_bytes: u64,
    /// Total bytes inside `cache/` (including `.part` chunks and artwork thumbnails).
    pub cache_bytes: u64,
    /// Total bytes inside `logs/`.
    pub logs_bytes: u64,
    /// Combined bytes of `orelauncher.db` and SQLite WAL/SHM sidecars.
    pub database_bytes: u64,
    /// Size of `settings.json` in bytes.
    pub settings_bytes: u64,
    /// Number of cached upstream metadata rows in SQLite `meta_cache`.
    pub meta_cache_entries: u64,
    /// Total bytes across all launcher-managed files and directories above.
    pub total_bytes: u64,
}

/// Summary returned after purging temporary download files, artwork cache, and SQLite metadata cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheCleanupOutcome {
    /// Disk bytes reclaimed under `cache/`.
    pub freed_bytes: u64,
    /// Number of cached files removed under `cache/`.
    pub removed_files: u64,
    /// Number of SQLite `meta_cache` entries deleted.
    pub cleared_meta_entries: u64,
}

/// Resolves the effective startup data root by inspecting `<default_root>/data_root.json`.
///
/// Falls back cleanly to `default_root` if the pointer file is absent, unreadable, or invalid.
pub fn resolve_effective_data_root(default_root: &Path) -> PathBuf {
    match read_configured_data_root(default_root) {
        Some(custom) => custom,
        None => clean_lexical_path(default_root),
    }
}

/// Reads the optional custom data root stored in `<default_root>/data_root.json`.
pub fn read_configured_data_root(default_root: &Path) -> Option<PathBuf> {
    let pointer_path = default_root.join(DATA_ROOT_POINTER_FILE);
    let raw = std::fs::read_to_string(pointer_path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let candidate = value.get("custom_root")?.as_str()?.trim();
    if candidate.is_empty() {
        return None;
    }
    let path = clean_lexical_path(Path::new(candidate));
    if path.is_absolute() { Some(path) } else { None }
}

/// Coordinates storage telemetry, safe directory opening preparation, custom data root
/// overrides, and full cache cleanup.
pub struct StorageService {
    paths: AppPaths,
    default_root: PathBuf,
    is_ephemeral: bool,
    meta_cache: Arc<dyn MetaCacheRepository>,
}

impl StorageService {
    /// Creates a new [`StorageService`] bound to the active [`AppPaths`].
    pub fn new(
        paths: AppPaths,
        default_root: PathBuf,
        is_ephemeral: bool,
        meta_cache: Arc<dyn MetaCacheRepository>,
    ) -> Self {
        Self {
            paths,
            default_root,
            is_ephemeral,
            meta_cache,
        }
    }

    /// Returns fast synchronous path and restart-requirement state without traversing directories.
    pub fn path_summary(&self) -> StoragePathSummary {
        let configured_root = if self.is_ephemeral {
            None
        } else {
            read_configured_data_root(&self.default_root)
        };
        let next_root = configured_root
            .as_deref()
            .unwrap_or(self.default_root.as_path());
        let restart_required = !self.is_ephemeral && !paths_equivalent(next_root, &self.paths.root);

        StoragePathSummary {
            active_root: self.paths.root.clone(),
            default_root: self.default_root.clone(),
            configured_root,
            restart_required,
            is_ephemeral: self.is_ephemeral,
        }
    }

    /// Computes live disk usage across all launcher-managed directories on a blocking worker thread.
    pub async fn compute_stats(&self) -> OreResult<StorageStatsSnapshot> {
        let summary = self.path_summary();
        let meta_cache_entries = self.meta_cache.count().await?;

        if self.is_ephemeral {
            return Ok(StorageStatsSnapshot {
                active_root: summary.active_root,
                default_root: summary.default_root,
                configured_root: summary.configured_root,
                restart_required: summary.restart_required,
                is_ephemeral: true,
                instances_bytes: 0,
                instances_count: 0,
                shared_pools_bytes: 0,
                assets_bytes: 0,
                libraries_bytes: 0,
                versions_bytes: 0,
                managed_java_bytes: 0,
                cache_bytes: 0,
                logs_bytes: 0,
                database_bytes: 0,
                settings_bytes: 0,
                meta_cache_entries,
                total_bytes: 0,
            });
        }

        let paths = self.paths.clone();
        let disk = tokio::task::spawn_blocking(move || measure_disk_layout(&paths))
            .await
            .map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: self.paths.root.clone(),
                    message: format!("storage stats worker failed: {err}"),
                })
            })?;

        let shared_pools_bytes = disk
            .assets_bytes
            .saturating_add(disk.libraries_bytes)
            .saturating_add(disk.versions_bytes);
        let total_bytes = disk
            .instances_bytes
            .saturating_add(shared_pools_bytes)
            .saturating_add(disk.managed_java_bytes)
            .saturating_add(disk.cache_bytes)
            .saturating_add(disk.logs_bytes)
            .saturating_add(disk.database_bytes)
            .saturating_add(disk.settings_bytes);

        Ok(StorageStatsSnapshot {
            active_root: summary.active_root,
            default_root: summary.default_root,
            configured_root: summary.configured_root,
            restart_required: summary.restart_required,
            is_ephemeral: false,
            instances_bytes: disk.instances_bytes,
            instances_count: disk.instances_count,
            shared_pools_bytes,
            assets_bytes: disk.assets_bytes,
            libraries_bytes: disk.libraries_bytes,
            versions_bytes: disk.versions_bytes,
            managed_java_bytes: disk.managed_java_bytes,
            cache_bytes: disk.cache_bytes,
            logs_bytes: disk.logs_bytes,
            database_bytes: disk.database_bytes,
            settings_bytes: disk.settings_bytes,
            meta_cache_entries,
            total_bytes,
        })
    }

    /// Resolves `kind` and ensures the directory exists on disk before launching an OS file manager.
    pub async fn ensure_directory(&self, kind: StorageDirectoryKind) -> OreResult<PathBuf> {
        if self.is_ephemeral {
            return Err(OreError::Validation(
                "当前处于内存预览模式，无本地磁盘目录可打开。".to_owned(),
            ));
        }
        let target = kind.resolve_path(&self.paths).to_path_buf();
        tokio::fs::create_dir_all(&target).await.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: target.clone(),
                message: format!("failed to prepare directory: {err}"),
            })
        })?;
        Ok(target)
    }

    /// Validates and persists (or clears) a custom data root override in `<default_root>/data_root.json`.
    ///
    /// The override takes effect on next startup so the currently open SQLite pool is never disturbed.
    pub async fn set_custom_data_root(
        &self,
        candidate: Option<PathBuf>,
    ) -> OreResult<StorageStatsSnapshot> {
        if self.is_ephemeral {
            return Err(OreError::Validation(
                "当前处于内存预览模式，无法持久化自定义数据目录。".to_owned(),
            ));
        }
        let default_root = self.default_root.clone();
        let active_root = self.paths.root.clone();

        tokio::task::spawn_blocking(move || {
            stage_data_root_override(&default_root, &active_root, candidate.as_deref())
        })
        .await
        .map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: self.default_root.clone(),
                message: format!("data root update worker failed: {err}"),
            })
        })??;

        self.compute_stats().await
    }

    /// Purges all temporary `.part` files, cached artwork/assets under `cache/`, and clears SQLite
    /// `meta_cache` entries without touching instances, saves, shared pools, or managed Java runtimes.
    pub async fn clear_caches(&self) -> OreResult<CacheCleanupOutcome> {
        let (freed_bytes, removed_files) = if self.is_ephemeral {
            (0, 0)
        } else {
            let cache_dir = self.paths.cache_dir.clone();
            tokio::task::spawn_blocking(move || clear_dir_contents_safe(&cache_dir))
                .await
                .map_err(|err| {
                    OreError::Storage(StorageError::Io {
                        path: self.paths.cache_dir.clone(),
                        message: format!("cache cleanup worker failed: {err}"),
                    })
                })??
        };

        let cleared_meta_entries = self.meta_cache.clear().await?;
        tracing::info!(
            freed_bytes,
            removed_files,
            cleared_meta_entries,
            "Cleared launcher cache directory and SQLite meta_cache"
        );

        Ok(CacheCleanupOutcome {
            freed_bytes,
            removed_files,
            cleared_meta_entries,
        })
    }
}

struct DiskLayoutBytes {
    instances_bytes: u64,
    instances_count: u32,
    assets_bytes: u64,
    libraries_bytes: u64,
    versions_bytes: u64,
    managed_java_bytes: u64,
    cache_bytes: u64,
    logs_bytes: u64,
    database_bytes: u64,
    settings_bytes: u64,
}

fn measure_disk_layout(paths: &AppPaths) -> DiskLayoutBytes {
    let instances_count = count_immediate_subdirs(&paths.instances_dir);
    let database_bytes = file_size_no_follow(&paths.db_path)
        .saturating_add(file_size_no_follow(&append_filename_suffix(
            &paths.db_path,
            "-wal",
        )))
        .saturating_add(file_size_no_follow(&append_filename_suffix(
            &paths.db_path,
            "-shm",
        )));

    DiskLayoutBytes {
        instances_bytes: dir_size_no_follow(&paths.instances_dir),
        instances_count,
        assets_bytes: dir_size_no_follow(&paths.assets_dir),
        libraries_bytes: dir_size_no_follow(&paths.libraries_dir),
        versions_bytes: dir_size_no_follow(&paths.versions_dir),
        managed_java_bytes: dir_size_no_follow(&paths.java_runtime_dir),
        cache_bytes: dir_size_no_follow(&paths.cache_dir),
        logs_bytes: dir_size_no_follow(&paths.logs_dir),
        database_bytes,
        settings_bytes: file_size_no_follow(&paths.settings_path),
    }
}

fn stage_data_root_override(
    default_root: &Path,
    active_root: &Path,
    candidate: Option<&Path>,
) -> OreResult<Option<PathBuf>> {
    let pointer_path = default_root.join(DATA_ROOT_POINTER_FILE);

    let Some(raw) = candidate else {
        remove_pointer_if_exists(&pointer_path)?;
        return Ok(None);
    };

    let trimmed = raw.to_string_lossy().trim().to_owned();
    if trimmed.is_empty() {
        remove_pointer_if_exists(&pointer_path)?;
        return Ok(None);
    }

    let cleaned = clean_lexical_path(Path::new(&trimmed));
    if !cleaned.is_absolute() {
        return Err(OreError::Validation(
            "数据根目录必须为绝对路径（例如 D:\\Games\\OreLauncher）。".to_owned(),
        ));
    }

    if paths_equivalent(&cleaned, default_root) {
        remove_pointer_if_exists(&pointer_path)?;
        return Ok(None);
    }

    if !paths_equivalent(&cleaned, active_root) && is_strict_subpath(&cleaned, active_root) {
        return Err(OreError::Validation(
            "新数据根目录不能位于当前数据目录内部，请选择独立路径。".to_owned(),
        ));
    }

    if cleaned.exists() && !cleaned.is_dir() {
        return Err(OreError::Validation(
            "所选路径是一个文件而非文件夹，请重新选择目录。".to_owned(),
        ));
    }

    // Ensure target directory exists and is writable before committing the override pointer.
    std::fs::create_dir_all(&cleaned).map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: cleaned.clone(),
            message: format!("无法创建目标数据目录: {err}"),
        })
    })?;
    let probe = cleaned.join(WRITE_PROBE_FILE);
    std::fs::write(&probe, b"ok").map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: cleaned.clone(),
            message: format!("目标目录不可写，请检查权限: {err}"),
        })
    })?;
    let _ = std::fs::remove_file(&probe);

    std::fs::create_dir_all(default_root).map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: default_root.to_path_buf(),
            message: format!("failed to prepare default data root for pointer file: {err}"),
        })
    })?;

    let payload = serde_json::json!({
        "custom_root": cleaned.to_string_lossy(),
    });
    let serialized = serde_json::to_string_pretty(&payload).map_err(|err| {
        OreError::Storage(StorageError::Serialization {
            context: "data_root.json",
            message: err.to_string(),
        })
    })?;

    let tmp_path = default_root.join(format!("{DATA_ROOT_POINTER_FILE}.tmp"));
    std::fs::write(&tmp_path, serialized.as_bytes()).map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: tmp_path.clone(),
            message: format!("failed to write temporary data_root pointer: {err}"),
        })
    })?;
    if std::fs::rename(&tmp_path, &pointer_path).is_err() {
        std::fs::write(&pointer_path, serialized.as_bytes()).map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: pointer_path.clone(),
                message: format!("failed to write data_root pointer: {err}"),
            })
        })?;
        let _ = std::fs::remove_file(&tmp_path);
    }

    Ok(Some(cleaned))
}

fn remove_pointer_if_exists(pointer_path: &Path) -> OreResult<()> {
    match std::fs::remove_file(pointer_path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(OreError::Storage(StorageError::Io {
            path: pointer_path.to_path_buf(),
            message: format!("failed to clear data_root pointer: {err}"),
        })),
    }
}

fn append_filename_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

fn file_size_no_follow(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.file_type().is_file() {
        meta.len()
    } else {
        0
    }
}

fn count_immediate_subdirs(dir: &Path) -> u32 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut count = 0_u32;
    for entry in entries.flatten() {
        if let Ok(meta) = std::fs::symlink_metadata(entry.path())
            && meta.file_type().is_dir()
        {
            count = count.saturating_add(1);
        }
    }
    count
}

fn dir_size_no_follow(root: &Path) -> u64 {
    let Ok(root_meta) = std::fs::symlink_metadata(root) else {
        return 0;
    };
    if !root_meta.file_type().is_dir() {
        return 0;
    }

    let mut total = 0_u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            let ft = meta.file_type();
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                stack.push(path);
            } else if ft.is_file() {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

fn clear_dir_contents_safe(dir: &Path) -> OreResult<(u64, u64)> {
    let Ok(root_meta) = std::fs::symlink_metadata(dir) else {
        return Ok((0, 0));
    };
    if !root_meta.file_type().is_dir() {
        return Ok((0, 0));
    }

    let mut freed_bytes = 0_u64;
    let mut removed_files = 0_u64;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok((0, 0));
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        let ft = meta.file_type();
        if ft.is_symlink() {
            // Unlink symlink without following into its target directory.
            if std::fs::remove_file(&path).is_ok() || std::fs::remove_dir(&path).is_ok() {
                removed_files = removed_files.saturating_add(1);
            }
        } else if ft.is_dir() {
            let (child_bytes, child_files) = clear_dir_contents_safe(&path)?;
            freed_bytes = freed_bytes.saturating_add(child_bytes);
            removed_files = removed_files.saturating_add(child_files);
            let _ = std::fs::remove_dir(&path);
        } else if ft.is_file() {
            let len = meta.len();
            if std::fs::remove_file(&path).is_ok() {
                freed_bytes = freed_bytes.saturating_add(len);
                removed_files = removed_files.saturating_add(1);
            }
        }
    }

    Ok((freed_bytes, removed_files))
}

fn clean_lexical_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push(comp.as_os_str());
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn normalize_compare_key(path: &Path) -> String {
    let cleaned = clean_lexical_path(path);
    let raw = cleaned.to_string_lossy();
    #[cfg(windows)]
    {
        raw.replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase()
    }
    #[cfg(not(windows))]
    {
        let trimmed = raw.trim_end_matches('/');
        if trimmed.is_empty() && raw.starts_with('/') {
            "/".to_owned()
        } else {
            trimmed.to_owned()
        }
    }
}

fn paths_equivalent(a: &Path, b: &Path) -> bool {
    normalize_compare_key(a) == normalize_compare_key(b)
}

fn is_strict_subpath(candidate: &Path, parent: &Path) -> bool {
    let cand = normalize_compare_key(candidate);
    let base = normalize_compare_key(parent);
    if cand == base || base.is_empty() {
        return false;
    }
    #[cfg(windows)]
    let sep = '\\';
    #[cfg(not(windows))]
    let sep = '/';

    if base.ends_with(sep) {
        cand.starts_with(&base)
    } else {
        cand.starts_with(&format!("{base}{sep}"))
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use ore_ports::MetaCacheEntry;
    use ore_storage_sqlite::SqliteDatabase;
    use uuid::Uuid;

    use super::*;

    fn temp_test_dir(label: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("orelauncher_storage_{label}_{}", Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    #[tokio::test]
    async fn compute_stats_and_clear_caches_work_end_to_end()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = temp_test_dir("stats");
        let paths = AppPaths::from_root(&root);
        let db = Arc::new(SqliteDatabase::open_path(&paths.db_path).await?);

        // Populate representative directories and files.
        std::fs::create_dir_all(paths.instances_dir.join("vanilla-1-21"))?;
        std::fs::create_dir_all(paths.instances_dir.join("creative-lab"))?;
        std::fs::write(
            paths.instances_dir.join("vanilla-1-21").join("level.dat"),
            vec![1_u8; 4096],
        )?;
        std::fs::create_dir_all(&paths.assets_dir)?;
        std::fs::write(paths.assets_dir.join("index.json"), vec![2_u8; 1024])?;
        std::fs::create_dir_all(&paths.libraries_dir)?;
        std::fs::write(paths.libraries_dir.join("lib.jar"), vec![3_u8; 2048])?;
        std::fs::create_dir_all(&paths.versions_dir)?;
        std::fs::write(paths.versions_dir.join("client.jar"), vec![4_u8; 512])?;
        std::fs::create_dir_all(&paths.java_runtime_dir)?;
        std::fs::write(paths.java_runtime_dir.join("jre.bin"), vec![5_u8; 8192])?;
        std::fs::create_dir_all(paths.cache_dir.join("parts"))?;
        std::fs::write(
            paths.cache_dir.join("parts").join("chunk.part"),
            vec![6_u8; 3072],
        )?;
        std::fs::write(paths.cache_dir.join("artwork.png"), vec![7_u8; 1024])?;
        std::fs::create_dir_all(&paths.logs_dir)?;
        std::fs::write(paths.logs_dir.join("latest.log"), vec![8_u8; 256])?;
        std::fs::write(&paths.settings_path, b"{}")?;

        // Seed two metadata cache entries in SQLite.
        let meta_repo: Arc<dyn MetaCacheRepository> = db.clone();
        meta_repo
            .put(&MetaCacheEntry {
                cache_key: "mojang:version_manifest_v2".to_owned(),
                etag: Some("\"v1\"".to_owned()),
                payload_json: "{}".to_owned(),
                fetched_at: Utc::now(),
            })
            .await?;
        meta_repo
            .put(&MetaCacheEntry {
                cache_key: "mojang:version:1.21.4".to_owned(),
                etag: None,
                payload_json: "{}".to_owned(),
                fetched_at: Utc::now(),
            })
            .await?;

        let service = StorageService::new(paths.clone(), root.clone(), false, meta_repo);
        let stats = service.compute_stats().await?;

        assert_eq!(stats.instances_count, 2);
        assert_eq!(stats.instances_bytes, 4096);
        assert_eq!(stats.assets_bytes, 1024);
        assert_eq!(stats.libraries_bytes, 2048);
        assert_eq!(stats.versions_bytes, 512);
        assert_eq!(stats.shared_pools_bytes, 1024 + 2048 + 512);
        assert_eq!(stats.managed_java_bytes, 8192);
        assert_eq!(stats.cache_bytes, 3072 + 1024);
        assert_eq!(stats.logs_bytes, 256);
        assert_eq!(stats.settings_bytes, 2);
        assert_eq!(stats.meta_cache_entries, 2);
        assert!(!stats.restart_required);
        assert!(stats.total_bytes >= 4096 + 3584 + 8192 + 4096 + 256 + 2);

        // Clear caches: must remove cache files + SQLite meta_cache while preserving instances/assets.
        let cleaned = service.clear_caches().await?;
        assert_eq!(cleaned.freed_bytes, 4096);
        assert_eq!(cleaned.removed_files, 2);
        assert_eq!(cleaned.cleared_meta_entries, 2);

        let after = service.compute_stats().await?;
        assert_eq!(after.cache_bytes, 0);
        assert_eq!(after.meta_cache_entries, 0);
        assert_eq!(after.instances_bytes, 4096);
        assert_eq!(after.shared_pools_bytes, 3584);

        drop(service);
        drop(db);
        let _ = std::fs::remove_dir_all(&root);
        Ok(())
    }

    #[tokio::test]
    async fn custom_data_root_override_validates_round_trips_and_resets() -> OreResult<()> {
        let default_root = temp_test_dir("default_root");
        let custom_root = temp_test_dir("custom_root");
        let paths = AppPaths::from_root(&default_root);
        let db = Arc::new(SqliteDatabase::open_in_memory().await?);
        let service = StorageService::new(paths.clone(), default_root.clone(), false, db);

        // Relative path must be rejected.
        assert!(
            service
                .set_custom_data_root(Some(PathBuf::from("relative/path")))
                .await
                .is_err()
        );

        // Subdirectory nested inside active root must be rejected.
        assert!(
            service
                .set_custom_data_root(Some(default_root.join("instances")))
                .await
                .is_err()
        );

        // Valid custom directory persists pointer and flags restart_required.
        let updated = service
            .set_custom_data_root(Some(custom_root.clone()))
            .await?;
        assert!(updated.restart_required);
        assert_eq!(
            updated.configured_root.as_deref(),
            Some(custom_root.as_path())
        );
        assert_eq!(
            resolve_effective_data_root(&default_root),
            clean_lexical_path(&custom_root)
        );

        // Resetting to default removes pointer and clears restart_required.
        let reset = service.set_custom_data_root(None).await?;
        assert!(!reset.restart_required);
        assert!(reset.configured_root.is_none());
        assert_eq!(
            resolve_effective_data_root(&default_root),
            clean_lexical_path(&default_root)
        );

        let _ = std::fs::remove_dir_all(&default_root);
        let _ = std::fs::remove_dir_all(&custom_root);
        Ok(())
    }
}
