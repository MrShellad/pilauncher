//! Read-only Minecraft panorama catalog discovery, 4-gate compliance enforcement,
//! and layered backdrop settings orchestration (**L3**).
//!
//! Strictly mirrors `AudioService` compliance guarantees:
//! - Never bundles, downloads, copies, or exports Mojang copyrighted panorama images;
//! - Official local Minecraft client JARs (`versions/<ver>/<ver>.jar`) and instance
//!   resource packs are read strictly on demand and only when a Microsoft official
//!   account is signed in AND the user has explicitly granted informed consent;
//! - Custom user folders / `.zip` packs remain usable without Microsoft account gating.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use chrono::Utc;
use ore_domain::{
    AuthProviderKind, BackdropMode, BackdropRuntimeSnapshot, BackdropSettings,
    CURRENT_GAME_PANORAMA_CONSENT_VERSION, MAX_PANORAMA_ROTATION_SPEED,
    MIN_PANORAMA_ROTATION_SPEED, OreError, OreResult, PanoramaArchiveKind, PanoramaBlockReason,
    PanoramaPackInfo, PanoramaSourceKind, ResolvedPanoramaSource,
};
use ore_event::{EventBus, OreEvent};
use ore_ports::{AccountRepository, InstanceRepository, PanoramaCatalogSource};
use parking_lot::Mutex;
use serde::Deserialize;
use tracing::{info, warn};
use uuid::Uuid;
use zip::ZipArchive;

use crate::paths::AppPaths;
use crate::services::SettingsService;

/// Canonical Mojang Java Edition title-screen panorama directory inside client JARs & resource packs.
pub const MC_PANORAMA_PREFIX: &str = "assets/minecraft/textures/gui/title/background/";

/// Canonical Mojang asset-index key prefix used by modern Minecraft Java Edition (1.21+ / 26.x)
/// where real `1024×1024` panoramas live in `assets/objects/` while the client JAR holds 1×1 stubs.
pub const MC_ASSET_PANORAMA_PREFIX: &str = "minecraft/textures/gui/title/background/";

/// Minimum valid panorama face dimension (px) to filter out Mojang's 69-byte 1×1 transparent stubs.
const MIN_PANORAMA_FACE_DIM: u32 = 16;

/// Required 6 cubemap face filenames per Minecraft Java Edition specification.
pub const PANORAMA_FACE_NAMES: [&str; 6] = [
    "panorama_0.png",
    "panorama_1.png",
    "panorama_2.png",
    "panorama_3.png",
    "panorama_4.png",
    "panorama_5.png",
];

/// Optional subtle vertical gradient overlay bundled alongside official panoramas.
pub const PANORAMA_OVERLAY_NAME: &str = "panorama_overlay.png";

/// Defensive upper bound for a single uncompressed panorama face PNG (`32 MiB`).
const MAX_PANORAMA_FACE_BYTES: u64 = 32 * 1024 * 1024;

