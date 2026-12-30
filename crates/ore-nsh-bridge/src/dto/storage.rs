//! Type-safe `JsObject` DTOs for `storage`.

use nsh_core::prelude::*;
use ore_app_core::{StoragePathSummary, StorageStatsSnapshot};

/// Fast synchronous path summary for the Storage & Data settings page.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct StorageSummaryDto {
    /// Currently active launcher data root path.
    pub active_root: String,
    /// Host OS default launcher data root path.
    pub default_root: String,
    /// Optional custom data root configured in `data_root.json` (`None` = default).
    pub configured_root: Option<String>,
    /// Whether switching to the configured root requires restarting OreLauncher.
    pub restart_required: bool,
    /// Whether this session is running in ephemeral in-memory mode.
    pub is_ephemeral: bool,
}

impl From<&StoragePathSummary> for StorageSummaryDto {
    fn from(value: &StoragePathSummary) -> Self {
        Self {
            active_root: value.active_root.display().to_string(),
            default_root: value.default_root.display().to_string(),
            configured_root: value
                .configured_root
                .as_ref()
                .map(|p| p.display().to_string()),
            restart_required: value.restart_required,
            is_ephemeral: value.is_ephemeral,
        }
    }
}

/// Live disk usage breakdown across launcher-managed directories.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct StorageStatsDto {
    /// Currently active launcher data root path.
    pub active_root: String,
    /// Host OS default launcher data root path.
    pub default_root: String,
    /// Optional custom data root configured in `data_root.json` (`None` = default).
    pub configured_root: Option<String>,
    /// Whether switching to the configured root requires restarting OreLauncher.
    pub restart_required: bool,
    /// Whether this session is running in ephemeral in-memory mode.
    pub is_ephemeral: bool,
    /// Total bytes under `instances/`.
    pub instances_bytes: u64,
    /// Number of immediate instance directories inside `instances/`.
    pub instances_count: u32,
    /// Combined bytes under `assets/`, `libraries/`, and `versions/`.
    pub shared_pools_bytes: u64,
    /// Total bytes under `assets/`.
    pub assets_bytes: u64,
    /// Total bytes under `libraries/`.
    pub libraries_bytes: u64,
    /// Total bytes under `versions/`.
    pub versions_bytes: u64,
    /// Total bytes under `runtime/java/`.
    pub managed_java_bytes: u64,
    /// Total bytes under `cache/`.
    pub cache_bytes: u64,
    /// Total bytes under `logs/`.
    pub logs_bytes: u64,
    /// Total bytes of `orelauncher.db` and WAL/SHM sidecars.
    pub database_bytes: u64,
    /// Size of `settings.json` in bytes.
    pub settings_bytes: u64,
    /// Cached upstream metadata row count in SQLite `meta_cache`.
    pub meta_cache_entries: u64,
    /// Total launcher-managed bytes across all directories above.
    pub total_bytes: u64,
}

impl From<&StorageStatsSnapshot> for StorageStatsDto {
    fn from(value: &StorageStatsSnapshot) -> Self {
        Self {
            active_root: value.active_root.display().to_string(),
            default_root: value.default_root.display().to_string(),
            configured_root: value
                .configured_root
                .as_ref()
                .map(|p| p.display().to_string()),
            restart_required: value.restart_required,
            is_ephemeral: value.is_ephemeral,
            instances_bytes: value.instances_bytes,
            instances_count: value.instances_count,
            shared_pools_bytes: value.shared_pools_bytes,
            assets_bytes: value.assets_bytes,
            libraries_bytes: value.libraries_bytes,
            versions_bytes: value.versions_bytes,
            managed_java_bytes: value.managed_java_bytes,
            cache_bytes: value.cache_bytes,
            logs_bytes: value.logs_bytes,
            database_bytes: value.database_bytes,
            settings_bytes: value.settings_bytes,
            meta_cache_entries: value.meta_cache_entries,
            total_bytes: value.total_bytes,
        }
    }
}

/// Result returned after purging download temp files, artwork cache, and SQLite metadata cache.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct CacheCleanupResultDto {
    /// Bytes reclaimed under `cache/`.
    pub freed_bytes: u64,
    /// Number of files deleted under `cache/`.
    pub removed_files: u64,
    /// Number of SQLite `meta_cache` rows removed.
    pub cleared_meta_entries: u64,
    /// Immediately refreshed storage statistics snapshot after cleanup.
    pub stats: StorageStatsDto,
}
