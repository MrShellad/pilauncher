//! Type-safe `JsObject` DTOs for bidirectional modpack transfer, external launcher migration,
//! and `.pipack` runtime visual themes (**L4**).

use nsh_core::prelude::*;
use ore_domain::{
    DetectedLauncherInstall, ExportFileNode, ExportPreview, ExternalContentItem,
    ExternalContentKind, ExternalInstanceSummary, ImportInstanceOutcome, ImportWarning,
    ImportWarningKind, PackExportSummary, ParsedLocalPack, PipackThemePreviewSummary,
    ResolvedInstanceBackdrop, ResolvedInstanceHero, ResolvedInstanceHomeLayout,
    ResolvedInstanceTheme, ResolvedParallaxLayer, ResolvedThemeLink, RestrictedModDownload,
};

use crate::dto::InstanceDto;

/// Non-fatal preflight or post-transfer warning surfaced to UI banners.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct ImportWarningDto {
    /// Machine-readable warning classification string.
    pub kind: String,
    /// Human-readable sanitized explanation.
    pub message: String,
}

impl From<&ImportWarning> for ImportWarningDto {
    fn from(value: &ImportWarning) -> Self {
        let kind = match value.kind {
            ImportWarningKind::CurseForgeApiKeyMissing => "curseforge_api_key_missing",
            ImportWarningKind::RestrictedThirdPartyMods => "restricted_third_party_mods",
            ImportWarningKind::NonIsolatedSharedDirectory => "non_isolated_shared_directory",
            ImportWarningKind::PartialThemeFallback => "partial_theme_fallback",
            ImportWarningKind::UnindexedModsBundledAsOverrides => {
                "unindexed_mods_bundled_as_overrides"
            }
        };
        Self {
            kind: kind.to_owned(),
            message: value.message.clone(),
        }
    }
}

/// Restricted CurseForge mod requiring manual browser download.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct RestrictedModDownloadDto {
    /// Project ID string.
    pub project_id: String,
    /// File ID string.
    pub file_id: String,
    /// Optional human-readable filename.
    pub file_name: Option<String>,
    /// Official webpage URL.
    pub webpage_url: String,
}

impl From<&RestrictedModDownload> for RestrictedModDownloadDto {
    fn from(value: &RestrictedModDownload) -> Self {
        Self {
            project_id: value.project_id.clone(),
            file_id: value.file_id.clone(),
            file_name: value.file_name.clone(),
            webpage_url: value.webpage_url.clone(),
        }
    }
}

/// Compact summary of bundled `.pipack` visual theme features detected inside an archive.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct PipackThemePreviewDto {
    /// Optional theme ID.
    pub theme_id: Option<String>,
    /// Backdrop mode (`"layered_parallax"` | `"panorama"` | `"static_image"`).
    pub backdrop_kind: Option<String>,
    /// Number of parallax layers (`0` if not layered parallax).
    pub parallax_layer_count: u32,
    /// Whether a custom HeroLogo is bundled.
    pub has_hero_logo: bool,
    /// HomePage layout preset (`"classic_bedrock"` | `"editorial_left"` | `"showcase_right"` | `"cinematic_bottom"`).
    pub home_layout_preset: Option<String>,
    /// Whether static modpack notes/changelog exist.
    pub has_notes_doc: bool,
    /// Whether bundled original BGM audio exists.
    pub has_bgm_audio: bool,
}

impl From<&PipackThemePreviewSummary> for PipackThemePreviewDto {
    fn from(value: &PipackThemePreviewSummary) -> Self {
        Self {
            theme_id: value.theme_id.clone(),
            backdrop_kind: value.backdrop_kind.map(|k| k.as_str().to_owned()),
            parallax_layer_count: value.parallax_layer_count,
            has_hero_logo: value.has_hero_logo,
            home_layout_preset: value.home_layout_preset.map(|p| p.as_str().to_owned()),
            has_notes_doc: value.has_notes_doc,
            has_bgm_audio: value.has_bgm_audio,
        }
    }
}

