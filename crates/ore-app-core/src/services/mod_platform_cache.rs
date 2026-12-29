//! SQLite `meta_cache` serialization helpers for cached mod/pack platform metadata,
//! `(normalized_name, size, mtime_ns)` file-stat snapshots, and 30-minute update checks.
//!
//! Cache key & TTL design inspired by Modrinth App (`packages/app-lib/src/state/cache.rs`
//! and `sync_content_files.rs`, GNU GPL v3.0-only).

use std::collections::HashMap;

use chrono::{Duration as ChronoDuration, Utc};
use ore_domain::{InstalledMod, MarketProjectVersion, ModPlatformDependency};
use ore_ports::{MetaCacheEntry, MetaCacheRepository};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const PLATFORM_CACHE_PREFIX: &str = "mod_platform_v3:";
const URL_CACHE_PREFIX: &str = "mod_icon_url_v1:";
const UPDATE_CACHE_PREFIX: &str = "mod_update_v1:";
const STAT_CACHE_PREFIX: &str = "mod_file_stat_v1:";
const NOT_FOUND_TTL_HOURS: i64 = 24;
const UPDATE_CHECK_TTL_MINUTES: i64 = 30;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CachedPlatformDep {
    pub project_id: String,
    #[serde(default)]
    pub slug: Option<String>,
    pub title: String,
}

impl From<&CachedPlatformDep> for ModPlatformDependency {
    fn from(value: &CachedPlatformDep) -> Self {
        Self {
            project_id: value.project_id.clone(),
            slug: value.slug.clone(),
            title: value.title.clone(),
        }
    }
}

