//! Upstream mod loader version catalog queries, SQLite caching, Maven XML parsing,
//! and semantic version filtering/ordering for Fabric, Quilt, NeoForge, and Forge.

use std::collections::BTreeMap;

use chrono::Utc;
use ore_domain::{ModLoaderKind, OreError, OreResult, ResourceKind, StorageError};
use ore_ports::{
    Downloader, FetchRequest, LoaderVersionEntry, LoaderVersionsCatalog, MetaCacheEntry,
    MetaCacheRepository,
};
use serde::Deserialize;
use tokio_util::sync::CancellationToken;
use tracing::{debug, warn};

use super::{
    FABRIC_META_BASE_URL, FORGE_MAVEN_BASE_URL, FORGE_PROMOTIONS_URL, NEOFORGE_MAVEN_BASE_URL,
    QUILT_META_BASE_URL,
};

/// Local cache TTL for mod loader version lists (15 minutes).
const LOADER_CACHE_TTL_SECS: i64 = 15 * 60;

#[derive(Debug, Deserialize)]
struct FabricLoaderItem {
    loader: FabricLoaderMeta,
}

#[derive(Debug, Deserialize)]
struct FabricLoaderMeta {
    version: String,
    #[serde(default)]
    stable: bool,
}

#[derive(Debug, Deserialize)]
struct QuiltLoaderItem {
    loader: QuiltLoaderMeta,
}

#[derive(Debug, Deserialize)]
struct QuiltLoaderMeta {
    version: String,
}

#[derive(Debug, Deserialize)]
struct ForgePromotionsFile {
    #[serde(default)]
    promos: BTreeMap<String, String>,
}

/// Fetches (or returns SQLite-cached) available loader versions for `(game_version, loader_kind)`.
pub async fn fetch_loader_versions(
    game_version: &str,
    loader_kind: ModLoaderKind,
    force_refresh: bool,
    meta_cache: &dyn MetaCacheRepository,
    downloader: &dyn Downloader,
    cancel: CancellationToken,
) -> OreResult<LoaderVersionsCatalog> {
    let trimmed = game_version.trim();
    if loader_kind == ModLoaderKind::Vanilla {
        return Ok(LoaderVersionsCatalog {
            game_version: trimmed.to_owned(),
            loader_kind,
            supported: true,
            versions: Vec::new(),
            from_cache: true,
        });
    }

    let cache_key = format!("loader_versions:{}:{trimmed}", loader_kind.as_str());
    let cached_entry = meta_cache.get(&cache_key).await.ok().flatten();
    if !force_refresh
        && let Some(ref entry) = cached_entry
        && let Ok(mut parsed) = serde_json::from_str::<LoaderVersionsCatalog>(&entry.payload_json)
    {
        let age = Utc::now()
            .signed_duration_since(entry.fetched_at)
            .num_seconds();
        if age < LOADER_CACHE_TTL_SECS {
            parsed.from_cache = true;
            return Ok(parsed);
        }
    }

    let fresh_result = match loader_kind {
        ModLoaderKind::Vanilla => unreachable!(),
        ModLoaderKind::Fabric => fetch_fabric_versions(trimmed, downloader, cancel).await,
        ModLoaderKind::Quilt => fetch_quilt_versions(trimmed, downloader, cancel).await,
        ModLoaderKind::NeoForge => {
            fetch_neoforge_versions(trimmed, meta_cache, downloader, force_refresh, cancel).await
        }
        ModLoaderKind::Forge => {
            fetch_forge_versions(trimmed, meta_cache, downloader, force_refresh, cancel).await
        }
    };

    match fresh_result {
        Ok(catalog) => {
            if let Ok(payload_json) = serde_json::to_string(&catalog) {
                let _ = meta_cache
                    .put(&MetaCacheEntry {
                        cache_key,
                        etag: None,
                        payload_json,
                        fetched_at: Utc::now(),
                    })
                    .await;
            }
            Ok(catalog)
        }
        Err(err) => {
            if let Some(entry) = cached_entry
                && let Ok(mut stale) =
                    serde_json::from_str::<LoaderVersionsCatalog>(&entry.payload_json)
            {
                warn!(
                    game_version = trimmed,
                    loader = loader_kind.as_str(),
                    %err,
                    "Upstream loader metadata refresh failed; serving stale SQLite cache"
                );
                stale.from_cache = true;
                return Ok(stale);
            }
            Err(err)
        }
    }
}

