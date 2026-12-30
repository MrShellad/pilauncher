//! Layered backdrop settings, Minecraft panorama source metadata, and compliance gate types.
//!
//! All types here are pure domain data (L0) with zero filesystem, archive, or GPU IO.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Current informed-consent schema version for read-only local official Minecraft panorama assets.
pub const CURRENT_GAME_PANORAMA_CONSENT_VERSION: u32 = 1;

/// Canonical Mojang Java Edition title-screen panorama directory inside client JARs & resource packs.
pub const MC_PANORAMA_PREFIX: &str = "assets/minecraft/textures/gui/title/background/";

/// Canonical Mojang asset-index key prefix used by modern Minecraft Java Edition (1.21+ / 26.x)
/// where real `1024×1024` panoramas live in `assets/objects/` while the client JAR holds 1×1 stubs.
pub const MC_ASSET_PANORAMA_PREFIX: &str = "minecraft/textures/gui/title/background/";

/// Required 6 cubemap face filenames per Minecraft Java Edition specification.
pub const PANORAMA_FACE_NAMES: [&str; 6] = [
    "panorama_0.png",
    "panorama_1.png",
    "panorama_2.png",
    "panorama_3.png",
    "panorama_4.png",
    "panorama_5.png",
];

/// Optional subtle vertical gradient overlay bundled alongside official panoramas.
pub const PANORAMA_OVERLAY_NAME: &str = "panorama_overlay.png";

/// Default smooth camera rotation speed multiplier (`1.0` = ~2.0 deg/s Minecraft title screen cadence).
pub const DEFAULT_PANORAMA_ROTATION_SPEED: f32 = 1.0;

/// Minimum allowed panorama rotation speed multiplier (`0.0` = static camera).
pub const MIN_PANORAMA_ROTATION_SPEED: f32 = 0.0;

/// Maximum allowed panorama rotation speed multiplier (`2.0` = 2× cadence).
pub const MAX_PANORAMA_ROTATION_SPEED: f32 = 2.0;

/// Default subtle bokeh/mipmap blur strength (`20%`) preserving crisp OreUI foreground legibility.
pub const DEFAULT_PANORAMA_BLUR: f32 = 0.20;

/// Default subtle parallax responsiveness strength (`50%`).
pub const DEFAULT_PARALLAX_STRENGTH: f32 = 0.50;

/// Top-level launcher backdrop rendering mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BackdropMode {
    /// Solid theme background only (no atmospheric/scenic/panorama visual layers).
    Off,
    /// Layered 5-plane interactive parallax wallpaper (default out-of-the-box launcher backdrop).
    #[default]
    Scenic,
    /// Hardware-accelerated 3D Minecraft cubemap panorama (gracefully falls back to `Scenic`
    /// when local game assets are unavailable or gated).
    Panorama,
    /// User-selected local static image wallpaper (e.g., chosen in Settings or from Screenshots).
    CustomImage,
}

impl BackdropMode {
    /// Returns the canonical lowercase identifier stored in `settings.json` and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Scenic => "scenic",
            Self::Panorama => "panorama",
            Self::CustomImage => "custom_image",
        }
    }

    /// Parses a backdrop mode string (`"off"`, `"scenic"`, `"panorama"`, `"custom_image"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "off" => Some(Self::Off),
            "scenic" => Some(Self::Scenic),
            "panorama" => Some(Self::Panorama),
            "custom_image" => Some(Self::CustomImage),
            _ => None,
        }
    }
}

/// Source selection strategy when [`BackdropMode::Panorama`] is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PanoramaSourceKind {
    /// Automatically follow the currently selected Home instance's Minecraft version JAR
    /// (and optionally its enabled resource packs). Requires Microsoft account + consent.
    #[default]
    FollowSelectedInstance,
    /// Pin a specific locally installed Minecraft version JAR from `<data_root>/versions/`.
    /// Requires Microsoft account + consent.
    InstalledVersion,
    /// User-selected local folder or `.zip` resource pack containing `panorama_0..5.png`.
    /// Does not require Microsoft account or Mojang asset consent.
    CustomPath,
}

