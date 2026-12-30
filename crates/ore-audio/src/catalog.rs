//! Read-only local audio catalog scanners (**L2**).
//!
//! - [`LocalJavaMenuMusicSource`]: strictly reads already-downloaded Mojang Java Edition
//!   main menu music (`minecraft/sounds/music/menu/*.ogg`) from `assets/indexes/*.json`
//!   and `assets/objects/<prefix>/<sha1>`. Never triggers downloads, never copies files,
//!   and never exposes raw disk paths in [`MusicTrackInfo`].
//! - [`CustomFolderMusicSource`]: scans a user-chosen local folder for `.ogg`, `.mp3`,
//!   `.flac`, and `.wav` files.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ore_domain::{MusicSourceKind, MusicTrackInfo, OreResult, StorageError};
use ore_ports::{AudioTrackEntry, MusicCatalogScanner, MusicCatalogSource};
use serde::Deserialize;
use tracing::warn;

/// Strict Mojang asset key prefix fallback for classic Minecraft Java Edition main menu music.
const MENU_MUSIC_PREFIX: &str = "minecraft/sounds/music/menu/";

/// Asset key for Mojang's sound event registry mapping `"music.menu"` to both classic and
/// modern-version main menu music tracks (e.g. `music/game/ebb`, `music/game/shores`).
const SOUNDS_JSON_KEY: &str = "minecraft/sounds.json";

/// Canonical sound event name for the Minecraft Java Edition title screen / main menu music.
const MUSIC_MENU_EVENT: &str = "music.menu";

/// Supported file extensions for user-selected custom music folders.
const SUPPORTED_CUSTOM_EXTENSIONS: &[&str] = &["ogg", "mp3", "flac", "wav"];

/// Maximum directory recursion depth when scanning a custom user music folder.
const MAX_CUSTOM_SCAN_DEPTH: usize = 2;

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

#[derive(Debug, Deserialize)]
struct SoundEventDef {
    #[serde(default)]
    sounds: Vec<SoundEventEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum SoundEventEntry {
    Name(String),
    Detailed {
        name: String,
        #[serde(rename = "type", default)]
        kind: Option<String>,
    },
}

/// Resolves all sound asset keys referenced by `"music.menu"` inside a Mojang `sounds.json`
/// file (supporting both direct file entries and nested `"type": "event"` references).
fn collect_menu_sound_keys_from_sounds_json(
    sounds_map: &BTreeMap<String, SoundEventDef>,
    event_name: &str,
    visited_events: &mut HashSet<String>,
    out_keys: &mut Vec<String>,
) {
    if !visited_events.insert(event_name.to_owned()) {
        return;
    }
    let Some(event) = sounds_map.get(event_name) else {
        return;
    };

    for entry in &event.sounds {
        let (raw_name, is_event) = match entry {
            SoundEventEntry::Name(name) => (name.as_str(), false),
            SoundEventEntry::Detailed { name, kind } => {
                (name.as_str(), kind.as_deref() == Some("event"))
            }
        };
        let normalized = raw_name
            .trim()
            .strip_prefix("minecraft:")
            .unwrap_or(raw_name.trim());
        if normalized.is_empty() {
            continue;
        }
        if is_event {
            collect_menu_sound_keys_from_sounds_json(
                sounds_map,
                normalized,
                visited_events,
                out_keys,
            );
        } else {
            let trimmed = normalized.trim_end_matches(".ogg");
            out_keys.push(format!("minecraft/sounds/{trimmed}.ogg"));
        }
    }
}

fn validate_object_file(objects_dir: &Path, obj: &MojangAssetObject) -> Option<(String, PathBuf)> {
    let hash = obj.hash.trim().to_ascii_lowercase();
    if hash.len() < 4 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let object_path = objects_dir.join(&hash[..2]).join(&hash);
    let meta = fs::metadata(&object_path).ok()?;
    if !meta.is_file() || meta.len() == 0 {
        return None;
    }
    if obj.size > 0 && meta.len() != obj.size {
        return None;
    }
    Some((hash, object_path))
}

/// Converts a raw file stem such as `"menu1"` or `"moog_city_2"` into a clean display title
/// (`"Menu 1"`, `"Moog City 2"`).
pub fn humanize_track_title(stem: &str) -> String {
    let mut words = Vec::new();
    for raw_part in stem.split(['_', '-']).filter(|s| !s.is_empty()) {
        // Split trailing digits from letters (e.g. `menu1` -> `Menu 1`).
        let split_idx = raw_part
            .char_indices()
            .rev()
            .take_while(|(_, ch)| ch.is_ascii_digit())
            .last()
            .map(|(idx, _)| idx);

        match split_idx {
            Some(idx) if idx > 0 && raw_part[..idx].chars().all(|c| c.is_ascii_alphabetic()) => {
                words.push(capitalize_word(&raw_part[..idx]));
                words.push(raw_part[idx..].to_owned());
            }
            _ => words.push(capitalize_word(raw_part)),
        }
    }

    if words.is_empty() {
        "Untitled Track".to_owned()
    } else {
        words.join(" ")
    }
}

fn capitalize_word(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => {
            let mut out = String::with_capacity(word.len());
            out.extend(first.to_uppercase());
            out.push_str(chars.as_str());
            out
        }
        None => String::new(),
    }
}

