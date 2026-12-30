//! Declarative `.pipack` modpack visual theme, layered backdrop, HeroLogo, and
//! HomePage layout specification models (**L0**, zero IO).

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Current schema version for `pipack/theme.json`.
pub const PIPACK_THEME_SCHEMA_VERSION: u32 = 1;

/// Maximum permitted parallax layers inside a `.pipack` theme.
pub const MAX_PIPACK_PARALLAX_LAYERS: usize = 8;

/// Minimum permitted parallax layers for `layered_parallax` mode.
pub const MIN_PIPACK_PARALLAX_LAYERS: usize = 2;

/// Maximum permitted external links in a `.pipack` HomePage layout.
pub const MAX_PIPACK_HOME_LINKS: usize = 2;

/// Maximum permitted byte size of the entire `pipack/` theme folder (`128 MiB`).
pub const MAX_PIPACK_THEME_TOTAL_BYTES: u64 = 128 * 1024 * 1024;

/// Maximum permitted byte size of a single `.pipack` image asset (`16 MiB`).
pub const MAX_PIPACK_IMAGE_BYTES: u64 = 16 * 1024 * 1024;

/// Maximum permitted width or height (px) for a `.pipack` image asset (`8192`).
pub const MAX_PIPACK_IMAGE_DIM: u32 = 8192;

/// Default atmosphere scrim opacity strength for `.pipack` backdrops.
pub const DEFAULT_PIPACK_SCRIM_STRENGTH: f32 = 0.45;

/// Minimum safe scrim opacity ensuring OreUI foreground text legibility.
pub const MIN_PIPACK_SCRIM_STRENGTH: f32 = 0.20;

/// Maximum safe scrim opacity preventing total backdrop blackout.
pub const MAX_PIPACK_SCRIM_STRENGTH: f32 = 0.85;

/// Minimum safe HeroLogo max width in logical points.
pub const MIN_PIPACK_HERO_MAX_WIDTH: u32 = 240;

/// Maximum safe HeroLogo max width in logical points.
pub const MAX_PIPACK_HERO_MAX_WIDTH: u32 = 720;

/// Multi-locale map or plain string stored inside `.pipack` manifests (`zh-CN`, `en`, etc.).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PipackLocalizedString {
    /// Single-language plain text string.
    Plain(String),
    /// Locale-keyed text map (e.g. `{"zh-CN": "...", "en": "..."}`).
    ByLocale(BTreeMap<String, String>),
}

impl PipackLocalizedString {
    /// Resolves the best matching text for `locale` (exact match -> language prefix -> `en` -> `zh-CN` -> first entry).
    pub fn resolve(&self, locale: &str) -> Option<&str> {
        match self {
            Self::Plain(s) => {
                let trimmed = s.trim();
                (!trimmed.is_empty()).then_some(trimmed)
            }
            Self::ByLocale(map) => {
                if map.is_empty() {
                    return None;
                }
                let req = locale.trim();
                if let Some(exact) = map.get(req).map(String::as_str).map(str::trim)
                    && !exact.is_empty()
                {
                    return Some(exact);
                }
                let req_lower = req.to_ascii_lowercase();
                if let Some(ci) = map
                    .iter()
                    .find(|(k, _)| k.to_ascii_lowercase() == req_lower)
                    .map(|(_, v)| v.trim())
                    && !ci.is_empty()
                {
                    return Some(ci);
                }
                let prefix = req_lower.split(['-', '_']).next().unwrap_or("");
                if !prefix.is_empty()
                    && let Some(pref) = map
                        .iter()
                        .find(|(k, _)| {
                            k.to_ascii_lowercase()
                                .split(['-', '_'])
                                .next()
                                .is_some_and(|p| p == prefix)
                        })
                        .map(|(_, v)| v.trim())
                    && !pref.is_empty()
                {
                    return Some(pref);
                }
                for fallback_key in ["en", "zh-CN"] {
                    if let Some(val) = map.get(fallback_key).map(String::as_str).map(str::trim)
                        && !val.is_empty()
                    {
                        return Some(val);
                    }
                }
                map.values()
                    .map(String::as_str)
                    .map(str::trim)
                    .find(|v| !v.is_empty())
            }
        }
    }
}

