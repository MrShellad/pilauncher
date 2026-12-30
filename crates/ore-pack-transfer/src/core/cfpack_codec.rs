//! Pure bidirectional codec for CurseForge modpack `.zip` (`manifest.json`).

use ore_domain::{
    ModLoaderKind, OreError, OreResult, PortableCurseForgeRef, PortablePackSpec, PortableRemoteFile,
};
use serde::{Deserialize, Serialize};

/// Parsed CurseForge `manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedCfpackManifest {
    /// Pack display name.
    pub name: String,
    /// Pack version string.
    pub version: Option<String>,
    /// Optional author string.
    pub author: Option<String>,
    /// Required Minecraft version.
    pub game_version: String,
    /// Resolved primary mod loader kind.
    pub loader_kind: ModLoaderKind,
    /// Resolved mod loader version.
    pub loader_version: Option<String>,
    /// Overrides directory inside the archive (typically `"overrides"`).
    pub overrides_dir: String,
    /// Referenced CurseForge `(projectId, fileId)` entries.
    pub remote_files: Vec<PortableRemoteFile>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCfManifest {
    minecraft: RawCfMinecraft,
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
    #[serde(default)]
    files: Vec<RawCfFile>,
    #[serde(default = "default_overrides")]
    overrides: String,
}

fn default_manifest_type() -> String {
    "minecraftModpack".to_owned()
}

const fn default_manifest_version() -> u32 {
    1
}

fn default_overrides() -> String {
    "overrides".to_owned()
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCfMinecraft {
    version: String,
    #[serde(default)]
    mod_loaders: Vec<RawCfModLoader>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCfModLoader {
    id: String,
    #[serde(default)]
    primary: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct RawCfFile {
    #[serde(rename = "projectID")]
    project_id: u64,
    #[serde(rename = "fileID")]
    file_id: u64,
    #[serde(default = "default_true")]
    required: bool,
}

const fn default_true() -> bool {
    true
}

/// Parses CurseForge `manifest.json` JSON text.
pub fn parse_cfpack_manifest_json(raw_json: &str) -> OreResult<ParsedCfpackManifest> {
    let raw: RawCfManifest = serde_json::from_str(raw_json.trim_start_matches('\u{feff}'))
        .map_err(|err| OreError::Validation(format!("Failed to parse manifest.json: {err}")))?;

    if !raw.manifest_type.is_empty() && !raw.manifest_type.eq_ignore_ascii_case("minecraftModpack")
    {
        return Err(OreError::Validation(format!(
            "Unsupported CurseForge manifestType: {}",
            raw.manifest_type
        )));
    }
    if raw.manifest_version != 0 && raw.manifest_version != 1 {
        return Err(OreError::Validation(format!(
            "Unsupported CurseForge manifestVersion: {}",
            raw.manifest_version
        )));
    }

    let game_version = raw.minecraft.version.trim().to_owned();
    if game_version.is_empty() {
        return Err(OreError::Validation(
            "CurseForge manifest.json is missing minecraft.version".to_owned(),
        ));
    }

    let loaders: Vec<(&str, bool)> = raw
        .minecraft
        .mod_loaders
        .iter()
        .map(|l| (l.id.as_str(), l.primary))
        .collect();
    let (loader_kind, loader_version) = parse_cf_mod_loaders(&loaders);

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

    let remote_files = raw
        .files
        .into_iter()
        .filter(|f| f.project_id > 0 && f.file_id > 0)
        .map(|f| PortableRemoteFile {
            relative_path: format!("mods/curseforge-{}-{}.jar", f.project_id, f.file_id).into(),
            downloads: Vec::new(),
            file_size: 0,
            sha1: None,
            sha512: None,
            curseforge: Some(PortableCurseForgeRef {
                project_id: f.project_id,
                file_id: f.file_id,
            }),
            required: f.required,
        })
        .collect();

    Ok(ParsedCfpackManifest {
        name: raw.name.trim().to_owned(),
        version: (!raw.version.trim().is_empty()).then(|| raw.version.trim().to_owned()),
        author: raw
            .author
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty()),
        game_version,
        loader_kind,
        loader_version,
        overrides_dir,
        remote_files,
    })
}

/// Serializes [`PortablePackSpec`] into CurseForge `manifest.json` JSON text.
pub fn serialize_cfpack_manifest_json(spec: &PortablePackSpec) -> OreResult<String> {
    let mut mod_loaders = Vec::new();
    if let Some(id) = format_cf_loader_id(spec.loader_kind, spec.loader_version.as_deref()) {
        mod_loaders.push(RawCfModLoader { id, primary: true });
    }

    let files = spec
        .remote_files
        .iter()
        .filter_map(|f| {
            f.curseforge.map(|cf| RawCfFile {
                project_id: cf.project_id,
                file_id: cf.file_id,
                required: f.required,
            })
        })
        .collect();

    let raw = RawCfManifest {
        minecraft: RawCfMinecraft {
            version: spec.game_version.clone(),
            mod_loaders,
        },
        manifest_type: "minecraftModpack".to_owned(),
        manifest_version: 1,
        name: spec.name.clone(),
        version: spec.version.clone(),
        author: (!spec.authors.is_empty()).then(|| spec.authors.join(", ")),
        files,
        overrides: "overrides".to_owned(),
    };

    serde_json::to_string_pretty(&raw)
        .map_err(|err| OreError::Validation(format!("Failed to serialize manifest.json: {err}")))
}

/// Resolves `(ModLoaderKind, Option<String>)` from CurseForge `modLoaders` entries.
pub fn parse_cf_mod_loaders(entries: &[(&str, bool)]) -> (ModLoaderKind, Option<String>) {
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
        .filter(|(_, p)| *p)
        .find_map(|(id, _)| parse_one(id))
    {
        return primary;
    }
    if let Some(any) = entries.iter().find_map(|(id, _)| parse_one(id)) {
        return any;
    }
    (ModLoaderKind::Vanilla, None)
}

/// Formats `(ModLoaderKind, Option<&str>)` into a CurseForge `modLoaders[].id` string.
pub fn format_cf_loader_id(kind: ModLoaderKind, version: Option<&str>) -> Option<String> {
    let ver = version.map(str::trim).filter(|s| !s.is_empty())?;
    let prefix = match kind {
        ModLoaderKind::NeoForge => "neoforge",
        ModLoaderKind::Fabric => "fabric",
        ModLoaderKind::Forge => "forge",
        ModLoaderKind::Quilt => "quilt",
        ModLoaderKind::Vanilla => return None,
    };
    Some(format!("{prefix}-{ver}"))
}