/// Partial update patch for layered backdrop, parallax, and panorama configuration.
#[derive(Debug, Clone, Default)]
pub struct BackdropSettingsPatch {
    /// Updated backdrop rendering mode (`off` | `scenic` | `panorama`).
    pub mode: Option<BackdropMode>,
    /// Updated panorama asset source (`follow_selected_instance` | `installed_version` | `custom_path`).
    pub panorama_source: Option<PanoramaSourceKind>,
    /// Updated pinned installed Minecraft version ID (`Some(None)` clears).
    pub panorama_version_id: Option<Option<String>>,
    /// Updated custom folder or `.zip` path (`Some(None)` clears).
    pub panorama_custom_path: Option<Option<PathBuf>>,
    /// Updated custom static wallpaper image path (`Some(None)` clears).
    pub custom_wallpaper_path: Option<Option<PathBuf>>,
    /// Whether to prefer enabled resource packs inside the selected instance.
    pub panorama_use_resource_pack: Option<bool>,
    /// Updated horizontal camera rotation speed multiplier (`0.0..=2.0`).
    pub panorama_rotation_speed: Option<f32>,
    /// Updated GPU mipmap blur intensity (`0.0..=1.0`).
    pub panorama_blur: Option<f32>,
    /// Updated multi-layer parallax toggle.
    pub parallax_enabled: Option<bool>,
    /// Updated parallax intensity (`0.0..=1.0`).
    pub parallax_strength: Option<f32>,
}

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
    pub fn new(paths: &AppPaths) -> Self {
        Self {
            versions_dir: paths.versions_dir.clone(),
            assets_dir: paths.assets_dir.clone(),
            instances_dir: paths.instances_dir.clone(),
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
                .unwrap_or("自定义全景目录")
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
                    .unwrap_or("自定义全景包")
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
                    label: format!("{clean_label}（材质包）"),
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
                        label: format!("{clean_label}（材质包）"),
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

/// Orchestrates backdrop settings, compliance gates (Microsoft account + consent), and
/// read-only Minecraft panorama resolution.
pub struct BackdropService {
    catalog: Arc<dyn PanoramaCatalogSource>,
    accounts: Arc<dyn AccountRepository>,
    instances: Arc<dyn InstanceRepository>,
    settings: Arc<SettingsService>,
    events: EventBus,
}

impl BackdropService {
    /// Creates a new [`BackdropService`] backed by `catalog`, repositories, and settings.
    pub fn new(
        catalog: Arc<dyn PanoramaCatalogSource>,
        accounts: Arc<dyn AccountRepository>,
        instances: Arc<dyn InstanceRepository>,
        settings: Arc<SettingsService>,
        events: EventBus,
    ) -> Self {
        Self {
            catalog,
            accounts,
            instances,
            settings,
            events,
        }
    }

    async fn has_microsoft_account(&self) -> OreResult<bool> {
        let accounts = self.accounts.list().await?;
        Ok(accounts
            .iter()
            .any(|acc| acc.provider == AuthProviderKind::Microsoft))
    }

    /// Computes the live backdrop & panorama runtime snapshot for the currently selected instance.
    pub async fn state(
        &self,
        selected_instance_id: Option<Uuid>,
    ) -> OreResult<BackdropRuntimeSnapshot> {
        let app_settings = self.settings.load().await?;
        let backdrop = app_settings.appearance.backdrop;
        let has_msa = self.has_microsoft_account().await?;
        let consent_accepted = backdrop.has_valid_game_panorama_consent();

        let installed_versions = match self.catalog.list_installed_versions() {
            Ok(list) => list,
            Err(err) => {
                warn!(error = %err, "Failed to scan local Minecraft versions for panoramas");
                Vec::new()
            }
        };

        let (block_reason, active_panorama) = self
            .resolve_active_panorama(
                &backdrop,
                has_msa,
                consent_accepted,
                &installed_versions,
                selected_instance_id,
            )
            .await?;

        Ok(BackdropRuntimeSnapshot {
            settings: backdrop,
            has_microsoft_account: has_msa,
            consent_accepted,
            block_reason,
            installed_versions,
            active_panorama,
        })
    }

    async fn resolve_active_panorama(
        &self,
        backdrop: &BackdropSettings,
        has_msa: bool,
        consent_accepted: bool,
        installed_versions: &[PanoramaPackInfo],
        selected_instance_id: Option<Uuid>,
    ) -> OreResult<(Option<PanoramaBlockReason>, Option<ResolvedPanoramaSource>)> {
        if backdrop.mode != BackdropMode::Panorama {
            return Ok((Some(PanoramaBlockReason::Disabled), None));
        }

        if backdrop.panorama_source.requires_official_game_gate() {
            if !has_msa {
                return Ok((Some(PanoramaBlockReason::MicrosoftAccountRequired), None));
            }
            if !consent_accepted {
                return Ok((Some(PanoramaBlockReason::ConsentRequired), None));
            }
        }

        match backdrop.panorama_source {
            PanoramaSourceKind::FollowSelectedInstance => {
                let target_instance = match selected_instance_id {
                    Some(id) => self.instances.get(id).await?,
                    None => self.instances.list().await?.into_iter().next(),
                };

                let Some(instance) = target_instance else {
                    // No instance created yet: if any local version JAR exists, still fall back cleanly.
                    return Ok((Some(PanoramaBlockReason::NoInstalledPanoramaFound), None));
                };

                if backdrop.panorama_use_resource_pack
                    && let Some(rp_pano) = self
                        .catalog
                        .resolve_instance_resource_pack(&instance.slug)?
                {
                    return Ok((None, Some(rp_pano)));
                }

                if let Some(jar_pano) = self.catalog.resolve_version_jar(&instance.game_version)? {
                    return Ok((None, Some(jar_pano)));
                }

                let reason = if installed_versions.is_empty() {
                    PanoramaBlockReason::NoInstalledPanoramaFound
                } else {
                    PanoramaBlockReason::SelectedInstanceNotDeployed
                };
                Ok((Some(reason), None))
            }
            PanoramaSourceKind::InstalledVersion => {
                if let Some(pinned) = backdrop
                    .panorama_version_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    && let Some(resolved) = self.catalog.resolve_version_jar(pinned)?
                {
                    return Ok((None, Some(resolved)));
                }
                if let Some(first) = installed_versions.first()
                    && let Some(resolved) = self.catalog.resolve_version_jar(&first.id)?
                {
                    return Ok((None, Some(resolved)));
                }
                Ok((Some(PanoramaBlockReason::NoInstalledPanoramaFound), None))
            }
            PanoramaSourceKind::CustomPath => {
                let Some(custom_path) = backdrop
                    .panorama_custom_path
                    .as_deref()
                    .filter(|p| !p.as_os_str().is_empty())
                else {
                    return Ok((Some(PanoramaBlockReason::CustomPathNotConfigured), None));
                };
                if let Some(resolved) = self.catalog.resolve_custom_path(custom_path)? {
                    Ok((None, Some(resolved)))
                } else {
                    Ok((Some(PanoramaBlockReason::CustomPathInvalid), None))
                }
            }
        }
    }

    /// Records explicit user consent for read-only local official Minecraft panorama reading
    /// and ensures `BackdropMode::Panorama` is active.
    pub async fn grant_game_panorama_consent(
        &self,
        selected_instance_id: Option<Uuid>,
    ) -> OreResult<BackdropRuntimeSnapshot> {
        if !self.has_microsoft_account().await? {
            return Err(OreError::Validation(
                "需先登录微软正版账号后，方可授权只读加载本机 Minecraft 全景背景。".to_owned(),
            ));
        }

        let mut app_settings = self.settings.load().await?;
        let bd = &mut app_settings.appearance.backdrop;
        bd.game_panorama_consent_accepted = true;
        bd.game_panorama_consent_version = CURRENT_GAME_PANORAMA_CONSENT_VERSION;
        bd.game_panorama_consent_accepted_at = Some(Utc::now());
        bd.mode = BackdropMode::Panorama;
        if bd.panorama_source == PanoramaSourceKind::CustomPath {
            bd.panorama_source = PanoramaSourceKind::FollowSelectedInstance;
        }
        self.settings.save(&app_settings).await?;
        self.events.publish(OreEvent::BackdropStateChanged);
        info!("User granted explicit consent for read-only local Minecraft panorama backdrop");
        self.state(selected_instance_id).await
    }

    /// Revokes previously granted official game panorama consent immediately.
    pub async fn revoke_game_panorama_consent(
        &self,
        selected_instance_id: Option<Uuid>,
    ) -> OreResult<BackdropRuntimeSnapshot> {
        let mut app_settings = self.settings.load().await?;
        let bd = &mut app_settings.appearance.backdrop;
        bd.game_panorama_consent_accepted = false;
        bd.game_panorama_consent_version = 0;
        bd.game_panorama_consent_accepted_at = None;
        self.settings.save(&app_settings).await?;
        self.events.publish(OreEvent::BackdropStateChanged);
        info!("User revoked consent for read-only local Minecraft panorama backdrop");
        self.state(selected_instance_id).await
    }

    /// Applies an atomic partial patch to backdrop/panorama settings and returns the refreshed snapshot.
    pub async fn update_config(
        &self,
        patch: BackdropSettingsPatch,
        selected_instance_id: Option<Uuid>,
    ) -> OreResult<BackdropRuntimeSnapshot> {
        let mut app_settings = self.settings.load().await?;
        let bd = &mut app_settings.appearance.backdrop;

        if let Some(mode) = patch.mode {
            bd.mode = mode;
        }
        if let Some(source) = patch.panorama_source {
            bd.panorama_source = source;
        }
        if let Some(version_id) = patch.panorama_version_id {
            bd.panorama_version_id = version_id
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty());
        }
        if let Some(custom_path) = patch.panorama_custom_path {
            bd.panorama_custom_path = custom_path.filter(|p| !p.as_os_str().is_empty());
        }
        if let Some(wallpaper_path) = patch.custom_wallpaper_path {
            bd.custom_wallpaper_path = wallpaper_path.filter(|p| !p.as_os_str().is_empty());
        }
        if let Some(use_rp) = patch.panorama_use_resource_pack {
            bd.panorama_use_resource_pack = use_rp;
        }
        if let Some(speed) = patch.panorama_rotation_speed {
            if !speed.is_finite()
                || !(MIN_PANORAMA_ROTATION_SPEED..=MAX_PANORAMA_ROTATION_SPEED).contains(&speed)
            {
                return Err(OreError::Validation(format!(
                    "panorama_rotation_speed must be within {MIN_PANORAMA_ROTATION_SPEED}..={MAX_PANORAMA_ROTATION_SPEED}: {speed}"
                )));
            }
            bd.panorama_rotation_speed = speed;
        }
        if let Some(blur) = patch.panorama_blur {
            if !blur.is_finite() || !(0.0..=1.0).contains(&blur) {
                return Err(OreError::Validation(format!(
                    "panorama_blur must be within 0.0..=1.0: {blur}"
                )));
            }
            bd.panorama_blur = blur;
        }
        if let Some(parallax) = patch.parallax_enabled {
            bd.parallax_enabled = parallax;
        }
        if let Some(strength) = patch.parallax_strength {
            if !strength.is_finite() || !(0.0..=1.0).contains(&strength) {
                return Err(OreError::Validation(format!(
                    "parallax_strength must be within 0.0..=1.0: {strength}"
                )));
            }
            bd.parallax_strength = strength;
        }

        self.settings.save(&app_settings).await?;
        self.events.publish(OreEvent::BackdropStateChanged);
        self.state(selected_instance_id).await
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;
    use crate::services::InMemoryAppSecretStore;
    use crate::settings_store::InMemorySettingsRepository;
    use ore_domain::{
        AccountSummary, EditionInstanceConfig, GameEdition, Instance, InstanceStatus,
        JavaInstanceConfig, ModLoaderKind,
    };
    use ore_storage_sqlite::SqliteDatabase;
    use zip::write::SimpleFileOptions;

    fn tiny_png_bytes() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let mut buf = Vec::new();
        let mut enc = png::Encoder::new(&mut buf, 16, 16);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header()?;
        writer.write_image_data(&[255u8; 16 * 16 * 4])?;
        drop(writer);
        Ok(buf)
    }

    fn stub_1x1_png_bytes() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let mut buf = Vec::new();
        let mut enc = png::Encoder::new(&mut buf, 1, 1);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header()?;
        writer.write_image_data(&[0, 0, 0, 0])?;
        drop(writer);
        Ok(buf)
    }

    fn write_panorama_zip(
        path: &Path,
        prefix: &str,
        face_count: usize,
        with_overlay: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let png = tiny_png_bytes()?;
        let file = File::create(path)?;
        let mut zip = zip::ZipWriter::new(file);
        let opts = SimpleFileOptions::default();
        for face in PANORAMA_FACE_NAMES.iter().take(face_count) {
            zip.start_file(format!("{prefix}{face}"), opts)?;
            zip.write_all(&png)?;
        }
        if with_overlay {
            zip.start_file(format!("{prefix}{PANORAMA_OVERLAY_NAME}"), opts)?;
            zip.write_all(&png)?;
        }
        zip.finish()?;
        Ok(())
    }

    #[tokio::test]
    async fn compliance_gates_block_until_msa_and_consent_and_allow_custom_path()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = std::env::temp_dir().join(format!("ore-backdrop-test-{}", Uuid::new_v4()));
        let paths = AppPaths::from_root(&root);
        let jar_121 = paths.versions_dir.join("1.21.4").join("1.21.4.jar");
        write_panorama_zip(&jar_121, MC_PANORAMA_PREFIX, 6, true)?;

        let db = Arc::new(SqliteDatabase::open_in_memory().await?);
        let account_repo: Arc<dyn AccountRepository> = db.clone();
        let instance_repo: Arc<dyn InstanceRepository> = db.clone();
        let settings_svc = Arc::new(SettingsService::new(
            Arc::new(InMemorySettingsRepository::default()),
            Arc::new(InMemoryAppSecretStore::default()),
            EventBus::default(),
        ));
        let catalog = Arc::new(LocalPanoramaCatalog::new(&paths));
        let svc = BackdropService::new(
            catalog,
            account_repo.clone(),
            instance_repo.clone(),
            settings_svc,
            EventBus::default(),
        );

        let now = Utc::now();
        let inst = Instance {
            id: Uuid::new_v4(),
            slug: "survival".to_owned(),
            name: "Survival".to_owned(),
            edition: GameEdition::Java,
            game_version: "1.21.4".to_owned(),
            loader_kind: ModLoaderKind::Vanilla,
            loader_version: None,
            icon_ref: None,
            status: InstanceStatus::Ready,
            edition_config: EditionInstanceConfig::Java(JavaInstanceConfig::default()),
            total_play_secs: 0,
            last_played_at: None,
            created_at: now,
            updated_at: now,
        };
        instance_repo.upsert(&inst).await?;

        // 1. Default mode is 5-layer parallax Scenic wallpaper (`PanoramaBlockReason::Disabled`),
        //    and switching to Panorama + FollowSelectedInstance is blocked by missing Microsoft account.
        let s_default = svc.state(Some(inst.id)).await?;
        assert_eq!(s_default.settings.mode, BackdropMode::Scenic);
        assert_eq!(s_default.block_reason, Some(PanoramaBlockReason::Disabled));
        assert!(s_default.active_panorama.is_none());
        assert_eq!(s_default.installed_versions.len(), 1);
        assert_eq!(s_default.installed_versions[0].id, "1.21.4");

        let s0 = svc
            .update_config(
                BackdropSettingsPatch {
                    mode: Some(BackdropMode::Panorama),
                    ..BackdropSettingsPatch::default()
                },
                Some(inst.id),
            )
            .await?;
        assert_eq!(s0.settings.mode, BackdropMode::Panorama);
        assert_eq!(
            s0.block_reason,
            Some(PanoramaBlockReason::MicrosoftAccountRequired)
        );
        assert!(s0.active_panorama.is_none());

        // Granting consent without MSA must fail cleanly.
        assert!(
            svc.grant_game_panorama_consent(Some(inst.id))
                .await
                .is_err()
        );

        // 2. Sign in Microsoft account -> blocked only by ConsentRequired.
        let msa = AccountSummary {
            id: Uuid::new_v4(),
            provider: AuthProviderKind::Microsoft,
            username: "Steve".to_owned(),
            mc_uuid: Uuid::new_v4(),
            avatar_url: None,
            is_active: true,
            token_expires_at: Utc::now() + chrono::Duration::hours(24),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        account_repo.upsert(&msa).await?;
        let s1 = svc.state(Some(inst.id)).await?;
        assert_eq!(s1.block_reason, Some(PanoramaBlockReason::ConsentRequired));
        assert!(s1.active_panorama.is_none());

        // 3. Grant explicit consent -> resolves 1.21.4.jar panorama!
        let s2 = svc.grant_game_panorama_consent(Some(inst.id)).await?;
        assert!(s2.consent_accepted);
        assert_eq!(s2.block_reason, None);
        let active = s2.active_panorama.ok_or("expected active panorama")?;
        assert_eq!(active.archive_kind, PanoramaArchiveKind::ZipArchive);
        assert_eq!(active.info.id, "1.21.4");
        assert!(active.info.has_overlay);

        // 4. Resource pack override listed in options.txt takes priority when enabled.
        let rp_dir = paths.instance_dir(&inst.slug).join("resourcepacks");
        let rp_zip = rp_dir.join("CherryPanorama.zip");
        write_panorama_zip(&rp_zip, MC_PANORAMA_PREFIX, 6, false)?;
        fs::write(
            paths.instance_dir(&inst.slug).join("options.txt"),
            "resourcePacks:[\"vanilla\",\"file/CherryPanorama.zip\"]\n",
        )?;
        let s3 = svc.state(Some(inst.id)).await?;
        let rp_active = s3
            .active_panorama
            .ok_or("expected resource pack panorama")?;
        assert_eq!(rp_active.info.id, "resourcepack:CherryPanorama.zip");

        // 5. Revoking consent immediately blocks official JAR / resource pack panorama again.
        let s4 = svc.revoke_game_panorama_consent(Some(inst.id)).await?;
        assert!(!s4.consent_accepted);
        assert_eq!(s4.block_reason, Some(PanoramaBlockReason::ConsentRequired));
        assert!(s4.active_panorama.is_none());

        // 6. Custom user directory works even without consent or Microsoft account.
        account_repo.delete(msa.id).await?;
        let custom_dir = root.join("my_custom_pano");
        fs::create_dir_all(&custom_dir)?;
        let png = tiny_png_bytes()?;
        for face in PANORAMA_FACE_NAMES {
            fs::write(custom_dir.join(face), &png)?;
        }
        let s5 = svc
            .update_config(
                BackdropSettingsPatch {
                    panorama_source: Some(PanoramaSourceKind::CustomPath),
                    panorama_custom_path: Some(Some(custom_dir.clone())),
                    ..BackdropSettingsPatch::default()
                },
                Some(inst.id),
            )
            .await?;
        assert_eq!(s5.block_reason, None);
        let custom_active = s5.active_panorama.ok_or("expected custom dir panorama")?;
        assert_eq!(custom_active.archive_kind, PanoramaArchiveKind::Directory);
        assert_eq!(custom_active.entry_prefix, "");

        // 7. Incomplete 5-face custom archive must be rejected cleanly.
        let incomplete_zip = root.join("broken.zip");
        write_panorama_zip(&incomplete_zip, "", 5, false)?;
        let s6 = svc
            .update_config(
                BackdropSettingsPatch {
                    panorama_custom_path: Some(Some(incomplete_zip)),
                    ..BackdropSettingsPatch::default()
                },
                Some(inst.id),
            )
            .await?;
        assert_eq!(
            s6.block_reason,
            Some(PanoramaBlockReason::CustomPathInvalid)
        );
        assert!(s6.active_panorama.is_none());

        let _ = fs::remove_dir_all(&root);
        Ok(())
    }

    #[tokio::test]
    async fn modern_asset_index_panorama_takes_precedence_over_1x1_jar_stubs()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = std::env::temp_dir().join(format!("ore-backdrop-asset-idx-{}", Uuid::new_v4()));
        let paths = AppPaths::from_root(&root);

        // Write a 26.4.1.jar containing only 1×1 placeholder stubs (matching real Minecraft 26.x).
        let ver_dir = paths.versions_dir.join("26.4.1");
        fs::create_dir_all(&ver_dir)?;
        let stub_png = stub_1x1_png_bytes()?;
        {
            let file = File::create(ver_dir.join("26.4.1.jar"))?;
            let mut zip = zip::ZipWriter::new(file);
            let opts = SimpleFileOptions::default();
            for face in PANORAMA_FACE_NAMES {
                zip.start_file(format!("{MC_PANORAMA_PREFIX}{face}"), opts)?;
                zip.write_all(&stub_png)?;
            }
            zip.finish()?;
        }
        fs::write(
            ver_dir.join("26.4.1.json"),
            r#"{ "id": "26.4.1", "assetIndex": { "id": "36" } }"#,
        )?;

        // Without asset index objects, 1×1 stubs in the JAR must be rejected.
        let catalog = LocalPanoramaCatalog::new(&paths);
        assert!(catalog.list_installed_versions()?.is_empty());
        assert!(catalog.resolve_version_jar("26.4.1")?.is_none());

        // Now populate real 16×16 panorama PNGs in assets/objects + assets/indexes/36.json.
        let real_png = tiny_png_bytes()?;
        let indexes_dir = paths.assets_dir.join("indexes");
        let objects_dir = paths.assets_dir.join("objects");
        fs::create_dir_all(&indexes_dir)?;
        let mut entries = Vec::new();
        for (i, face) in PANORAMA_FACE_NAMES.iter().enumerate() {
            let hash = format!("{i}{i}11223344556677889900aabbccddeeff001122");
            let bucket = objects_dir.join(&hash[..2]);
            fs::create_dir_all(&bucket)?;
            fs::write(bucket.join(&hash), &real_png)?;
            entries.push(format!(
                "\"{MC_ASSET_PANORAMA_PREFIX}{face}\": {{\"hash\": \"{hash}\", \"size\": {}}}",
                real_png.len()
            ));
        }
        fs::write(
            indexes_dir.join("36.json"),
            format!("{{\"objects\": {{{}}}}}", entries.join(",")),
        )?;

        let list = catalog.list_installed_versions()?;
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "26.4.1");
        let resolved = catalog
            .resolve_version_jar("26.4.1")?
            .ok_or("expected modern asset_index panorama resolution")?;
        assert_eq!(resolved.archive_kind, PanoramaArchiveKind::AssetIndex);
        assert_eq!(resolved.source_path, indexes_dir.join("36.json"));

        let _ = fs::remove_dir_all(&root);
        Ok(())
    }
}