impl PanoramaSourceKind {
    /// Returns the canonical lowercase identifier stored in `settings.json` and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FollowSelectedInstance => "follow_selected_instance",
            Self::InstalledVersion => "installed_version",
            Self::CustomPath => "custom_path",
        }
    }

    /// Parses a panorama source string (`"follow_selected_instance"`, `"installed_version"`, `"custom_path"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "follow_selected_instance" => Some(Self::FollowSelectedInstance),
            "installed_version" => Some(Self::InstalledVersion),
            "custom_path" => Some(Self::CustomPath),
            _ => None,
        }
    }

    /// Returns `true` when this source reads locally installed Mojang Minecraft client JARs
    /// and therefore requires Microsoft official account + explicit user consent.
    pub const fn requires_official_game_gate(self) -> bool {
        matches!(self, Self::FollowSelectedInstance | Self::InstalledVersion)
    }
}

/// Persisted backdrop layering, parallax, and MC panorama preferences inside `settings.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BackdropSettings {
    /// Active backdrop rendering mode (`off` | `scenic` | `panorama`).
    pub mode: BackdropMode,
    /// Active panorama asset source (`follow_selected_instance` | `installed_version` | `custom_path`).
    pub panorama_source: PanoramaSourceKind,
    /// Optional pinned Minecraft version ID when `panorama_source == InstalledVersion`.
    pub panorama_version_id: Option<String>,
    /// Optional user-selected local directory or `.zip` path when `panorama_source == CustomPath`.
    pub panorama_custom_path: Option<PathBuf>,
    /// Optional local static wallpaper image path when `mode == BackdropMode::CustomImage`.
    pub custom_wallpaper_path: Option<PathBuf>,
    /// When following the selected instance, prefer enabled resource packs that override `panorama_0..5.png`.
    pub panorama_use_resource_pack: bool,
    /// Horizontal camera spin speed multiplier (`0.0..=2.0`, default `1.0`).
    pub panorama_rotation_speed: f32,
    /// Real-time GPU mipmap blur intensity (`0.0..=1.0`, default `0.20`).
    pub panorama_blur: f32,
    /// Enable subtle multi-layer parallax response (suppressed automatically under `reduced_motion`).
    pub parallax_enabled: bool,
    /// Parallax displacement intensity (`0.0..=1.0`, default `0.50`).
    pub parallax_strength: f32,
    /// Enable mobile gyroscope / motion-sensor parallax tilting (mobile only, default `true`).
    pub parallax_gyro_enabled: bool,
    /// Whether the user explicitly accepted the read-only local official Minecraft panorama notice.
    pub game_panorama_consent_accepted: bool,
    /// Schema version of the accepted panorama consent notice (`0` when not accepted).
    pub game_panorama_consent_version: u32,
    /// UTC timestamp when panorama consent was accepted.
    pub game_panorama_consent_accepted_at: Option<DateTime<Utc>>,
}

impl Default for BackdropSettings {
    fn default() -> Self {
        Self {
            mode: BackdropMode::Scenic,
            panorama_source: PanoramaSourceKind::FollowSelectedInstance,
            panorama_version_id: None,
            panorama_custom_path: None,
            custom_wallpaper_path: None,
            panorama_use_resource_pack: true,
            panorama_rotation_speed: DEFAULT_PANORAMA_ROTATION_SPEED,
            panorama_blur: DEFAULT_PANORAMA_BLUR,
            parallax_enabled: true,
            parallax_strength: DEFAULT_PARALLAX_STRENGTH,
            parallax_gyro_enabled: true,
            game_panorama_consent_accepted: false,
            game_panorama_consent_version: 0,
            game_panorama_consent_accepted_at: None,
        }
    }
}

