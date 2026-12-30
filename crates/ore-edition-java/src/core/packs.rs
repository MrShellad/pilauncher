//! Pure Minecraft Java Edition resource pack & shader pack metadata parsers and inspectors.
//!
//! - Parses `pack.mcmeta` (both plain strings and JSON text components, stripping `§` color codes);
//! - Inspects `.zip` / `.zip.disabled` archives and unpacked pack folders without reading icons;
//! - Provides an offline-only icon extractor (`extract_pack_icon_blocking`) feeding the unified
//!   content-addressed `cache/mod-icons/<icon_sha1>.<ext>` cache.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use ore_domain::{ContentPackKind, InstalledContentPack, OreError, OreResult};
use serde_json::Value;
use zip::ZipArchive;

use crate::core::mods::{cache_icon_bytes_to_dir, hash_file_sha1_and_murmur2};

const MAX_MCMETA_BYTES: u64 = 128 * 1024;
const MAX_PACK_ICON_BYTES: u64 = 2 * 1024 * 1024;

/// Parsed fields extracted from `pack.mcmeta` (pure data, zero IO).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedPackMcmeta {
    /// Optional `pack.pack_format` integer.
    pub pack_format: Option<u32>,
    /// Cleaned plain-text description with Minecraft `§` color codes stripped.
    pub description: Option<String>,
}

/// Strips legacy Minecraft `§<code>` formatting sequences and collapses repeated whitespace.
pub fn strip_mc_formatting_codes(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '§' {
            let _ = chars.next();
            continue;
        }
        if ch == '\r' {
            continue;
        }
        out.push(if ch == '\n' { ' ' } else { ch });
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn flatten_mc_text_component(value: &Value, buf: &mut String) {
    match value {
        Value::String(s) => buf.push_str(s),
        Value::Array(items) => {
            for item in items {
                flatten_mc_text_component(item, buf);
            }
        }
        Value::Object(map) => {
            if let Some(text) = map.get("text").and_then(Value::as_str) {
                buf.push_str(text);
            }
            if let Some(extra) = map.get("extra") {
                flatten_mc_text_component(extra, buf);
            }
        }
        _ => {}
    }
}

/// Pure parser for Minecraft `pack.mcmeta`.
pub fn parse_pack_mcmeta(raw: &str) -> Option<ParsedPackMcmeta> {
    let json: Value = serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()?;
    let pack = json.get("pack")?;
    let pack_format = pack
        .get("pack_format")
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok());

    let mut desc_raw = String::new();
    if let Some(desc_val) = pack.get("description") {
        flatten_mc_text_component(desc_val, &mut desc_raw);
    }
    let cleaned = strip_mc_formatting_codes(&desc_raw);
    let description = (!cleaned.is_empty()).then_some(cleaned);

    Some(ParsedPackMcmeta {
        pack_format,
        description,
    })
}

/// Derives a clean display stem from `.zip`, `.zip.disabled`, or `.disabled` pack names.
pub fn pack_filename_stem(file_name: &str) -> String {
    let stripped = file_name
        .strip_suffix(".zip.disabled")
        .or_else(|| file_name.strip_suffix(".zip"))
        .or_else(|| file_name.strip_suffix(".disabled"))
        .unwrap_or(file_name);
    stripped.to_owned()
}

/// Inspects a single local resource pack or shader pack without reading embedded icons.
pub fn inspect_content_pack_blocking(
    path: &Path,
    kind: ContentPackKind,
) -> OreResult<InstalledContentPack> {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| {
            OreError::Validation(format!("Invalid content pack path: {}", path.display()))
        })?
        .to_owned();
    let is_directory = path.is_dir();
    let enabled = !file_name.ends_with(".disabled");
    let stem = pack_filename_stem(&file_name);

    let (size_bytes, sha1, curseforge_fingerprint, mcmeta) = if is_directory {
        let size = dir_size_bytes(path);
        let raw_meta = std::fs::read_to_string(path.join("pack.mcmeta")).ok();
        let parsed = raw_meta.as_deref().and_then(parse_pack_mcmeta);
        (size, String::new(), None, parsed)
    } else {
        let (size, hash, fp) = hash_file_sha1_and_murmur2(path)?;
        let parsed = read_zip_mcmeta(path);
        (size, hash, Some(fp), parsed)
    };

    Ok(InstalledContentPack {
        kind,
        file_name,
        name: stem,
        version: None,
        description: mcmeta.as_ref().and_then(|m| m.description.clone()),
        pack_format: mcmeta.as_ref().and_then(|m| m.pack_format),
        enabled,
        is_directory,
        size_bytes,
        provider: None,
        sha1,
        curseforge_fingerprint,
        icon_cache_path: None,
    })
}

