//! Mojang `version_manifest_v2.json` HTTP client with ETag validation, SQLite `meta_cache`
//! persistence, offline fallback, and local Minecraft Wiki Key Artwork disk caching.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use ore_domain::{NetworkError, OreError, OreResult, ResourceKind, StorageError};
use ore_ports::{Downloader, FetchRequest, MetaCacheEntry, MetaCacheRepository};
use reqwest::StatusCode;
use reqwest::header::{CONTENT_TYPE, ETAG, IF_NONE_MATCH};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

use crate::artwork::{
    bundled_artwork_uri, materialize_embedded_artwork_uri, path_to_file_uri, resolve_group_meta,
};

/// Official Mojang Piston Meta V2 version manifest endpoint.
pub const MOJANG_VERSION_MANIFEST_V2_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

const CACHE_KEY_MANIFEST_V2: &str = "mojang_version_manifest_v2";
const CACHE_TTL_SECS: i64 = 1800; // 30 minutes fresh window before revalidating via ETag
const USER_AGENT: &str = concat!("OreLauncher/", env!("CARGO_PKG_VERSION"), " (GPL-3.0-only)");

/// Latest release and snapshot pointers inside Mojang's version manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MojangLatest {
    /// Latest official release ID (e.g. `"26.4.1"`).
    pub release: String,
    /// Latest snapshot ID (e.g. `"26.4.1"`).
    pub snapshot: String,
}

/// Individual version record from Mojang's `version_manifest_v2.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MojangVersionEntry {
    /// Version identifier (e.g. `"26.4.1"`, `"1.21.4"`, `"25w06a"`).
    pub id: String,
    /// Classification (`"release"`, `"snapshot"`, `"old_beta"`, `"old_alpha"`).
    #[serde(rename = "type")]
    pub release_type: String,
    /// Direct URL to the version's detailed metadata JSON.
    pub url: String,
    /// Last metadata update timestamp (UTC).
    pub time: DateTime<Utc>,
    /// Official release timestamp (UTC).
    #[serde(rename = "releaseTime")]
    pub release_time: DateTime<Utc>,
    /// SHA-1 checksum of the version JSON.
    pub sha1: String,
    /// Mojang player safety compliance level.
    #[serde(rename = "complianceLevel", default)]
    pub compliance_level: u8,
}

/// Deserialized root object of `version_manifest_v2.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MojangVersionManifest {
    /// Latest release/snapshot pointers.
    pub latest: MojangLatest,
    /// Full reverse-chronological list of official Minecraft Java Edition versions.
    pub versions: Vec<MojangVersionEntry>,
}

/// Result returned by [`MojangMetaClient::fetch_manifest`].
#[derive(Debug, Clone)]
pub struct ManifestFetchOutcome {
    /// Parsed Mojang manifest.
    pub manifest: MojangVersionManifest,
    /// `true` when served from SQLite cache or built-in offline fallback.
    pub from_cache: bool,
}

/// Async Mojang metadata & Wiki artwork client backed by [`MetaCacheRepository`].
pub struct MojangMetaClient {
    http: reqwest::Client,
    cache: Arc<dyn MetaCacheRepository>,
    downloader: Option<Arc<dyn Downloader>>,
}

impl MojangMetaClient {
    /// Constructs a new [`MojangMetaClient`] using the injected metadata cache repository.
    pub fn new(cache: Arc<dyn MetaCacheRepository>) -> OreResult<Self> {
        Self::build(cache, None)
    }

    /// Constructs a new [`MojangMetaClient`] routing manifest fetches through `downloader`
    /// so active mirror (BMCLAPI / custom) and HTTP/SOCKS5 proxy settings apply automatically.
    pub fn with_downloader(
        cache: Arc<dyn MetaCacheRepository>,
        downloader: Arc<dyn Downloader>,
    ) -> OreResult<Self> {
        Self::build(cache, Some(downloader))
    }

    fn build(
        cache: Arc<dyn MetaCacheRepository>,
        downloader: Option<Arc<dyn Downloader>>,
    ) -> OreResult<Self> {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(Duration::from_secs(6))
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|err| {
                OreError::Network(NetworkError::Transport {
                    url: MOJANG_VERSION_MANIFEST_V2_URL.to_owned(),
                    attempts: 0,
                    message: format!("failed to build HTTP client: {err}"),
                })
            })?;