/// Backdrop rendering mode declared by a `.pipack` theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PipackBackdropKind {
    /// Multi-plane depth-sorted interactive parallax layers (`2..=8` PNG/WebP planes).
    #[default]
    LayeredParallax,
    /// Hardware-accelerated 3D 6-face cubemap panorama (`panorama_0..5.png`).
    Panorama,
    /// Single high-resolution static wallpaper image with optional subtle parallax.
    StaticImage,
}

impl PipackBackdropKind {
    /// Canonical lowercase identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LayeredParallax => "layered_parallax",
            Self::Panorama => "panorama",
            Self::StaticImage => "static_image",
        }
    }

    /// Parses a backdrop kind string.
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "layered_parallax" => Some(Self::LayeredParallax),
            "panorama" => Some(Self::Panorama),
            "static_image" => Some(Self::StaticImage),
            _ => None,
        }
    }
}

/// Single parallax plane inside `pipack/theme.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PipackParallaxLayer {
    /// Stable layer identifier (e.g. `"sky"`, `"hills"`, `"frame"`).
    pub id: String,
    /// Path relative to `pipack/` (e.g. `"backdrop/layers/layer_1_sky.webp"`).
    pub file: String,
    /// Depth multiplier (`0.0` = locked, `1.0` = nearest foreground).
    #[serde(default = "default_layer_depth")]
    pub depth: f32,
    /// Layer opacity (`0.0..=1.0`, default `1.0`).
    #[serde(default = "default_layer_opacity")]
    pub opacity: f32,
}

const fn default_layer_depth() -> f32 {
    0.5
}

const fn default_layer_opacity() -> f32 {
    1.0
}

/// Multi-plane parallax configuration inside `pipack/theme.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PipackParallaxConfig {
    /// Maximum horizontal shift in logical points (`0..=48`, default `26`).
    #[serde(default = "default_max_shift_px")]
    pub max_shift_px: u32,
    /// Vertical displacement ratio relative to horizontal shift (`0.0..=1.0`, default `0.45`).
    #[serde(default = "default_vertical_ratio")]
    pub vertical_ratio: f32,
    /// Horizontal overscan margin in logical points (clamped to `>= max_shift_px + 4`).
    #[serde(default = "default_overscan_px")]
    pub overscan_px: u32,
    /// Vertical overscan margin in logical points.
    #[serde(default = "default_overscan_y_px")]
    pub overscan_y_px: u32,
    /// Depth-ordered parallax image layers (`2..=8`).
    #[serde(default)]
    pub layers: Vec<PipackParallaxLayer>,
}

const fn default_max_shift_px() -> u32 {
    26
}

const fn default_vertical_ratio() -> f32 {
    0.45
}

const fn default_overscan_px() -> u32 {
    30
}

const fn default_overscan_y_px() -> u32 {
    16
}

impl Default for PipackParallaxConfig {
    fn default() -> Self {
        Self {
            max_shift_px: default_max_shift_px(),
            vertical_ratio: default_vertical_ratio(),
            overscan_px: default_overscan_px(),
            overscan_y_px: default_overscan_y_px(),
            layers: Vec::new(),
        }
    }
}

/// 3D cubemap panorama settings inside `pipack/theme.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PipackPanoramaConfig {
    /// Directory relative to `pipack/` containing `panorama_0..5.png` (default `"backdrop/panorama"`).
    #[serde(default = "default_panorama_dir")]
    pub panorama_dir: String,
    /// Horizontal camera rotation speed multiplier (`0.0..=2.0`, default `1.0`).
    #[serde(default = "default_panorama_speed")]
    pub rotation_speed: f32,
    /// Real-time GPU mipmap blur intensity (`0.0..=1.0`, default `0.20`).
    #[serde(default = "default_panorama_blur")]
    pub blur: f32,
}

fn default_panorama_dir() -> String {
    "backdrop/panorama".to_owned()
}

const fn default_panorama_speed() -> f32 {
    1.0
}

const fn default_panorama_blur() -> f32 {
    0.20
}

