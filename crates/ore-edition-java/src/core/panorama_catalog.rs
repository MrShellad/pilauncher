//! Read-only Minecraft Java Edition panorama catalog scanner (**L2**).
//!
//! Scans already-downloaded Mojang client JARs (`versions/<ver>/<ver>.jar`),
//! Mojang asset indexes (`assets/indexes/*.json` + `assets/objects/`),
//! instance resource packs, and user-chosen custom folders/ZIPs without
//! downloading or copying copyrighted assets.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ore_domain::{
    MC_ASSET_PANORAMA_PREFIX, MC_PANORAMA_PREFIX, OreResult, PANORAMA_FACE_NAMES,
    PANORAMA_OVERLAY_NAME, PanoramaArchiveKind, PanoramaPackInfo, PanoramaSourceKind,
    ResolvedPanoramaSource,
};
use ore_ports::PanoramaCatalogSource;
use parking_lot::Mutex;
use serde::Deserialize;
use zip::ZipArchive;

/// Minimum valid panorama face dimension (px) to filter out Mojang's 69-byte 1×1 transparent stubs.
const MIN_PANORAMA_FACE_DIM: u32 = 16;

/// Defensive upper bound for a single uncompressed panorama face PNG (`32 MiB`).
const MAX_PANORAMA_FACE_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
struct FileStamp {
    len: u64,
    modified: Option<SystemTime>,
}

fn file_stamp(path: &Path) -> Option<FileStamp> {
    let meta = fs::metadata(path).ok()?;
    Some(FileStamp {
        len: meta.len(),
        modified: meta.modified().ok(),
    })
}

type ZipInspectionResult = Option<(String, bool)>;
type ZipInspectionCache = HashMap<PathBuf, (FileStamp, ZipInspectionResult)>;
type AssetIndexInspectionCache = HashMap<PathBuf, (FileStamp, Option<bool>)>;

#[derive(Debug, Deserialize)]
struct VersionJsonAssetRef {
    #[serde(rename = "assetIndex", default)]
    asset_index: Option<AssetIndexIdRef>,
    #[serde(rename = "inheritsFrom", default)]
    inherits_from: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AssetIndexIdRef {
    id: String,
}

#[derive(Debug, Deserialize)]
struct MojangAssetIndexFile {
    #[serde(default)]
    objects: BTreeMap<String, MojangAssetObject>,
}

#[derive(Debug, Deserialize)]
struct MojangAssetObject {
    hash: String,
    #[serde(default)]
    size: u64,
}

/// Read-only filesystem, Mojang asset-index, and ZIP/JAR scanner implementing [`PanoramaCatalogSource`].
///
/// Caches ZIP & asset-index inspection results keyed by `(path, file_size, mtime)` so
/// repeated UI refreshes, page switches, and slider updates perform zero archive re-parsing.
#[derive(Debug)]
pub struct LocalPanoramaCatalog {
    versions_dir: PathBuf,
    assets_dir: PathBuf,
    instances_dir: PathBuf,
    zip_cache: Mutex<ZipInspectionCache>,
    asset_index_cache: Mutex<AssetIndexInspectionCache>,
}

impl LocalPanoramaCatalog {
    /// Creates a read-only scanner anchored to the launcher's `versions/`, `assets/`, and `instances/` roots.
    pub fn new(versions_dir: PathBuf, assets_dir: PathBuf, instances_dir: PathBuf) -> Self {
        Self {
            versions_dir,
            assets_dir,
            instances_dir,
            zip_cache: Mutex::new(HashMap::new()),
            asset_index_cache: Mutex::new(HashMap::new()),
        }
    }

    fn inspect_zip_cached(&self, path: &Path) -> Option<(String, bool)> {
        let stamp = file_stamp(path)?;
        if let Some((cached_stamp, cached_res)) = self.zip_cache.lock().get(path)
            && *cached_stamp == stamp
        {
            return cached_res.clone();
        }
        let inspected = inspect_zip_for_panorama(path);
        let mut cache = self.zip_cache.lock();
        if cache.len() >= 128 && !cache.contains_key(path) {
            cache.clear();
        }
        cache.insert(path.to_path_buf(), (stamp, inspected.clone()));
        inspected
    }