/// Read-only catalog source for locally downloaded Minecraft Java Edition main menu music.
#[derive(Debug, Clone)]
pub struct LocalJavaMenuMusicSource {
    assets_dir: PathBuf,
}

impl LocalJavaMenuMusicSource {
    /// Creates a read-only scanner anchored at `<data_root>/assets`.
    pub fn new(assets_dir: impl Into<PathBuf>) -> Self {
        Self {
            assets_dir: assets_dir.into(),
        }
    }
}

impl MusicCatalogSource for LocalJavaMenuMusicSource {
    fn source_kind(&self) -> MusicSourceKind {
        MusicSourceKind::LocalGameMenu
    }

    fn scan(&self) -> OreResult<Vec<AudioTrackEntry>> {
        let indexes_dir = self.assets_dir.join("indexes");
        let objects_dir = self.assets_dir.join("objects");
        if !indexes_dir.is_dir() || !objects_dir.is_dir() {
            return Ok(Vec::new());
        }

        let mut index_files: Vec<(SystemTime, PathBuf)> = Vec::new();
        let entries = fs::read_dir(&indexes_dir).map_err(|err| StorageError::Io {
            path: indexes_dir.clone(),
            message: err.to_string(),
        })?;

        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let modified = entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            index_files.push((modified, path));
        }

        // Prefer newest Mojang asset index first; deduplicate shared objects by SHA-1 hash.
        index_files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

        let mut seen_hashes = HashSet::new();
        let mut tracks = Vec::new();