/// Preview snapshot returned after inspecting a local `.pipack` / `.mrpack` / `.zip` archive.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct LocalPackPreviewDto {
    /// Detected archive format (`"pipack"` | `"mrpack"` | `"curseforge_zip"` | `"multimc_zip"` | `"mcbbs_zip"`).
    pub format: String,
    /// Absolute local path to the inspected archive.
    pub archive_path: String,
    /// Pack display name.
    pub name: String,
    /// Optional pack version string.
    pub version: Option<String>,
    /// Optional summary text.
    pub summary: Option<String>,
    /// Optional author text.
    pub author: Option<String>,
    /// Required Minecraft version ID.
    pub game_version: String,
    /// Required mod loader kind (`"vanilla"` | `"fabric"` | `"neoforge"` | `"forge"` | `"quilt"`).
    pub loader_kind: String,
    /// Optional exact mod loader version.
    pub loader_version: Option<String>,
    /// Number of remote downloadable files declared in the manifest.
    pub remote_file_count: u32,
    /// Number of override files inside the archive.
    pub override_file_count: u32,
    /// Optional `.pipack` visual theme capability summary.
    pub pipack_theme: Option<PipackThemePreviewDto>,
    /// Preflight warnings.
    pub warnings: Vec<ImportWarningDto>,
}

impl From<&ParsedLocalPack> for LocalPackPreviewDto {
    fn from(value: &ParsedLocalPack) -> Self {
        Self {
            format: value.format.as_str().to_owned(),
            archive_path: value.archive_path.display().to_string(),
            name: value.name.clone(),
            version: value.version.clone(),
            summary: value.summary.clone(),
            author: value.author.clone(),
            game_version: value.game_version.clone(),
            loader_kind: value.loader_kind.as_str().to_owned(),
            loader_version: value.loader_version.clone(),
            remote_file_count: value.remote_files.len() as u32,
            override_file_count: value.override_file_count,
            pipack_theme: value
                .pipack_theme_summary
                .as_ref()
                .map(PipackThemePreviewDto::from),
            warnings: value.warnings.iter().map(ImportWarningDto::from).collect(),
        }
    }
}

/// Input payload for starting a local modpack import task.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct ImportLocalPackInputDto {
    /// Local path to the modpack archive.
    pub archive_path: String,
    /// Optional custom instance name override.
    pub instance_name: Option<String>,
    /// Optional custom folder slug override.
    pub folder_name: Option<String>,
    /// Whether to extract `.pipack` theme assets when present (defaults to `true`).
    pub include_pipack_theme: Option<bool>,
}

/// Discovered local third-party desktop launcher installation.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct DetectedLauncherInstallDto {
    /// Launcher family identifier (`"prism_launcher"`, `"multimc"`, `"modrinth_app"`, `"curseforge_app"`, `"hmcl"`, `"pcl2"`, `"official_minecraft"`, `"atlauncher"`, `"gdlauncher"`).
    pub kind: String,
    /// Human-readable display label (e.g. `"Prism Launcher (Flatpak)"`).
    pub display_label: String,
    /// Root launcher data path.
    pub root_path: String,
    /// Number of discovered importable instances.
    pub instance_count: u32,
    /// Whether this installation lives inside a Linux/SteamOS Flatpak sandbox.
    pub is_flatpak: bool,
}

impl From<&DetectedLauncherInstall> for DetectedLauncherInstallDto {
    fn from(value: &DetectedLauncherInstall) -> Self {
        Self {
            kind: value.kind.as_str().to_owned(),
            display_label: value.display_label.clone(),
            root_path: value.root_path.display().to_string(),
            instance_count: value.instance_count,
            is_flatpak: value.is_flatpak,
        }
    }
}

/// Associated folder, world, or config entry discovered inside an external instance.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct ExternalContentItemDto {
    /// Relative path or bundle key beneath the instance game directory (e.g. `"saves/MyWorld"`, `"resourcepacks"`, `"__modded_bundle__"`).
    pub relative_path: String,
    /// Concrete sanitized relative paths copied when this item is selected.
    pub copy_paths: Vec<String>,
    /// Category string (`"saves"`, `"mods"`, `"config"`, `"resource_packs"`, `"shader_packs"`, `"screenshots"`, `"other"`).
    pub kind: String,
    /// Display name (world `LevelName` from `level.dat` when available).
    pub label: String,
    /// Optional concise summary of bundled directories/files (e.g. `"mods/ · config/ · tacz/ · options.txt"`).
    pub detail_hint: Option<String>,
    /// Number of files contained.
    pub file_count: u32,
    /// Exact byte size on disk.
    pub size_bytes: u64,
    /// Optional Minecraft version string parsed from `saves/<world>/level.dat`.
    pub version_hint: Option<String>,
    /// Whether this item lives in a shared (non-isolated) `.minecraft` folder.
    pub is_shared: bool,
    /// Whether this item should be pre-checked by default for this instance.
    pub default_selected: bool,
}

