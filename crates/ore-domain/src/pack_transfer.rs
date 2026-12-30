//! Bidirectional modpack transfer IR, local archive preview, third-party launcher
//! discovery, and export planning domain models (**L0**, zero IO).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    EditionInstanceConfig, GameEdition, Instance, ModLoaderKind, PipackBackdropKind,
    PipackHomeLayoutPreset, PipackThemeManifest,
};

/// Supported local modpack archive formats detected automatically on import.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocalPackFormat {
    /// OreLauncher native `.pipack` archive (`pipack.index.json` + optional `pipack/` theme).
    Pipack,
    /// Modrinth `.mrpack` archive (`modrinth.index.json`).
    ModrinthMrpack,
    /// CurseForge `.zip` archive (`manifest.json` with `manifestType = "minecraftModpack"`).
    CurseForgeZip,
    /// MultiMC / PrismLauncher `.zip` export (`mmc-pack.json` + `instance.cfg`).
    MultiMcZip,
    /// MCBBS / HMCL `.zip` modpack (`mcbbs.packmeta`).
    McbbsZip,
}

impl LocalPackFormat {
    /// Canonical lowercase identifier for DTOs and i18n keys.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pipack => "pipack",
            Self::ModrinthMrpack => "mrpack",
            Self::CurseForgeZip => "curseforge_zip",
            Self::MultiMcZip => "multimc_zip",
            Self::McbbsZip => "mcbbs_zip",
        }
    }
}

/// Supported target archive formats for exporting an OreLauncher instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ExportPackFormat {
    /// OreLauncher native `.pipack` format with optional `pipack/` visual theme & HomePage layout.
    #[default]
    Pipack,
    /// Modrinth `.mrpack` cross-launcher format.
    ModrinthMrpack,
    /// CurseForge `.zip` modpack format.
    CurseForgeZip,
    /// MultiMC / PrismLauncher offline `.zip` archive.
    MultiMcZip,
    /// MCBBS / HMCL `.zip` modpack format.
    McbbsZip,
}

impl ExportPackFormat {
    /// Canonical lowercase identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pipack => "pipack",
            Self::ModrinthMrpack => "mrpack",
            Self::CurseForgeZip => "curseforge_zip",
            Self::MultiMcZip => "multimc_zip",
            Self::McbbsZip => "mcbbs_zip",
        }
    }

    /// Parses an export format identifier string.
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "pipack" => Some(Self::Pipack),
            "mrpack" | "modrinth" | "modrinth_mrpack" => Some(Self::ModrinthMrpack),
            "curseforge" | "curseforge_zip" => Some(Self::CurseForgeZip),
            "multimc" | "prism" | "multimc_zip" => Some(Self::MultiMcZip),
            "mcbbs" | "hmcl" | "mcbbs_zip" => Some(Self::McbbsZip),
            _ => None,
        }
    }

    /// Default file extension (without leading dot) for save dialogs.
    pub const fn file_extension(self) -> &'static str {
        match self {
            Self::Pipack => "pipack",
            Self::ModrinthMrpack => "mrpack",
            Self::CurseForgeZip | Self::MultiMcZip | Self::McbbsZip => "zip",
        }
    }
}

/// Supported external desktop Minecraft launchers for read-only instance migration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExternalLauncherKind {
    /// PrismLauncher (native and Steam Deck Flatpak).
    PrismLauncher,
    /// MultiMC.
    MultiMc,
    /// Modrinth App (read-only profile metadata scan).
    ModrinthApp,
    /// CurseForge App.
    CurseForgeApp,
    /// Hello Minecraft! Launcher (HMCL).
    Hmcl,
    /// Plain Craft Launcher 2 (PCL2).
    Pcl2,
    /// Official Mojang Minecraft Launcher (`.minecraft`).
    OfficialMinecraft,
    /// ATLauncher.
    AtLauncher,
    /// GDLauncher.
    GdLauncher,
}

