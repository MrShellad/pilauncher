//! Official Minecraft Wiki (`https://minecraft.wiki/`) Key Artwork mapping,
//! bundled project artwork resolution (`ui/assets/artwork/`), and MediaWiki thumbnail fallback.

use std::path::{Path, PathBuf};

/// Display metadata and Key Artwork locations for a major version group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupMetaInfo {
    /// Compact sidebar label (e.g. `"26.4"`, `"1.21"`).
    pub short_title: String,
    /// Full section heading (e.g. `"26.4 · Deep Freeze"`, `"1.21 · 棘巧试炼"`).
    pub title: String,
    /// Local filename under `ui/assets/artwork/` when bundled in the project.
    pub bundled_file: Option<String>,
    /// Verified 640px remote thumbnail URL on `https://minecraft.wiki/images/thumb/...`.
    pub remote_artwork_url: String,
}

/// Builds a 640px MediaWiki thumbnail URL for a `minecraft.wiki` `File:` asset name.
///
/// Example: `"Deep_Freeze_Key_Art.png"` ->
/// `"https://minecraft.wiki/images/thumb/Deep_Freeze_Key_Art.png/640px-Deep_Freeze_Key_Art.png"`.
pub fn wiki_thumb_url(encoded_filename: &str) -> String {
    format!("https://minecraft.wiki/images/thumb/{encoded_filename}/640px-{encoded_filename}")
}

/// Resolves canonical English display titles (without `"系列"`), bundled local filename,
/// and remote Minecraft Wiki Key Artwork URL for a group ID.
pub fn resolve_group_meta(group_id: &str) -> GroupMetaInfo {
    let (short_title, title, bundled, encoded_file) = match group_id {
        "26.4" => (
            "26.4",
            "26.4 · Deep Freeze",
            "26.4.png",
            "Deep_Freeze_Key_Art.png",
        ),
        "26.3" => (
            "26.3",
            "26.3 · Wilderness Bound",
            "26.3.png",
            "Wilderness_Bound_Key_Art.png",
        ),
        "26.2" => (
            "26.2",
            "26.2 · Chaos Cubed",
            "26.2.png",
            "Chaos_Cubed_Key_Art.png",
        ),
        "26.1" => (
            "26.1",
            "26.1 · Tiny Takeover",
            "26.1.png",
            "Tiny_Takeover_Key_Art.png",
        ),
        "1.21" => (
            "1.21",
            "1.21 · Tricky Trials",
            "1.21.png",
            "Tricky_Trials_Key_Art.png",
        ),
        "1.20" => (
            "1.20",
            "1.20 · Trails & Tales",
            "1.20.png",
            "Trails_%26_Tales_key_art.png",
        ),
        "1.19" => (
            "1.19",
            "1.19 · The Wild Update",
            "1.19.png",
            "Wild_key_art.png",
        ),
        "1.18" => (
            "1.18",
            "1.18 · Caves & Cliffs: Part II",
            "1.18.png",
            "Java_Edition_1.18.png",
        ),
        "1.17" => (
            "1.17",
            "1.17 · Caves & Cliffs: Part I",
            "1.17.jpg",
            "Java_Edition_1.17.jpg",
        ),
        "1.16" => (
            "1.16",
            "1.16 · Nether Update",
            "1.16.png",
            "NetherUpdateArtwork.png",
        ),
        "1.15" => (
            "1.15",
            "1.15 · Buzzy Bees",
            "1.15.jpg",
            "BuzzyBeesArtwork.jpg",
        ),
        "1.14" => (
            "1.14",
            "1.14 · Village & Pillage",
            "1.14.png",
            "Village_%26_Pillage_banner.png",
        ),
        "1.13" => (
            "1.13",
            "1.13 · Update Aquatic",
            "1.13.png",
            "Java_Edition_1.13_menu.png",
        ),
        "1.12" => (
            "1.12",
            "1.12 · World of Color",
            "1.12.png",
            "World_of_Color_Update.png",
        ),
        "1.11" => (
            "1.11",
            "1.11 · Exploration Update",
            "1.11.png",
            "ExplorationUpdateJava.png",
        ),
        "1.10" => (
            "1.10",
            "1.10 · Frostburn Update",
            "1.10.png",
            "Frostburn_Update.png",
        ),
        "1.9" => (
            "1.9",
            "1.9 · Combat Update",
            "1.9.png",
            "Java_Edition_1.9_features.png",
        ),
        "1.8" => (
            "1.8",
            "1.8 · The Bountiful Update",
            "1.8.png",
            "The_Bountiful_Update.png",
        ),
        "legacy" => (
            "1.7 & Earlier",
            "1.0 – 1.7 · Classic Releases",
            "classic.jpg",
            "Minecraft_Key_Art_2024.jpg",
        ),
        "old" => (
            "Ancient Versions",
            "Beta / Alpha",
            "classic.jpg",
            "Minecraft_Key_Art_2024.jpg",
        ),
        other => {
            let dynamic_file = format!("Java_Edition_{other}.png");
            return GroupMetaInfo {
                short_title: other.to_owned(),
                title: format!("Minecraft {other}"),
                bundled_file: None,
                remote_artwork_url: wiki_thumb_url(&dynamic_file),
            };
        }
    };

    GroupMetaInfo {
        short_title: short_title.to_owned(),
        title: title.to_owned(),
        bundled_file: Some(bundled.to_owned()),
        remote_artwork_url: wiki_thumb_url(encoded_file),
    }
}

