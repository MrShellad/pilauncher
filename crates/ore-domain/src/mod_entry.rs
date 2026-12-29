use serde::{Deserialize, Serialize};

/// Detected Minecraft mod metadata format inside a local `.jar` archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModMetadataKind {
    /// Fabric (`fabric.mod.json`).
    Fabric,
    /// Quilt (`quilt.mod.json`).
    Quilt,
    /// NeoForge (`META-INF/neoforge.mods.toml`).
    NeoForge,
    /// Legacy / Forge (`META-INF/mods.toml`).
    Forge,
    /// Unrecognized or plain JAR without standard mod descriptor.
    Unknown,
}

impl ModMetadataKind {
    /// Canonical lowercase string representation for DTOs and serialization.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fabric => "fabric",
            Self::Quilt => "quilt",
            Self::NeoForge => "neoforge",
            Self::Forge => "forge",
            Self::Unknown => "unknown",
        }
    }
}

/// Required external mod dependency resolved from the mod platform (never JAR internals).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModPlatformDependency {
    /// Upstream platform project ID (e.g. Modrinth `"AANobbMI"`).
    pub project_id: String,
    /// Optional upstream project slug (e.g. `"sodium"`).
    pub slug: Option<String>,
    /// Human-readable project display title (e.g. `"Sodium"`).
    pub title: String,
}

/// Snapshot of a single mod file discovered inside an instance's `mods/` folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledMod {
    /// Exact filename inside `mods/` (e.g., `"sodium-0.6.5.jar"` or `"...jar.disabled"`).
    pub file_name: String,
    /// Canonical mod ID (`modId` / `id`), falling back to filename stem.
    pub mod_id: String,
    /// Optional upstream platform provider ID (e.g. `"modrinth"` or `"curseforge"`).
    #[serde(default)]
    pub provider: Option<String>,
    /// Optional upstream platform project ID resolved from Modrinth / CurseForge / SQLite records.
    pub project_id: Option<String>,
    /// Optional upstream platform version ID for the currently installed archive.
    #[serde(default)]
    pub version_id: Option<String>,
    /// Human-readable display name.
    pub name: String,
    /// Mod version string (e.g., `"0.6.5"`).
    pub version: String,
    /// Optional concise description extracted from mod metadata.
    pub description: Option<String>,
    /// Author names extracted from mod metadata.
    pub authors: Vec<String>,
    /// Required external dependencies resolved strictly from the mod platform (never JAR internals).
    pub required_deps: Vec<ModPlatformDependency>,
    /// `true` for active `.jar` files, `false` for `.jar.disabled`.
    pub enabled: bool,
    /// File size on disk in bytes.
    pub size_bytes: u64,
    /// Lowercase hex SHA-1 digest of the archive (ready for online update lookup).
    pub sha1: String,
    /// Optional CurseForge Murmur2 32-bit fingerprint (whitespace-stripped, seed 1).
    #[serde(default)]
    pub curseforge_fingerprint: Option<u32>,
    /// Detected metadata descriptor flavor.
    pub metadata_kind: ModMetadataKind,
    /// Optional cached local PNG icon path on disk.
    pub icon_cache_path: Option<String>,
    /// Optional upstream version ID of a newer compatible release detected via update check.
    #[serde(default)]
    pub update_version_id: Option<String>,
    /// Optional human-readable version number of the detected update (e.g. `"0.6.13+mc1.21.4"`).
    #[serde(default)]
    pub update_version_number: Option<String>,
}

/// Summary returned after batch-checking installed mods for compatible updates.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModUpdateCheckSummary {
    /// Total installed mods inspected for updates.
    pub checked_count: u32,
    /// Number of mods with a newer compatible version available.
    pub updatable_count: u32,
    /// Full updated mod list with `update_version_id` / `update_version_number` populated.
    pub mods: Vec<InstalledMod>,
}

/// Result returned after applying one or more mod updates to an instance.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModUpdateApplyOutcome {
    /// Number of mods successfully upgraded to their latest compatible version.
    pub updated_count: u32,
    /// Number of mods whose update failed (non-empty only on partial batch failure).
    pub failed_count: u32,
    /// Human-readable failure summaries for any failed items.
    pub errors: Vec<String>,
    /// Updated mod entries ready for in-place UI state reconciliation without a full rescan.
    pub updated_mods: Vec<InstalledMod>,
}

/// Supported non-mod local instance content pack directories (`resourcepacks/` & `shaderpacks/`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentPackKind {
    /// Texture / resource pack under `instances/<slug>/resourcepacks/`.
    ResourcePack,
    /// Shader pack under `instances/<slug>/shaderpacks/`.
    ShaderPack,
}

impl ContentPackKind {
    /// Canonical lowercase identifier shared across DTOs and bridge calls.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ResourcePack => "resourcepack",
            Self::ShaderPack => "shader",
        }
    }

    /// Parses a bridge/UI content pack kind string.
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "resourcepack" | "resourcepacks" | "resource_pack" => Some(Self::ResourcePack),
            "shader" | "shaders" | "shaderpack" | "shaderpacks" | "shader_pack" => {
                Some(Self::ShaderPack)
            }
            _ => None,
        }
    }

    /// Subdirectory name inside an instance root (`resourcepacks` or `shaderpacks`).
    pub const fn dir_name(self) -> &'static str {
        match self {
            Self::ResourcePack => "resourcepacks",
            Self::ShaderPack => "shaderpacks",
        }
    }
}

/// Snapshot of a single resource pack or shader pack discovered inside an instance directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledContentPack {
    /// Pack category (`resourcepack` or `shader`).
    pub kind: ContentPackKind,
    /// Exact entry name inside `resourcepacks/` or `shaderpacks/` (e.g., `Faithful.zip` or `...zip.disabled`).
    pub file_name: String,
    /// Human-readable display name (marketplace title or cleaned filename stem).
    pub name: String,
    /// Optional version label (hydrated from marketplace records when installed via Downloads).
    pub version: Option<String>,
    /// Optional pack description extracted from `pack.mcmeta` (stripped of `§` codes).
    pub description: Option<String>,
    /// Optional Minecraft `pack.pack_format` integer from `pack.mcmeta`.
    pub pack_format: Option<u32>,
    /// `true` when active (`.zip` or active folder), `false` when `.disabled`.
    pub enabled: bool,
    /// `true` when stored as an unpacked folder rather than a `.zip` archive.
    pub is_directory: bool,
    /// Total file size on disk in bytes.
    pub size_bytes: u64,
    /// Optional upstream platform provider ID (e.g. `"modrinth"` or `"curseforge"`).
    #[serde(default)]
    pub provider: Option<String>,
    /// Lowercase hex SHA-1 digest for `.zip` archives (empty for unpacked directories).
    pub sha1: String,
    /// Optional CurseForge Murmur2 32-bit fingerprint for `.zip` archives.
    #[serde(default)]
    pub curseforge_fingerprint: Option<u32>,
    /// Optional cached local icon path on disk inside shared `cache/mod-icons/`.
    pub icon_cache_path: Option<String>,
}