    fn inspect_asset_index_cached(&self, index_path: &Path) -> Option<bool> {
        let stamp = file_stamp(index_path)?;
        if let Some((cached_stamp, cached_res)) = self.asset_index_cache.lock().get(index_path)
            && *cached_stamp == stamp
        {
            return *cached_res;
        }
        let inspected =
            inspect_asset_index_for_panorama(index_path, &self.assets_dir.join("objects"));
        let mut cache = self.asset_index_cache.lock();
        if cache.len() >= 64 && !cache.contains_key(index_path) {
            cache.clear();
        }
        cache.insert(index_path.to_path_buf(), (stamp, inspected));
        inspected
    }

    /// Resolves the `assetIndex.id` referenced by `versions/<ver>/<ver>.json` (following one
    /// `inheritsFrom` hop for modded version profiles).
    fn resolve_version_asset_index_id(&self, version_id: &str) -> Option<String> {
        let mut current = version_id.trim().to_owned();
        for _ in 0..2 {
            if !is_safe_single_segment(&current) {
                return None;
            }
            let json_path = self
                .versions_dir
                .join(&current)
                .join(format!("{current}.json"));
            let raw = fs::read_to_string(&json_path).ok()?;
            let parsed: VersionJsonAssetRef = serde_json::from_str(&raw).ok()?;
            if let Some(id) = parsed
                .asset_index
                .map(|a| a.id.trim().to_owned())
                .filter(|id| is_safe_single_segment(id))
            {
                return Some(id);
            }
            current = parsed.inherits_from?;
        }
        None
    }

    fn resolve_version_asset_index(&self, version_id: &str) -> Option<ResolvedPanoramaSource> {
        let index_id = self.resolve_version_asset_index_id(version_id)?;
        let index_path = self
            .assets_dir
            .join("indexes")
            .join(format!("{index_id}.json"));
        let has_overlay = self.inspect_asset_index_cached(&index_path)?;
        Some(ResolvedPanoramaSource {
            info: PanoramaPackInfo {
                id: version_id.to_owned(),
                label: format!("Minecraft {version_id}"),
                source_kind: PanoramaSourceKind::InstalledVersion,
                has_overlay,
            },
            archive_kind: PanoramaArchiveKind::AssetIndex,
            source_path: index_path,
            entry_prefix: self.assets_dir.join("objects").display().to_string(),
        })
    }
}

impl PanoramaCatalogSource for LocalPanoramaCatalog {
    fn list_installed_versions(&self) -> OreResult<Vec<PanoramaPackInfo>> {
        if !self.versions_dir.is_dir() {
            return Ok(Vec::new());
        }
        let Ok(entries) = fs::read_dir(&self.versions_dir) else {
            return Ok(Vec::new());
        };

        let mut found = Vec::new();
        for entry in entries.flatten() {
            let dir_path = entry.path();
            if !dir_path.is_dir() {
                continue;
            }
            let Some(version_id) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if !is_safe_single_segment(&version_id) {
                continue;
            }
            let jar_path = dir_path.join(format!("{version_id}.jar"));
            if !jar_path.is_file() {
                continue;
            }
            // Prefer modern Mojang asset-index panoramas (1.21+ / 26.x), then fall back to classic JARs.
            if let Some(resolved) = self.resolve_version_asset_index(&version_id) {
                found.push(resolved.info);
            } else if let Some((_, has_overlay)) = self.inspect_zip_cached(&jar_path) {
                found.push(PanoramaPackInfo {
                    id: version_id.clone(),
                    label: format!("Minecraft {version_id}"),
                    source_kind: PanoramaSourceKind::InstalledVersion,
                    has_overlay,
                });
            }
        }

        found.sort_by(|a, b| compare_version_desc(&a.id, &b.id));
        Ok(found)
    }

    fn resolve_version_jar(&self, version_id: &str) -> OreResult<Option<ResolvedPanoramaSource>> {
        let trimmed = version_id.trim();
        if !is_safe_single_segment(trimmed) {
            return Ok(None);
        }
        // 1. Modern Minecraft (1.21+ / 26.x): real 1024×1024 panoramas live in `assets/objects/`
        //    indexed via `versions/<ver>/<ver>.json` -> `assets/indexes/<id>.json`.
        if let Some(resolved) = self.resolve_version_asset_index(trimmed) {
            return Ok(Some(resolved));
        }

        // 2. Classic Minecraft: real panoramas are bundled directly inside `versions/<ver>/<ver>.jar`.
        let jar_path = self
            .versions_dir
            .join(trimmed)
            .join(format!("{trimmed}.jar"));
        if !jar_path.is_file() {
            return Ok(None);
        }
        let Some((entry_prefix, has_overlay)) = self.inspect_zip_cached(&jar_path) else {
            return Ok(None);
        };
        Ok(Some(ResolvedPanoramaSource {
            info: PanoramaPackInfo {
                id: trimmed.to_owned(),
                label: format!("Minecraft {trimmed}"),
                source_kind: PanoramaSourceKind::InstalledVersion,
                has_overlay,
            },
            archive_kind: PanoramaArchiveKind::ZipArchive,
            source_path: jar_path,
            entry_prefix,
        }))
    }