/// Returns the compile-time embedded artwork bytes for a bundled version cover filename
/// (all 19 major release artworks under `ui/assets/artwork/`), enabling single-file desktop
/// binaries and mobile packages to resolve offline cover art without loose `assets/artwork/`
/// directories next to the executable.
pub fn embedded_artwork_bytes(file_name: &str) -> Option<&'static [u8]> {
    match file_name {
        "26.4.png" => Some(include_bytes!("../../../ui/assets/artwork/26.4.png")),
        "26.3.png" => Some(include_bytes!("../../../ui/assets/artwork/26.3.png")),
        "26.2.png" => Some(include_bytes!("../../../ui/assets/artwork/26.2.png")),
        "26.1.png" => Some(include_bytes!("../../../ui/assets/artwork/26.1.png")),
        "1.21.png" => Some(include_bytes!("../../../ui/assets/artwork/1.21.png")),
        "1.20.png" => Some(include_bytes!("../../../ui/assets/artwork/1.20.png")),
        "1.19.png" => Some(include_bytes!("../../../ui/assets/artwork/1.19.png")),
        "1.18.png" => Some(include_bytes!("../../../ui/assets/artwork/1.18.png")),
        "1.17.jpg" => Some(include_bytes!("../../../ui/assets/artwork/1.17.jpg")),
        "1.16.png" => Some(include_bytes!("../../../ui/assets/artwork/1.16.png")),
        "1.15.jpg" => Some(include_bytes!("../../../ui/assets/artwork/1.15.jpg")),
        "1.14.png" => Some(include_bytes!("../../../ui/assets/artwork/1.14.png")),
        "1.13.png" => Some(include_bytes!("../../../ui/assets/artwork/1.13.png")),
        "1.12.png" => Some(include_bytes!("../../../ui/assets/artwork/1.12.png")),
        "1.11.png" => Some(include_bytes!("../../../ui/assets/artwork/1.11.png")),
        "1.10.png" => Some(include_bytes!("../../../ui/assets/artwork/1.10.png")),
        "1.9.png" => Some(include_bytes!("../../../ui/assets/artwork/1.9.png")),
        "1.8.png" => Some(include_bytes!("../../../ui/assets/artwork/1.8.png")),
        "classic.jpg" => Some(include_bytes!("../../../ui/assets/artwork/classic.jpg")),
        _ => None,
    }
}