pub(super) async fn resolve_concrete_loader_version(
    game_version: &str,
    loader_kind: ModLoaderKind,
    requested: Option<&str>,
    force_refresh: bool,
    meta_cache: &dyn MetaCacheRepository,
    downloader: &dyn Downloader,
    cancel: CancellationToken,
) -> OreResult<(String, Option<String>)> {
    let trimmed_req = requested.map(str::trim).filter(|s| !s.is_empty());

    if trimmed_req.is_none()
        || matches!(loader_kind, ModLoaderKind::Forge | ModLoaderKind::NeoForge)
    {
        let catalog = fetch_loader_versions(
            game_version,
            loader_kind,
            force_refresh,
            meta_cache,
            downloader,
            cancel,
        )
        .await?;

        if let Some(req) = trimmed_req {
            if let Some(found) = catalog
                .versions
                .iter()
                .find(|v| v.version == req || v.maven_version.as_deref() == Some(req))
            {
                return Ok((found.version.clone(), found.maven_version.clone()));
            }
            let synthesized_maven = if loader_kind == ModLoaderKind::Forge
                && !req.starts_with(&format!("{game_version}-"))
            {
                Some(format!("{game_version}-{req}"))
            } else if loader_kind == ModLoaderKind::NeoForge
                && game_version == "1.20.1"
                && !req.starts_with("1.20.1-")
            {
                Some(format!("1.20.1-{req}"))
            } else {
                None
            };
            return Ok((req.to_owned(), synthesized_maven));
        }

        let picked = catalog
            .versions
            .iter()
            .find(|v| v.recommended)
            .or_else(|| catalog.versions.first())
            .ok_or_else(|| OreError::NotFound {
                entity: "mod_loader_version",
                id: format!("{game_version}/{}", loader_kind.as_str()),
            })?;
        return Ok((picked.version.clone(), picked.maven_version.clone()));
    }

    Ok((trimmed_req.unwrap_or("latest").to_owned(), None))
}

async fn fetch_fabric_versions(
    game_version: &str,
    downloader: &dyn Downloader,
    cancel: CancellationToken,
) -> OreResult<LoaderVersionsCatalog> {
    let url = format!("{FABRIC_META_BASE_URL}/v2/versions/loader/{game_version}");
    let body = match downloader
        .fetch_bytes(FetchRequest::get(&url, ResourceKind::Metadata), cancel)
        .await
    {
        Ok(resp) => resp.body,
        Err(OreError::Network(ore_domain::NetworkError::HttpStatus { status, .. }))
            if status == 400 || status == 404 =>
        {
            return Ok(LoaderVersionsCatalog {
                game_version: game_version.to_owned(),
                loader_kind: ModLoaderKind::Fabric,
                supported: false,
                versions: Vec::new(),
                from_cache: false,
            });
        }
        Err(err) => return Err(err),
    };

    let items: Vec<FabricLoaderItem> = serde_json::from_slice(&body).map_err(|err| {
        OreError::Storage(StorageError::Serialization {
            context: "fabric_loader_versions",
            message: err.to_string(),
        })
    })?;

    let mut marked_rec = false;
    let mut versions: Vec<LoaderVersionEntry> = items
        .into_iter()
        .map(|item| {
            let recommended = if !marked_rec && item.loader.stable {
                marked_rec = true;
                true
            } else {
                false
            };
            LoaderVersionEntry {
                version: item.loader.version,
                stable: item.loader.stable,
                recommended,
                release_date: None,
                maven_version: None,
            }
        })
        .collect();
    if !marked_rec && let Some(first) = versions.first_mut() {
        first.recommended = true;
    }

    Ok(LoaderVersionsCatalog {
        game_version: game_version.to_owned(),
        loader_kind: ModLoaderKind::Fabric,
        supported: !versions.is_empty(),
        versions,
        from_cache: false,
    })
}

