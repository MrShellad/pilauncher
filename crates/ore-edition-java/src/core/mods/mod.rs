//! Minecraft Java Edition `.jar` mod archive inspector & pure metadata parsers.
//!
//! Supports NeoForge (`META-INF/neoforge.mods.toml`), Forge (`META-INF/mods.toml`),
//! Fabric (`fabric.mod.json`), Quilt (`quilt.mod.json`), `META-INF/MANIFEST.MF`
//! `${file.jarVersion}` resolution, SHA-1 hashing, and content-addressed PNG icon caching.

mod icon_cache;
mod json_parser;
mod toml_parser;

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use ore_domain::{
    CurseForgeMurmur2Hasher, InstalledMod, ModMetadataKind, OreError, OreResult, StorageError,
    count_curseforge_normalized_bytes,
};
use sha1::{Digest, Sha1};
use zip::ZipArchive;

pub use icon_cache::cache_icon_bytes_to_dir;
use icon_cache::extract_and_cache_icon;
pub use json_parser::{parse_fabric_mod_json, parse_quilt_mod_json};
pub use toml_parser::{parse_forge_mods_toml, parse_manifest_impl_version};

/// Built-in runtime/loader IDs excluded from user-facing missing-dependency checks.
const BUILTIN_DEPENDENCY_IDS: &[&str] = &[
    "minecraft",
    "java",
    "neoforge",
    "forge",
    "fml",
    "fabricloader",
    "fabric-loader",
    "quilt_loader",
    "quilt-loader",
];

/// Parsed metadata fields extracted from a mod descriptor (pure data, zero IO).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedModDescriptor {
    /// Canonical mod identifier.
    pub mod_id: String,
    /// Human-readable display name.
    pub name: String,
    /// Version string (may still contain `${file.jarVersion}` before manifest resolution).
    pub version: String,
    /// Optional summary text.
    pub description: Option<String>,
    /// Author list.
    pub authors: Vec<String>,
    /// Required external dependency mod IDs.
    pub required_deps: Vec<String>,
    /// Optional archive-relative icon path (e.g., `"assets/sodium/icon.png"`).
    pub icon_entry: Option<String>,
    /// Metadata descriptor kind.
    pub kind: ModMetadataKind,
}

pub(super) fn push_unique_dep(deps: &mut Vec<String>, raw_id: &str) {
    let trimmed = raw_id.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.is_empty() || BUILTIN_DEPENDENCY_IDS.contains(&lower.as_str()) {
        return;
    }
    if !deps
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(trimmed))
    {
        deps.push(trimmed.to_owned());
    }
}

const MAX_DESCRIPTOR_BYTES: u64 = 256 * 1024;

/// Derives clean base stem for `.jar` or `.jar.disabled` filenames.
pub fn mod_filename_stem(file_name: &str) -> String {
    let stripped = file_name
        .strip_suffix(".jar.disabled")
        .or_else(|| file_name.strip_suffix(".jar"))
        .unwrap_or(file_name);
    stripped.to_owned()
}

/// Extracts only the embedded icon from a local mod archive into `cache_dir`
/// (used strictly as an offline / fallback path when platform icon download is unavailable).
pub fn extract_mod_jar_icon_blocking(path: &Path, cache_dir: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    let mut archive = ZipArchive::new(BufReader::new(file)).ok()?;

    let neoforge = read_zip_text(&mut archive, "META-INF/neoforge.mods.toml")
        .and_then(|raw| parse_forge_mods_toml(&raw, true));
    let forge = if neoforge.is_none() {
        read_zip_text(&mut archive, "META-INF/mods.toml")
            .and_then(|raw| parse_forge_mods_toml(&raw, false))
    } else {
        None
    };
    let fabric =
        read_zip_text(&mut archive, "fabric.mod.json").and_then(|raw| parse_fabric_mod_json(&raw));
    let quilt = if fabric.is_none() {
        read_zip_text(&mut archive, "quilt.mod.json").and_then(|raw| parse_quilt_mod_json(&raw))
    } else {
        None
    };

    let mut icon_candidates = Vec::new();
    for desc in [&neoforge, &forge, &fabric, &quilt].into_iter().flatten() {
        if let Some(icon) = &desc.icon_entry
            && !icon_candidates.iter().any(|c| c == icon)
        {
            icon_candidates.push(icon.clone());
        }
    }
    let parsed = neoforge.or(forge).or(fabric).or(quilt);
    let mod_id_hint = parsed
        .as_ref()
        .map(|p| p.mod_id.as_str())
        .unwrap_or_default();
    extract_and_cache_icon(&mut archive, &icon_candidates, mod_id_hint, cache_dir)
}