        Ok(Self {
            http,
            cache,
            downloader,
        })
    }

    /// Returns the locally cached SQLite manifest (or built-in fallback) immediately without network IO.
    pub async fn cached_manifest(&self) -> OreResult<ManifestFetchOutcome> {
        let cached = self.cache.get(CACHE_KEY_MANIFEST_V2).await?;
        Ok(self.offline_fallback(cached.as_ref()))
    }

    /// Fetches Mojang's `version_manifest_v2.json` with ETag revalidation and SQLite caching.
    ///
    /// - Returns cached manifest immediately when `< 30m` fresh (unless `force_refresh == true`).
    /// - Uses `If-None-Match` conditional GET to avoid redundant downloads (`304 Not Modified`).
    /// - Gracefully degrades to SQLite cache or embedded official snapshot when offline.
    pub async fn fetch_manifest(&self, force_refresh: bool) -> OreResult<ManifestFetchOutcome> {
        let mut cached = self.cache.get(CACHE_KEY_MANIFEST_V2).await?;
        let now = Utc::now();

        if !force_refresh
            && let Some(ref entry) = cached
            && (now - entry.fetched_at).num_seconds() < CACHE_TTL_SECS
            && let Ok(manifest) = serde_json::from_str::<MojangVersionManifest>(&entry.payload_json)
        {
            return Ok(ManifestFetchOutcome {
                manifest,
                from_cache: true,
            });
        }

        if is_offline_mode() {
            return Ok(self.offline_fallback(cached.as_ref()));
        }

        if let Some(ref downloader) = self.downloader {
            let mut fetch_req =
                FetchRequest::get(MOJANG_VERSION_MANIFEST_V2_URL, ResourceKind::Metadata);
            if let Some(ref entry) = cached
                && let Some(ref etag) = entry.etag
            {
                fetch_req = fetch_req.with_etag(etag.clone());
            }
            match downloader
                .fetch_bytes(fetch_req, CancellationToken::new())
                .await
            {
                Ok(resp) if resp.status == 304 => {
                    if let Some(ref mut entry) = cached
                        && let Ok(manifest) =
                            serde_json::from_str::<MojangVersionManifest>(&entry.payload_json)
                    {
                        entry.fetched_at = now;
                        let _ = self.cache.put(entry).await;
                        info!("Mojang version manifest unchanged (304 Not Modified)");
                        return Ok(ManifestFetchOutcome {
                            manifest,
                            from_cache: true,
                        });
                    }
                }
                Ok(resp) if (200..300).contains(&resp.status) => {
                    match String::from_utf8(resp.body) {
                        Ok(body) => match serde_json::from_str::<MojangVersionManifest>(&body) {
                            Ok(manifest) => {
                                info!(
                                    resolved_url = %resp.resolved_url,
                                    latest_release = %manifest.latest.release,
                                    total_versions = manifest.versions.len(),
                                    "Fetched live Mojang version_manifest_v2.json via universal downloader"
                                );
                                let cache_entry = MetaCacheEntry {
                                    cache_key: CACHE_KEY_MANIFEST_V2.to_owned(),
                                    etag: resp.etag,
                                    payload_json: body,
                                    fetched_at: now,
                                };
                                if let Err(err) = self.cache.put(&cache_entry).await {
                                    warn!("Failed to cache Mojang manifest in SQLite: {err}");
                                }
                                return Ok(ManifestFetchOutcome {
                                    manifest,
                                    from_cache: false,
                                });
                            }
                            Err(err) => {
                                warn!("Failed to parse Mojang version_manifest_v2.json: {err}");
                            }
                        },
                        Err(err) => {
                            warn!("Mojang version_manifest_v2.json was not valid UTF-8: {err}");
                        }
                    }
                }
                Ok(resp) => {
                    warn!(
                        status = resp.status,
                        "Unexpected HTTP status from Mojang version_manifest_v2.json"
                    );
                }
                Err(err) => {
                    warn!("Unable to reach Mojang version_manifest_v2.json via downloader: {err}");
                }
            }
            return Ok(self.offline_fallback(cached.as_ref()));
        }

        let mut req = self.http.get(MOJANG_VERSION_MANIFEST_V2_URL);
        if let Some(ref entry) = cached
            && let Some(ref etag) = entry.etag
        {
            req = req.header(IF_NONE_MATCH, etag.as_str());
        }

        match req.send().await {
            Ok(resp) if resp.status() == StatusCode::NOT_MODIFIED => {
                if let Some(ref mut entry) = cached
                    && let Ok(manifest) =
                        serde_json::from_str::<MojangVersionManifest>(&entry.payload_json)
                {
                    entry.fetched_at = now;
                    let _ = self.cache.put(entry).await;
                    info!("Mojang version manifest unchanged (304 Not Modified)");
                    return Ok(ManifestFetchOutcome {
                        manifest,
                        from_cache: true,
                    });
                }
            }
            Ok(resp) if resp.status().is_success() => {
                let etag = resp
                    .headers()
                    .get(ETAG)
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_owned);
                match resp.text().await {
                    Ok(body) => match serde_json::from_str::<MojangVersionManifest>(&body) {
                        Ok(manifest) => {
                            info!(
                                latest_release = %manifest.latest.release,
                                total_versions = manifest.versions.len(),
                                "Fetched live Mojang version_manifest_v2.json"
                            );
                            let cache_entry = MetaCacheEntry {
                                cache_key: CACHE_KEY_MANIFEST_V2.to_owned(),
                                etag,
                                payload_json: body,
                                fetched_at: now,
                            };
                            if let Err(err) = self.cache.put(&cache_entry).await {
                                warn!("Failed to cache Mojang manifest in SQLite: {err}");
                            }
                            return Ok(ManifestFetchOutcome {
                                manifest,
                                from_cache: false,
                            });
                        }
                        Err(err) => {
                            warn!("Failed to parse Mojang version_manifest_v2.json: {err}");
                        }
                    },
                    Err(err) => {
                        warn!("Failed to read Mojang version_manifest_v2.json body: {err}");
                    }
                }
            }
            Ok(resp) => {
                warn!(
                    status = %resp.status(),
                    "Unexpected HTTP status from Mojang version_manifest_v2.json"
                );
            }
            Err(err) => {
                warn!("Unable to reach Mojang version_manifest_v2.json: {err}");
            }
        }

        Ok(self.offline_fallback(cached.as_ref()))
    }

    /// Resolves the Key Artwork URI for `group_id`:
    /// 1. Returns the project-bundled asset under `ui/assets/artwork/` when present on disk.
    /// 2. Materializes the compile-time embedded artwork into `<cache_dir>/artwork/` (0ms, offline).
    /// 3. For future drops not yet embedded, downloads and caches under `<cache_dir>/artwork/`.
    pub async fn ensure_artwork_uri(&self, group_id: &str, cache_dir: &Path) -> Option<String> {
        if let Some(bundled) = bundled_artwork_uri(group_id) {
            return Some(bundled);
        }
        if let Some(embedded) = materialize_embedded_artwork_uri(group_id, cache_dir) {
            return Some(embedded);
        }

        let meta = resolve_group_meta(group_id);
        let url = meta.remote_artwork_url;
        let ext = if url.ends_with(".jpg") || url.ends_with(".jpeg") {
            "jpg"
        } else {
            "png"
        };
        let safe_id: String = group_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let art_dir = cache_dir.join("artwork");
        let target_path = art_dir.join(format!("{safe_id}.{ext}"));

        if tokio::fs::try_exists(&target_path).await.unwrap_or(false) {
            return Some(path_to_file_uri(&target_path));
        }

        if is_offline_mode() {
            return None;
        }

        match self
            .download_artwork_to_disk(&url, &art_dir, &target_path)
            .await
        {
            Ok(()) => Some(path_to_file_uri(&target_path)),
            Err(err) => {
                warn!(group_id, url = %url, "Failed to download Minecraft Wiki artwork: {err}");
                // Fall back to direct HTTPS URL so NSH's own image loader can still retry later.
                Some(url)
            }
        }
    }

    async fn download_artwork_to_disk(
        &self,
        url: &str,
        art_dir: &Path,
        target_path: &Path,
    ) -> OreResult<()> {
        let resp = self.http.get(url).send().await.map_err(|err| {
            OreError::Network(NetworkError::Transport {
                url: url.to_owned(),
                attempts: 1,
                message: err.to_string(),
            })
        })?;

        if !resp.status().is_success() {
            return Err(OreError::Network(NetworkError::HttpStatus {
                status: resp.status().as_u16(),
                url: url.to_owned(),
                message: resp.status().to_string(),
            }));
        }

        let is_image = resp
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_none_or(|ct| ct.starts_with("image/"));
        if !is_image {
            return Err(OreError::Network(NetworkError::Transport {
                url: url.to_owned(),
                attempts: 1,
                message: "artwork response was not an image".to_owned(),
            }));
        }

        let bytes = resp.bytes().await.map_err(|err| {
            OreError::Network(NetworkError::Transport {
                url: url.to_owned(),
                attempts: 1,
                message: format!("failed to read artwork bytes: {err}"),
            })
        })?;
        if bytes.is_empty() {
            return Err(OreError::Network(NetworkError::Transport {
                url: url.to_owned(),
                attempts: 1,
                message: "artwork response was empty".to_owned(),
            }));
        }

        tokio::fs::create_dir_all(art_dir).await.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: art_dir.to_path_buf(),
                message: err.to_string(),
            })
        })?;
        let tmp_path = PathBuf::from(format!("{}.tmp", target_path.display()));
        tokio::fs::write(&tmp_path, &bytes).await.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: tmp_path.clone(),
                message: err.to_string(),
            })
        })?;
        tokio::fs::rename(&tmp_path, target_path)
            .await
            .map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: target_path.to_path_buf(),
                    message: err.to_string(),
                })
            })?;
        Ok(())
    }

    fn offline_fallback(&self, cached: Option<&MetaCacheEntry>) -> ManifestFetchOutcome {
        if let Some(entry) = cached
            && let Ok(manifest) = serde_json::from_str::<MojangVersionManifest>(&entry.payload_json)
        {
            return ManifestFetchOutcome {
                manifest,
                from_cache: true,
            };
        }
        ManifestFetchOutcome {
            manifest: embedded_fallback_manifest(),
            from_cache: true,
        }
    }
}