    fn resolve_instance_resource_pack(
        &self,
        instance_slug: &str,
    ) -> OreResult<Option<ResolvedPanoramaSource>> {
        let trimmed = instance_slug.trim();
        if !is_safe_single_segment(trimmed) {
            return Ok(None);
        }
        let instance_dir = self.instances_dir.join(trimmed);
        let packs_dir = instance_dir.join("resourcepacks");
        if !packs_dir.is_dir() {
            return Ok(None);
        }

        // 1. Respect Minecraft's own `options.txt` active `resourcePacks:[...]` order
        //    (last entry has highest visual priority).
        let ordered_names =
            parse_active_resource_packs_from_options(&instance_dir.join("options.txt"));
        for pack_name in ordered_names.iter().rev() {
            if !is_safe_single_segment(pack_name) {
                continue;
            }
            let candidate = packs_dir.join(pack_name);
            if let Some(resolved) = self.inspect_resource_pack_candidate(&candidate, pack_name) {
                return Ok(Some(resolved));
            }
        }

        // 2. Fallback: if `options.txt` has no explicit file packs yet, scan enabled packs
        //    (ignoring `.disabled`) in deterministic reverse-lexical order.
        if ordered_names.is_empty()
            && let Ok(entries) = fs::read_dir(&packs_dir)
        {
            let mut candidates: Vec<(String, PathBuf)> = entries
                .flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_str()?.to_owned();
                    if name.starts_with('.') || name.ends_with(".disabled") {
                        return None;
                    }
                    Some((name, e.path()))
                })
                .collect();
            candidates.sort_by(|a, b| a.0.cmp(&b.0));
            for (name, path) in candidates {
                if let Some(resolved) = self.inspect_resource_pack_candidate(&path, &name) {
                    return Ok(Some(resolved));
                }
            }
        }

        Ok(None)
    }

    fn resolve_custom_path(&self, path: &Path) -> OreResult<Option<ResolvedPanoramaSource>> {
        if path.is_dir() {
            let Some((entry_prefix, has_overlay)) = inspect_dir_for_panorama(path) else {
                return Ok(None);
            };
            let label = path
                .file_name()
                .and_then(|n| n.to_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Custom Panorama Folder")
                .to_owned();
            return Ok(Some(ResolvedPanoramaSource {
                info: PanoramaPackInfo {
                    id: "custom".to_owned(),
                    label,
                    source_kind: PanoramaSourceKind::CustomPath,
                    has_overlay,
                },
                archive_kind: PanoramaArchiveKind::Directory,
                source_path: path.to_path_buf(),
                entry_prefix,
            }));
        }

        if path.is_file() {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase);
            if matches!(ext.as_deref(), Some("zip" | "jar"))
                && let Some((entry_prefix, has_overlay)) = self.inspect_zip_cached(path)
            {
                let label = path
                    .file_stem()
                    .and_then(|n| n.to_str())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("Custom Panorama Pack")
                    .to_owned();
                return Ok(Some(ResolvedPanoramaSource {
                    info: PanoramaPackInfo {
                        id: "custom".to_owned(),
                        label,
                        source_kind: PanoramaSourceKind::CustomPath,
                        has_overlay,
                    },
                    archive_kind: PanoramaArchiveKind::ZipArchive,
                    source_path: path.to_path_buf(),
                    entry_prefix,
                }));
            }
        }

        Ok(None)
    }
}