impl Default for PipackPanoramaConfig {
    fn default() -> Self {
        Self {
            panorama_dir: default_panorama_dir(),
            rotation_speed: default_panorama_speed(),
            blur: default_panorama_blur(),
        }
    }
}

/// Static wallpaper configuration inside `pipack/theme.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PipackStaticImageConfig {
    /// Image path relative to `pipack/` (e.g. `"backdrop/wallpaper.webp"`).
    pub image_file: String,
    /// Optional subtle single-plane parallax depth (`0.0..=0.55`, default `0.35`).
    #[serde(default = "default_static_parallax_depth")]
    pub parallax_depth: f32,
}

const fn default_static_parallax_depth() -> f32 {
    0.35
}

/// Backdrop configuration block inside `pipack/theme.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PipackBackdropConfig {
    /// Backdrop rendering flavor.
    pub kind: PipackBackdropKind,
    /// Optional solid hex fallback color (`#RRGGBB`) rendered before textures load.
    #[serde(default)]
    pub fallback_color: Option<String>,
    /// Atmosphere vignette/scrim intensity (`0.20..=0.85`, default `0.45`).
    #[serde(default = "default_scrim_strength")]
    pub scrim_strength: f32,
    /// Multi-plane parallax configuration when `kind == LayeredParallax`.
    #[serde(default)]
    pub parallax: Option<PipackParallaxConfig>,
    /// 3D cubemap panorama configuration when `kind == Panorama`.
    #[serde(default)]
    pub panorama: Option<PipackPanoramaConfig>,
    /// Static image configuration when `kind == StaticImage`.
    #[serde(default)]
    pub static_image: Option<PipackStaticImageConfig>,
}

const fn default_scrim_strength() -> f32 {
    DEFAULT_PIPACK_SCRIM_STRENGTH
}

/// Custom floating HeroLogo configuration inside `pipack/theme.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PipackHeroConfig {
    /// Primary HeroLogo image path relative to `pipack/` (e.g. `"hero/logo.png"`).
    pub logo_file: String,
    /// Optional compact HeroLogo image path for Android landscape / short viewports.
    #[serde(default)]
    pub compact_logo_file: Option<String>,
    /// Maximum rendered width in logical points (clamped to `240..=720`, default `600`).
    #[serde(default = "default_hero_max_width")]
    pub max_width: u32,
    /// Optional left optical trim ratio (`0.0..=0.10`) for left-aligned hero compositions.
    #[serde(default)]
    pub optical_left_trim_ratio: f32,
    /// Optional localized subtitle/tagline rendered beneath the HeroLogo (clamped to 64 chars).
    #[serde(default)]
    pub tagline: Option<PipackLocalizedString>,
    /// Whether to display a compact version + loader badge beneath the HeroLogo.
    #[serde(default)]
    pub show_version_badge: bool,
}

const fn default_hero_max_width() -> u32 {
    600
}

/// Verified first-class HomePage layout presets safe across Desktop, Steam Deck, TV, and Android landscape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PipackHomeLayoutPreset {
    /// Default Bedrock layout: centered upper HeroLogo + centered 3-tier action stack + corner stats & 3D skin.
    #[default]
    ClassicBedrock,
    /// Left editorial column: left-aligned HeroLogo + action stack, leaving ~60% right stage for scenic artwork.
    EditorialLeft,
    /// Right showcase column: mirrored `EditorialLeft`, leaving ~60% left stage for scenic artwork.
    ShowcaseRight,
    /// Cinematic bottom dock: elevated centered HeroLogo + compact single-row bottom action dock.
    CinematicBottom,
}

impl PipackHomeLayoutPreset {
    /// Canonical lowercase identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ClassicBedrock => "classic_bedrock",
            Self::EditorialLeft => "editorial_left",
            Self::ShowcaseRight => "showcase_right",
            Self::CinematicBottom => "cinematic_bottom",
        }
    }

    /// Parses a layout preset string.
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "classic_bedrock" => Some(Self::ClassicBedrock),
            "editorial_left" => Some(Self::EditorialLeft),
            "showcase_right" => Some(Self::ShowcaseRight),
            "cinematic_bottom" => Some(Self::CinematicBottom),
            _ => None,
        }
    }
}