async fn fetch_quilt_versions(
    game_version: &str,
    downloader: &dyn Downloader,
    cancel: CancellationToken,
) -> OreResult<LoaderVersionsCatalog> {
    let url = format!("{QUILT_META_BASE_URL}/v3/versions/loader/{game_version}");
    let body = match downloader
        .fetch_bytes(FetchRequest::get(&url, ResourceKind::Metadata), cancel)
        .await
    {
        Ok(resp) => resp.body,
        Err(OreError::Network(ore_domain::NetworkError::HttpStatus { status, .. }))
            if status == 400 || status == 404 =>
        {
            return Ok(LoaderVersionsCatalog {
                game_version: game_version.to_owned(),
                loader_kind: ModLoaderKind::Quilt,
                supported: false,
                versions: Vec::new(),
                from_cache: false,
            });
        }
        Err(err) => return Err(err),
    };

    let items: Vec<QuiltLoaderItem> = serde_json::from_slice(&body).map_err(|err| {
        OreError::Storage(StorageError::Serialization {
            context: "quilt_loader_versions",
            message: err.to_string(),
        })
    })?;

    let mut raw_versions: Vec<String> = items.into_iter().map(|i| i.loader.version).collect();
    raw_versions.sort_by(|a, b| compare_version_strings(b, a));
    raw_versions.dedup();

    let mut marked_rec = false;
    let mut versions: Vec<LoaderVersionEntry> = raw_versions
        .into_iter()
        .map(|ver| {
            let lower = ver.to_ascii_lowercase();
            let stable = !lower.contains("beta") && !lower.contains("alpha");
            let recommended = if !marked_rec && stable {
                marked_rec = true;
                true
            } else {
                false
            };
            LoaderVersionEntry {
                version: ver,
                stable,
                recommended,
                release_date: None,
                maven_version: None,
            }
        })
        .collect();
    if !marked_rec && let Some(first) = versions.first_mut() {
        first.recommended = true;
    }

    Ok(LoaderVersionsCatalog {
        game_version: game_version.to_owned(),
        loader_kind: ModLoaderKind::Quilt,
        supported: !versions.is_empty(),
        versions,
        from_cache: false,
    })
}

async fn fetch_cached_maven_xml(
    cache_key: &str,
    url: &str,
    force_refresh: bool,
    meta_cache: &dyn MetaCacheRepository,
    downloader: &dyn Downloader,
    cancel: CancellationToken,
) -> OreResult<String> {
    let cached = meta_cache.get(cache_key).await.ok().flatten();
    if !force_refresh && let Some(ref entry) = cached {
        let age = Utc::now()
            .signed_duration_since(entry.fetched_at)
            .num_seconds();
        if age < LOADER_CACHE_TTL_SECS {
            return Ok(entry.payload_json.clone());
        }
    }

    match downloader
        .fetch_bytes(FetchRequest::get(url, ResourceKind::Metadata), cancel)
        .await
    {
        Ok(resp) => {
            let xml = String::from_utf8_lossy(&resp.body).into_owned();
            let _ = meta_cache
                .put(&MetaCacheEntry {
                    cache_key: cache_key.to_owned(),
                    etag: resp.etag,
                    payload_json: xml.clone(),
                    fetched_at: Utc::now(),
                })
                .await;
            Ok(xml)
        }
        Err(err) => {
            if let Some(entry) = cached {
                debug!(cache_key, %err, "Using stale cached Maven metadata XML");
                return Ok(entry.payload_json);
            }
            Err(err)
        }
    }
}

async fn fetch_neoforge_versions(
    game_version: &str,
    meta_cache: &dyn MetaCacheRepository,
    downloader: &dyn Downloader,
    force_refresh: bool,
    cancel: CancellationToken,
) -> OreResult<LoaderVersionsCatalog> {
    if game_version == "1.20.1" {
        let xml = fetch_cached_maven_xml(
            "maven_xml:neoforge_legacy_1_20_1",
            &format!("{NEOFORGE_MAVEN_BASE_URL}/net/neoforged/forge/maven-metadata.xml"),
            force_refresh,
            meta_cache,
            downloader,
            cancel,
        )
        .await?;
        let all = parse_maven_metadata_versions(&xml);
        let versions = filter_neoforge_1201_versions(&all);
        return Ok(LoaderVersionsCatalog {
            game_version: game_version.to_owned(),
            loader_kind: ModLoaderKind::NeoForge,
            supported: !versions.is_empty(),
            versions,
            from_cache: false,
        });
    }

    let prefixes = neoforge_prefixes_for_mc(game_version);
    if prefixes.is_empty() {
        return Ok(LoaderVersionsCatalog {
            game_version: game_version.to_owned(),
            loader_kind: ModLoaderKind::NeoForge,
            supported: false,
            versions: Vec::new(),
            from_cache: false,
        });
    }

    let xml = fetch_cached_maven_xml(
        "maven_xml:neoforge_releases",
        &format!("{NEOFORGE_MAVEN_BASE_URL}/net/neoforged/neoforge/maven-metadata.xml"),
        force_refresh,
        meta_cache,
        downloader,
        cancel,
    )
    .await?;
    let all = parse_maven_metadata_versions(&xml);
    let versions = filter_neoforge_versions(&all, &prefixes);

    Ok(LoaderVersionsCatalog {
        game_version: game_version.to_owned(),
        loader_kind: ModLoaderKind::NeoForge,
        supported: !versions.is_empty(),
        versions,
        from_cache: false,
    })
}