impl ExternalLauncherKind {
    /// Canonical lowercase identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PrismLauncher => "prism_launcher",
            Self::MultiMc => "multimc",
            Self::ModrinthApp => "modrinth_app",
            Self::CurseForgeApp => "curseforge_app",
            Self::Hmcl => "hmcl",
            Self::Pcl2 => "pcl2",
            Self::OfficialMinecraft => "official_minecraft",
            Self::AtLauncher => "atlauncher",
            Self::GdLauncher => "gdlauncher",
        }
    }

    /// Parses an external launcher kind identifier string.
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "prism" | "prism_launcher" | "prismlauncher" => Some(Self::PrismLauncher),
            "multimc" | "mmc" => Some(Self::MultiMc),
            "modrinth" | "modrinth_app" => Some(Self::ModrinthApp),
            "curseforge" | "curseforge_app" => Some(Self::CurseForgeApp),
            "hmcl" => Some(Self::Hmcl),
            "pcl" | "pcl2" => Some(Self::Pcl2),
            "official" | "official_minecraft" | "minecraft" => Some(Self::OfficialMinecraft),
            "atlauncher" => Some(Self::AtLauncher),
            "gdlauncher" => Some(Self::GdLauncher),
            _ => None,
        }
    }

    /// Human-readable launcher display name.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::PrismLauncher => "Prism Launcher",
            Self::MultiMc => "MultiMC",
            Self::ModrinthApp => "Modrinth App",
            Self::CurseForgeApp => "CurseForge App",
            Self::Hmcl => "HMCL",
            Self::Pcl2 => "PCL2",
            Self::OfficialMinecraft => "Minecraft Launcher",
            Self::AtLauncher => "ATLauncher",
            Self::GdLauncher => "GDLauncher",
        }
    }
}

/// Optional CurseForge `(projectId, fileId)` anchor carried on a remote pack file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortableCurseForgeRef {
    /// Numeric CurseForge project ID (`modId`).
    pub project_id: u64,
    /// Numeric CurseForge file ID (`fileId`).
    pub file_id: u64,
}

/// Remote downloadable file entry inside [`PortablePackSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortableRemoteFile {
    /// Sanitized relative destination beneath the instance directory (e.g. `mods/sodium.jar`).
    pub relative_path: PathBuf,
    /// Candidate direct download URLs (primary first).
    pub downloads: Vec<String>,
    /// Expected byte size (`0` if unknown).
    pub file_size: u64,
    /// Optional lowercase hex SHA-1 digest.
    pub sha1: Option<String>,
    /// Optional lowercase hex SHA-512 digest.
    pub sha512: Option<String>,
    /// Optional CurseForge `(projectId, fileId)` anchor for dual-platform resolution.
    pub curseforge: Option<PortableCurseForgeRef>,
    /// Whether the file is mandatory for client execution.
    pub required: bool,
}

/// Backing source for an override entry when writing an exported pack archive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PortableOverrideSource {
    /// Local file on disk to stream into the archive.
    LocalFile(PathBuf),
    /// In-memory UTF-8/binary payload (e.g. generated theme file or metadata).
    InlineBytes(Vec<u8>),
}

/// Local override entry carried inside [`PortablePackSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortableOverrideEntry {
    /// Sanitized path relative to the instance root (e.g. `config/sodium-options.json`).
    pub relative_path: PathBuf,
    /// Backing source for archive serialization.
    pub source: PortableOverrideSource,
}

/// Local theme asset bundled into `pipack/<relative_path>` when exporting a `.pipack`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortableThemeAsset {
    /// Sanitized path relative to `pipack/` (e.g. `hero/logo.png`).
    pub relative_path: PathBuf,
    /// Local source file on disk.
    pub source_path: PathBuf,
}

/// Canonical bidirectional Intermediate Representation shared by import and export codecs (**L0**).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortablePackSpec {
    /// Pack display name.
    pub name: String,
    /// Pack version string (e.g. `"1.0.0"`).
    pub version: String,
    /// Optional concise summary.
    pub summary: Option<String>,
    /// Optional author list.
    pub authors: Vec<String>,
    /// Target Minecraft edition (Java in MVP; Bedrock slot preserved).
    pub edition: GameEdition,
    /// Target Minecraft version identifier (e.g. `"1.21.4"`).
    pub game_version: String,
    /// Mod loader family.
    pub loader_kind: ModLoaderKind,
    /// Optional exact mod loader version string.
    pub loader_version: Option<String>,
    /// Optional edition-scoped runtime hints (e.g. recommended Java memory).
    pub edition_hints: Option<EditionInstanceConfig>,
    /// Remote downloadable files declared in the pack index.
    pub remote_files: Vec<PortableRemoteFile>,
    /// Local override files to embed in `overrides/`.
    pub override_entries: Vec<PortableOverrideEntry>,
    /// Optional `.pipack` declarative visual theme & HomePage layout manifest.
    pub pipack_theme: Option<PipackThemeManifest>,
    /// Local files to pack under `pipack/` alongside `theme.json`.
    pub pipack_assets: Vec<PortableThemeAsset>,
}