/// Horizontal HeroLogo alignment hint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PipackHeroAlign {
    /// Centered horizontally.
    #[default]
    Center,
    /// Left aligned.
    Left,
    /// Right aligned.
    Right,
}

impl PipackHeroAlign {
    /// Canonical lowercase identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Center => "center",
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    /// Parses a hero align string.
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "center" => Some(Self::Center),
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            _ => None,
        }
    }
}

/// Visibility mode for HomePage play-time / last-played statistics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PipackStatsVisibility {
    /// Full play-time + last-played block.
    #[default]
    Full,
    /// Compact single-line summary.
    Compact,
    /// Hidden to maximize backdrop showcase area.
    Hidden,
}

impl PipackStatsVisibility {
    /// Canonical lowercase identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Compact => "compact",
            Self::Hidden => "hidden",
        }
    }

    /// Parses a stats visibility string.
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "full" => Some(Self::Full),
            "compact" => Some(Self::Compact),
            "hidden" => Some(Self::Hidden),
            _ => None,
        }
    }
}

/// Visibility recommendation for the HomePage 3D skin showcase (still subordinate to user global toggle).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PipackSkin3dVisibility {
    /// Show the 3D skin showcase when enabled in user settings.
    #[default]
    Visible,
    /// Hide the 3D skin showcase to keep backdrop composition uncluttered.
    Hidden,
}

impl PipackSkin3dVisibility {
    /// Canonical lowercase identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Visible => "visible",
            Self::Hidden => "hidden",
        }
    }

    /// Parses a 3D skin visibility string.
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "visible" => Some(Self::Visible),
            "hidden" => Some(Self::Hidden),
            _ => None,
        }
    }
}

/// Validated `https://` external link button declared by a `.pipack` theme (max 2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PipackLinkItem {
    /// Localized button label.
    pub label: PipackLocalizedString,
    /// Strict `https://` target URL.
    pub url: String,
    /// Optional safe built-in OreIcon key (e.g. `"book-open"`, `"external-link"`).
    #[serde(default)]
    pub icon: Option<String>,
}

/// Declarative HomePage layout configuration block inside `pipack/theme.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PipackHomeLayoutConfig {
    /// First-class layout preset (`classic_bedrock` | `editorial_left` | `showcase_right` | `cinematic_bottom`).
    #[serde(default)]
    pub preset: PipackHomeLayoutPreset,
    /// Optional alignment override for HeroLogo (`center` | `left` | `right`).
    #[serde(default)]
    pub hero_align: Option<PipackHeroAlign>,
    /// Visibility mode for HomePage stats.
    #[serde(default)]
    pub stats_visibility: PipackStatsVisibility,
    /// Visibility suggestion for HomePage 3D player skin showcase.
    #[serde(default)]
    pub skin_3d_visibility: PipackSkin3dVisibility,
    /// Optional locale-keyed relative paths under `pipack/` for static modpack notes / changelog Markdown.
    #[serde(default)]
    pub notes_doc: Option<PipackLocalizedString>,
    /// Optional external `https://` links (maximum 2).
    #[serde(default)]
    pub links: Vec<PipackLinkItem>,
}

/// Optional original modpack background audio block inside `pipack/theme.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PipackAudioConfig {
    /// Audio file path relative to `pipack/` (`.ogg` / `.flac` / `.mp3` / `.wav`).
    pub bgm_file: String,
    /// Default volume gain multiplier (`0.0..=1.0`, default `0.65`).
    #[serde(default = "default_bgm_gain")]
    pub default_gain: f32,
}

const fn default_bgm_gain() -> f32 {
    0.65
}

/// Top-level `pipack/theme.json` declarative manifest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PipackThemeManifest {
    /// Must equal [`PIPACK_THEME_SCHEMA_VERSION`] (`1`).
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    /// Optional stable theme identifier.
    #[serde(default)]
    pub theme_id: Option<String>,
    /// Optional custom layered parallax, 3D panorama, or static backdrop.
    #[serde(default)]
    pub backdrop: Option<PipackBackdropConfig>,
    /// Optional custom floating HeroLogo configuration.
    #[serde(default)]
    pub hero: Option<PipackHeroConfig>,
    /// Optional HomePage layout preset and safe slot overrides.
    #[serde(default)]
    pub home_layout: Option<PipackHomeLayoutConfig>,
    /// Optional original modpack BGM track configuration.
    #[serde(default)]
    pub audio: Option<PipackAudioConfig>,
}

