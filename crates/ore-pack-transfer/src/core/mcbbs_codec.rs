//! Pure bidirectional codec for MCBBS / HMCL `.zip` modpacks (`mcbbs.packmeta`).

use ore_domain::{
    EditionInstanceConfig, JavaInstanceConfig, ModLoaderKind, OreError, OreResult,
    PortableCurseForgeRef, PortablePackSpec, PortableRemoteFile,
};
use serde::{Deserialize, Serialize};

use crate::core::path_guard::guard_relative_path;

/// Parsed `mcbbs.packmeta` descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedMcbbsPack {
    /// Pack display name.
    pub name: String,
    /// Pack version string.
    pub version: Option<String>,
    /// Optional author string.
    pub author: Option<String>,
    /// Optional summary / description.
    pub summary: Option<String>,
    /// Target Minecraft version.
    pub game_version: String,
    /// Resolved mod loader kind.
    pub loader_kind: ModLoaderKind,
    /// Resolved mod loader version.
    pub loader_version: Option<String>,
    /// Optional Java runtime hints.
    pub edition_hints: Option<EditionInstanceConfig>,
    /// Remote files (CurseForge anchors or direct URLs).
    pub remote_files: Vec<PortableRemoteFile>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMcbbsPack {
    #[serde(default = "default_manifest_type")]
    manifest_type: String,
    #[serde(default = "default_manifest_version")]
    manifest_version: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    #[serde(default)]
    addons: Vec<RawMcbbsAddon>,
    #[serde(default)]
    files: Vec<RawMcbbsFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    launch_info: Option<RawMcbbsLaunchInfo>,
}

fn default_manifest_type() -> String {
    "minecraftModpack".to_owned()
}

const fn default_manifest_version() -> u32 {
    2
}

#[derive(Debug, Serialize, Deserialize)]
struct RawMcbbsAddon {
    id: String,
    version: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct RawMcbbsFile {
    #[serde(rename = "type", default)]
    file_type: String,
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    hash: Option<String>,
    #[serde(rename = "projectID", default)]
    project_id: Option<u64>,
    #[serde(rename = "fileID", default)]
    file_id: Option<u64>,
    #[serde(default)]
    force: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMcbbsLaunchInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    min_memory: Option<u32>,
}

/// Parses `mcbbs.packmeta` JSON text.
pub fn parse_mcbbs_packmeta_json(raw_json: &str) -> OreResult<ParsedMcbbsPack> {
    let raw: RawMcbbsPack = serde_json::from_str(raw_json.trim_start_matches('\u{feff}'))
        .map_err(|err| OreError::Validation(format!("Failed to parse mcbbs.packmeta: {err}")))?;

    let mut game_version: Option<String> = None;
    let mut loader_kind = ModLoaderKind::Vanilla;
    let mut loader_version: Option<String> = None;

    for addon in &raw.addons {
        let ver = addon.version.trim();
        if ver.is_empty() {
            continue;
        }
        match addon.id.trim().to_ascii_lowercase().as_str() {
            "game" | "minecraft" => game_version = Some(ver.to_owned()),
            "neoforge" => {
                loader_kind = ModLoaderKind::NeoForge;
                loader_version = Some(ver.to_owned());
            }
            "fabric" => {
                loader_kind = ModLoaderKind::Fabric;
                loader_version = Some(ver.to_owned());
            }
            "forge" => {
                loader_kind = ModLoaderKind::Forge;
                loader_version = Some(ver.to_owned());
            }
            "quilt" => {
                loader_kind = ModLoaderKind::Quilt;
                loader_version = Some(ver.to_owned());
            }
            _ => {}
        }
    }

    let game_version = game_version.ok_or_else(|| {
        OreError::Validation("mcbbs.packmeta is missing addons[id=game]".to_owned())
    })?;

    let edition_hints = raw
        .launch_info
        .and_then(|l| l.min_memory)
        .filter(|m| *m > 0)
        .map(|mem| {
            EditionInstanceConfig::Java(JavaInstanceConfig {
                memory_min_mb: Some(mem),
                ..JavaInstanceConfig::default()
            })
        });

    let mut remote_files = Vec::new();
    for entry in raw.files {
        if entry.file_type.eq_ignore_ascii_case("curse")
            && let (Some(pid), Some(fid)) = (entry.project_id, entry.file_id)
            && pid > 0
            && fid > 0
        {
            let rel = entry
                .path
                .as_deref()
                .and_then(|p| guard_relative_path(p).ok())
                .unwrap_or_else(|| format!("mods/curseforge-{pid}-{fid}.jar").into());
            remote_files.push(PortableRemoteFile {
                relative_path: rel,
                downloads: Vec::new(),
                file_size: 0,
                sha1: entry.hash,
                sha512: None,
                curseforge: Some(PortableCurseForgeRef {
                    project_id: pid,
                    file_id: fid,
                }),
                required: true,
            });
        }
    }

    Ok(ParsedMcbbsPack {
        name: raw.name.trim().to_owned(),
        version: (!raw.version.trim().is_empty()).then(|| raw.version.trim().to_owned()),
        author: raw
            .author
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty()),
        summary: raw
            .description
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty()),
        game_version,
        loader_kind,
        loader_version,
        edition_hints,
        remote_files,
    })
}

/// Serializes [`PortablePackSpec`] into MCBBS / HMCL `mcbbs.packmeta` JSON text.
pub fn serialize_mcbbs_packmeta_json(spec: &PortablePackSpec) -> OreResult<String> {
    let mut addons = vec![RawMcbbsAddon {
        id: "game".to_owned(),
        version: spec.game_version.clone(),
    }];
    if let Some(ver) = spec
        .loader_version
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let id = match spec.loader_kind {
            ModLoaderKind::NeoForge => Some("neoforge"),
            ModLoaderKind::Fabric => Some("fabric"),
            ModLoaderKind::Forge => Some("forge"),
            ModLoaderKind::Quilt => Some("quilt"),
            ModLoaderKind::Vanilla => None,
        };
        if let Some(id) = id {
            addons.push(RawMcbbsAddon {
                id: id.to_owned(),
                version: ver.to_owned(),
            });
        }
    }

    let files = spec
        .remote_files
        .iter()
        .filter_map(|f| {
            f.curseforge.map(|cf| RawMcbbsFile {
                file_type: "curse".to_owned(),
                path: Some(f.relative_path.to_string_lossy().replace('\\', "/")),
                hash: f.sha1.clone(),
                project_id: Some(cf.project_id),
                file_id: Some(cf.file_id),
                force: f.required,
            })
        })
        .collect();

    let launch_info = match spec.edition_hints.as_ref() {
        Some(EditionInstanceConfig::Java(j)) if j.memory_min_mb.is_some() => {
            Some(RawMcbbsLaunchInfo {
                min_memory: j.memory_min_mb,
            })
        }
        _ => None,
    };

    let raw = RawMcbbsPack {
        manifest_type: "minecraftModpack".to_owned(),
        manifest_version: 2,
        name: spec.name.clone(),
        version: spec.version.clone(),
        author: (!spec.authors.is_empty()).then(|| spec.authors.join(", ")),
        description: spec.summary.clone(),
        addons,
        files,
        launch_info,
    };

    serde_json::to_string_pretty(&raw)
        .map_err(|err| OreError::Validation(format!("Failed to serialize mcbbs.packmeta: {err}")))
}