impl LocalPanoramaCatalog {
    fn inspect_resource_pack_candidate(
        &self,
        path: &Path,
        display_name: &str,
    ) -> Option<ResolvedPanoramaSource> {
        let clean_label = display_name
            .strip_suffix(".zip")
            .or_else(|| display_name.strip_suffix(".ZIP"))
            .unwrap_or(display_name);

        if path.is_dir() {
            let (entry_prefix, has_overlay) = inspect_dir_for_panorama(path)?;
            return Some(ResolvedPanoramaSource {
                info: PanoramaPackInfo {
                    id: format!("resourcepack:{display_name}"),
                    label: format!("{clean_label} (Resource Pack)"),
                    source_kind: PanoramaSourceKind::FollowSelectedInstance,
                    has_overlay,
                },
                archive_kind: PanoramaArchiveKind::Directory,
                source_path: path.to_path_buf(),
                entry_prefix,
            });
        }
        if path.is_file() {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase);
            if matches!(ext.as_deref(), Some("zip" | "jar")) {
                let (entry_prefix, has_overlay) = self.inspect_zip_cached(path)?;
                return Some(ResolvedPanoramaSource {
                    info: PanoramaPackInfo {
                        id: format!("resourcepack:{display_name}"),
                        label: format!("{clean_label} (Resource Pack)"),
                        source_kind: PanoramaSourceKind::FollowSelectedInstance,
                        has_overlay,
                    },
                    archive_kind: PanoramaArchiveKind::ZipArchive,
                    source_path: path.to_path_buf(),
                    entry_prefix,
                });
            }
        }
        None
    }
}

fn is_safe_single_segment(raw: &str) -> bool {
    !raw.is_empty()
        && raw != "."
        && raw != ".."
        && !raw.contains('/')
        && !raw.contains('\\')
        && !raw.contains('\0')
}

