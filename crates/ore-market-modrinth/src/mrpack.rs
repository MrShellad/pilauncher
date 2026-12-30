//! Modrinth `.mrpack` (Modrinth Pack Format v1) manifest parser and safe override extractor.
//!
//! Validates every manifest file path and archive override path against Zip-Slip traversal
//! (`..`, root prefixes, Windows drive letters) before touching the instance directory.

use std::collections::HashMap;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use ore_domain::{DownloadError, ModLoaderKind, OreError, OreResult, sanitize_relative_path};
use serde::Deserialize;
use tokio_util::sync::CancellationToken;

/// Parsed Modrinth `.mrpack` manifest (`modrinth.index.json`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MrpackManifest {
    /// Modpack display name recorded inside the archive.
    pub name: String,
    /// Optional short summary from the archive.
    pub summary: Option<String>,
    /// Pack version identifier string.
    pub version_id: String,
    /// Required Minecraft release version (e.g. `"1.21.4"`).
    pub game_version: String,
    /// Resolved mod loader kind (`Fabric`, `NeoForge`, `Forge`, `Quilt`, or `Vanilla`).
    pub loader_kind: ModLoaderKind,
    /// Exact mod loader version declared in `dependencies`, if any.
    pub loader_version: Option<String>,
    /// Client-compatible external files to download into the instance directory.
    pub client_files: Vec<MrpackFileEntry>,
}

/// Single downloadable file declared inside a `.mrpack` manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MrpackFileEntry {
    /// Sanitized relative path beneath the instance directory (e.g. `mods/sodium.jar`).
    pub relative_path: PathBuf,
    /// Ordered download URLs (primary + fallbacks).
    pub downloads: Vec<String>,
    /// Declared file byte size.
    pub file_size: u64,
    /// Optional lowercase hex SHA-1 digest.
    pub sha1: Option<String>,
    /// Optional lowercase hex SHA-512 digest.
    pub sha512: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMrpackIndex {
    #[serde(default)]
    format_version: u32,
    #[serde(default)]
    game: String,
    #[serde(default)]
    version_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    summary: Option<String>,
    #[serde(default)]
    files: Vec<RawMrpackFile>,
    #[serde(default)]
    dependencies: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMrpackFile {
    path: String,
    #[serde(default)]
    hashes: HashMap<String, String>,
    #[serde(default)]
    env: Option<RawMrpackEnv>,
    #[serde(default)]
    downloads: Vec<String>,
    #[serde(default)]
    file_size: u64,
}

#[derive(Debug, Deserialize)]
struct RawMrpackEnv {
    #[serde(default)]
    client: Option<String>,
}

/// Parses `modrinth.index.json` directly from a local `.mrpack` ZIP file.
pub fn parse_mrpack_file(archive_path: &Path) -> OreResult<MrpackManifest> {
    let file = std::fs::File::open(archive_path).map_err(|err| {
        OreError::Download(DownloadError::ArchiveExtraction {
            path: archive_path.to_path_buf(),
            message: format!("Failed to open modpack archive: {err}"),
        })
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|err| {
        OreError::Download(DownloadError::ArchiveExtraction {
            path: archive_path.to_path_buf(),
            message: format!("Modpack is not a valid ZIP/.mrpack archive: {err}"),
        })
    })?;

    let mut index_entry = archive.by_name("modrinth.index.json").map_err(|err| {
        OreError::Validation(format!(
            "Modpack is missing modrinth.index.json manifest: {err}"
        ))
    })?;
    let mut json_buf = String::new();
    index_entry.read_to_string(&mut json_buf).map_err(|err| {
        OreError::Validation(format!("Failed to read modrinth.index.json: {err}"))
    })?;

    parse_mrpack_index_json(&json_buf)
}

/// Pure parser for `modrinth.index.json` JSON text (unit-testable without disk IO).
pub fn parse_mrpack_index_json(raw_json: &str) -> OreResult<MrpackManifest> {
    let raw: RawMrpackIndex = serde_json::from_str(raw_json).map_err(|err| {
        OreError::Validation(format!("Failed to parse modrinth.index.json: {err}"))
    })?;

    if raw.format_version != 1 {
        return Err(OreError::Validation(format!(
            "Unsupported Modrinth modpack format version: {}",
            raw.format_version
        )));
    }
    if !raw.game.is_empty() && !raw.game.eq_ignore_ascii_case("minecraft") {
        return Err(OreError::Validation(format!(
            "Modpack target game is not Minecraft: {}",
            raw.game
        )));
    }

    let game_version = raw
        .dependencies
        .get("minecraft")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            OreError::Validation("Modpack manifest does not declare a Minecraft version".to_owned())
        })?;

    let (loader_kind, loader_version) = resolve_mrpack_loader(&raw.dependencies);

    let mut client_files = Vec::new();
    for entry in raw.files {
        let client_unsupported = entry
            .env
            .as_ref()
            .and_then(|e| e.client.as_deref())
            .is_some_and(|mode| mode.eq_ignore_ascii_case("unsupported"));
        if client_unsupported {
            continue;
        }
        let relative_path = sanitize_relative_path(&entry.path)?;
        let downloads: Vec<String> = entry
            .downloads
            .into_iter()
            .map(|u| u.trim().to_owned())
            .filter(|u| !u.is_empty())
            .collect();
        if downloads.is_empty() {
            continue;
        }
        client_files.push(MrpackFileEntry {
            relative_path,
            downloads,
            file_size: entry.file_size,
            sha1: entry
                .hashes
                .get("sha1")
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            sha512: entry
                .hashes
                .get("sha512")
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
        });
    }

    Ok(MrpackManifest {
        name: raw.name.trim().to_owned(),
        summary: raw
            .summary
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty()),
        version_id: raw.version_id.trim().to_owned(),
        game_version,
        loader_kind,
        loader_version,
        client_files,
    })
}