/// Extracts an embedded icon (`pack.png` / `icon.png` / `logo.png`) from a `.zip` or folder pack
/// into the unified content-addressed `cache_dir` (offline / platform-unavailable fallback only).
pub fn extract_pack_icon_blocking(path: &Path, cache_dir: &Path) -> Option<String> {
    const CANDIDATES: &[&str] = &["pack.png", "icon.png", "logo.png", "pack.jpg", "pack.webp"];

    if path.is_dir() {
        for name in CANDIDATES {
            let candidate = path.join(name);
            if candidate.is_file()
                && let Ok(meta) = std::fs::metadata(&candidate)
                && meta.len() > 0
                && meta.len() <= MAX_PACK_ICON_BYTES
                && let Ok(bytes) = std::fs::read(&candidate)
                && let Some(cached) = cache_icon_bytes_to_dir(cache_dir, &bytes)
            {
                return Some(cached);
            }
        }
        return None;
    }

    let file = File::open(path).ok()?;
    let mut archive = ZipArchive::new(BufReader::new(file)).ok()?;
    for candidate in CANDIDATES {
        if let Some(bytes) = read_zip_entry_bytes(&mut archive, candidate, MAX_PACK_ICON_BYTES)
            && let Some(cached) = cache_icon_bytes_to_dir(cache_dir, &bytes)
        {
            return Some(cached);
        }
    }

    // Also match a single nested `<root>/pack.png` inside wrapped archives.
    let nested_entry = archive
        .file_names()
        .flatten()
        .find(|n| {
            let lower = n.to_ascii_lowercase();
            lower.ends_with("/pack.png") && lower.matches('/').count() == 1
        })
        .map(std::borrow::Cow::into_owned);
    if let Some(entry_name) = nested_entry
        && let Some(bytes) = read_zip_entry_bytes(&mut archive, &entry_name, MAX_PACK_ICON_BYTES)
    {
        return cache_icon_bytes_to_dir(cache_dir, &bytes);
    }

    None
}

fn read_zip_mcmeta(path: &Path) -> Option<ParsedPackMcmeta> {
    let file = File::open(path).ok()?;
    let mut archive = ZipArchive::new(BufReader::new(file)).ok()?;
    if let Some(bytes) = read_zip_entry_bytes(&mut archive, "pack.mcmeta", MAX_MCMETA_BYTES)
        && let Ok(raw) = String::from_utf8(bytes)
    {
        return parse_pack_mcmeta(&raw);
    }
    let nested = archive
        .file_names()
        .flatten()
        .find(|n| {
            let lower = n.to_ascii_lowercase();
            lower.ends_with("/pack.mcmeta") && lower.matches('/').count() == 1
        })
        .map(std::borrow::Cow::into_owned)?;
    let bytes = read_zip_entry_bytes(&mut archive, &nested, MAX_MCMETA_BYTES)?;
    let raw = String::from_utf8(bytes).ok()?;
    parse_pack_mcmeta(&raw)
}

fn read_zip_entry_bytes(
    archive: &mut ZipArchive<BufReader<File>>,
    entry_name: &str,
    max_bytes: u64,
) -> Option<Vec<u8>> {
    let entry = archive.by_name(entry_name).ok()?;
    if entry.size() == 0 || entry.size() > max_bytes {
        return None;
    }
    let mut bytes = Vec::with_capacity(entry.size() as usize);
    entry.take(max_bytes).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

fn dir_size_bytes(dir: &Path) -> u64 {
    let mut total = 0_u64;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            total = total.saturating_add(dir_size_bytes(&p));
        } else if let Ok(meta) = entry.metadata() {
            total = total.saturating_add(meta.len());
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;
    use std::io::Write;

    #[test]
    fn parses_pack_mcmeta_string_and_text_component_stripping_color_codes()
    -> Result<(), Box<dyn Error>> {
        let plain =
            r#"{"pack":{"pack_format":46,"description":"§aFaithful §f32x\n§7Classic Look"}}"#;
        let parsed = parse_pack_mcmeta(plain).ok_or("failed to parse plain pack.mcmeta")?;
        assert_eq!(parsed.pack_format, Some(46));
        assert_eq!(
            parsed.description.as_deref(),
            Some("Faithful 32x Classic Look")
        );

        let component = r#"{"pack":{"pack_format":34,"description":{"text":"§bFresh ","extra":[{"text":"Animations"}]}}}"#;
        let parsed2 =
            parse_pack_mcmeta(component).ok_or("failed to parse component pack.mcmeta")?;
        assert_eq!(parsed2.pack_format, Some(34));
        assert_eq!(parsed2.description.as_deref(), Some("Fresh Animations"));
        Ok(())
    }

    #[test]
    fn inspects_zip_pack_without_reading_icon_and_extracts_pack_png_on_fallback()
    -> Result<(), Box<dyn Error>> {
        let tmp = std::env::temp_dir().join(format!("ore-pack-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp)?;
        let zip_path = tmp.join("Faithful-32x.zip");
        let cache_dir = tmp.join("cache");
        let png_bytes: &[u8] = &[
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00,
            0x00, 0x90, 0x77, 0x53, 0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08,
            0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00, 0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D,
            0xB0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ];
        {
            let mut zip = zip::ZipWriter::new(File::create(&zip_path)?);
            let opts = zip::write::SimpleFileOptions::default();
            zip.start_file("pack.mcmeta", opts)?;
            zip.write_all(
                br#"{"pack":{"pack_format":46,"description":"High-res default textures"}}"#,
            )?;
            zip.start_file("pack.png", opts)?;
            zip.write_all(png_bytes)?;
            zip.finish()?;
        }

        let inspected = inspect_content_pack_blocking(&zip_path, ContentPackKind::ResourcePack)?;
        assert_eq!(inspected.name, "Faithful-32x");
        assert_eq!(inspected.pack_format, Some(46));
        assert_eq!(
            inspected.description.as_deref(),
            Some("High-res default textures")
        );
        assert!(inspected.enabled);
        assert_eq!(inspected.sha1.len(), 40);
        assert!(inspected.icon_cache_path.is_none());

        let extracted =
            extract_pack_icon_blocking(&zip_path, &cache_dir).ok_or("expected pack.png")?;
        assert!(Path::new(&extracted).is_file());

        let _ = std::fs::remove_dir_all(&tmp);
        Ok(())
    }
}