/// Non-fatal preflight warning surfaced before or after importing/exporting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportWarningKind {
    /// CurseForge archive requires a configured CurseForge API key to resolve remote mods.
    CurseForgeApiKeyMissing,
    /// One or more files disabled third-party distribution and must be downloaded manually.
    RestrictedThirdPartyMods,
    /// Selected external launcher instance shares a non-isolated `.minecraft` directory.
    NonIsolatedSharedDirectory,
    /// `.pipack` theme contained partial/invalid optional media that will fall back safely.
    PartialThemeFallback,
    /// Export fell back to bundling unindexed mods directly into `overrides/`.
    UnindexedModsBundledAsOverrides,
}

/// Structured warning item surfaced to UI banners.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportWarning {
    /// Machine-readable warning classification.
    pub kind: ImportWarningKind,
    /// Human-readable sanitized explanation.
    pub message: String,
}

/// Restricted third-party mod download link requiring manual user browser download.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestrictedModDownload {
    /// Project ID string.
    pub project_id: String,
    /// File ID string.
    pub file_id: String,
    /// Optional human-readable file name.
    pub file_name: Option<String>,
    /// Official webpage URL where the user can manually download the file.
    pub webpage_url: String,
}

/// Compact summary of `.pipack` theme capabilities shown during local import preview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PipackThemePreviewSummary {
    /// Optional theme ID.
    pub theme_id: Option<String>,
    /// Backdrop kind if declared.
    pub backdrop_kind: Option<PipackBackdropKind>,
    /// Number of parallax layers if `layered_parallax`.
    pub parallax_layer_count: u32,
    /// Whether a custom HeroLogo is bundled.
    pub has_hero_logo: bool,
    /// HomePage layout preset if declared.
    pub home_layout_preset: Option<PipackHomeLayoutPreset>,
    /// Whether bundled modpack notes/changelog exist.
    pub has_notes_doc: bool,
    /// Whether bundled original BGM audio exists.
    pub has_bgm_audio: bool,
}

/// Result of inspecting a local modpack archive before creating an instance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParsedLocalPack {
    /// Detected archive format.
    pub format: LocalPackFormat,
    /// Source archive path on disk.
    pub archive_path: PathBuf,
    /// Display name recorded in the pack manifest.
    pub name: String,
    /// Pack version string, if declared.
    pub version: Option<String>,
    /// Optional summary text.
    pub summary: Option<String>,
    /// Optional author display string.
    pub author: Option<String>,
    /// Target Minecraft edition.
    pub edition: GameEdition,
    /// Required Minecraft version ID.
    pub game_version: String,
    /// Required mod loader kind.
    pub loader_kind: ModLoaderKind,
    /// Optional exact mod loader version.
    pub loader_version: Option<String>,
    /// Optional edition-scoped runtime hints (e.g. recommended memory).
    pub edition_hints: Option<EditionInstanceConfig>,
    /// Relative prefix inside the archive when wrapped in a single top-level folder.
    pub archive_root_prefix: String,
    /// Overrides subdirectory inside the archive (e.g. `"overrides"` or `".minecraft"`).
    pub overrides_dir: Option<String>,
    /// Remote files declared in the manifest (direct URLs and/or CurseForge IDs).
    pub remote_files: Vec<PortableRemoteFile>,
    /// Count of override files detected inside the archive.
    pub override_file_count: u32,
    /// Optional `.pipack` theme summary if `pipack/theme.json` is present.
    pub pipack_theme_summary: Option<PipackThemePreviewSummary>,
    /// Preflight warnings surfaced to the user before confirming import.
    pub warnings: Vec<ImportWarning>,
}

/// Extraction instructions passed to [`ore_ports::PackArchiveReader::extract_payload`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackExtractSpec {
    /// Archive format previously detected by `inspect`.
    pub format: LocalPackFormat,
    /// Optional wrapper root prefix inside the archive.
    pub archive_root_prefix: String,
    /// Overrides directory name inside the archive.
    pub overrides_dir: Option<String>,
    /// Whether to also extract `pipack/` theme assets (for `.pipack` archives).
    pub include_pipack_theme: bool,
}

/// Outcome returned after extracting archive overrides and optional `pipack/` theme assets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackExtractOutcome {
    /// Number of override files extracted into `instances/<slug>/`.
    pub override_files_extracted: u64,
    /// Number of `.pipack` theme asset files extracted into `instances/<slug>/pipack/`.
    pub theme_files_extracted: u64,
}

