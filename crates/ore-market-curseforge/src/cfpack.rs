//! CurseForge modpack `.zip` (`manifest.json`) parser and safe `overrides/` extractor.
//!
//! Validates every extracted archive entry path via [`ore_domain::sanitize_relative_path`]
//! against Zip-Slip traversal before touching the instance directory.

use std::io::{self, Read};
use std::path::{Path, PathBuf};

use ore_domain::{DownloadError, ModLoaderKind, OreError, OreResult, sanitize_relative_path};
use serde::Deserialize;
use tokio_util::sync::CancellationToken;

/// Parsed CurseForge modpack `manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CfpackManifest {
    /// Modpack display name recorded in `manifest.json`.
    pub name: String,
    /// Modpack version string.
    pub version: String,
    /// Optional author string.
    pub author: Option<String>,
    /// Required Minecraft release version (e.g. `"1.20.1"`).
    pub game_version: String,
    /// Resolved primary mod loader kind (`Forge`, `NeoForge`, `Fabric`, `Quilt`, or `Vanilla`).
    pub loader_kind: ModLoaderKind,
    /// Exact mod loader version extracted from `modLoaders[].id`, if any.
    pub loader_version: Option<String>,
    /// Relative root folder inside the ZIP containing override files (usually `"overrides"`).
    pub overrides_dir: String,
    /// Referenced CurseForge project/file pairs to hydrate via `POST /v1/mods/files`.
    pub files: Vec<CfpackFileRef>,
}

/// Single `(project_id, file_id)` reference declared in CurseForge `manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CfpackFileRef {
    /// CurseForge project (`modId`).
    pub project_id: u64,
    /// CurseForge file (`fileId`).
    pub file_id: u64,
    /// Whether this file is mandatory for the pack (`true` by default in CurseForge spec).
    pub required: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCfManifest {
    #[serde(default)]
    manifest_type: String,
    #[serde(default)]
    manifest_version: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    author: Option<String>,
    #[serde(default = "default_overrides_dir")]
    overrides: String,
    minecraft: RawCfMinecraft,
    #[serde(default)]
    files: Vec<RawCfFileRef>,
}