impl BackdropSettings {
    /// Returns `true` when the user has accepted the current official game panorama consent notice.
    pub const fn has_valid_game_panorama_consent(&self) -> bool {
        self.game_panorama_consent_accepted
            && self.game_panorama_consent_version >= CURRENT_GAME_PANORAMA_CONSENT_VERSION
    }

    /// Returns `true` when any atmospheric/scenic/panorama visual backdrop layer is active.
    pub const fn is_visual_backdrop_enabled(&self) -> bool {
        !matches!(self.mode, BackdropMode::Off)
    }

    /// Clamps `panorama_rotation_speed` into `0.0..=2.0`.
    pub fn clamped_rotation_speed(&self) -> f32 {
        if self.panorama_rotation_speed.is_finite() {
            self.panorama_rotation_speed
                .clamp(MIN_PANORAMA_ROTATION_SPEED, MAX_PANORAMA_ROTATION_SPEED)
        } else {
            DEFAULT_PANORAMA_ROTATION_SPEED
        }
    }

    /// Clamps `panorama_blur` into `0.0..=1.0`.
    pub fn clamped_blur(&self) -> f32 {
        if self.panorama_blur.is_finite() {
            self.panorama_blur.clamp(0.0, 1.0)
        } else {
            DEFAULT_PANORAMA_BLUR
        }
    }

    /// Clamps `parallax_strength` into `0.0..=1.0`.
    pub fn clamped_parallax_strength(&self) -> f32 {
        if self.parallax_strength.is_finite() {
            self.parallax_strength.clamp(0.0, 1.0)
        } else {
            DEFAULT_PARALLAX_STRENGTH
        }
    }
}

/// Reason why MC 3D panorama rendering is currently unavailable (UI falls back seamlessly to `Scenic`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PanoramaBlockReason {
    /// Backdrop mode is not set to `panorama`.
    Disabled,
    /// Reading local Minecraft Java client JARs requires at least one signed-in Microsoft account.
    MicrosoftAccountRequired,
    /// Reading local Minecraft Java client JARs requires explicit informed user consent.
    ConsentRequired,
    /// The selected Home instance's version JAR is not yet downloaded/deployed locally.
    SelectedInstanceNotDeployed,
    /// No locally installed Minecraft client JARs with valid `panorama_0..5.png` were found.
    NoInstalledPanoramaFound,
    /// `custom_path` has no folder or `.zip` archive configured yet.
    CustomPathNotConfigured,
    /// Configured `custom_path` does not exist or lacks complete `panorama_0..5.png` faces.
    CustomPathInvalid,
}

impl PanoramaBlockReason {
    /// Returns the canonical lowercase identifier exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::MicrosoftAccountRequired => "microsoft_account_required",
            Self::ConsentRequired => "consent_required",
            Self::SelectedInstanceNotDeployed => "selected_instance_not_deployed",
            Self::NoInstalledPanoramaFound => "no_installed_panorama_found",
            Self::CustomPathNotConfigured => "custom_path_not_configured",
            Self::CustomPathInvalid => "custom_path_invalid",
        }
    }
}

/// Backing storage format of a resolved 6-face Minecraft panorama set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PanoramaArchiveKind {
    /// Unpacked local directory containing `panorama_0..5.png`.
    Directory,
    /// Local `.jar` or `.zip` archive read directly from memory without extracting temp files.
    ZipArchive,
    /// Mojang content-addressed asset index (`assets/indexes/<id>.json` -> `assets/objects/<prefix>/<sha1>`)
    /// used by modern Minecraft Java Edition (1.21+ / 26.x) where client JARs only hold 1×1 stubs.
    AssetIndex,
}

impl PanoramaArchiveKind {
    /// Returns the canonical lowercase identifier consumed by the `ore.panorama` GPU view.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Directory => "dir",
            Self::ZipArchive => "zip",
            Self::AssetIndex => "asset_index",
        }
    }
}