        for (_, index_path) in index_files {
            let raw = match fs::read_to_string(&index_path) {
                Ok(content) => content,
                Err(err) => {
                    warn!(
                        path = %index_path.display(),
                        error = %err,
                        "Skipping unreadable Mojang asset index"
                    );
                    continue;
                }
            };
            let parsed: MojangAssetIndexFile = match serde_json::from_str(&raw) {
                Ok(idx) => idx,
                Err(err) => {
                    warn!(
                        path = %index_path.display(),
                        error = %err,
                        "Skipping malformed Mojang asset index"
                    );
                    continue;
                }
            };

            // 1. Primary source (modern + classic MC): parse `minecraft/sounds.json` -> `"music.menu"`
            //    so newer versions' menu music stored under `music/game/*` (e.g. `ebb`, `home`,
            //    `memories`, `nightly`, `shores`) is discovered automatically.
            let mut candidate_keys: Vec<String> = Vec::new();
            if let Some(sounds_obj) = parsed.objects.get(SOUNDS_JSON_KEY)
                && let Some((_, sounds_path)) = validate_object_file(&objects_dir, sounds_obj)
            {
                match fs::read_to_string(&sounds_path)
                    .ok()
                    .and_then(|s| serde_json::from_str::<BTreeMap<String, SoundEventDef>>(&s).ok())
                {
                    Some(sounds_map) => {
                        let mut visited = HashSet::new();
                        collect_menu_sound_keys_from_sounds_json(
                            &sounds_map,
                            MUSIC_MENU_EVENT,
                            &mut visited,
                            &mut candidate_keys,
                        );
                    }
                    None => {
                        warn!(
                            path = %sounds_path.display(),
                            "Skipping unreadable or malformed Mojang sounds.json"
                        );
                    }
                }
            }

            // 2. Fallback: also include direct `minecraft/sounds/music/menu/*.ogg` keys for
            //    older indexes or minimal asset layouts without `sounds.json`.
            for logical_key in parsed.objects.keys() {
                if let Some(rel_name) = logical_key.strip_prefix(MENU_MUSIC_PREFIX)
                    && rel_name.ends_with(".ogg")
                    && !rel_name.contains('/')
                    && !rel_name.contains('\\')
                {
                    candidate_keys.push(logical_key.clone());
                }
            }

            for logical_key in candidate_keys {
                let Some(obj) = parsed.objects.get(&logical_key) else {
                    continue;
                };
                let Some((hash, object_path)) = validate_object_file(&objects_dir, obj) else {
                    continue;
                };
                if !seen_hashes.insert(hash) {
                    continue;
                }

                let rel_sound = logical_key
                    .strip_prefix("minecraft/sounds/music/")
                    .or_else(|| logical_key.strip_prefix("minecraft/sounds/"))
                    .unwrap_or(&logical_key)
                    .trim_end_matches(".ogg");
                let stem = rel_sound.rsplit('/').next().unwrap_or(rel_sound);
                tracks.push(AudioTrackEntry {
                    info: MusicTrackInfo {
                        id: rel_sound.to_owned(),
                        title: humanize_track_title(stem),
                        source: MusicSourceKind::LocalGameMenu,
                    },
                    local_path: object_path,
                });
            }
        }

        tracks.sort_by(|a, b| a.info.id.cmp(&b.info.id));
        Ok(tracks)
    }
}

/// Read-only catalog source scanning a user-selected custom music folder.
#[derive(Debug, Clone)]
pub struct CustomFolderMusicSource {
    folder_path: Option<PathBuf>,
}

impl CustomFolderMusicSource {
    /// Creates a scanner for the optional user-configured folder.
    pub fn new(folder_path: Option<PathBuf>) -> Self {
        Self { folder_path }
    }
}

impl MusicCatalogSource for CustomFolderMusicSource {
    fn source_kind(&self) -> MusicSourceKind {
        MusicSourceKind::CustomFolder
    }

    fn scan(&self) -> OreResult<Vec<AudioTrackEntry>> {
        let Some(root) = self.folder_path.as_ref() else {
            return Ok(Vec::new());
        };
        if !root.is_dir() {
            return Ok(Vec::new());
        }

        let mut files = Vec::new();
        collect_supported_audio_files(root, 0, &mut files);
        files.sort();

        let tracks = files
            .into_iter()
            .enumerate()
            .map(|(idx, path)| {
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Untitled Track");
                AudioTrackEntry {
                    info: MusicTrackInfo {
                        id: format!("custom/{idx}"),
                        title: stem.trim().to_owned(),
                        source: MusicSourceKind::CustomFolder,
                    },
                    local_path: path,
                }
            })
            .collect();

        Ok(tracks)
    }
}

/// Default read-only [`MusicCatalogScanner`] combining [`LocalJavaMenuMusicSource`]
/// and [`CustomFolderMusicSource`].
#[derive(Debug, Clone)]
pub struct DefaultMusicCatalogScanner {
    assets_dir: PathBuf,
}

impl DefaultMusicCatalogScanner {
    /// Creates a scanner anchored to the shared Minecraft `assets/` pool.
    pub fn new(assets_dir: impl Into<PathBuf>) -> Self {
        Self {
            assets_dir: assets_dir.into(),
        }
    }
}

