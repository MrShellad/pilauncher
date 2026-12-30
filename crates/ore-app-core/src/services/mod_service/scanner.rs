//! Parallel `(normalized_name, size, mtime_ns)`-cached `mods/` directory scanner (**L3**).
//!
//! Fingerprint cache keying (`size + modified_at_ns + path.trim_end_matches(".disabled")`)
//! is adapted from Modrinth App (`packages/app-lib/src/state/instances/commands/sync_content_files.rs`
//! and `state/cache.rs`, GNU GPL v3.0-only) so repeat list opens and `.jar <-> .jar.disabled`
//! toggles reuse cached metadata & SHA-1 with zero disk re-hashing and zero ZIP re-parsing.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use ore_domain::{InstalledMod, OreError, OreResult, StorageError};
use ore_ports::ContentArchiveInspector;

const MAX_PARSE_THREADS: usize = 8;

/// Computes the toggle-invariant stat cache key for a mod file.
///
/// Stripping `.disabled` ensures toggling `.jar <-> .jar.disabled` hits the exact same
/// cached entry without recomputing SHA-1 or re-parsing ZIP descriptors.
pub(crate) fn mod_stat_cache_key(file_name: &str, size_bytes: u64, modified_at_ns: u128) -> String {
    let normalized = file_name.trim_end_matches(".disabled");
    format!("{normalized}|{size_bytes}|{modified_at_ns}")
}

/// Reads `(size_bytes, modified_at_ns)` from filesystem metadata for fast cache lookup.
pub(crate) fn file_stat_fingerprint(path: &Path) -> Option<(u64, u128)> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let size = meta.len();
    let mtime_ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    Some((size, mtime_ns))
}

pub(crate) struct ModScanOutcome {
    pub mods: Vec<InstalledMod>,
    pub next_cache: HashMap<String, InstalledMod>,
    pub parsed_count: usize,
    pub cache_changed: bool,
}

struct ScannedFileCandidate {
    path: PathBuf,
    file_name: String,
    enabled: bool,
    cache_key: String,
}

/// Scans `mods_dir` using `existing_cache`, parsing only uncached/modified JARs in parallel.
pub(crate) fn scan_mods_dir_cached_blocking(
    mods_dir: &Path,
    existing_cache: &HashMap<String, InstalledMod>,
    inspector: &dyn ContentArchiveInspector,
) -> OreResult<ModScanOutcome> {
    if !mods_dir.is_dir() {
        return Ok(ModScanOutcome {
            mods: Vec::new(),
            next_cache: HashMap::new(),
            parsed_count: 0,
            cache_changed: !existing_cache.is_empty(),
        });
    }

    let read_dir = std::fs::read_dir(mods_dir).map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: mods_dir.to_path_buf(),
            message: err.to_string(),
        })
    })?;

    let mut hits: Vec<InstalledMod> = Vec::new();
    let mut misses: Vec<ScannedFileCandidate> = Vec::new();
    let mut next_cache: HashMap<String, InstalledMod> = HashMap::new();

    for entry in read_dir.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()).map(str::to_owned) else {
            continue;
        };
        if !(name.ends_with(".jar") || name.ends_with(".jar.disabled")) {
            continue;
        }
        let Some((size_bytes, mtime_ns)) = file_stat_fingerprint(&path) else {
            continue;
        };
        let enabled = name.ends_with(".jar");
        let key = mod_stat_cache_key(&name, size_bytes, mtime_ns);

        if let Some(cached) = existing_cache.get(&key) {
            let mut reused = cached.clone();
            reused.file_name = name;
            reused.enabled = enabled;
            // Clear ephemeral update badges; caller attaches fresh TTL update hints.
            reused.update_version_id = None;
            reused.update_version_number = None;
            next_cache.insert(key, reused.clone());
            hits.push(reused);
        } else {
            misses.push(ScannedFileCandidate {
                path,
                file_name: name,
                enabled,
                cache_key: key,
            });
        }
    }

    let parsed_count = misses.len();
    let parsed_misses = parse_misses_parallel(misses, inspector);
    for (key, parsed) in parsed_misses {
        next_cache.insert(key, parsed.clone());
        hits.push(parsed);
    }

    sort_installed_mods(&mut hits);
    let cache_changed = parsed_count > 0 || next_cache.len() != existing_cache.len();

    Ok(ModScanOutcome {
        mods: hits,
        next_cache,
        parsed_count,
        cache_changed,
    })
}

fn parse_misses_parallel(
    misses: Vec<ScannedFileCandidate>,
    inspector: &dyn ContentArchiveInspector,
) -> Vec<(String, InstalledMod)> {
    if misses.is_empty() {
        return Vec::new();
    }
    if misses.len() <= 2 {
        return misses
            .into_iter()
            .filter_map(|cand| {
                let mut item = inspector.inspect_mod_jar(&cand.path, None).ok()?;
                item.file_name = cand.file_name;
                item.enabled = cand.enabled;
                Some((cand.cache_key, item))
            })
            .collect();
    }

    let worker_count = misses.len().min(MAX_PARSE_THREADS);
    let chunk_size = misses.len().div_ceil(worker_count);
    let mut results = Vec::with_capacity(misses.len());

    std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(worker_count);
        for chunk in misses.chunks(chunk_size) {
            handles.push(scope.spawn(move || {
                chunk
                    .iter()
                    .filter_map(|cand| {
                        let mut item = inspector.inspect_mod_jar(&cand.path, None).ok()?;
                        item.file_name = cand.file_name.clone();
                        item.enabled = cand.enabled;
                        Some((cand.cache_key.clone(), item))
                    })
                    .collect::<Vec<_>>()
            }));
        }
        for handle in handles {
            if let Ok(part) = handle.join() {
                results.extend(part);
            }
        }
    });

    results
}

/// Deterministic sort order: enabled mods first, then alphabetical by display name & filename.
pub(crate) fn sort_installed_mods(items: &mut [InstalledMod]) {
    items.sort_by(|a, b| {
        b.enabled
            .cmp(&a.enabled)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.file_name.cmp(&b.file_name))
    });
}
