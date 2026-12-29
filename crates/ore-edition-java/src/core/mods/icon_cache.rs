//! Shared content-addressed mod icon extraction & caching (`cache/mod-icons/<icon_sha1>.<ext>`).
//!
//! Resolves declared icons from NeoForge (`iconFile` / `logoFile`), Forge (`logoFile`),
//! Fabric / Quilt (`icon`), and multi-loader JARs even when a descriptor specifies only
//! a filename (e.g. `iconFile = "iris-logo.png"` -> `assets/iris/textures/gui/iris-logo.png`).
//!
//! Icons are keyed strictly by the SHA-1 hash of the raw image bytes so identical mods or
//! identical icon artwork across different instances share a single cached file on disk.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use sha1::{Digest, Sha1};
use zip::ZipArchive;

const MAX_ICON_BYTES: u64 = 2 * 1024 * 1024;

/// Validates raw PNG/JPEG/WebP image bytes and stores them once in `cache_dir`
/// under `<icon_sha1>.<ext>`, returning the cached file path.
pub fn cache_icon_bytes_to_dir(cache_dir: &Path, bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() || bytes.len() as u64 > MAX_ICON_BYTES {
        return None;
    }
    let ext = detect_image_ext(bytes)?;
    write_shared_icon_cache(cache_dir, bytes, ext)
}

/// Resolves the best embedded icon inside `archive` and stores it once in `cache_dir`
/// under `<icon_sha1>.<ext>`, returning the cached file path.
pub(super) fn extract_and_cache_icon(
    archive: &mut ZipArchive<BufReader<File>>,
    declared_candidates: &[String],
    mod_id: &str,
    cache_dir: &Path,
) -> Option<String> {
    let entry_name = resolve_icon_zip_entry(archive, declared_candidates, mod_id)?;
    let bytes = read_zip_icon_bytes(archive, &entry_name)?;
    cache_icon_bytes_to_dir(cache_dir, &bytes)
}

fn normalize_zip_path(raw: &str) -> String {
    let mut normalized = raw.trim().replace('\\', "/");
    while let Some(rest) = normalized
        .strip_prefix("./")
        .or_else(|| normalized.strip_prefix('/'))
    {
        normalized = rest.to_owned();
    }
    normalized
}

fn resolve_icon_zip_entry(
    archive: &mut ZipArchive<BufReader<File>>,
    declared_candidates: &[String],
    mod_id: &str,
) -> Option<String> {
    let mod_id_lower = mod_id.trim().to_ascii_lowercase();

    for raw in declared_candidates {
        let norm = normalize_zip_path(raw);
        if norm.is_empty() {
            continue;
        }
        if let Some(found) = try_direct_candidates(archive, &norm, &mod_id_lower) {
            return Some(found);
        }
        if let Some(found) = scan_archive_for_candidate(archive, &norm, &mod_id_lower) {
            return Some(found);
        }
    }

    // Fallback to common icon locations when descriptors omit iconFile/logoFile/icon.
    let fallbacks = [
        format!("assets/{mod_id_lower}/icon.png"),
        format!("{mod_id_lower}-icon.png"),
        format!("{mod_id_lower}_icon.png"),
        "icon.png".to_owned(),
        "logo.png".to_owned(),
    ];
    for candidate in &fallbacks {
        if archive.by_name(candidate).is_ok() {
            return Some(candidate.clone());
        }
    }

    None
}

fn try_direct_candidates(
    archive: &mut ZipArchive<BufReader<File>>,
    norm: &str,
    mod_id_lower: &str,
) -> Option<String> {
    let mut probes = Vec::with_capacity(5);
    probes.push(norm.to_owned());
    if !norm.contains('/') {
        probes.push(format!("META-INF/{norm}"));
        if !mod_id_lower.is_empty() {
            probes.push(format!("assets/{mod_id_lower}/{norm}"));
            probes.push(format!("assets/{mod_id_lower}/textures/gui/{norm}"));
            probes.push(format!("assets/{mod_id_lower}/textures/{norm}"));
        }
    }
    probes
        .into_iter()
        .find(|probe| archive.by_name(probe).is_ok())
}

fn scan_archive_for_candidate(
    archive: &ZipArchive<BufReader<File>>,
    norm: &str,
    mod_id_lower: &str,
) -> Option<String> {
    let target_lower = norm.to_ascii_lowercase();
    let basename_lower = target_lower.rsplit('/').next().unwrap_or(&target_lower);
    let suffix_slash = format!("/{basename_lower}");
    let preferred_prefix = format!("assets/{mod_id_lower}/");

    let mut best: Option<(u8, usize, String)> = None;

    for name in archive.file_names().flatten() {
        let lower = name.to_ascii_lowercase();
        let rank = if lower == target_lower {
            0
        } else if lower.ends_with(&suffix_slash) {
            if !mod_id_lower.is_empty() && lower.starts_with(&preferred_prefix) {
                1
            } else {
                2
            }
        } else {
            continue;
        };

        let score = (rank, name.len());
        let replace = match &best {
            None => true,
            Some((best_rank, best_len, _)) => score < (*best_rank, *best_len),
        };
        if replace {
            let owned = name.into_owned();
            best = Some((rank, owned.len(), owned));
            if rank == 0 {
                break;
            }
        }
    }

    best.map(|(_, _, name)| name)
}

fn read_zip_icon_bytes(
    archive: &mut ZipArchive<BufReader<File>>,
    entry_name: &str,
) -> Option<Vec<u8>> {
    let entry = archive.by_name(entry_name).ok()?;
    if entry.size() == 0 || entry.size() > MAX_ICON_BYTES {
        return None;
    }
    let mut bytes = Vec::with_capacity(entry.size() as usize);
    entry.take(MAX_ICON_BYTES).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

fn detect_image_ext(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("png");
    }
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Some("jpg");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("webp");
    }
    None
}

fn write_shared_icon_cache(cache_dir: &Path, bytes: &[u8], ext: &str) -> Option<String> {
    let icon_sha1 = hex::encode(Sha1::digest(bytes));
    let target = cache_dir.join(format!("{icon_sha1}.{ext}"));
    if target.is_file() {
        return Some(target.display().to_string());
    }
    std::fs::create_dir_all(cache_dir).ok()?;
    let tmp = cache_dir.join(format!("{icon_sha1}.{}.part.{ext}", uuid::Uuid::new_v4()));
    std::fs::write(&tmp, bytes).ok()?;
    if std::fs::rename(&tmp, &target).is_err() {
        let _ = std::fs::remove_file(&tmp);
        if !target.is_file() {
            return None;
        }
    }
    Some(target.display().to_string())
}