/// Inspects a single local `.jar` / `.jar.disabled` mod archive on a blocking thread.
pub fn inspect_mod_jar_blocking(
    path: &Path,
    icon_cache_dir: Option<&Path>,
) -> OreResult<InstalledMod> {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| OreError::Validation(format!("Invalid mod file path: {}", path.display())))?
        .to_owned();
    let enabled = file_name.ends_with(".jar");
    let (size_bytes, sha1, curseforge_fingerprint) = hash_file_sha1_and_murmur2(path)?;

    let mut parsed = None;
    let mut manifest_version = None;
    let mut icon_cache_path = None;

    if let Ok(file) = File::open(path)
        && let Ok(mut archive) = ZipArchive::new(BufReader::new(file))
    {
        let neoforge = read_zip_text(&mut archive, "META-INF/neoforge.mods.toml")
            .and_then(|raw| parse_forge_mods_toml(&raw, true));
        let forge = if neoforge.is_none() {
            read_zip_text(&mut archive, "META-INF/mods.toml")
                .and_then(|raw| parse_forge_mods_toml(&raw, false))
        } else {
            None
        };
        let fabric = read_zip_text(&mut archive, "fabric.mod.json")
            .and_then(|raw| parse_fabric_mod_json(&raw));
        let quilt = if fabric.is_none() {
            read_zip_text(&mut archive, "quilt.mod.json").and_then(|raw| parse_quilt_mod_json(&raw))
        } else {
            None
        };

        let mut icon_candidates = Vec::new();
        for desc in [&neoforge, &forge, &fabric, &quilt].into_iter().flatten() {
            if let Some(icon) = &desc.icon_entry
                && !icon_candidates.iter().any(|c| c == icon)
            {
                icon_candidates.push(icon.clone());
            }
        }
        parsed = neoforge.or(forge).or(fabric).or(quilt);

        if let Some(raw_manifest) = read_zip_text(&mut archive, "META-INF/MANIFEST.MF") {
            manifest_version = parse_manifest_impl_version(&raw_manifest);
        }
        if let Some(cache_dir) = icon_cache_dir {
            let mod_id_hint = parsed
                .as_ref()
                .map(|p| p.mod_id.as_str())
                .unwrap_or_default();
            icon_cache_path =
                extract_and_cache_icon(&mut archive, &icon_candidates, mod_id_hint, cache_dir);
        }
    }

    let stem = mod_filename_stem(&file_name);
    match parsed {
        Some(mut desc) => {
            if desc.version.contains("${file.jarVersion}") {
                desc.version = manifest_version.unwrap_or_else(|| "unknown".to_owned());
            }
            Ok(InstalledMod {
                file_name,
                mod_id: desc.mod_id,
                provider: None,
                project_id: None,
                version_id: None,
                name: desc.name,
                version: desc.version,
                description: desc.description,
                authors: desc.authors,
                // Never trust JAR-internal dependency declarations; resolved strictly from platform.
                required_deps: Vec::new(),
                enabled,
                size_bytes,
                sha1,
                curseforge_fingerprint: Some(curseforge_fingerprint),
                metadata_kind: desc.kind,
                icon_cache_path,
                update_version_id: None,
                update_version_number: None,
            })
        }
        None => Ok(InstalledMod {
            file_name,
            mod_id: stem.clone(),
            provider: None,
            project_id: None,
            version_id: None,
            name: stem,
            version: manifest_version.unwrap_or_else(|| "unknown".to_owned()),
            description: None,
            authors: Vec::new(),
            required_deps: Vec::new(),
            enabled,
            size_bytes,
            sha1,
            curseforge_fingerprint: Some(curseforge_fingerprint),
            metadata_kind: ModMetadataKind::Unknown,
            icon_cache_path,
            update_version_id: None,
            update_version_number: None,
        }),
    }
}

