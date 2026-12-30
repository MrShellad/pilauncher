//! Type-safe `JsObject` DTOs for `mods_packs`.

use nsh_core::prelude::*;
use ore_domain::{
    InstalledContentPack, InstalledMod, InstalledModDependencyEdge, InstalledModRecord,
    ModPlatformDependency, ModUpdateApplyOutcome, ModUpdateCheckSummary,
};

/// Required platform mod dependency exposed to TSX (never sourced from JAR internals).
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ModDependencyDto {
    /// Upstream platform project ID (e.g., Modrinth `"AANobbMI"`).
    pub project_id: String,
    /// Optional upstream project slug.
    pub slug: Option<String>,
    /// Human-readable project display title (e.g., `"Sodium"`).
    pub title: String,
}

impl From<&ModPlatformDependency> for ModDependencyDto {
    fn from(value: &ModPlatformDependency) -> Self {
        Self {
            project_id: value.project_id.clone(),
            slug: value.slug.clone(),
            title: value.title.clone(),
        }
    }
}

/// Installed mod entry inside an instance's `mods/` folder exposed to TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InstalledModDto {
    /// Exact filename inside `mods/` (`.jar` or `.jar.disabled`).
    pub file_name: String,
    /// Canonical mod identifier (`modId` / `id`).
    pub mod_id: String,
    /// Optional upstream platform provider ID (`"modrinth"` | `"curseforge"`).
    pub provider: Option<String>,
    /// Optional upstream platform project ID resolved from Modrinth / CurseForge / SQLite records.
    pub project_id: Option<String>,
    /// Optional upstream platform version ID for the currently installed archive.
    pub version_id: Option<String>,
    /// Human-readable display name.
    pub name: String,
    /// Version string.
    pub version: String,
    /// Optional description summary.
    pub description: Option<String>,
    /// Author list.
    pub authors: Vec<String>,
    /// Required external dependencies resolved strictly from the mod platform.
    pub required_deps: Vec<ModDependencyDto>,
    /// `true` when active (`.jar`), `false` when disabled (`.jar.disabled`).
    pub enabled: bool,
    /// Archive size in bytes.
    pub size_bytes: u64,
    /// Lowercase hex SHA-1 digest.
    pub sha1: String,
    /// Detected descriptor kind (`"neoforge"`, `"forge"`, `"fabric"`, `"quilt"`, `"unknown"`).
    pub metadata_kind: String,
    /// Optional cached local `file://` icon URI.
    pub icon_uri: Option<String>,
    /// Optional upstream version ID of an available compatible update.
    pub update_version_id: Option<String>,
    /// Optional human-readable version number of the available update.
    pub update_version_number: Option<String>,
}

/// Result returned by `LauncherMods.checkUpdates`.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ModUpdateCheckDto {
    /// Total installed mods inspected.
    pub checked_count: u32,
    /// Number of mods with a newer compatible version available.
    pub updatable_count: u32,
    /// Full refreshed mod list with update metadata attached.
    pub mods: Vec<InstalledModDto>,
}

impl From<&ModUpdateCheckSummary> for ModUpdateCheckDto {
    fn from(value: &ModUpdateCheckSummary) -> Self {
        Self {
            checked_count: value.checked_count,
            updatable_count: value.updatable_count,
            mods: value.mods.iter().map(InstalledModDto::from).collect(),
        }
    }
}

/// Result returned by `LauncherMods.updateAll`.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ModUpdateApplyDto {
    /// Number of mods upgraded cleanly.
    pub updated_count: u32,
    /// Number of mods that failed to update.
    pub failed_count: u32,
    /// Error descriptions for any failed mods.
    pub errors: Vec<String>,
    /// Newly upgraded mod entries for in-place UI reconciliation.
    pub updated_mods: Vec<InstalledModDto>,
}

impl From<&ModUpdateApplyOutcome> for ModUpdateApplyDto {
    fn from(value: &ModUpdateApplyOutcome) -> Self {
        Self {
            updated_count: value.updated_count,
            failed_count: value.failed_count,
            errors: value.errors.clone(),
            updated_mods: value
                .updated_mods
                .iter()
                .map(InstalledModDto::from)
                .collect(),
        }
    }
}

