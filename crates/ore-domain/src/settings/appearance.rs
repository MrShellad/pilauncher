//! Visual, accessibility, font, scale, and backdrop appearance settings.

use serde::{Deserialize, Serialize};

use crate::backdrop::BackdropSettings;

/// Application color theme preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    /// Follow host operating system preference.
    System,
    /// Minecraft Bedrock Ore UI default dark palette.
    #[default]
    Dark,
    /// Light Ore UI palette.
    Light,
}

impl ThemeMode {
    /// Returns the canonical lowercase identifier stored in JSON and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    /// Parses a theme mode string (`"system"`, `"dark"`, `"light"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "system" => Some(Self::System),
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }
}

/// Big-screen / TV / Steam Deck layout override mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BigScreenMode {
    /// Automatically detect SteamOS/Gamescope or large viewport.
    #[default]
    Auto,
    /// Always enable 10-foot big-screen scaling and safe-area margins.
    AlwaysOn,
    /// Keep standard desktop/handheld density.
    Off,
}

impl BigScreenMode {
    /// Returns the canonical lowercase identifier stored in JSON and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::AlwaysOn => "always_on",
            Self::Off => "off",
        }
    }

    /// Parses a big-screen mode string (`"auto"`, `"always_on"`, `"off"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "always_on" => Some(Self::AlwaysOn),
            "off" => Some(Self::Off),
            _ => None,
        }
    }
}

/// Global UI font family preset for OreLauncher.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UiFontPreset {
    /// Native host operating system UI font (`system-ui`).
    #[default]
    System,
    /// Bundled SIL OFL Fusion Pixel 12px Proportional font for authentic Minecraft styling.
    Pixel,
    /// Bundled OPPO Sans 4.0 font (`ui/assets/fonts/OPPOSans4.ttf`).
    Oppo,
}

impl UiFontPreset {
    /// Returns the canonical lowercase identifier stored in JSON and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Pixel => "pixel",
            Self::Oppo => "oppo",
        }
    }

    /// Parses a UI font preset string (`"system"`, `"pixel"`, `"oppo"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "system" => Some(Self::System),
            "pixel" => Some(Self::Pixel),
            "oppo" => Some(Self::Oppo),
            _ => None,
        }
    }
}

/// Visual and accessibility preferences mapped to `nsh-oreui` `HostSignals`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceSettings {
    /// Language tag (e.g., `"system"`, `"zh-CN"`, `"en"`).
    pub locale: String,
    /// Theme preference.
    pub theme: ThemeMode,
    /// High-contrast accessibility toggle.
    pub high_contrast: bool,
    /// Reduced-motion accessibility toggle.
    pub reduced_motion: bool,
    /// Global Ore UI scale multiplier (`0.75..=2.0`, default `1.0`).
    pub ui_scale: f32,
    /// Big-screen / handheld mode preference.
    pub big_screen_mode: BigScreenMode,
    /// Global UI font preset (`system` | `pixel` | `oppo`).
    pub ui_font_preset: UiFontPreset,
    /// Whether to render the hardware-accelerated 3D player skin showcase on HomePage.
    pub show_home_skin_3d: bool,
    /// Whether instances imported from `.pipack` may apply their bundled backdrop, HeroLogo, and HomePage layout.
    pub allow_instance_pack_theme: bool,
    /// Layered backdrop, parallax, and Minecraft 3D panorama configuration.
    pub backdrop: BackdropSettings,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            locale: "system".to_owned(),
            theme: ThemeMode::Dark,
            high_contrast: false,
            reduced_motion: false,
            ui_scale: 1.0,
            big_screen_mode: BigScreenMode::Auto,
            ui_font_preset: UiFontPreset::System,
            show_home_skin_3d: true,
            allow_instance_pack_theme: true,
            backdrop: BackdropSettings::default(),
        }
    }
}