/// Computes `(size_bytes, lowercase_sha1, curseforge_murmur2_fingerprint)` for a local archive.
pub(crate) fn hash_file_sha1_and_murmur2(path: &Path) -> OreResult<(u64, String, u32)> {
    const IN_MEMORY_THRESHOLD: u64 = 4 * 1024 * 1024;
    let mut file = File::open(path).map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: path.to_path_buf(),
            message: err.to_string(),
        })
    })?;
    let meta_len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let mut keep_in_memory = meta_len <= IN_MEMORY_THRESHOLD;
    let mut mem_buf: Vec<u8> = if keep_in_memory {
        Vec::with_capacity(meta_len as usize)
    } else {
        Vec::new()
    };

    let mut sha1_hasher = Sha1::new();
    let mut buf = [0_u8; 16 * 1024];
    let mut total = 0_u64;
    let mut norm_len = 0_u32;
    loop {
        let n = file.read(&mut buf).map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: path.to_path_buf(),
                message: err.to_string(),
            })
        })?;
        if n == 0 {
            break;
        }
        let slice = &buf[..n];
        sha1_hasher.update(slice);
        norm_len = norm_len.wrapping_add(count_curseforge_normalized_bytes(slice));
        total = total.saturating_add(n as u64);
        if keep_in_memory {
            if total <= IN_MEMORY_THRESHOLD {
                mem_buf.extend_from_slice(slice);
            } else {
                keep_in_memory = false;
                mem_buf.clear();
                mem_buf.shrink_to_fit();
            }
        }
    }
    let sha1_hex = hex::encode(sha1_hasher.finalize());

    let mut murmur = CurseForgeMurmur2Hasher::new(norm_len);
    if keep_in_memory {
        murmur.update(&mem_buf);
    } else {
        file.seek(SeekFrom::Start(0)).map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: path.to_path_buf(),
                message: err.to_string(),
            })
        })?;
        loop {
            let n = file.read(&mut buf).map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: path.to_path_buf(),
                    message: err.to_string(),
                })
            })?;
            if n == 0 {
                break;
            }
            murmur.update(&buf[..n]);
        }
    }

    Ok((total, sha1_hex, murmur.finalize()))
}