async fn fetch_forge_versions(
    game_version: &str,
    meta_cache: &dyn MetaCacheRepository,
    downloader: &dyn Downloader,
    force_refresh: bool,
    cancel: CancellationToken,
) -> OreResult<LoaderVersionsCatalog> {
    let xml = fetch_cached_maven_xml(
        "maven_xml:forge_releases",
        &format!("{FORGE_MAVEN_BASE_URL}/net/minecraftforge/forge/maven-metadata.xml"),
        force_refresh,
        meta_cache,
        downloader,
        cancel.clone(),
    )
    .await?;

    let promos: BTreeMap<String, String> = match fetch_cached_maven_xml(
        "json:forge_promotions_slim",
        FORGE_PROMOTIONS_URL,
        force_refresh,
        meta_cache,
        downloader,
        cancel,
    )
    .await
    {
        Ok(raw) => serde_json::from_str::<ForgePromotionsFile>(&raw)
            .map(|p| p.promos)
            .unwrap_or_default(),
        Err(_) => BTreeMap::new(),
    };

    let all = parse_maven_metadata_versions(&xml);
    let recommended_ver = promos
        .get(&format!("{game_version}-recommended"))
        .or_else(|| promos.get(&format!("{game_version}-latest")))
        .map(String::as_str);

    let versions = filter_forge_versions(game_version, &all, recommended_ver);

    Ok(LoaderVersionsCatalog {
        game_version: game_version.to_owned(),
        loader_kind: ModLoaderKind::Forge,
        supported: !versions.is_empty(),
        versions,
        from_cache: false,
    })
}

/// Pure function extracting `<version>...</version>` tags from a Maven `maven-metadata.xml` document.
pub fn parse_maven_metadata_versions(xml: &str) -> Vec<String> {
    let mut versions = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<version>") {
        let after = &rest[start + "<version>".len()..];
        let Some(end) = after.find("</version>") else {
            break;
        };
        let ver = after[..end].trim();
        if !ver.is_empty() {
            versions.push(ver.to_owned());
        }
        rest = &after[end + "</version>".len()..];
    }
    versions
}

/// Pure function mapping a Minecraft version to matching NeoForge Maven version prefixes.
pub fn neoforge_prefixes_for_mc(game_version: &str) -> Vec<String> {
    let trimmed = game_version.trim();
    let lower = trimmed.to_ascii_lowercase();
    if is_snapshot_like(&lower) {
        return Vec::new();
    }

    let parts: Vec<u32> = trimmed
        .split('.')
        .filter_map(|p| p.parse::<u32>().ok())
        .collect();
    if parts.len() < 2 {
        return Vec::new();
    }

    if parts[0] == 1 {
        let minor = parts[1];
        let patch = parts.get(2).copied().unwrap_or(0);
        if minor < 20 || (minor == 20 && patch < 2) {
            return Vec::new();
        }
        vec![format!("{minor}.{patch}.")]
    } else if parts[0] >= 26 {
        let year = parts[0];
        let drop = parts[1];
        let mut out = Vec::new();
        if let Some(patch) = parts.get(2).copied() {
            out.push(format!("{year}.{drop}.{patch}."));
        }
        out.push(format!("{year}.{drop}."));
        out
    } else {
        Vec::new()
    }
}

pub(super) fn filter_neoforge_versions(
    all: &[String],
    prefixes: &[String],
) -> Vec<LoaderVersionEntry> {
    let mut matched: Vec<String> = all
        .iter()
        .filter(|v| {
            let lower = v.to_ascii_lowercase();
            if lower.contains("snapshot") {
                return false;
            }
            prefixes.iter().any(|p| v.starts_with(p))
        })
        .cloned()
        .collect();
    matched.sort_by(|a, b| compare_version_strings(b, a));
    matched.dedup();

    let mut marked_rec = false;
    let mut out: Vec<LoaderVersionEntry> = matched
        .into_iter()
        .map(|ver| {
            let lower = ver.to_ascii_lowercase();
            let stable = !lower.contains("beta") && !lower.contains("alpha");
            let recommended = if !marked_rec && stable {
                marked_rec = true;
                true
            } else {
                false
            };
            LoaderVersionEntry {
                version: ver,
                stable,
                recommended,
                release_date: None,
                maven_version: None,
            }
        })
        .collect();
    if !marked_rec && let Some(first) = out.first_mut() {
        first.recommended = true;
    }
    out
}