impl From<&ExternalContentItem> for ExternalContentItemDto {
    fn from(value: &ExternalContentItem) -> Self {
        let kind = match value.kind {
            ExternalContentKind::Saves => "saves",
            ExternalContentKind::Mods => "mods",
            ExternalContentKind::Config => "config",
            ExternalContentKind::ResourcePacks => "resource_packs",
            ExternalContentKind::ShaderPacks => "shader_packs",
            ExternalContentKind::Screenshots => "screenshots",
            ExternalContentKind::Other => "other",
        };
        let copy_paths = if value.copy_paths.is_empty() {
            vec![value.relative_path.clone()]
        } else {
            value.copy_paths.clone()
        };
        Self {
            relative_path: value.relative_path.clone(),
            copy_paths,
            kind: kind.to_owned(),
            label: value.label.clone(),
            detail_hint: value.detail_hint.clone(),
            file_count: value.file_count,
            size_bytes: value.size_bytes,
            version_hint: value.version_hint.clone(),
            is_shared: value.is_shared,
            default_selected: value.default_selected,
        }
    }
}

/// Single importable instance discovered inside an external desktop launcher.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct ExternalInstanceSummaryDto {
    /// Stable source identifier within the launcher root.
    pub source_id: String,
    /// External launcher family identifier.
    pub launcher_kind: String,
    /// Display name.
    pub name: String,
    /// Minecraft version ID.
    pub game_version: String,
    /// Mod loader kind.
    pub loader_kind: String,
    /// Optional exact mod loader version.
    pub loader_version: Option<String>,
    /// Whether this instance uses an isolated game directory (`false` = shared `.minecraft`).
    pub is_version_isolated: bool,
    /// Estimated total bytes of default-selected safe user files to copy.
    pub estimated_bytes: u64,
    /// Associated worlds, mods, configs, packs, and screenshots with exact folder sizes.
    pub content_items: Vec<ExternalContentItemDto>,
}

impl From<&ExternalInstanceSummary> for ExternalInstanceSummaryDto {
    fn from(value: &ExternalInstanceSummary) -> Self {
        Self {
            source_id: value.source_id.clone(),
            launcher_kind: value.launcher_kind.as_str().to_owned(),
            name: value.name.clone(),
            game_version: value.game_version.clone(),
            loader_kind: value.loader_kind.as_str().to_owned(),
            loader_version: value.loader_version.clone(),
            is_version_isolated: value.is_version_isolated,
            estimated_bytes: value.estimated_bytes,
            content_items: value
                .content_items
                .iter()
                .map(ExternalContentItemDto::from)
                .collect(),
        }
    }
}

/// Input payload for importing an external launcher instance.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct ImportExternalInstanceInputDto {
    /// External launcher family identifier.
    pub launcher_kind: String,
    /// Root directory that was scanned.
    pub root_path: String,
    /// `sourceId` of the target instance.
    pub source_id: String,
    /// Optional custom instance name override.
    pub instance_name: Option<String>,
    /// Explicitly include shared `mods/` for non-isolated `.minecraft` instances.
    pub include_shared_mods: Option<bool>,
    /// Explicitly include shared `saves/` for non-isolated `.minecraft` instances.
    pub include_shared_saves: Option<bool>,
    /// Include `saves/` on isolated instances (default `true`).
    pub include_saves: Option<bool>,
    /// Include `screenshots/` (default `true`).
    pub include_screenshots: Option<bool>,
    /// Optional exact relative paths picked by the user inside this instance's accordion.
    pub selected_paths: Option<Vec<String>>,
}