/// Reads the 24-byte PNG signature + IHDR header to extract `(width, height)` without
/// decoding the full image body, rejecting 1×1 transparent placeholder stubs.
fn png_ihdr_dimensions(header: &[u8]) -> Option<(u32, u32)> {
    const PNG_SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if header.len() < 24 || header[..8] != PNG_SIG || &header[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes([header[16], header[17], header[18], header[19]]);
    let height = u32::from_be_bytes([header[20], header[21], header[22], header[23]]);
    Some((width, height))
}

fn file_has_valid_panorama_png(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() || meta.len() < 24 || meta.len() > MAX_PANORAMA_FACE_BYTES {
        return false;
    }
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let mut header = [0u8; 24];
    if file.read_exact(&mut header).is_err() {
        return false;
    }
    png_ihdr_dimensions(&header)
        .is_some_and(|(w, h)| w >= MIN_PANORAMA_FACE_DIM && h >= MIN_PANORAMA_FACE_DIM)
}

/// Checks a Mojang `assets/indexes/<id>.json` and its `assets/objects/` pool for all 6
/// non-stub `minecraft/textures/gui/title/background/panorama_0..5.png` textures.
pub fn inspect_asset_index_for_panorama(index_path: &Path, objects_dir: &Path) -> Option<bool> {
    let raw = fs::read_to_string(index_path).ok()?;
    let parsed: MojangAssetIndexFile = serde_json::from_str(&raw).ok()?;

    for face in PANORAMA_FACE_NAMES {
        let key = format!("{MC_ASSET_PANORAMA_PREFIX}{face}");
        let obj = parsed.objects.get(&key)?;
        let hash = obj.hash.trim().to_ascii_lowercase();
        if hash.len() < 4 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let obj_path = objects_dir.join(&hash[..2]).join(&hash);
        if obj.size > 0 && fs::metadata(&obj_path).map(|m| m.len()).ok() != Some(obj.size) {
            return None;
        }
        if !file_has_valid_panorama_png(&obj_path) {
            return None;
        }
    }

    let overlay_key = format!("{MC_ASSET_PANORAMA_PREFIX}{PANORAMA_OVERLAY_NAME}");
    let has_overlay = parsed
        .objects
        .get(&overlay_key)
        .map(|obj| {
            let hash = obj.hash.trim().to_ascii_lowercase();
            hash.len() >= 4 && objects_dir.join(&hash[..2]).join(&hash).is_file()
        })
        .unwrap_or(false);
    Some(has_overlay)
}

/// Checks a local directory for a complete 6-face PNG panorama set (`panorama_0..5.png`),
/// supporting both flat directories and standard Minecraft resource-pack layouts.
pub fn inspect_dir_for_panorama(dir: &Path) -> Option<(String, bool)> {
    for prefix in ["", MC_PANORAMA_PREFIX] {
        let base = if prefix.is_empty() {
            dir.to_path_buf()
        } else {
            dir.join(prefix)
        };
        if !base.is_dir() {
            continue;
        }
        let all_valid = PANORAMA_FACE_NAMES
            .iter()
            .all(|name| file_has_valid_panorama_png(&base.join(name)));
        if all_valid {
            let has_overlay = fs::metadata(base.join(PANORAMA_OVERLAY_NAME))
                .map(|m| m.is_file() && m.len() > 0)
                .unwrap_or(false);
            return Some((prefix.to_owned(), has_overlay));
        }
    }
    None
}

/// Checks a `.jar` or `.zip` archive read-only for a complete 6-face PNG panorama set.
///
/// Prioritizes the canonical Minecraft Java path (`assets/minecraft/textures/gui/title/background/`),
/// then flat root (`panorama_0..5.png`), then any single nested folder prefix containing all 6 faces.
pub fn inspect_zip_for_panorama(path: &Path) -> Option<(String, bool)> {
    let file = File::open(path).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;

    // Fast path: check canonical Mojang path and archive root without scanning every entry.
    for prefix in [MC_PANORAMA_PREFIX, ""] {
        if zip_has_all_faces(&mut archive, prefix) {
            let overlay_key = format!("{prefix}{PANORAMA_OVERLAY_NAME}");
            let has_overlay = archive
                .by_name(&overlay_key)
                .map(|f| f.size() > 0 && f.size() <= MAX_PANORAMA_FACE_BYTES)
                .unwrap_or(false);
            return Some((prefix.to_owned(), has_overlay));
        }
    }

    // Fallback: custom zipped packs with a single wrapper folder (e.g. `MyPack/panorama_0.png`).
    let mut candidate_prefixes = HashSet::new();
    for i in 0..archive.len() {
        let Some(Ok(name)) = archive.name_for_index(i) else {
            continue;
        };
        if let Some(prefix) = name.strip_suffix("panorama_0.png") {
            candidate_prefixes.insert(prefix.to_owned());
        }
    }

    let mut sorted_prefixes: Vec<String> = candidate_prefixes.into_iter().collect();
    sorted_prefixes.sort();
    for prefix in sorted_prefixes {
        if zip_has_all_faces(&mut archive, &prefix) {
            let overlay_key = format!("{prefix}{PANORAMA_OVERLAY_NAME}");
            let has_overlay = archive
                .by_name(&overlay_key)
                .map(|f| f.size() > 0 && f.size() <= MAX_PANORAMA_FACE_BYTES)
                .unwrap_or(false);
            return Some((prefix, has_overlay));
        }
    }

    None
}

fn zip_has_all_faces(archive: &mut ZipArchive<File>, prefix: &str) -> bool {
    PANORAMA_FACE_NAMES.iter().all(|face| {
        let key = format!("{prefix}{face}");
        let Ok(mut entry) = archive.by_name(&key) else {
            return false;
        };
        if !entry.is_file() || entry.size() < 24 || entry.size() > MAX_PANORAMA_FACE_BYTES {
            return false;
        }
        let mut header = [0u8; 24];
        if entry.read_exact(&mut header).is_err() {
            return false;
        }
        png_ihdr_dimensions(&header)
            .is_some_and(|(w, h)| w >= MIN_PANORAMA_FACE_DIM && h >= MIN_PANORAMA_FACE_DIM)
    })
}

/// Parses active `"file/<pack>"` resource pack names in load order from Minecraft's `options.txt`.
pub fn parse_active_resource_packs_from_options(options_path: &Path) -> Vec<String> {
    let Ok(raw) = fs::read_to_string(options_path) else {
        return Vec::new();
    };
    let Some(line) = raw.lines().find(|l| l.starts_with("resourcePacks:")) else {
        return Vec::new();
    };
    let json_part = line.trim_start_matches("resourcePacks:").trim();
    let Ok(items) = serde_json::from_str::<Vec<String>>(json_part) else {
        return Vec::new();
    };
    items
        .into_iter()
        .filter_map(|entry| entry.strip_prefix("file/").map(str::to_owned))
        .collect()
}

/// Natural descending version comparison (`1.21.4` > `1.20.6` > `1.8.9`).
fn compare_version_desc(a: &str, b: &str) -> Ordering {
    let segs_a: Vec<Result<u32, &str>> = a
        .split(['.', '-', '_'])
        .map(|s| s.parse::<u32>().map_err(|_| s))
        .collect();
    let segs_b: Vec<Result<u32, &str>> = b
        .split(['.', '-', '_'])
        .map(|s| s.parse::<u32>().map_err(|_| s))
        .collect();

    for (sa, sb) in segs_a.iter().zip(segs_b.iter()) {
        let ord = match (sa, sb) {
            (Ok(na), Ok(nb)) => nb.cmp(na),
            (Ok(_), Err(_)) => Ordering::Less,
            (Err(_), Ok(_)) => Ordering::Greater,
            (Err(ta), Err(tb)) => tb.cmp(ta),
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    segs_b.len().cmp(&segs_a.len()).then_with(|| b.cmp(a))
}