/// Ensures the compile-time embedded artwork for `group_id` is materialized under
/// `<cache_dir>/artwork/<file_name>` and returns its `file://` URI.
///
/// Idempotent: skips disk writes when the cached file already exists with the expected size.
pub fn materialize_embedded_artwork_uri(group_id: &str, cache_dir: &Path) -> Option<String> {
    let meta = resolve_group_meta(group_id);
    let file_name = meta.bundled_file?;
    let bytes = embedded_artwork_bytes(&file_name)?;
    let art_dir = cache_dir.join("artwork");
    let target = art_dir.join(&file_name);

    let already_valid =
        std::fs::metadata(&target).is_ok_and(|m| m.is_file() && m.len() == bytes.len() as u64);
    if !already_valid {
        std::fs::create_dir_all(&art_dir).ok()?;
        let tmp = art_dir.join(format!("{file_name}.tmp"));
        std::fs::write(&tmp, bytes).ok()?;
        if std::fs::rename(&tmp, &target).is_err() {
            let _ = std::fs::remove_file(&tmp);
            std::fs::write(&target, bytes).ok()?;
        }
    }

    Some(path_to_file_uri(&target))
}

/// Searches standard bundled artwork directories (`assets/artwork/` next to the packaged binary,
/// working directory `ui/assets/artwork/`, and workspace dev root `../../ui/assets/artwork/`)
/// and returns a `file://` URI if the project-bundled Key Artwork exists on disk.
pub fn bundled_artwork_uri(group_id: &str) -> Option<String> {
    let meta = resolve_group_meta(group_id);
    let file_name = meta.bundled_file?;
    find_bundled_artwork_path(&file_name).map(|p| path_to_file_uri(&p))
}

/// Resolves the best immediately available artwork URI for `group_id`:
/// prefers the project-bundled file under `ui/assets/artwork/` (instant 0ms offline)
/// and falls back to the verified `minecraft.wiki` thumbnail URL for future drops.
pub fn preferred_artwork_uri(group_id: &str) -> String {
    if let Some(local) = bundled_artwork_uri(group_id) {
        return local;
    }
    resolve_group_meta(group_id).remote_artwork_url
}

fn find_bundled_artwork_path(file_name: &str) -> Option<PathBuf> {
    let mut candidates = Vec::with_capacity(4);

    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        candidates.push(exe_dir.join("assets").join("artwork").join(file_name));
        candidates.push(
            exe_dir
                .join("ui")
                .join("assets")
                .join("artwork")
                .join(file_name),
        );
    }

    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(
            cwd.join("ui")
                .join("assets")
                .join("artwork")
                .join(file_name),
        );
    }

    let workspace_dev = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../ui/assets/artwork")
        .join(file_name);
    candidates.push(workspace_dev);

    candidates.into_iter().find(|p| p.is_file())
}

pub(crate) fn path_to_file_uri(path: &Path) -> String {
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let raw = canonical.to_string_lossy();
    // Strip Windows extended-length path prefix (`\\?\`) so URL parsers accept `file:///C:/...`.
    let cleaned = raw.strip_prefix(r"\\?\").unwrap_or(&raw).replace('\\', "/");
    if cleaned.starts_with('/') {
        format!("file://{cleaned}")
    } else {
        format!("file:///{cleaned}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_artwork_covers_all_known_release_groups() {
        let groups = [
            "26.4", "26.3", "26.2", "26.1", "1.21", "1.20", "1.19", "1.18", "1.17", "1.16", "1.15",
            "1.14", "1.13", "1.12", "1.11", "1.10", "1.9", "1.8", "legacy", "old",
        ];
        for group_id in groups {
            let meta = resolve_group_meta(group_id);
            let file = meta.bundled_file.as_deref();
            assert!(file.is_some(), "missing bundled filename for {group_id}");
            if let Some(name) = file {
                let bytes = embedded_artwork_bytes(name);
                assert!(
                    bytes.is_some_and(|b| b.len() > 1024),
                    "missing or empty embedded artwork bytes for {group_id} ({name})"
                );
            }
        }
    }

    #[test]
    fn materializes_embedded_artwork_into_cache_dir() {
        let tmp = std::env::temp_dir().join(format!("ore-artwork-test-{}", uuid::Uuid::new_v4()));
        let uri = materialize_embedded_artwork_uri("1.21", &tmp);
        assert!(
            uri.as_deref()
                .is_some_and(|u| u.starts_with("file://") && u.ends_with("1.21.png"))
        );
        let cached_file = tmp.join("artwork").join("1.21.png");
        assert!(cached_file.is_file());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