const fn default_schema_version() -> u32 {
    PIPACK_THEME_SCHEMA_VERSION
}

impl Default for PipackThemeManifest {
    fn default() -> Self {
        Self {
            schema_version: PIPACK_THEME_SCHEMA_VERSION,
            theme_id: None,
            backdrop: None,
            hero: None,
            home_layout: None,
            audio: None,
        }
    }
}

impl PipackThemeManifest {
    /// Clamps every numeric visual parameter into safe OreUI bounds so themes never break legibility or focus.
    pub fn sanitize_bounds(&mut self) {
        if let Some(ref mut backdrop) = self.backdrop {
            backdrop.scrim_strength = if backdrop.scrim_strength.is_finite() {
                backdrop
                    .scrim_strength
                    .clamp(MIN_PIPACK_SCRIM_STRENGTH, MAX_PIPACK_SCRIM_STRENGTH)
            } else {
                DEFAULT_PIPACK_SCRIM_STRENGTH
            };
            if let Some(ref mut parallax) = backdrop.parallax {
                parallax.max_shift_px = parallax.max_shift_px.min(48);
                parallax.vertical_ratio = if parallax.vertical_ratio.is_finite() {
                    parallax.vertical_ratio.clamp(0.0, 1.0)
                } else {
                    0.45
                };
                parallax.overscan_px = parallax.overscan_px.max(parallax.max_shift_px + 4).min(96);
                parallax.overscan_y_px = parallax.overscan_y_px.min(64);
                parallax.layers.truncate(MAX_PIPACK_PARALLAX_LAYERS);
                for layer in &mut parallax.layers {
                    layer.depth = if layer.depth.is_finite() {
                        layer.depth.clamp(0.0, 1.0)
                    } else {
                        0.5
                    };
                    layer.opacity = if layer.opacity.is_finite() {
                        layer.opacity.clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                }
                parallax.layers.sort_by(|a, b| {
                    a.depth
                        .partial_cmp(&b.depth)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
            }
            if let Some(ref mut panorama) = backdrop.panorama {
                panorama.rotation_speed = if panorama.rotation_speed.is_finite() {
                    panorama.rotation_speed.clamp(0.0, 2.0)
                } else {
                    1.0
                };
                panorama.blur = if panorama.blur.is_finite() {
                    panorama.blur.clamp(0.0, 1.0)
                } else {
                    0.20
                };
            }
            if let Some(ref mut static_img) = backdrop.static_image {
                static_img.parallax_depth = if static_img.parallax_depth.is_finite() {
                    static_img.parallax_depth.clamp(0.0, 0.55)
                } else {
                    0.35
                };
            }
        }

        if let Some(ref mut hero) = self.hero {
            hero.max_width = hero
                .max_width
                .clamp(MIN_PIPACK_HERO_MAX_WIDTH, MAX_PIPACK_HERO_MAX_WIDTH);
            hero.optical_left_trim_ratio = if hero.optical_left_trim_ratio.is_finite() {
                hero.optical_left_trim_ratio.clamp(0.0, 0.10)
            } else {
                0.0
            };
        }

        if let Some(ref mut layout) = self.home_layout {
            layout.links.truncate(MAX_PIPACK_HOME_LINKS);
        }

        if let Some(ref mut audio) = self.audio {
            audio.default_gain = if audio.default_gain.is_finite() {
                audio.default_gain.clamp(0.0, 1.0)
            } else {
                0.65
            };
        }
    }
}

/// Resolved single parallax plane with a verified local filesystem URI ready for TSX rendering.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedParallaxLayer {
    /// Layer identifier.
    pub id: String,
    /// Local `file://` URI pointing into `instances/<slug>/pipack/...`.
    pub file_uri: String,
    /// Clamped depth multiplier (`0.0..=1.0`).
    pub depth: f32,
    /// Clamped opacity (`0.0..=1.0`).
    pub opacity: f32,
}

/// Resolved instance-scoped `.pipack` backdrop payload ready for `BackdropStage`.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedInstanceBackdrop {
    /// Backdrop rendering kind.
    pub kind: PipackBackdropKind,
    /// Optional hex fallback color.
    pub fallback_color: Option<String>,
    /// Clamped scrim intensity (`0.20..=0.85`).
    pub scrim_strength: f32,
    /// Clamped parallax shift config & resolved layer URIs (`LayeredParallax`).
    pub max_shift_px: u32,
    /// Vertical displacement ratio.
    pub vertical_ratio: f32,
    /// Horizontal overscan in logical points.
    pub overscan_px: u32,
    /// Vertical overscan in logical points.
    pub overscan_y_px: u32,
    /// Ordered parallax layers (`LayeredParallax`).
    pub parallax_layers: Vec<ResolvedParallaxLayer>,
    /// Local directory containing `panorama_0..5.png` (`Panorama`).
    pub panorama_dir_path: Option<PathBuf>,
    /// Clamped panorama rotation speed (`0.0..=2.0`).
    pub panorama_rotation_speed: f32,
    /// Clamped panorama blur (`0.0..=1.0`).
    pub panorama_blur: f32,
    /// Local `file://` URI for static image wallpaper (`StaticImage`).
    pub static_image_uri: Option<String>,
    /// Clamped single-plane parallax depth for `StaticImage`.
    pub static_parallax_depth: f32,
}

/// Resolved instance-scoped custom HeroLogo payload with probed pixel dimensions for zero layout shift.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedInstanceHero {
    /// Local `file://` URI of the primary HeroLogo image.
    pub logo_uri: String,
    /// Probed intrinsic width in pixels (fallback `2100`).
    pub intrinsic_width: u32,
    /// Probed intrinsic height in pixels (fallback `351`).
    pub intrinsic_height: u32,
    /// Optional local `file://` URI of the compact HeroLogo for Android landscape.
    pub compact_logo_uri: Option<String>,
    /// Probed compact intrinsic width in pixels.
    pub compact_intrinsic_width: Option<u32>,
    /// Probed compact intrinsic height in pixels.
    pub compact_intrinsic_height: Option<u32>,
    /// Clamped max width in logical points.
    pub max_width: u32,
    /// Clamped left optical trim ratio.
    pub optical_left_trim_ratio: f32,
    /// Optional localized tagline string (already resolved for active locale).
    pub tagline: Option<String>,
    /// Whether to display the compact version + loader badge.
    pub show_version_badge: bool,
}