fn read_zip_text(archive: &mut ZipArchive<BufReader<File>>, entry_name: &str) -> Option<String> {
    let entry = archive.by_name(entry_name).ok()?;
    if entry.size() > MAX_DESCRIPTOR_BYTES {
        return None;
    }
    let mut out = String::new();
    entry
        .take(MAX_DESCRIPTOR_BYTES)
        .read_to_string(&mut out)
        .ok()?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;
    use std::io::Write;

    #[test]
    fn parses_fabric_mod_json_with_deps_and_icon_map() -> Result<(), Box<dyn Error>> {
        let raw = r#"{
            "id": "iris",
            "version": "1.8.4",
            "name": "Iris Shaders",
            "description": "Modern shader mod for Minecraft.",
            "authors": ["coderbot", {"name": "IMS212"}],
            "icon": {"64": "assets/iris/icon64.png", "128": "assets/iris/icon128.png"},
            "depends": {
                "fabricloader": ">=0.16.0",
                "minecraft": "1.21.4",
                "sodium": ">=0.6.0"
            }
        }"#;
        let parsed = parse_fabric_mod_json(raw).ok_or("failed to parse fabric.mod.json")?;
        assert_eq!(parsed.mod_id, "iris");
        assert_eq!(parsed.name, "Iris Shaders");
        assert_eq!(parsed.version, "1.8.4");
        assert_eq!(parsed.authors, vec!["coderbot", "IMS212"]);
        assert_eq!(parsed.required_deps, vec!["sodium"]);
        assert_eq!(
            parsed.icon_entry.as_deref(),
            Some("assets/iris/icon128.png")
        );
        assert_eq!(parsed.kind, ModMetadataKind::Fabric);
        Ok(())
    }

    #[test]
    fn parses_neoforge_mods_toml_with_required_deps_and_jar_version_token()
    -> Result<(), Box<dyn Error>> {
        let raw = r#"
modLoader="javafml"
[[mods]]
modId="sodium"
version="${file.jarVersion}"
displayName="Sodium"
authors="JellySquid, IMS"
logoFile="icon.png"
description='''
A modern rendering engine for Minecraft.
'''
[[dependencies.sodium]]
modId="neoforge"
type="required"
[[dependencies.sodium]]
modId="fabric_api"
type="required"
[[dependencies.sodium]]
modId="optional_mod"
type="optional"
"#;
        let parsed = parse_forge_mods_toml(raw, true).ok_or("failed to parse mods.toml")?;
        assert_eq!(parsed.mod_id, "sodium");
        assert_eq!(parsed.name, "Sodium");
        assert_eq!(parsed.version, "${file.jarVersion}");
        assert_eq!(parsed.authors, vec!["JellySquid", "IMS"]);
        assert_eq!(parsed.required_deps, vec!["fabric_api"]);
        assert_eq!(parsed.icon_entry.as_deref(), Some("icon.png"));
        assert_eq!(parsed.kind, ModMetadataKind::NeoForge);
        Ok(())
    }

    #[test]
    fn inspects_real_zip_jar_and_resolves_manifest_version() -> Result<(), Box<dyn Error>> {
        let tmp_dir =
            std::env::temp_dir().join(format!("ore-mod-jar-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp_dir)?;
        let jar_path = tmp_dir.join("jei-26.4.1.jar");
        let file = File::create(&jar_path)?;
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("META-INF/neoforge.mods.toml", opts)?;
        zip.write_all(
            b"[[mods]]\nmodId=\"jei\"\ndisplayName=\"Just Enough Items (JEI)\"\nversion=\"${file.jarVersion}\"\nauthors=\"mezz\"\n",
        )?;
        zip.start_file("META-INF/MANIFEST.MF", opts)?;
        zip.write_all(b"Manifest-Version: 1.0\nImplementation-Version: 19.21.0\n")?;
        zip.finish()?;

        let inspected = inspect_mod_jar_blocking(&jar_path, None)?;
        assert_eq!(inspected.mod_id, "jei");
        assert_eq!(inspected.name, "Just Enough Items (JEI)");
        assert_eq!(inspected.version, "19.21.0");
        assert!(inspected.enabled);
        assert_eq!(inspected.sha1.len(), 40);

        let _ = std::fs::remove_dir_all(&tmp_dir);
        Ok(())
    }

    #[test]
    fn caches_neoforge_icon_file_nested_paths_and_deduplicates_across_instances()
    -> Result<(), Box<dyn Error>> {
        let tmp_dir =
            std::env::temp_dir().join(format!("ore-mod-icon-dedup-{}", uuid::Uuid::new_v4()));
        let cache_dir = tmp_dir.join("cache").join("mod-icons");
        std::fs::create_dir_all(&tmp_dir)?;

        // Valid minimal 1x1 PNG bytes.
        let png_bytes: &[u8] = &[
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00,
            0x00, 0x90, 0x77, 0x53, 0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08,
            0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00, 0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D,
            0xB0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ];

        // Instance A: NeoForge mod using `iconFile` at JAR root (like Sodium).
        let jar_a = tmp_dir.join("sodium-1.21.4.jar");
        {
            let mut zip = zip::ZipWriter::new(File::create(&jar_a)?);
            let opts = zip::write::SimpleFileOptions::default();
            zip.start_file("META-INF/neoforge.mods.toml", opts)?;
            zip.write_all(
                b"[[mods]]\nmodId=\"sodium\"\ndisplayName=\"Sodium\"\nversion=\"0.6.5\"\niconFile=\"sodium-icon.png\"\n",
            )?;
            zip.start_file("sodium-icon.png", opts)?;
            zip.write_all(png_bytes)?;
            zip.finish()?;
        }

        // Instance B: Different version/JAR with basename `iconFile` pointing into `assets/iris/textures/gui/` (like Iris),
        // embedding the exact same icon bytes to verify content-addressed cross-instance deduplication.
        let jar_b = tmp_dir.join("iris-26.4.1.jar");
        {
            let mut zip = zip::ZipWriter::new(File::create(&jar_b)?);
            let opts = zip::write::SimpleFileOptions::default();
            zip.start_file("META-INF/neoforge.mods.toml", opts)?;
            zip.write_all(
                b"[[mods]]\nmodId=\"iris\"\ndisplayName=\"Iris\"\nversion=\"1.12.5\"\niconFile=\"iris-logo.png\"\n",
            )?;
            zip.start_file("assets/iris/textures/gui/iris-logo.png", opts)?;
            zip.write_all(png_bytes)?;
            zip.finish()?;
        }

        let mod_a = inspect_mod_jar_blocking(&jar_a, Some(&cache_dir))?;
        let mod_b = inspect_mod_jar_blocking(&jar_b, Some(&cache_dir))?;

        assert!(mod_a.icon_cache_path.is_some());
        assert_eq!(mod_a.icon_cache_path, mod_b.icon_cache_path);
        let cached_files: Vec<_> = std::fs::read_dir(&cache_dir)?.collect();
        assert_eq!(
            cached_files.len(),
            1,
            "shared mod-icons cache must deduplicate identical icons to one file"
        );

        let _ = std::fs::remove_dir_all(&tmp_dir);
        Ok(())
    }
}