/// Result returned when starting a local pack or external launcher import task.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ImportInstanceResultDto {
    /// Tracked background task UUID.
    pub task_id: String,
    /// Newly created instance DTO.
    pub instance: InstanceDto,
    /// Total file count scheduled for extraction/download/copy.
    pub total_files: u32,
    /// Restricted third-party mods requiring manual browser download.
    pub restricted_files: Vec<RestrictedModDownloadDto>,
    /// Non-fatal warnings.
    pub warnings: Vec<ImportWarningDto>,
}

impl From<&ImportInstanceOutcome> for ImportInstanceResultDto {
    fn from(value: &ImportInstanceOutcome) -> Self {
        Self {
            task_id: value.task_id.to_string(),
            instance: InstanceDto::from(&value.instance),
            total_files: value.total_files,
            restricted_files: value
                .restricted_files
                .iter()
                .map(RestrictedModDownloadDto::from)
                .collect(),
            warnings: value.warnings.iter().map(ImportWarningDto::from).collect(),
        }
    }
}

/// Selectable file/folder node shown in the Export instance view.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct ExportFileNodeDto {
    /// Relative path under `instances/<slug>/`.
    pub relative_path: String,
    /// Display name.
    pub label: String,
    /// Whether this entry is a directory.
    pub is_dir: bool,
    /// Contained file count.
    pub file_count: u32,
    /// Total uncompressed bytes.
    pub size_bytes: u64,
    /// Privacy-first default checked state.
    pub default_selected: bool,
}

impl From<&ExportFileNode> for ExportFileNodeDto {
    fn from(value: &ExportFileNode) -> Self {
        Self {
            relative_path: value.relative_path.clone(),
            label: value.label.clone(),
            is_dir: value.is_dir,
            file_count: value.file_count,
            size_bytes: value.size_bytes,
            default_selected: value.default_selected,
        }
    }
}

/// Export preview snapshot for an existing instance.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ExportPreviewDto {
    /// Source instance UUID.
    pub instance_id: String,
    /// Suggested default pack name.
    pub default_name: String,
    /// Suggested default pack version (`"1.0.0"`).
    pub default_version: String,
    /// Minecraft version ID.
    pub game_version: String,
    /// Mod loader kind.
    pub loader_kind: String,
    /// Optional mod loader version.
    pub loader_version: Option<String>,
    /// Selectable top-level files/folders.
    pub entries: Vec<ExportFileNodeDto>,
    /// Whether `instances/<slug>/pipack/theme.json` already exists.
    pub has_existing_pipack_theme: bool,
    /// Existing `.pipack` HomePage layout preset if present.
    pub existing_layout_preset: Option<String>,
    /// Existing `.pipack` backdrop kind if present.
    pub existing_backdrop_kind: Option<String>,
    /// Installed mods indexed by hash/platform.
    pub indexed_mod_count: u32,
    /// Total installed mods.
    pub total_mod_count: u32,
}

impl From<&ExportPreview> for ExportPreviewDto {
    fn from(value: &ExportPreview) -> Self {
        Self {
            instance_id: value.instance_id.to_string(),
            default_name: value.default_name.clone(),
            default_version: value.default_version.clone(),
            game_version: value.game_version.clone(),
            loader_kind: value.loader_kind.as_str().to_owned(),
            loader_version: value.loader_version.clone(),
            entries: value.entries.iter().map(ExportFileNodeDto::from).collect(),
            has_existing_pipack_theme: value.existing_pipack_theme.is_some(),
            existing_layout_preset: value
                .existing_pipack_theme
                .as_ref()
                .and_then(|t| t.home_layout.as_ref())
                .map(|l| l.preset.as_str().to_owned()),
            existing_backdrop_kind: value
                .existing_pipack_theme
                .as_ref()
                .and_then(|t| t.backdrop.as_ref())
                .map(|b| b.kind.as_str().to_owned()),
            indexed_mod_count: value.indexed_mod_count,
            total_mod_count: value.total_mod_count,
        }
    }
}

/// Parallax layer authoring input from the `.pipack` visual theme builder UI.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct PipackParallaxLayerInputDto {
    /// Layer ID (e.g. `"layer_1"`).
    pub id: String,
    /// Local source image file path on disk chosen by the author.
    pub source_path: String,
    /// Depth multiplier (`0.0..=1.0`).
    pub depth: f64,
    /// Opacity (`0.0..=1.0`).
    pub opacity: Option<f64>,
}