/// Summary returned after exporting an instance into a pack archive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackExportSummary {
    /// Target export format used.
    pub format: ExportPackFormat,
    /// Output archive file path on disk.
    pub output_path: PathBuf,
    /// Output archive file name.
    pub file_name: String,
    /// Total compressed archive size in bytes.
    pub archive_size_bytes: u64,
    /// Number of files indexed via remote CDN / CurseForge references.
    pub remote_file_count: u32,
    /// Number of local override files bundled inside the archive.
    pub override_file_count: u32,
    /// Number of `.pipack` theme files bundled under `pipack/`.
    pub theme_file_count: u32,
    /// Non-fatal warnings generated during export (e.g. unindexed mods bundled as overrides).
    pub warnings: Vec<ImportWarning>,
}

/// Discovered local installation of an external desktop launcher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectedLauncherInstall {
    /// External launcher family.
    pub kind: ExternalLauncherKind,
    /// Display label (e.g. `"Prism Launcher (Flatpak)"`).
    pub display_label: String,
    /// Root data directory of the launcher.
    pub root_path: PathBuf,
    /// Number of valid importable instances discovered under `root_path`.
    pub instance_count: u32,
    /// Whether this installation lives inside a Linux/SteamOS Flatpak sandbox directory.
    pub is_flatpak: bool,
}

/// Semantic category of an associated folder/file discovered inside an external launcher instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExternalContentKind {
    /// Individual Minecraft world folder inside `saves/<world>/`.
    Saves,
    /// `mods/` directory.
    Mods,
    /// `config/`, `defaultconfigs/`, `options.txt`, `servers.dat`, etc.
    Config,
    /// `resourcepacks/` directory.
    ResourcePacks,
    /// `shaderpacks/` directory.
    ShaderPacks,
    /// `screenshots/` directory.
    Screenshots,
    /// Other whitelisted game data (`kubejs/`, `datapacks/`, `schematics/`, etc.).
    Other,
}

/// Associated folder, world, or config item discovered for an external instance,
/// displayed inside the per-instance Accordion with exact file count and byte size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalContentItem {
    /// Stable UI key / relative path beneath `game_dir` (e.g. `"saves/MyWorld"`, `"resourcepacks"`, `"__modded_bundle__"`).
    pub relative_path: String,
    /// Concrete sanitized paths under `game_dir` copied when this item is selected.
    /// For single items this equals `[relative_path]`; for a complete modded bundle it lists
    /// `mods`, `config`, custom mod folders, and top-level config files so nothing is missed.
    #[serde(default)]
    pub copy_paths: Vec<String>,
    /// Category for UI grouping & badging.
    pub kind: ExternalContentKind,
    /// Display name (world `LevelName` from `level.dat` when present, else folder/file name).
    pub label: String,
    /// Optional concise summary of bundled folders/files (e.g. `"mods/ · config/ · tacz/ · options.txt"`).
    #[serde(default)]
    pub detail_hint: Option<String>,
    /// Number of files contained (1 for single files).
    pub file_count: u32,
    /// Exact uncompressed byte size on disk.
    pub size_bytes: u64,
    /// Optional Minecraft version string read from `saves/<world>/level.dat` (`Data.Version.Name`).
    pub version_hint: Option<String>,
    /// Whether this item resides in a shared (non-isolated) `.minecraft` folder.
    pub is_shared: bool,
    /// Whether this item should be pre-checked by default for this instance.
    pub default_selected: bool,
}

/// Single importable instance discovered inside an external launcher directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalInstanceSummary {
    /// Stable identifier within the scanned launcher root (typically folder name).
    pub source_id: String,
    /// Owning external launcher kind.
    pub launcher_kind: ExternalLauncherKind,
    /// Instance display name.
    pub name: String,
    /// Target Minecraft edition.
    pub edition: GameEdition,
    /// Resolved Minecraft version string.
    pub game_version: String,
    /// Resolved mod loader kind.
    pub loader_kind: ModLoaderKind,
    /// Resolved mod loader version, if any.
    pub loader_version: Option<String>,
    /// Absolute source root directory of the external instance.
    pub source_dir: PathBuf,
    /// Absolute source `.minecraft` / game directory containing `mods/`, `config/`, `saves/`, etc.
    pub game_dir: PathBuf,
    /// Whether this instance uses an isolated game directory (`false` for shared `.minecraft`).
    pub is_version_isolated: bool,
    /// Estimated total bytes of default-selected whitelisted user files to copy.
    pub estimated_bytes: u64,
    /// Granular breakdown of associated worlds, mods, configs, packs, and screenshots with exact sizes.
    #[serde(default)]
    pub content_items: Vec<ExternalContentItem>,
    /// Optional local icon file path discovered in the source launcher.
    pub icon_path: Option<PathBuf>,
    /// Edition-scoped runtime configuration mapped from the external launcher (never flattened).
    pub edition_config: EditionInstanceConfig,
}