/// Sanitized metadata describing a discovered panorama pack/version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanoramaPackInfo {
    /// Stable identifier (e.g. `"1.21.4"`, `"resourcepack:VanillaTweaks"`, `"custom"`).
    pub id: String,
    /// Human-readable display label shown in Settings.
    pub label: String,
    /// Source category that produced this panorama.
    pub source_kind: PanoramaSourceKind,
    /// Whether an optional `panorama_overlay.png` exists alongside the 6 cubemap faces.
    pub has_overlay: bool,
}

/// Resolved read-only panorama source handed directly to the `ore.panorama` GPU renderer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedPanoramaSource {
    /// Sanitized display metadata.
    pub info: PanoramaPackInfo,
    /// Storage format (`dir` | `zip`).
    pub archive_kind: PanoramaArchiveKind,
    /// Local directory or `.jar`/`.zip` archive path.
    pub source_path: PathBuf,
    /// Archive-internal prefix (e.g. `"assets/minecraft/textures/gui/title/background/"`)
    /// or empty string for flat directories.
    pub entry_prefix: String,
}

/// Complete runtime backdrop & panorama state snapshot exposed across service and bridge boundaries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackdropRuntimeSnapshot {
    /// Persisted backdrop settings.
    pub settings: BackdropSettings,
    /// Whether at least one Microsoft official account is currently signed in.
    pub has_microsoft_account: bool,
    /// Whether the user has accepted the current official game panorama consent notice.
    pub consent_accepted: bool,
    /// Blocking gate preventing 3D panorama rendering, if any (UI falls back to layered `Scenic`).
    pub block_reason: Option<PanoramaBlockReason>,
    /// Discovered locally installed Minecraft versions containing complete 6-face panoramas.
    pub installed_versions: Vec<PanoramaPackInfo>,
    /// Active resolved panorama source when unblocked and available.
    pub active_panorama: Option<ResolvedPanoramaSource>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backdrop_settings_default_to_scenic_parallax_wallpaper_without_consent() {
        let defaults = BackdropSettings::default();
        assert_eq!(defaults.mode, BackdropMode::Scenic);
        assert_eq!(
            defaults.panorama_source,
            PanoramaSourceKind::FollowSelectedInstance
        );
        assert!(defaults.is_visual_backdrop_enabled());
        assert!(!defaults.has_valid_game_panorama_consent());
        assert!(defaults.parallax_enabled);
        assert!(defaults.parallax_gyro_enabled);
        assert!((defaults.clamped_parallax_strength() - DEFAULT_PARALLAX_STRENGTH).abs() < 1e-6);
        assert!((defaults.clamped_rotation_speed() - DEFAULT_PANORAMA_ROTATION_SPEED).abs() < 1e-6);
        assert!((defaults.clamped_blur() - DEFAULT_PANORAMA_BLUR).abs() < 1e-6);
    }

    #[test]
    fn backdrop_enums_round_trip() {
        for mode in [
            BackdropMode::Off,
            BackdropMode::Scenic,
            BackdropMode::Panorama,
            BackdropMode::CustomImage,
        ] {
            assert_eq!(BackdropMode::parse_str(mode.as_str()), Some(mode));
        }
        assert_eq!(BackdropMode::parse_str("unknown"), None);

        for src in [
            PanoramaSourceKind::FollowSelectedInstance,
            PanoramaSourceKind::InstalledVersion,
            PanoramaSourceKind::CustomPath,
        ] {
            assert_eq!(PanoramaSourceKind::parse_str(src.as_str()), Some(src));
        }
        assert!(PanoramaSourceKind::FollowSelectedInstance.requires_official_game_gate());
        assert!(PanoramaSourceKind::InstalledVersion.requires_official_game_gate());
        assert!(!PanoramaSourceKind::CustomPath.requires_official_game_gate());
    }
}
