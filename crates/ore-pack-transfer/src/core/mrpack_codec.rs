//! Pure bidirectional codec for Modrinth `.mrpack` (`modrinth.index.json`).

use std::collections::{BTreeMap, HashMap};

use ore_domain::{ModLoaderKind, OreError, OreResult, PortablePackSpec, PortableRemoteFile};
use serde::{Deserialize, Serialize};

use crate::core::path_guard::guard_relative_path;
use crate::core::pipack_codec::{loader_to_dep_pair, resolve_loader_from_deps};

/// Parsed `modrinth.index.json` manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedMrpackIndex {
    /// Display name.
    pub name: String,
    /// Optional pack summary.
    pub summary: Option<String>,
    /// Pack version identifier.
    pub version: Option<String>,
    /// Required Minecraft version.
    pub game_version: String,
    /// Resolved mod loader kind.
    pub loader_kind: ModLoaderKind,
    /// Resolved mod loader version.
    pub loader_version: Option<String>,
    /// Client-compatible remote files.
    pub remote_files: Vec<PortableRemoteFile>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMrpackIndex {
    format_version: u32,
    game: String,
    version_id: String,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    summary: Option<String>,
    #[serde(default)]
    files: Vec<RawMrpackFile>,
    #[serde(default)]
    dependencies: BTreeMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMrpackFile {
    path: String,
    #[serde(default)]
    hashes: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    env: Option<RawMrpackEnv>,
    #[serde(default)]
    downloads: Vec<String>,
    #[serde(default)]
    file_size: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct RawMrpackEnv {
    #[serde(default)]
    client: Option<String>,
    #[serde(default)]
    server: Option<String>,
}

/// Parses `modrinth.index.json` JSON text.
pub fn parse_mrpack_index_json(raw_json: &str) -> OreResult<ParsedMrpackIndex> {
    let raw: RawMrpackIndex = serde_json::from_str(raw_json.trim_start_matches('\u{feff}'))
        .map_err(|err| {
            OreError::Validation(format!("Failed to parse modrinth.index.json: {err}"))
        })?;

    if raw.format_version != 1 {
        return Err(OreError::Validation(format!(
            "Unsupported .mrpack formatVersion: {}",
            raw.format_version
        )));
    }
    if !raw.game.is_empty() && !raw.game.eq_ignore_ascii_case("minecraft") {
        return Err(OreError::Validation(format!(
            "Modrinth pack target game is not Minecraft: {}",
            raw.game
        )));
    }

    let game_version = raw
        .dependencies
        .get("minecraft")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            OreError::Validation("modrinth.index.json is missing dependencies.minecraft".to_owned())
        })?;

    let dep_map: HashMap<String, String> = raw.dependencies.into_iter().collect();
    let (loader_kind, loader_version) = resolve_loader_from_deps(&dep_map);

    let mut remote_files = Vec::new();
    for entry in raw.files {
        let unsupported = entry
            .env
            .as_ref()
            .and_then(|e| e.client.as_deref())
            .is_some_and(|m| m.eq_ignore_ascii_case("unsupported"));
        if unsupported {
            continue;
        }
        let relative_path = guard_relative_path(&entry.path)?;
        let downloads: Vec<String> = entry
            .downloads
            .into_iter()
            .map(|u| u.trim().to_owned())
            .filter(|u| !u.is_empty())
            .collect();
        if downloads.is_empty() {
            continue;
        }
        remote_files.push(PortableRemoteFile {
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
            curseforge: None,
            required: true,
        });
    }

    Ok(ParsedMrpackIndex {
        name: raw.name.trim().to_owned(),
        summary: raw
            .summary
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty()),
        version: (!raw.version_id.trim().is_empty()).then(|| raw.version_id.trim().to_owned()),
        game_version,
        loader_kind,
        loader_version,
        remote_files,
    })
}

/// Serializes [`PortablePackSpec`] into Modrinth `.mrpack` `modrinth.index.json` text.
pub fn serialize_mrpack_index_json(spec: &PortablePackSpec) -> OreResult<String> {
    let mut dependencies = BTreeMap::new();
    dependencies.insert("minecraft".to_owned(), spec.game_version.clone());
    if let Some((key, ver)) = loader_to_dep_pair(spec.loader_kind, spec.loader_version.as_deref()) {
        dependencies.insert(key.to_owned(), ver);
    }

    let files = spec
        .remote_files
        .iter()
        .filter(|f| !f.downloads.is_empty())
        .map(|f| {
            let mut hashes = BTreeMap::new();
            if let Some(ref s1) = f.sha1 {
                hashes.insert("sha1".to_owned(), s1.clone());
            }
            if let Some(ref s512) = f.sha512 {
                hashes.insert("sha512".to_owned(), s512.clone());
            }
            RawMrpackFile {
                path: f.relative_path.to_string_lossy().replace('\\', "/"),
                hashes,
                env: Some(RawMrpackEnv {
                    client: Some("required".to_owned()),
                    server: Some("optional".to_owned()),
                }),
                downloads: f.downloads.clone(),
                file_size: f.file_size,
            }
        })
        .collect();

    let raw = RawMrpackIndex {
        format_version: 1,
        game: "minecraft".to_owned(),
        version_id: spec.version.clone(),
        name: spec.name.clone(),
        summary: spec.summary.clone().filter(|s| !s.trim().is_empty()),
        files,
        dependencies,
    };

    serde_json::to_string_pretty(&raw).map_err(|err| {
        OreError::Validation(format!("Failed to serialize modrinth.index.json: {err}"))
    })
}