/// Resolved external `https://` link button for the HomePage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedThemeLink {
    /// Resolved button label for the active locale.
    pub label: String,
    /// Validated `https://` URL.
    pub url: String,
    /// Safe OreIcon key.
    pub icon: String,
}

/// Resolved HomePage layout payload ready for `HomePage`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedInstanceHomeLayout {
    /// First-class layout preset.
    pub preset: PipackHomeLayoutPreset,
    /// Resolved hero alignment.
    pub hero_align: PipackHeroAlign,
    /// Stats visibility mode.
    pub stats_visibility: PipackStatsVisibility,
    /// 3D skin showcase visibility suggestion.
    pub skin_3d_visibility: PipackSkin3dVisibility,
    /// Optional resolved static modpack notes/changelog Markdown text.
    pub notes_markdown: Option<String>,
    /// Validated external links (max 2).
    pub links: Vec<ResolvedThemeLink>,
}

/// Complete resolved `.pipack` runtime visual theme for the currently selected instance.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedInstanceTheme {
    /// Owning instance ID.
    pub instance_id: uuid::Uuid,
    /// Optional theme ID from `pipack/theme.json`.
    pub theme_id: Option<String>,
    /// Resolved backdrop override, if declared and valid.
    pub backdrop: Option<ResolvedInstanceBackdrop>,
    /// Resolved HeroLogo override, if declared and valid.
    pub hero: Option<ResolvedInstanceHero>,
    /// Resolved HomePage layout preset and slots, if declared.
    pub home_layout: Option<ResolvedInstanceHomeLayout>,
    /// Optional validated BGM file path under `instances/<slug>/pipack/`.
    pub bgm_file_path: Option<PathBuf>,
    /// Optional default BGM gain (`0.0..=1.0`).
    pub bgm_default_gain: Option<f32>,
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn localized_string_resolves_exact_prefix_and_fallback() {
        let mut map = BTreeMap::new();
        map.insert("zh-CN".to_owned(), "极寒边境".to_owned());
        map.insert("en".to_owned(), "Winter Frontier".to_owned());
        let loc = PipackLocalizedString::ByLocale(map);

        assert_eq!(loc.resolve("zh-CN"), Some("极寒边境"));
        assert_eq!(loc.resolve("zh-TW"), Some("极寒边境"));
        assert_eq!(loc.resolve("en-US"), Some("Winter Frontier"));
        assert_eq!(loc.resolve("fr-FR"), Some("Winter Frontier"));
    }

    #[test]
    fn sanitize_bounds_clamps_extreme_theme_values() {
        let mut theme = PipackThemeManifest {
            schema_version: 1,
            theme_id: Some("extreme".to_owned()),
            backdrop: Some(PipackBackdropConfig {
                kind: PipackBackdropKind::LayeredParallax,
                fallback_color: None,
                scrim_strength: 0.01,
                parallax: Some(PipackParallaxConfig {
                    max_shift_px: 200,
                    vertical_ratio: 5.0,
                    overscan_px: 2,
                    overscan_y_px: 200,
                    layers: vec![
                        PipackParallaxLayer {
                            id: "near".to_owned(),
                            file: "backdrop/layers/near.webp".to_owned(),
                            depth: 2.5,
                            opacity: 3.0,
                        },
                        PipackParallaxLayer {
                            id: "far".to_owned(),
                            file: "backdrop/layers/far.webp".to_owned(),
                            depth: -0.5,
                            opacity: -1.0,
                        },
                    ],
                }),
                panorama: None,
                static_image: None,
            }),
            hero: Some(PipackHeroConfig {
                logo_file: "hero/logo.png".to_owned(),
                compact_logo_file: None,
                max_width: 9999,
                optical_left_trim_ratio: 0.8,
                tagline: None,
                show_version_badge: true,
            }),
            home_layout: Some(PipackHomeLayoutConfig {
                preset: PipackHomeLayoutPreset::EditorialLeft,
                hero_align: Some(PipackHeroAlign::Left),
                stats_visibility: PipackStatsVisibility::Compact,
                skin_3d_visibility: PipackSkin3dVisibility::Visible,
                notes_doc: None,
                links: vec![
                    PipackLinkItem {
                        label: PipackLocalizedString::Plain("1".to_owned()),
                        url: "https://a.example".to_owned(),
                        icon: None,
                    },
                    PipackLinkItem {
                        label: PipackLocalizedString::Plain("2".to_owned()),
                        url: "https://b.example".to_owned(),
                        icon: None,
                    },
                    PipackLinkItem {
                        label: PipackLocalizedString::Plain("3".to_owned()),
                        url: "https://c.example".to_owned(),
                        icon: None,
                    },
                ],
            }),
            audio: None,
        };

        theme.sanitize_bounds();

        let bd = theme.backdrop.as_ref().expect("backdrop present");
        assert!((bd.scrim_strength - MIN_PIPACK_SCRIM_STRENGTH).abs() < 1e-6);
        let px = bd.parallax.as_ref().expect("parallax present");
        assert_eq!(px.max_shift_px, 48);
        assert!(px.overscan_px >= px.max_shift_px + 4);
        assert_eq!(px.layers[0].id, "far");
        assert_eq!(px.layers[0].depth, 0.0);
        assert_eq!(px.layers[1].depth, 1.0);

        let hero = theme.hero.as_ref().expect("hero present");
        assert_eq!(hero.max_width, MAX_PIPACK_HERO_MAX_WIDTH);
        assert!((hero.optical_left_trim_ratio - 0.10).abs() < 1e-6);

        let layout = theme.home_layout.as_ref().expect("layout present");
        assert_eq!(layout.links.len(), MAX_PIPACK_HOME_LINKS);
    }
}