fn local_path_to_file_uri(raw: &str) -> String {
    let normalized = raw.strip_prefix(r"\\?\").unwrap_or(raw).replace('\\', "/");
    if normalized.starts_with('/') {
        format!("file://{normalized}")
    } else {
        format!("file:///{normalized}")
    }
}

impl From<&InstalledMod> for InstalledModDto {
    fn from(value: &InstalledMod) -> Self {
        Self {
            file_name: value.file_name.clone(),
            mod_id: value.mod_id.clone(),
            provider: value.provider.clone(),
            project_id: value.project_id.clone(),
            version_id: value.version_id.clone(),
            name: value.name.clone(),
            version: value.version.clone(),
            description: value.description.clone(),
            authors: value.authors.clone(),
            required_deps: value
                .required_deps
                .iter()
                .map(ModDependencyDto::from)
                .collect(),
            enabled: value.enabled,
            size_bytes: value.size_bytes,
            sha1: value.sha1.clone(),
            metadata_kind: value.metadata_kind.as_str().to_owned(),
            icon_uri: value.icon_cache_path.as_deref().map(local_path_to_file_uri),
            update_version_id: value.update_version_id.clone(),
            update_version_number: value.update_version_number.clone(),
        }
    }
}

/// Installed resource pack or shader pack entry exposed to TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InstalledPackDto {
    /// Content pack kind (`"resourcepack"` | `"shader"`).
    pub kind: String,
    /// Exact entry name inside `resourcepacks/` or `shaderpacks/`.
    pub file_name: String,
    /// Display name (marketplace title or cleaned filename stem).
    pub name: String,
    /// Optional version label from marketplace metadata.
    pub version: Option<String>,
    /// Optional cleaned description from `pack.mcmeta`.
    pub description: Option<String>,
    /// Optional `pack.pack_format` integer from `pack.mcmeta`.
    pub pack_format: Option<u32>,
    /// `true` when active, `false` when `.disabled`.
    pub enabled: bool,
    /// `true` when stored as an unpacked folder.
    pub is_directory: bool,
    /// Total size in bytes.
    pub size_bytes: u64,
    /// Lowercase hex SHA-1 digest for `.zip` archives.
    pub sha1: String,
    /// Optional cached local `file://` icon URI.
    pub icon_uri: Option<String>,
}

impl From<&InstalledContentPack> for InstalledPackDto {
    fn from(value: &InstalledContentPack) -> Self {
        Self {
            kind: value.kind.as_str().to_owned(),
            file_name: value.file_name.clone(),
            name: value.name.clone(),
            version: value.version.clone(),
            description: value.description.clone(),
            pack_format: value.pack_format,
            enabled: value.enabled,
            is_directory: value.is_directory,
            size_bytes: value.size_bytes,
            sha1: value.sha1.clone(),
            icon_uri: value.icon_cache_path.as_deref().map(local_path_to_file_uri),
        }
    }
}

/// Persisted marketplace mod record stored in SQLite for an instance.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InstalledModRecordDto {
    /// Upstream provider (`"modrinth"`).
    pub provider: String,
    /// Upstream project ID.
    pub project_id: String,
    /// Upstream project slug.
    pub project_slug: String,
    /// Human-readable title.
    pub project_title: String,
    /// Content kind (`"mod"`, `"shader"`, `"resourcepack"`, `"modpack"`).
    pub content_kind: String,
    /// Installed version ID.
    pub version_id: String,
    /// Installed version number.
    pub version_number: String,
    /// Exact filename on disk.
    pub file_name: String,
    /// Whether automatically installed as a required dependency of another mod.
    pub installed_as_dep: bool,
    /// ISO-8601 UTC installation timestamp.
    pub installed_at: String,
}

impl From<&InstalledModRecord> for InstalledModRecordDto {
    fn from(value: &InstalledModRecord) -> Self {
        Self {
            provider: value.provider.clone(),
            project_id: value.project_id.clone(),
            project_slug: value.project_slug.clone(),
            project_title: value.project_title.clone(),
            content_kind: value.content_kind.as_str().to_owned(),
            version_id: value.version_id.clone(),
            version_number: value.version_number.clone(),
            file_name: value.file_name.clone(),
            installed_as_dep: value.installed_as_dep,
            installed_at: value.installed_at.clone(),
        }
    }
}

/// Directed dependency edge persisted in SQLite for instance mod management.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InstalledModDependencyEdgeDto {
    /// Upstream provider (`"modrinth"`).
    pub provider: String,
    /// Dependent project ID.
    pub project_id: String,
    /// Required/optional dependency project ID.
    pub dep_project_id: String,
    /// Optional pinned version ID.
    pub dep_version_id: Option<String>,
    /// Human-readable dependency project title.
    pub dep_project_title: Option<String>,
    /// Installed dependency filename if present.
    pub dep_file_name: Option<String>,
    /// Relationship kind (`"required"`, `"optional"`, `"incompatible"`, `"embedded"`).
    pub dependency_type: String,
}

impl From<&InstalledModDependencyEdge> for InstalledModDependencyEdgeDto {
    fn from(value: &InstalledModDependencyEdge) -> Self {
        Self {
            provider: value.provider.clone(),
            project_id: value.project_id.clone(),
            dep_project_id: value.dep_project_id.clone(),
            dep_version_id: value.dep_version_id.clone(),
            dep_project_title: value.dep_project_title.clone(),
            dep_file_name: value.dep_file_name.clone(),
            dependency_type: value.dependency_type.as_str().to_owned(),
        }
    }
}

/// Combined SQLite mod records + directed dependency edges for an instance.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InstanceModDependencyGraphDto {
    /// Persisted marketplace mod records for this instance.
    pub records: Vec<InstalledModRecordDto>,
    /// Directed dependency edges for this instance.
    pub edges: Vec<InstalledModDependencyEdgeDto>,
}