/// User options controlling how an external launcher instance is copied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalCopyOptions {
    /// For non-isolated `.minecraft` instances, explicitly allow copying shared `mods/`.
    pub include_shared_mods: bool,
    /// For non-isolated `.minecraft` instances, explicitly allow copying shared `saves/`.
    pub include_shared_saves: bool,
    /// Whether to include `saves/` on isolated instances (default `true`).
    pub include_saves: bool,
    /// Whether to include `screenshots/` (default `true`).
    pub include_screenshots: bool,
    /// Optional exact relative paths picked by the user from `ExternalInstanceSummary::content_items`
    /// (e.g. `["saves/MyWorld", "mods", "options.txt"]`). When `Some`, overrides legacy booleans
    /// while still enforcing the security blacklist.
    #[serde(default)]
    pub selected_paths: Option<Vec<String>>,
}

impl Default for ExternalCopyOptions {
    fn default() -> Self {
        Self {
            include_shared_mods: false,
            include_shared_saves: false,
            include_saves: true,
            include_screenshots: true,
            selected_paths: None,
        }
    }
}

/// Single planned source -> destination relative file copy for external launcher import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalCopyFileSpec {
    /// Absolute source file path on disk.
    pub source_path: PathBuf,
    /// Sanitized destination path relative to the target instance directory.
    pub relative_dest: PathBuf,
    /// File byte size.
    pub size_bytes: u64,
}

/// Planned read-only file migration set for an external launcher instance.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExternalCopyPlan {
    /// Ordered files passing the safety whitelist and credential blacklist.
    pub files: Vec<ExternalCopyFileSpec>,
    /// Total planned bytes across `files`.
    pub total_bytes: u64,
    /// Count of files skipped by the credential/cache blacklist.
    pub skipped_blacklisted_count: u64,
}

/// Outcome returned immediately when a local pack or external launcher import task starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportInstanceOutcome {
    /// Background task ID tracked by `TaskService`.
    pub task_id: Uuid,
    /// Newly created OreLauncher instance record.
    pub instance: Instance,
    /// Total remote/copy file count scheduled in the background pipeline.
    pub total_files: u32,
    /// Restricted third-party mod downloads requiring manual browser download.
    pub restricted_files: Vec<RestrictedModDownload>,
    /// Non-fatal import warnings.
    pub warnings: Vec<ImportWarning>,
}

/// Top-level or child directory/file entry presented in the Export selection tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportFileNode {
    /// Sanitized relative path beneath `instances/<slug>/` (e.g. `"mods"`, `"options.txt"`).
    pub relative_path: String,
    /// Display name.
    pub label: String,
    /// Whether this entry is a directory.
    pub is_dir: bool,
    /// Number of files contained (1 for single file).
    pub file_count: u32,
    /// Total uncompressed bytes.
    pub size_bytes: u64,
    /// Default checked state per privacy/size rules (`saves/`/`screenshots/` default `false`).
    pub default_selected: bool,
}

/// Export preview snapshot for an existing instance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportPreview {
    /// Target instance ID.
    pub instance_id: Uuid,
    /// Suggested default pack name.
    pub default_name: String,
    /// Suggested default pack version (`"1.0.0"`).
    pub default_version: String,
    /// Instance Minecraft version.
    pub game_version: String,
    /// Instance mod loader kind.
    pub loader_kind: ModLoaderKind,
    /// Instance mod loader version.
    pub loader_version: Option<String>,
    /// Selectable top-level files/folders inside the instance directory.
    pub entries: Vec<ExportFileNode>,
    /// Existing `.pipack` theme manifest if `instances/<slug>/pipack/theme.json` already exists.
    pub existing_pipack_theme: Option<PipackThemeManifest>,
    /// Number of installed mods with known platform records or hashes.
    pub indexed_mod_count: u32,
    /// Total installed mods inside `mods/`.
    pub total_mod_count: u32,
}