/// Resolves the Minecraft mod loader kind & version from `.mrpack` `dependencies`.
pub fn resolve_mrpack_loader(
    dependencies: &HashMap<String, String>,
) -> (ModLoaderKind, Option<String>) {
    const PRIORITY: &[(&str, ModLoaderKind)] = &[
        ("neoforge", ModLoaderKind::NeoForge),
        ("fabric-loader", ModLoaderKind::Fabric),
        ("forge", ModLoaderKind::Forge),
        ("quilt-loader", ModLoaderKind::Quilt),
    ];
    for (key, kind) in PRIORITY {
        if let Some(ver) = dependencies
            .get(*key)
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
        {
            return (*kind, Some(ver));
        }
    }
    (ModLoaderKind::Vanilla, None)
}

/// Safely extracts `overrides/` and then `client-overrides/` from a `.mrpack` archive
/// into `instance_dir`, reporting `(completed, total, relative_path)` via `on_entry`.
pub fn extract_mrpack_overrides_blocking<F>(
    archive_path: &Path,
    instance_dir: &Path,
    cancel: &CancellationToken,
    mut on_entry: F,
) -> OreResult<u64>
where
    F: FnMut(u64, u64, &str),
{
    std::fs::create_dir_all(instance_dir).map_err(|err| {
        OreError::Download(DownloadError::ArchiveExtraction {
            path: instance_dir.to_path_buf(),
            message: err.to_string(),
        })
    })?;

    let file = std::fs::File::open(archive_path).map_err(|err| {
        OreError::Download(DownloadError::ArchiveExtraction {
            path: archive_path.to_path_buf(),
            message: err.to_string(),
        })
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|err| {
        OreError::Download(DownloadError::ArchiveExtraction {
            path: archive_path.to_path_buf(),
            message: format!("invalid mrpack archive: {err}"),
        })
    })?;

    let mut common_indices: Vec<(usize, PathBuf)> = Vec::new();
    let mut client_indices: Vec<(usize, PathBuf)> = Vec::new();

    for idx in 0..archive.len() {
        let entry = archive.by_index(idx).map_err(|err| {
            OreError::Download(DownloadError::ArchiveExtraction {
                path: archive_path.to_path_buf(),
                message: format!("zip entry error: {err}"),
            })
        })?;
        if entry.is_dir() {
            continue;
        }
        let entry_name = entry.name().map_err(|err| {
            OreError::Download(DownloadError::ArchiveExtraction {
                path: archive_path.to_path_buf(),
                message: format!("invalid zip entry name: {err}"),
            })
        })?;
        let raw_name = entry_name.replace('\\', "/");
        if let Some(rest) = raw_name.strip_prefix("overrides/") {
            if !rest.is_empty() {
                common_indices.push((idx, sanitize_relative_path(rest)?));
            }
        } else if let Some(rest) = raw_name.strip_prefix("client-overrides/")
            && !rest.is_empty()
        {
            client_indices.push((idx, sanitize_relative_path(rest)?));
        }
    }

    let ordered: Vec<(usize, PathBuf)> = common_indices.into_iter().chain(client_indices).collect();
    let total = ordered.len() as u64;
    let mut extracted = 0_u64;

    for (idx, rel_path) in ordered {
        if cancel.is_cancelled() {
            return Err(OreError::Cancelled);
        }
        let dest = instance_dir.join(&rel_path);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|err| {
                OreError::Download(DownloadError::ArchiveExtraction {
                    path: parent.to_path_buf(),
                    message: err.to_string(),
                })
            })?;
        }
        let mut entry = archive.by_index(idx).map_err(|err| {
            OreError::Download(DownloadError::ArchiveExtraction {
                path: archive_path.to_path_buf(),
                message: format!("zip entry error: {err}"),
            })
        })?;
        let mut out_file = std::fs::File::create(&dest).map_err(|err| {
            OreError::Download(DownloadError::ArchiveExtraction {
                path: dest.clone(),
                message: err.to_string(),
            })
        })?;
        io::copy(&mut entry, &mut out_file).map_err(|err| {
            OreError::Download(DownloadError::ArchiveExtraction {
                path: dest.clone(),
                message: err.to_string(),
            })
        })?;
        extracted = extracted.saturating_add(1);
        on_entry(extracted, total, &rel_path.to_string_lossy());
    }

    Ok(extracted)
}