fn filter_neoforge_1201_versions(all: &[String]) -> Vec<LoaderVersionEntry> {
    let mut matched: Vec<String> = all
        .iter()
        .filter(|v| v.starts_with("1.20.1-"))
        .cloned()
        .collect();
    matched.sort_by(|a, b| compare_version_strings(b, a));
    matched.dedup();

    let mut marked_rec = false;
    let mut out: Vec<LoaderVersionEntry> = matched
        .into_iter()
        .map(|mv| {
            let display = mv.strip_prefix("1.20.1-").unwrap_or(&mv).to_owned();
            let lower = display.to_ascii_lowercase();
            let stable = !lower.contains("beta") && !lower.contains("alpha");
            let recommended = if !marked_rec && stable {
                marked_rec = true;
                true
            } else {
                false
            };
            LoaderVersionEntry {
                version: display,
                stable,
                recommended,
                release_date: None,
                maven_version: Some(mv),
            }
        })
        .collect();
    if !marked_rec && let Some(first) = out.first_mut() {
        first.recommended = true;
    }
    out
}

/// Pure function filtering Forge Maven versions for `game_version` and ordering newest first.
pub fn filter_forge_versions(
    game_version: &str,
    all_maven_versions: &[String],
    recommended_forge_version: Option<&str>,
) -> Vec<LoaderVersionEntry> {
    let prefix = format!("{game_version}-");
    let mut matched: Vec<(String, String)> = all_maven_versions
        .iter()
        .filter_map(|mv| {
            let rest = mv.strip_prefix(&prefix)?;
            let display = rest
                .strip_suffix(&format!("-{game_version}"))
                .unwrap_or(rest)
                .to_owned();
            if display.is_empty() {
                return None;
            }
            Some((display, mv.clone()))
        })
        .collect();

    matched.sort_by(|a, b| compare_version_strings(&b.0, &a.0));
    matched.dedup_by(|a, b| a.0 == b.0);

    let mut marked_rec = false;
    let mut out: Vec<LoaderVersionEntry> = matched
        .into_iter()
        .map(|(display, mv)| {
            let lower = display.to_ascii_lowercase();
            let stable = !lower.contains("beta") && !lower.contains("alpha");
            let recommended = if let Some(rec) = recommended_forge_version {
                if display == rec {
                    marked_rec = true;
                    true
                } else {
                    false
                }
            } else {
                false
            };
            LoaderVersionEntry {
                version: display,
                stable,
                recommended,
                release_date: None,
                maven_version: Some(mv),
            }
        })
        .collect();

    if !marked_rec && let Some(first) = out.first_mut() {
        first.recommended = true;
    }
    out
}

fn is_snapshot_like(lower: &str) -> bool {
    lower.contains("-pre")
        || lower.contains("-rc")
        || lower.contains("snapshot")
        || lower.starts_with("b1.")
        || lower.starts_with("a1.")
        || lower.starts_with("rd-")
        || lower.starts_with("c0.")
        || lower.starts_with("inf-")
        || (lower.len() >= 6
            && lower.as_bytes()[0].is_ascii_digit()
            && lower.as_bytes()[1].is_ascii_digit()
            && lower.as_bytes()[2] == b'w')
}

fn compare_version_strings(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> (Vec<u64>, bool, String) {
        let (core, suffix) = match s.split_once('-') {
            Some((c, rest)) => (c, rest.to_ascii_lowercase()),
            None => (s, String::new()),
        };
        let nums: Vec<u64> = core
            .split('.')
            .map(|seg| seg.parse::<u64>().unwrap_or(0))
            .collect();
        let is_stable = suffix.is_empty();
        (nums, is_stable, suffix)
    };
    let pa = parse(a);
    let pb = parse(b);
    pa.0.cmp(&pb.0)
        .then_with(|| pa.1.cmp(&pb.1))
        .then_with(|| pa.2.cmp(&pb.2))
        .then_with(|| a.cmp(b))
}