fn is_offline_mode() -> bool {
    std::env::var("ORE_OFFLINE_META")
        .ok()
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
}

/// Minimal embedded snapshot of real Mojang releases used ONLY when completely offline with a cold cache.
fn embedded_fallback_manifest() -> MojangVersionManifest {
    let rows = [
        ("26.4.1", "release", "2026-12-17T14:36:40+00:00"),
        ("26.4", "release", "2026-12-08T09:55:40+00:00"),
        ("26.4-snapshot-1", "snapshot", "2026-11-18T12:00:00+00:00"),
        ("26.3", "release", "2026-09-15T11:23:02+00:00"),
        ("26.2", "release", "2026-06-16T12:03:33+00:00"),
        ("26.1.2", "release", "2026-04-09T10:12:23+00:00"),
        ("26.1", "release", "2026-03-24T12:11:04+00:00"),
        ("1.21.11", "release", "2025-12-09T12:23:30+00:00"),
        ("1.21.5", "release", "2025-03-25T12:14:58+00:00"),
        ("1.21.4", "release", "2024-12-03T10:12:57+00:00"),
        ("1.21.1", "release", "2024-08-08T12:24:45+00:00"),
        ("1.21", "release", "2024-06-13T08:24:03+00:00"),
        ("1.20.6", "release", "2024-04-29T12:40:45+00:00"),
        ("1.20.4", "release", "2023-12-07T12:56:20+00:00"),
        ("1.20.1", "release", "2023-06-12T13:25:51+00:00"),
        ("1.19.4", "release", "2023-03-14T12:56:18+00:00"),
        ("1.19.2", "release", "2022-08-05T11:57:05+00:00"),
        ("1.18.2", "release", "2022-02-28T10:48:16+00:00"),
        ("1.16.5", "release", "2021-01-15T10:03:55+00:00"),
        ("1.12.2", "release", "2017-09-18T08:39:46+00:00"),
        ("1.8.9", "release", "2015-12-09T08:53:23+00:00"),
        ("b1.7.3", "old_beta", "2011-07-08T12:00:00+00:00"),
        ("a1.2.6", "old_alpha", "2010-12-03T12:00:00+00:00"),
    ];

    let versions = rows
        .into_iter()
        .map(|(id, rtype, iso)| {
            let dt = DateTime::parse_from_rfc3339(iso)
                .map(|d| d.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now());
            MojangVersionEntry {
                id: id.to_owned(),
                release_type: rtype.to_owned(),
                url: format!("{MOJANG_VERSION_MANIFEST_V2_URL}#{id}"),
                time: dt,
                release_time: dt,
                sha1: String::new(),
                compliance_level: 1,
            }
        })
        .collect();

    MojangVersionManifest {
        latest: MojangLatest {
            release: "26.4.1".to_owned(),
            snapshot: "26.4.1".to_owned(),
        },
        versions,
    }
}