fn default_overrides_dir() -> String {
    "overrides".to_owned()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCfMinecraft {
    version: String,
    #[serde(default)]
    mod_loaders: Vec<RawCfModLoader>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCfModLoader {
    id: String,
    #[serde(default)]
    primary: bool,
}

#[derive(Debug, Deserialize)]
struct RawCfFileRef {
    #[serde(rename = "projectID")]
    project_id: u64,
    #[serde(rename = "fileID")]
    file_id: u64,
    #[serde(default = "default_required")]
    required: bool,
}

const fn default_required() -> bool {
    true
}

/// Parses `manifest.json` directly from a local CurseForge modpack `.zip` file.
pub fn parse_cfpack_file(archive_path: &Path) -> OreResult<CfpackManifest> {
    let file = std::fs::File::open(archive_path).map_err(|err| {
        OreError::Download(DownloadError::ArchiveExtraction {
            path: archive_path.to_path_buf(),
            message: format!("Failed to open CurseForge modpack archive: {err}"),
        })
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|err| {
        OreError::Download(DownloadError::ArchiveExtraction {
            path: archive_path.to_path_buf(),
            message: format!("Modpack is not a valid ZIP archive: {err}"),
        })
    })?;

    let mut manifest_entry = archive.by_name("manifest.json").map_err(|err| {
        OreError::Validation(format!(
            "CurseForge modpack is missing manifest.json: {err}"
        ))
    })?;
    let mut json_buf = String::new();
    manifest_entry
        .read_to_string(&mut json_buf)
        .map_err(|err| OreError::Validation(format!("Failed to read manifest.json: {err}")))?;

    parse_cfpack_manifest_json(&json_buf)
}

/// Pure parser for CurseForge `manifest.json` text (unit-testable without disk IO).
pub fn parse_cfpack_manifest_json(raw_json: &str) -> OreResult<CfpackManifest> {
    let raw: RawCfManifest = serde_json::from_str(raw_json.trim_start_matches('\u{feff}'))
        .map_err(|err| OreError::Validation(format!("Failed to parse manifest.json: {err}")))?;

    if !raw.manifest_type.is_empty() && !raw.manifest_type.eq_ignore_ascii_case("minecraftModpack")
    {
        return Err(OreError::Validation(format!(
            "Unsupported CurseForge modpack type: {}",
            raw.manifest_type
        )));
    }
    if raw.manifest_version != 0 && raw.manifest_version != 1 {
        return Err(OreError::Validation(format!(
            "Unsupported CurseForge modpack manifest version: {}",
            raw.manifest_version
        )));
    }

    let game_version = raw.minecraft.version.trim().to_owned();
    if game_version.is_empty() {
        return Err(OreError::Validation(
            "CurseForge modpack manifest does not declare a Minecraft version".to_owned(),
        ));
    }

    let loader_entries: Vec<(&str, bool)> = raw
        .minecraft
        .mod_loaders
        .iter()
        .map(|m| (m.id.as_str(), m.primary))
        .collect();
    let (loader_kind, loader_version) = resolve_cfpack_loader(&loader_entries);

    let overrides_dir = raw
        .overrides
        .trim()
        .trim_matches('/')
        .trim_matches('\\')
        .to_owned();
    let overrides_dir = if overrides_dir.is_empty() {
        "overrides".to_owned()
    } else {
        overrides_dir
    };

    let files = raw
        .files
        .into_iter()
        .filter(|f| f.project_id > 0 && f.file_id > 0)
        .map(|f| CfpackFileRef {
            project_id: f.project_id,
            file_id: f.file_id,
            required: f.required,
        })
        .collect();

    Ok(CfpackManifest {
        name: raw.name.trim().to_owned(),
        version: raw.version.trim().to_owned(),
        author: raw
            .author
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty()),
        game_version,
        loader_kind,
        loader_version,
        overrides_dir,
        files,
    })
}

/// Resolves the Minecraft mod loader kind & version from CurseForge `modLoaders` entries
/// (e.g. `"neoforge-21.1.77"`, `"fabric-0.16.10"`, `"forge-47.3.0"`, `"quilt-0.26.4"`).
pub fn resolve_cfpack_loader(entries: &[(&str, bool)]) -> (ModLoaderKind, Option<String>) {
    let parse_one = |raw_id: &str| -> Option<(ModLoaderKind, Option<String>)> {
        let trimmed = raw_id.trim();
        let lower = trimmed.to_ascii_lowercase();
        const PREFIXES: &[(&str, ModLoaderKind)] = &[
            ("neoforge-", ModLoaderKind::NeoForge),
            ("fabric-", ModLoaderKind::Fabric),
            ("forge-", ModLoaderKind::Forge),
            ("quilt-", ModLoaderKind::Quilt),
        ];
        for (prefix, kind) in PREFIXES {
            if lower.starts_with(prefix) {
                let ver = trimmed[prefix.len()..].trim();
                return Some((*kind, (!ver.is_empty()).then(|| ver.to_owned())));
            }
        }
        None
    };

    if let Some(primary) = entries
        .iter()
        .filter(|(_, is_primary)| *is_primary)
        .find_map(|(id, _)| parse_one(id))
    {
        return primary;
    }

    if let Some(any) = entries.iter().find_map(|(id, _)| parse_one(id)) {
        return any;
    }

    (ModLoaderKind::Vanilla, None)
}

/// Safely extracts `<overrides_dir>/` from a CurseForge modpack `.zip` into `instance_dir`,
/// reporting `(completed, total, relative_path)` via `on_entry`.
pub fn extract_cfpack_overrides_blocking<F>(
    archive_path: &Path,
    overrides_dir: &str,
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
            message: format!("invalid CurseForge modpack zip: {err}"),
        })
    })?;

    let clean_prefix = overrides_dir
        .trim()
        .replace('\\', "/")
        .trim_matches('/')
        .to_owned();
    let prefix = format!(
        "{}/",
        if clean_prefix.is_empty() {
            "overrides"
        } else {
            &clean_prefix
        }
    );

    let mut targets: Vec<(usize, PathBuf)> = Vec::new();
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
        if let Some(rest) = raw_name.strip_prefix(&prefix)
            && !rest.is_empty()
        {
            targets.push((idx, sanitize_relative_path(rest)?));
        }
    }

    let total = targets.len() as u64;
    let mut extracted = 0_u64;

    for (idx, rel_path) in targets {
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

/// Pluggable [`ore_ports::ModpackFormatAdapter`] implementation for CurseForge `.zip` modpacks.
#[derive(Debug, Clone, Copy, Default)]
pub struct CurseForgeModpackAdapter;

impl ore_ports::ModpackFormatAdapter for CurseForgeModpackAdapter {
    fn format_id(&self) -> &'static str {
        "curseforge_zip"
    }

    fn matches_archive(&self, archive_path: &Path) -> bool {
        let Ok(file) = std::fs::File::open(archive_path) else {
            return false;
        };
        let Ok(mut archive) = zip::ZipArchive::new(file) else {
            return false;
        };
        archive.by_name("manifest.json").is_ok()
    }

    fn parse_archive(&self, archive_path: &Path) -> OreResult<ore_ports::ParsedModpackArchive> {
        let manifest = parse_cfpack_file(archive_path)?;
        let deferred_files = manifest
            .files
            .into_iter()
            .map(|f| ore_ports::ModpackDeferredFileRef {
                project_id: f.project_id,
                file_id: f.file_id,
                required: f.required,
            })
            .collect();
        Ok(ore_ports::ParsedModpackArchive {
            format_id: self.format_id(),
            name: manifest.name,
            game_version: manifest.game_version,
            loader_kind: manifest.loader_kind,
            loader_version: manifest.loader_version,
            overrides_dir: Some(manifest.overrides_dir),
            direct_files: Vec::new(),
            deferred_files,
        })
    }

    fn extract_overrides(
        &self,
        archive_path: &Path,
        overrides_dir: Option<&str>,
        dest_dir: &Path,
        cancel: &CancellationToken,
    ) -> OreResult<u64> {
        extract_cfpack_overrides_blocking(
            archive_path,
            overrides_dir.unwrap_or("overrides"),
            dest_dir,
            cancel,
            |_, _, _| {},
        )
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn parses_curseforge_manifest_json_and_resolves_primary_loader() {
        let json = r#"{
            "minecraft": {
                "version": "1.21.1",
                "modLoaders": [
                    { "id": "neoforge-21.1.77", "primary": true }
                ]
            },
            "manifestType": "minecraftModpack",
            "manifestVersion": 1,
            "name": "All the Mods 10",
            "version": "2.15",
            "author": "ATMTeam",
            "files": [
                { "projectID": 238222, "fileID": 5846810, "required": true },
                { "projectID": 306612, "fileID": 5846811, "required": false }
            ],
            "overrides": "overrides"
        }"#;

        let parsed = parse_cfpack_manifest_json(json).ok();
        assert!(parsed.is_some());
        if let Some(m) = parsed {
            assert_eq!(m.name, "All the Mods 10");
            assert_eq!(m.game_version, "1.21.1");
            assert_eq!(m.loader_kind, ModLoaderKind::NeoForge);
            assert_eq!(m.loader_version.as_deref(), Some("21.1.77"));
            assert_eq!(m.overrides_dir, "overrides");
            assert_eq!(m.files.len(), 2);
            assert!(m.files[0].required);
            assert!(!m.files[1].required);
        }
    }

    #[test]
    fn parses_and_extracts_cfpack_zip_overrides_safely() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir =
            std::env::temp_dir().join(format!("ore-cfpack-test-{}-{stamp}", std::process::id()));
        let archive_path = dir.join("pack.zip");
        let dest_dir = dir.join("instance");
        let _ = std::fs::create_dir_all(&dir);

        if let Ok(file) = std::fs::File::create(&archive_path) {
            let mut writer = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();
            let _ = writer.start_file("manifest.json", opts);
            let _ = writer.write_all(
                br#"{"minecraft":{"version":"1.20.1","modLoaders":[{"id":"forge-47.3.0","primary":true}]},"manifestType":"minecraftModpack","manifestVersion":1,"name":"Test CF Pack","version":"1.0","files":[],"overrides":"overrides"}"#,
            );
            let _ = writer.start_file("overrides/config/jei.toml", opts);
            let _ = writer.write_all(b"cheatMode = false");
            let _ = writer.finish();
        }

        let manifest = parse_cfpack_file(&archive_path).ok();
        assert_eq!(
            manifest.as_ref().map(|m| m.loader_kind),
            Some(ModLoaderKind::Forge)
        );
        let count = extract_cfpack_overrides_blocking(
            &archive_path,
            "overrides",
            &dest_dir,
            &CancellationToken::new(),
            |_, _, _| {},
        )
        .ok();
        assert_eq!(count, Some(1));
        assert_eq!(
            std::fs::read_to_string(dest_dir.join("config/jei.toml"))
                .ok()
                .as_deref(),
            Some("cheatMode = false")
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