/// Visual theme authoring configuration submitted when exporting a `.pipack`.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct PipackThemeAuthoringDto {
    /// Backdrop mode (`"none"` | `"keep_existing"` | `"layered_parallax"` | `"panorama"` | `"static_image"`).
    pub backdrop_mode: String,
    /// Scrim opacity (`0.20..=0.85`).
    pub scrim_strength: Option<f64>,
    /// Ordered local parallax layers when `backdrop_mode == "layered_parallax"`.
    pub parallax_layers: Vec<PipackParallaxLayerInputDto>,
    /// Local folder containing `panorama_0..5.png` when `backdrop_mode == "panorama"`.
    pub panorama_folder_path: Option<String>,
    /// Local static wallpaper path when `backdrop_mode == "static_image"`.
    pub static_image_path: Option<String>,
    /// Local custom HeroLogo image path.
    pub hero_logo_path: Option<String>,
    /// Local compact HeroLogo image path (Android landscape).
    pub compact_hero_logo_path: Option<String>,
    /// Optional HeroLogo tagline string.
    pub hero_tagline: Option<String>,
    /// Whether to display version + loader badge beneath HeroLogo.
    pub show_version_badge: Option<bool>,
    /// HomePage layout preset (`"classic_bedrock"` | `"editorial_left"` | `"showcase_right"` | `"cinematic_bottom"`).
    pub home_layout_preset: Option<String>,
    /// Stats visibility (`"full"` | `"compact"` | `"hidden"`).
    pub stats_visibility: Option<String>,
    /// 3D skin showcase visibility (`"visible"` | `"hidden"`).
    pub skin_3d_visibility: Option<String>,
    /// Optional plain/Markdown modpack notes string written into `pipack/docs/notes.md`.
    pub notes_markdown: Option<String>,
}

/// Preview metadata for a user-added extra export directory.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct ExportExtraDirPreviewDto {
    /// Absolute local folder path on disk.
    pub source_dir: String,
    /// Relative destination folder name inside `overrides/`.
    pub target_relative_dir: String,
    /// Display folder name.
    pub label: String,
    /// Contained safe file count.
    pub file_count: u32,
    /// Total uncompressed bytes.
    pub size_bytes: u64,
}

/// Extra user-chosen directory input submitted during instance export.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct ExportExtraDirInputDto {
    /// Absolute local folder path on disk.
    pub source_dir: String,
    /// Relative destination folder name inside `overrides/`.
    pub target_relative_dir: String,
}

/// Input payload for exporting an instance into `.pipack` or a cross-launcher archive.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ExportInstanceInputDto {
    /// Source instance UUID.
    pub instance_id: String,
    /// Target format (`"pipack"` | `"mrpack"` | `"curseforge_zip"` | `"multimc_zip"` | `"mcbbs_zip"`).
    pub format: String,
    /// Destination directory path where the archive will be saved.
    pub dest_dir: String,
    /// Pack display name.
    pub pack_name: String,
    /// Pack version string.
    pub pack_version: String,
    /// Optional summary text.
    pub summary: Option<String>,
    /// Optional author name.
    pub author: Option<String>,
    /// Selected top-level relative paths to include.
    pub selected_paths: Vec<String>,
    /// Optional extra user-chosen directories bundled into `overrides/<target_relative_dir>/`.
    pub extra_dirs: Option<Vec<ExportExtraDirInputDto>>,
    /// Whether to resolve installed mods against Modrinth/CurseForge APIs.
    pub resolve_remote_links: Option<bool>,
    /// Optional `.pipack` visual theme builder payload.
    pub pipack_theme: Option<PipackThemeAuthoringDto>,
}

/// Summary returned after an export archive finishes writing atomically.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct ExportPackResultDto {
    /// Target export format used.
    pub format: String,
    /// Full output file path.
    pub output_path: String,
    /// Output filename.
    pub file_name: String,
    /// Compressed archive byte size.
    pub archive_size_bytes: u64,
    /// Remote indexed file count.
    pub remote_file_count: u32,
    /// Local override file count.
    pub override_file_count: u32,
    /// Bundled `pipack/` theme file count.
    pub theme_file_count: u32,
    /// Non-fatal warnings.
    pub warnings: Vec<ImportWarningDto>,
}