impl From<&ModPlatformDependency> for CachedPlatformDep {
    fn from(value: &ModPlatformDependency) -> Self {
        Self {
            project_id: value.project_id.clone(),
            slug: value.slug.clone(),
            title: value.title.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CachedModPlatformRecord {
    /// `"platform"` | `"not_found"` | `"embedded"`.
    pub source: String,
    /// Upstream content provider ID (`"modrinth"` | `"curseforge"`).
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub version_number: Option<String>,
    #[serde(default)]
    pub project_slug: Option<String>,
    #[serde(default)]
    pub icon_url: Option<String>,
    /// Filename inside `<data_root>/cache/mod-icons/` (e.g. `<icon_sha1>.png`).
    #[serde(default)]
    pub cache_file: Option<String>,
    #[serde(default)]
    pub required_deps: Vec<CachedPlatformDep>,
}

/// Cached 30-minute result of a marketplace update check for one mod.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CachedModUpdateRecord {
    /// Upstream provider ID that reported the update (`"modrinth"` | `"curseforge"`).
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub update_version_id: Option<String>,
    #[serde(default)]
    pub update_version_number: Option<String>,
    /// Full target version payload so single/bulk update can execute immediately without re-querying.
    #[serde(default)]
    pub target_version: Option<MarketProjectVersion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedUrlIconRecord {
    cache_file: String,
}

pub(crate) async fn read_platform_cache(
    meta_cache: &dyn MetaCacheRepository,
    archive_sha1: &str,
) -> Option<(CachedModPlatformRecord, bool)> {
    let key = format!(
        "{PLATFORM_CACHE_PREFIX}{}",
        archive_sha1.to_ascii_lowercase()
    );
    let entry = meta_cache.get(&key).await.ok().flatten()?;
    let parsed: CachedModPlatformRecord = serde_json::from_str(&entry.payload_json).ok()?;
    let is_fresh_negative = parsed.source == "not_found"
        && Utc::now().signed_duration_since(entry.fetched_at)
            < ChronoDuration::hours(NOT_FOUND_TTL_HOURS);
    Some((parsed, is_fresh_negative))
}

pub(crate) async fn write_platform_cache(
    meta_cache: &dyn MetaCacheRepository,
    archive_sha1: &str,
    rec: &CachedModPlatformRecord,
) {
    let key = format!(
        "{PLATFORM_CACHE_PREFIX}{}",
        archive_sha1.to_ascii_lowercase()
    );
    if let Ok(payload_json) = serde_json::to_string(rec) {
        let _ = meta_cache
            .put(&MetaCacheEntry {
                cache_key: key,
                etag: None,
                payload_json,
                fetched_at: Utc::now(),
            })
            .await;
    }
}

pub(crate) async fn read_url_icon_cache(
    meta_cache: &dyn MetaCacheRepository,
    icon_url: &str,
) -> Option<String> {
    let key = format!("{URL_CACHE_PREFIX}{icon_url}");
    let entry = meta_cache.get(&key).await.ok().flatten()?;
    let parsed: CachedUrlIconRecord = serde_json::from_str(&entry.payload_json).ok()?;
    Some(parsed.cache_file)
}

pub(crate) async fn write_url_icon_cache(
    meta_cache: &dyn MetaCacheRepository,
    icon_url: &str,
    cache_file: &str,
) {
    let key = format!("{URL_CACHE_PREFIX}{icon_url}");
    if let Ok(payload_json) = serde_json::to_string(&CachedUrlIconRecord {
        cache_file: cache_file.to_owned(),
    }) {
        let _ = meta_cache
            .put(&MetaCacheEntry {
                cache_key: key,
                etag: None,
                payload_json,
                fetched_at: Utc::now(),
            })
            .await;
    }
}

fn update_cache_key(archive_sha1: &str, loader: &str, game_version: &str) -> String {
    format!(
        "{UPDATE_CACHE_PREFIX}{}:{}:{}",
        archive_sha1.to_ascii_lowercase(),
        loader.trim().to_ascii_lowercase(),
        game_version.trim()
    )
}

pub(crate) async fn read_update_cache(
    meta_cache: &dyn MetaCacheRepository,
    archive_sha1: &str,
    loader: &str,
    game_version: &str,
) -> Option<CachedModUpdateRecord> {
    let key = update_cache_key(archive_sha1, loader, game_version);
    let entry = meta_cache.get(&key).await.ok().flatten()?;
    if Utc::now().signed_duration_since(entry.fetched_at)
        >= ChronoDuration::minutes(UPDATE_CHECK_TTL_MINUTES)
    {
        return None;
    }
    serde_json::from_str(&entry.payload_json).ok()
}

pub(crate) async fn write_update_cache(
    meta_cache: &dyn MetaCacheRepository,
    archive_sha1: &str,
    loader: &str,
    game_version: &str,
    rec: &CachedModUpdateRecord,
) {
    let key = update_cache_key(archive_sha1, loader, game_version);
    if let Ok(payload_json) = serde_json::to_string(rec) {
        let _ = meta_cache
            .put(&MetaCacheEntry {
                cache_key: key,
                etag: None,
                payload_json,
                fetched_at: Utc::now(),
            })
            .await;
    }
}

pub(crate) async fn read_instance_stat_cache(
    meta_cache: &dyn MetaCacheRepository,
    instance_id: Uuid,
) -> HashMap<String, InstalledMod> {
    let key = format!("{STAT_CACHE_PREFIX}{instance_id}");
    let Some(entry) = meta_cache.get(&key).await.ok().flatten() else {
        return HashMap::new();
    };
    serde_json::from_str(&entry.payload_json).unwrap_or_default()
}

pub(crate) async fn write_instance_stat_cache(
    meta_cache: &dyn MetaCacheRepository,
    instance_id: Uuid,
    entries: &HashMap<String, InstalledMod>,
) {
    let key = format!("{STAT_CACHE_PREFIX}{instance_id}");
    if let Ok(payload_json) = serde_json::to_string(entries) {
        let _ = meta_cache
            .put(&MetaCacheEntry {
                cache_key: key,
                etag: None,
                payload_json,
                fetched_at: Utc::now(),
            })
            .await;
    }
}