/// Pluggable [`ore_ports::ModpackFormatAdapter`] implementation for Modrinth `.mrpack` archives.
#[derive(Debug, Clone, Copy, Default)]
pub struct MrpackModpackAdapter;

impl ore_ports::ModpackFormatAdapter for MrpackModpackAdapter {
    fn format_id(&self) -> &'static str {
        "mrpack"
    }

    fn matches_archive(&self, archive_path: &Path) -> bool {
        let Ok(file) = std::fs::File::open(archive_path) else {
            return false;
        };
        let Ok(mut archive) = zip::ZipArchive::new(file) else {
            return false;
        };
        archive.by_name("modrinth.index.json").is_ok()
    }

    fn parse_archive(&self, archive_path: &Path) -> OreResult<ore_ports::ParsedModpackArchive> {
        let manifest = parse_mrpack_file(archive_path)?;
        let direct_files = manifest
            .client_files
            .into_iter()
            .map(|entry| ore_ports::ModpackFileSpec {
                relative_path: entry.relative_path,
                downloads: entry.downloads,
                file_size: entry.file_size,
                sha1: entry.sha1,
                sha512: entry.sha512,
            })
            .collect();
        Ok(ore_ports::ParsedModpackArchive {
            format_id: self.format_id(),
            name: manifest.name,
            game_version: manifest.game_version,
            loader_kind: manifest.loader_kind,
            loader_version: manifest.loader_version,
            overrides_dir: None,
            direct_files,
            deferred_files: Vec::new(),
        })
    }

    fn extract_overrides(
        &self,
        archive_path: &Path,
        _overrides_dir: Option<&str>,
        dest_dir: &Path,
        cancel: &CancellationToken,
    ) -> OreResult<u64> {
        extract_mrpack_overrides_blocking(archive_path, dest_dir, cancel, |_, _, _| {})
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn parses_mrpack_index_and_filters_server_only_files() {
        let json = r#"{
            "formatVersion": 1,
            "game": "minecraft",
            "versionId": "6.1.0",
            "name": "Fabulously Optimized",
            "summary": "Performance pack",
            "files": [
                {
                    "path": "mods/sodium.jar",
                    "hashes": { "sha1": "aaa", "sha512": "bbb" },
                    "env": { "client": "required", "server": "unsupported" },
                    "downloads": ["https://cdn.modrinth.com/sodium.jar"],
                    "fileSize": 1024
                },
                {
                    "path": "mods/server-only.jar",
                    "hashes": { "sha1": "ccc" },
                    "env": { "client": "unsupported", "server": "required" },
                    "downloads": ["https://cdn.modrinth.com/server.jar"],
                    "fileSize": 512
                }
            ],
            "dependencies": {
                "minecraft": "1.21.4",
                "fabric-loader": "0.16.10"
            }
        }"#;

        let parsed = parse_mrpack_index_json(json).ok();
        assert!(parsed.is_some());
        if let Some(m) = parsed {
            assert_eq!(m.name, "Fabulously Optimized");
            assert_eq!(m.game_version, "1.21.4");
            assert_eq!(m.loader_kind, ModLoaderKind::Fabric);
            assert_eq!(m.loader_version.as_deref(), Some("0.16.10"));
            assert_eq!(m.client_files.len(), 1);
            assert_eq!(
                m.client_files[0].relative_path,
                PathBuf::from("mods/sodium.jar")
            );
            assert_eq!(m.client_files[0].sha512.as_deref(), Some("bbb"));
        }
    }

    #[test]
    fn rejects_zip_slip_paths_in_mrpack() {
        assert!(sanitize_relative_path("../escape.jar").is_err());
        assert!(sanitize_relative_path("mods/../../evil.jar").is_err());
        assert!(sanitize_relative_path("/etc/passwd").is_err());
        assert!(sanitize_relative_path("config/options.txt").is_ok());
    }

    #[test]
    fn extracts_overrides_and_client_overrides_in_precedence_order() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir =
            std::env::temp_dir().join(format!("ore-mrpack-test-{}-{stamp}", std::process::id()));
        let archive_path = dir.join("pack.mrpack");
        let dest_dir = dir.join("instance");
        let _ = std::fs::create_dir_all(&dir);

        if let Ok(file) = std::fs::File::create(&archive_path) {
            let mut writer = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();
            let _ = writer.start_file("modrinth.index.json", opts);
            let _ = writer.write_all(
                br#"{"formatVersion":1,"game":"minecraft","versionId":"1.0","name":"Test","files":[],"dependencies":{"minecraft":"1.21.4","neoforge":"21.4.100"}}"#,
            );
            let _ = writer.start_file("overrides/config/a.txt", opts);
            let _ = writer.write_all(b"base");
            let _ = writer.start_file("client-overrides/config/a.txt", opts);
            let _ = writer.write_all(b"client-win");
            let _ = writer.start_file("overrides/options.txt", opts);
            let _ = writer.write_all(b"gamma:1.0");
            let _ = writer.finish();
        }

        let manifest = parse_mrpack_file(&archive_path).ok();
        assert_eq!(
            manifest.as_ref().map(|m| m.loader_kind),
            Some(ModLoaderKind::NeoForge)
        );
        let count = extract_mrpack_overrides_blocking(
            &archive_path,
            &dest_dir,
            &CancellationToken::new(),
            |_, _, _| {},
        )
        .ok();
        assert_eq!(count, Some(3));
        assert_eq!(
            std::fs::read_to_string(dest_dir.join("config/a.txt"))
                .ok()
                .as_deref(),
            Some("client-win")
        );
        assert_eq!(
            std::fs::read_to_string(dest_dir.join("options.txt"))
                .ok()
                .as_deref(),
            Some("gamma:1.0")
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