impl From<&PackExportSummary> for ExportPackResultDto {
    fn from(value: &PackExportSummary) -> Self {
        Self {
            format: value.format.as_str().to_owned(),
            output_path: value.output_path.display().to_string(),
            file_name: value.file_name.clone(),
            archive_size_bytes: value.archive_size_bytes,
            remote_file_count: value.remote_file_count,
            override_file_count: value.override_file_count,
            theme_file_count: value.theme_file_count,
            warnings: value.warnings.iter().map(ImportWarningDto::from).collect(),
        }
    }
}

/// Resolved single parallax plane for `BackdropStage`.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ResolvedParallaxLayerDto {
    /// Stable layer identifier.
    pub id: String,
    /// Local `file://` URI.
    pub file_uri: String,
    /// Clamped depth multiplier (`0.0..=1.0`).
    pub depth: f64,
    /// Clamped layer opacity (`0.0..=1.0`).
    pub opacity: f64,
}

impl From<&ResolvedParallaxLayer> for ResolvedParallaxLayerDto {
    fn from(value: &ResolvedParallaxLayer) -> Self {
        Self {
            id: value.id.clone(),
            file_uri: value.file_uri.clone(),
            depth: f64::from(value.depth),
            opacity: f64::from(value.opacity),
        }
    }
}

/// Resolved `.pipack` backdrop override for `BackdropStage`.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ResolvedInstanceBackdropDto {
    /// Backdrop mode (`"layered_parallax"` | `"panorama"` | `"static_image"`).
    pub kind: String,
    /// Optional hex fallback color.
    pub fallback_color: Option<String>,
    /// Clamped scrim opacity (`0.20..=0.85`).
    pub scrim_strength: f64,
    /// Clamped horizontal shift points.
    pub max_shift_px: u32,
    /// Clamped vertical displacement ratio.
    pub vertical_ratio: f64,
    /// Clamped horizontal overscan points.
    pub overscan_px: u32,
    /// Clamped vertical overscan points.
    pub overscan_y_px: u32,
    /// Depth-ordered parallax layers.
    pub parallax_layers: Vec<ResolvedParallaxLayerDto>,
    /// Directory path for 3D cubemap panorama rendering (`ore.panorama`).
    pub panorama_dir_path: Option<String>,
    /// Clamped panorama rotation speed.
    pub panorama_rotation_speed: f64,
    /// Clamped panorama blur.
    pub panorama_blur: f64,
    /// Local `file://` URI for static image wallpaper.
    pub static_image_uri: Option<String>,
    /// Clamped single-plane parallax depth for static image.
    pub static_parallax_depth: f64,
}

impl From<&ResolvedInstanceBackdrop> for ResolvedInstanceBackdropDto {
    fn from(value: &ResolvedInstanceBackdrop) -> Self {
        Self {
            kind: value.kind.as_str().to_owned(),
            fallback_color: value.fallback_color.clone(),
            scrim_strength: f64::from(value.scrim_strength),
            max_shift_px: value.max_shift_px,
            vertical_ratio: f64::from(value.vertical_ratio),
            overscan_px: value.overscan_px,
            overscan_y_px: value.overscan_y_px,
            parallax_layers: value
                .parallax_layers
                .iter()
                .map(ResolvedParallaxLayerDto::from)
                .collect(),
            panorama_dir_path: value
                .panorama_dir_path
                .as_ref()
                .map(|p| p.display().to_string()),
            panorama_rotation_speed: f64::from(value.panorama_rotation_speed),
            panorama_blur: f64::from(value.panorama_blur),
            static_image_uri: value.static_image_uri.clone(),
            static_parallax_depth: f64::from(value.static_parallax_depth),
        }
    }
}

/// Resolved `.pipack` custom HeroLogo with probed pixel dimensions.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ResolvedInstanceHeroDto {
    /// Local `file://` URI of primary logo.
    pub logo_uri: String,
    /// Intrinsic pixel width.
    pub intrinsic_width: u32,
    /// Intrinsic pixel height.
    pub intrinsic_height: u32,
    /// Optional compact logo URI for Android landscape.
    pub compact_logo_uri: Option<String>,
    /// Compact logo pixel width.
    pub compact_intrinsic_width: Option<u32>,
    /// Compact logo pixel height.
    pub compact_intrinsic_height: Option<u32>,
    /// Clamped max width in logical points.
    pub max_width: u32,
    /// Clamped optical left trim ratio.
    pub optical_left_trim_ratio: f64,
    /// Optional localized tagline string.
    pub tagline: Option<String>,
    /// Whether to display version + loader badge.
    pub show_version_badge: bool,
}