impl MusicCatalogScanner for DefaultMusicCatalogScanner {
    fn scan_local_game_menu(&self) -> OreResult<Vec<AudioTrackEntry>> {
        LocalJavaMenuMusicSource::new(&self.assets_dir).scan()
    }

    fn scan_custom_folder(&self, folder: Option<&Path>) -> OreResult<Vec<AudioTrackEntry>> {
        CustomFolderMusicSource::new(folder.map(Path::to_path_buf)).scan()
    }
}

fn collect_supported_audio_files(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > MAX_CUSTOM_SCAN_DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let file_name = entry.file_name();
        if file_name.to_string_lossy().starts_with('.') {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_dir() {
            if depth < MAX_CUSTOM_SCAN_DEPTH {
                collect_supported_audio_files(&path, depth + 1, out);
            }
            continue;
        }
        if !meta.is_file() || meta.len() == 0 {
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        if SUPPORTED_CUSTOM_EXTENSIONS
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(ext))
        {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn temp_dir(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("ore-audio-{tag}-{}", Uuid::new_v4()))
    }

    #[test]
    fn humanize_track_title_formats_menu_stems_cleanly() {
        assert_eq!(humanize_track_title("menu1"), "Menu 1");
        assert_eq!(humanize_track_title("menu4"), "Menu 4");
        assert_eq!(humanize_track_title("moog_city_2"), "Moog City 2");
        assert_eq!(humanize_track_title("a-familiar-room"), "A Familiar Room");
    }

    #[test]
    fn local_java_menu_source_filters_strictly_to_menu_ogg_and_deduplicates_hashes()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = temp_dir("menu-scan");
        let indexes = root.join("indexes");
        let objects = root.join("objects");
        fs::create_dir_all(&indexes)?;

        let hash_menu1 = "aa11223344556677889900aabbccddeeff001122";
        let hash_menu2 = "bb223344556677889900aabbccddeeff00112233";
        let hash_game = "cc3344556677889900aabbccddeeff0011223344";
        let hash_missing = "dd44556677889900aabbccddeeff001122334455";

        for hash in [hash_menu1, hash_menu2, hash_game] {
            let dir = objects.join(&hash[..2]);
            fs::create_dir_all(&dir)?;
            fs::write(dir.join(hash), b"OggS-fake-payload")?;
        }

        let payload = b"OggS-fake-payload".len();
        fs::write(
            indexes.join("17.json"),
            format!(
                r#"{{
                    "objects": {{
                        "minecraft/sounds/music/menu/menu1.ogg": {{ "hash": "{hash_menu1}", "size": {payload} }},
                        "minecraft/sounds/music/menu/menu2.ogg": {{ "hash": "{hash_menu2}", "size": {payload} }},
                        "minecraft/sounds/music/menu/menu3.ogg": {{ "hash": "{hash_missing}", "size": {payload} }},
                        "minecraft/sounds/music/game/calm1.ogg": {{ "hash": "{hash_game}", "size": {payload} }},
                        "minecraft/sounds/records/cat.ogg": {{ "hash": "{hash_game}", "size": {payload} }}
                    }}
                }}"#
            ),
        )?;
        // Second index referencing the same menu1 hash should deduplicate cleanly.
        fs::write(
            indexes.join("24.json"),
            format!(
                r#"{{
                    "objects": {{
                        "minecraft/sounds/music/menu/menu1.ogg": {{ "hash": "{hash_menu1}", "size": {payload} }}
                    }}
                }}"#
            ),
        )?;

        let source = LocalJavaMenuMusicSource::new(&root);
        let tracks = source.scan()?;
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].info.id, "menu/menu1");
        assert_eq!(tracks[0].info.title, "Menu 1");
        assert_eq!(tracks[1].info.id, "menu/menu2");
        assert_eq!(tracks[1].info.title, "Menu 2");

        let _ = fs::remove_dir_all(&root);
        Ok(())
    }

    #[test]
    fn local_java_menu_source_resolves_modern_music_menu_entries_from_sounds_json()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = temp_dir("modern-sounds-json");
        let indexes = root.join("indexes");
        let objects = root.join("objects");
        fs::create_dir_all(&indexes)?;

        let hash_ebb = "1111223344556677889900aabbccddeeff001122";
        let hash_shores = "2222223344556677889900aabbccddeeff001122";
        let hash_mut = "3333223344556677889900aabbccddeeff001122";
        let hash_non_menu = "4444223344556677889900aabbccddeeff001122";
        let hash_sounds_json = "5555223344556677889900aabbccddeeff001122";

        let audio_bytes = b"OggS-modern-menu";
        for h in [hash_ebb, hash_shores, hash_mut, hash_non_menu] {
            let dir = objects.join(&h[..2]);
            fs::create_dir_all(&dir)?;
            fs::write(dir.join(h), audio_bytes)?;
        }

        let sounds_json_body = r#"{
            "music.menu": {
                "sounds": [
                    { "name": "music/game/ebb", "stream": true, "volume": 0.4, "weight": 2 },
                    { "name": "minecraft:music/game/shores", "stream": true, "volume": 0.4, "weight": 2 },
                    "music/menu/mutation"
                ]
            },
            "music.game": {
                "sounds": [
                    { "name": "music/game/calm1", "stream": true }
                ]
            }
        }"#;
        let sj_dir = objects.join(&hash_sounds_json[..2]);
        fs::create_dir_all(&sj_dir)?;
        fs::write(sj_dir.join(hash_sounds_json), sounds_json_body)?;

        let a_len = audio_bytes.len();
        let sj_len = sounds_json_body.len();
        fs::write(
            indexes.join("36.json"),
            format!(
                r#"{{
                    "objects": {{
                        "minecraft/sounds.json": {{ "hash": "{hash_sounds_json}", "size": {sj_len} }},
                        "minecraft/sounds/music/game/ebb.ogg": {{ "hash": "{hash_ebb}", "size": {a_len} }},
                        "minecraft/sounds/music/game/shores.ogg": {{ "hash": "{hash_shores}", "size": {a_len} }},
                        "minecraft/sounds/music/menu/mutation.ogg": {{ "hash": "{hash_mut}", "size": {a_len} }},
                        "minecraft/sounds/music/game/calm1.ogg": {{ "hash": "{hash_non_menu}", "size": {a_len} }}
                    }}
                }}"#
            ),
        )?;

        let source = LocalJavaMenuMusicSource::new(&root);
        let tracks = source.scan()?;
        let ids: Vec<&str> = tracks.iter().map(|t| t.info.id.as_str()).collect();
        let titles: Vec<&str> = tracks.iter().map(|t| t.info.title.as_str()).collect();
        assert_eq!(tracks.len(), 3);
        assert!(ids.contains(&"game/ebb"));
        assert!(ids.contains(&"game/shores"));
        assert!(ids.contains(&"menu/mutation"));
        assert!(!ids.contains(&"game/calm1"));
        assert!(titles.contains(&"Ebb"));
        assert!(titles.contains(&"Shores"));
        assert!(titles.contains(&"Mutation"));

        let _ = fs::remove_dir_all(&root);
        Ok(())
    }

    #[test]
    fn custom_folder_source_scans_supported_audio_formats_only()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = temp_dir("custom-scan");
        fs::create_dir_all(root.join("sub"))?;
        fs::write(root.join("Track A.ogg"), b"data")?;
        fs::write(root.join("Track B.mp3"), b"data")?;
        fs::write(root.join("sub").join("Track C.flac"), b"data")?;
        fs::write(root.join("notes.txt"), b"ignore")?;
        fs::write(root.join("empty.wav"), b"")?;

        let source = CustomFolderMusicSource::new(Some(root.clone()));
        let tracks = source.scan()?;
        assert_eq!(tracks.len(), 3);
        let titles: Vec<&str> = tracks.iter().map(|t| t.info.title.as_str()).collect();
        assert!(titles.contains(&"Track A"));
        assert!(titles.contains(&"Track B"));
        assert!(titles.contains(&"Track C"));

        let _ = fs::remove_dir_all(&root);
        Ok(())
    }
}