impl From<&ResolvedInstanceHero> for ResolvedInstanceHeroDto {
    fn from(value: &ResolvedInstanceHero) -> Self {
        Self {
            logo_uri: value.logo_uri.clone(),
            intrinsic_width: value.intrinsic_width,
            intrinsic_height: value.intrinsic_height,
            compact_logo_uri: value.compact_logo_uri.clone(),
            compact_intrinsic_width: value.compact_intrinsic_width,
            compact_intrinsic_height: value.compact_intrinsic_height,
            max_width: value.max_width,
            optical_left_trim_ratio: f64::from(value.optical_left_trim_ratio),
            tagline: value.tagline.clone(),
            show_version_badge: value.show_version_badge,
        }
    }
}

/// Validated `https://` external link button for HomePage.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct ResolvedThemeLinkDto {
    /// Localized button label.
    pub label: String,
    /// Validated `https://` URL.
    pub url: String,
    /// Built-in OreIcon name.
    pub icon: String,
}

impl From<&ResolvedThemeLink> for ResolvedThemeLinkDto {
    fn from(value: &ResolvedThemeLink) -> Self {
        Self {
            label: value.label.clone(),
            url: value.url.clone(),
            icon: value.icon.clone(),
        }
    }
}

/// Resolved `.pipack` HomePage layout configuration.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct ResolvedInstanceHomeLayoutDto {
    /// Preset (`"classic_bedrock"` | `"editorial_left"` | `"showcase_right"` | `"cinematic_bottom"`).
    pub preset: String,
    /// Hero alignment (`"center"` | `"left"` | `"right"`).
    pub hero_align: String,
    /// Stats visibility (`"full"` | `"compact"` | `"hidden"`).
    pub stats_visibility: String,
    /// 3D skin showcase visibility (`"visible"` | `"hidden"`).
    pub skin_3d_visibility: String,
    /// Optional static modpack notes/changelog Markdown text.
    pub notes_markdown: Option<String>,
    /// Validated external links (max 2).
    pub links: Vec<ResolvedThemeLinkDto>,
}

impl From<&ResolvedInstanceHomeLayout> for ResolvedInstanceHomeLayoutDto {
    fn from(value: &ResolvedInstanceHomeLayout) -> Self {
        Self {
            preset: value.preset.as_str().to_owned(),
            hero_align: value.hero_align.as_str().to_owned(),
            stats_visibility: value.stats_visibility.as_str().to_owned(),
            skin_3d_visibility: value.skin_3d_visibility.as_str().to_owned(),
            notes_markdown: value.notes_markdown.clone(),
            links: value.links.iter().map(ResolvedThemeLinkDto::from).collect(),
        }
    }
}

/// Complete resolved `.pipack` visual theme snapshot for the active Home instance.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ResolvedInstanceThemeDto {
    /// Owning instance UUID.
    pub instance_id: String,
    /// Optional theme ID.
    pub theme_id: Option<String>,
    /// Resolved backdrop override, if any.
    pub backdrop: Option<ResolvedInstanceBackdropDto>,
    /// Resolved HeroLogo override, if any.
    pub hero: Option<ResolvedInstanceHeroDto>,
    /// Resolved HomePage layout preset & slots, if any.
    pub home_layout: Option<ResolvedInstanceHomeLayoutDto>,
}

impl From<&ResolvedInstanceTheme> for ResolvedInstanceThemeDto {
    fn from(value: &ResolvedInstanceTheme) -> Self {
        Self {
            instance_id: value.instance_id.to_string(),
            theme_id: value.theme_id.clone(),
            backdrop: value
                .backdrop
                .as_ref()
                .map(ResolvedInstanceBackdropDto::from),
            hero: value.hero.as_ref().map(ResolvedInstanceHeroDto::from),
            home_layout: value
                .home_layout
                .as_ref()
                .map(ResolvedInstanceHomeLayoutDto::from),
        }
    }
}
