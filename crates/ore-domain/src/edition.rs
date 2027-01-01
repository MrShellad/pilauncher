//! Edition-isolated configuration models keeping Java Edition and future
//! Bedrock Edition concerns strictly separated.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Supported Minecraft editions. MVP implements [`GameEdition::Java`];
/// [`GameEdition::Bedrock`] is reserved to enforce multi-edition decoupling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameEdition {
    /// Minecraft: Java Edition.
    Java,
    /// Minecraft: Bedrock Edition (Post-MVP slot).
    Bedrock,
}

impl GameEdition {
    /// Stable lowercase identifier for SQLite and DTO serialization.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Java => "java",
            Self::Bedrock => "bedrock",
        }
    }
}

/// Mod loader classification. MVP launches [`ModLoaderKind::Vanilla`]; loader
/// variants are reserved in schema and domain models for Post-MVP evolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ModLoaderKind {
    /// Unmodified official Minecraft release.
    #[default]
    Vanilla,
    /// Fabric Loader (Post-MVP).
    Fabric,
    /// NeoForge Loader (Post-MVP).
    NeoForge,
    /// Legacy Forge Loader (Post-MVP).
    Forge,
    /// Quilt Loader (Post-MVP).
    Quilt,
}

impl ModLoaderKind {
    /// Stable lowercase identifier for SQLite and DTO serialization.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Vanilla => "vanilla",
            Self::Fabric => "fabric",
            Self::NeoForge => "neoforge",
            Self::Forge => "forge",
            Self::Quilt => "quilt",
        }
    }

    /// Parses a case-insensitive loader identifier (`"vanilla"`, `"neoforge"`, `"fabric"`, `"forge"`, `"quilt"`).
    pub fn parse_str(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "vanilla" => Some(Self::Vanilla),
            "fabric" => Some(Self::Fabric),
            "neoforge" => Some(Self::NeoForge),
            "forge" => Some(Self::Forge),
            "quilt" => Some(Self::Quilt),
            _ => None,
        }
    }
}

/// Edition-specific instance configuration stored inside [`crate::Instance`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "edition", rename_all = "snake_case")]
pub enum EditionInstanceConfig {
    /// Java Edition runtime configuration.
    Java(JavaInstanceConfig),
    /// Bedrock Edition runtime configuration (Post-MVP).
    Bedrock(BedrockInstanceConfig),
}

impl EditionInstanceConfig {
    /// Returns the matching [`GameEdition`] tag for this configuration.
    pub fn edition(&self) -> GameEdition {
        match self {
            Self::Java(_) => GameEdition::Java,
            Self::Bedrock(_) => GameEdition::Bedrock,
        }
    }
}

/// Built-in default Android OpenGL-to-GLES 3.2 renderer identifier (MobileGlues).
pub const ANDROID_RENDERER_MOBILEGLUES: &str = "mobileglues";

/// Built-in legacy Android OpenGL fallback renderer identifier (GL4ES for MC 1.7.10–1.16.5).
pub const ANDROID_RENDERER_GL4ES: &str = "gl4es";

/// Minimum supported Android render resolution scale percentage (`50%`).
pub const MIN_ANDROID_RESOLUTION_SCALE_PCT: u8 = 50;

/// Maximum supported Android render resolution scale percentage (`100%`).
pub const MAX_ANDROID_RESOLUTION_SCALE_PCT: u8 = 100;

/// Default Android render resolution scale percentage (`100%`).
pub const DEFAULT_ANDROID_RESOLUTION_SCALE_PCT: u8 = 100;

/// Clamps an Android resolution scale percentage into `50..=100`.
pub const fn clamp_android_resolution_scale_pct(pct: u8) -> u8 {
    if pct < MIN_ANDROID_RESOLUTION_SCALE_PCT {
        MIN_ANDROID_RESOLUTION_SCALE_PCT
    } else if pct > MAX_ANDROID_RESOLUTION_SCALE_PCT {
        MAX_ANDROID_RESOLUTION_SCALE_PCT
    } else {
        pct
    }
}

/// Identifier of an Android OpenGL-to-GLES renderer (built-in `"mobileglues"` / `"gl4es"`,
/// or an external APK plugin renderer identifier).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AndroidRendererId(String);

impl AndroidRendererId {
    /// Default primary renderer (`"mobileglues"`).
    pub fn mobileglues() -> Self {
        Self(ANDROID_RENDERER_MOBILEGLUES.to_owned())
    }

    /// Legacy fallback renderer (`"gl4es"`).
    pub fn gl4es() -> Self {
        Self(ANDROID_RENDERER_GL4ES.to_owned())
    }

    /// Parses and normalizes a renderer identifier, rejecting empty or whitespace-containing IDs.
    pub fn parse_str(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.len() > 128 || trimmed.chars().any(char::is_whitespace) {
            return None;
        }
        let lower = trimmed.to_ascii_lowercase();
        match lower.as_str() {
            ANDROID_RENDERER_MOBILEGLUES | "mg" => Some(Self::mobileglues()),
            ANDROID_RENDERER_GL4ES | "holy_gl4es" => Some(Self::gl4es()),
            _ => Some(Self(trimmed.to_owned())),
        }
    }

    /// Returns the raw identifier string.
    pub fn as_str(&self) -> &str {
        if self.0.trim().is_empty() {
            ANDROID_RENDERER_MOBILEGLUES
        } else {
            self.0.as_str()
        }
    }

    /// Returns `true` when this identifier refers to one of the bundled renderers.
    pub fn is_builtin(&self) -> bool {
        matches!(
            self.as_str(),
            ANDROID_RENDERER_MOBILEGLUES | ANDROID_RENDERER_GL4ES
        )
    }
}

impl Default for AndroidRendererId {
    fn default() -> Self {
        Self::mobileglues()
    }
}

/// In-game Android touchscreen control strategy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AndroidTouchControlMode {
    /// Automatically prefer `TouchController` Proxy when installed, else use built-in virtual overlay.
    #[default]
    Auto,
    /// Always use OreLauncher's built-in OreUI virtual button/joystick overlay.
    VirtualOverlay,
    /// Prefer `TouchController` Proxy native multi-touch forwarding.
    TouchController,
}

impl AndroidTouchControlMode {
    /// Canonical lowercase identifier for JSON and bridge DTOs.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::VirtualOverlay => "virtual_overlay",
            Self::TouchController => "touch_controller",
        }
    }

    /// Parses a touch control mode identifier.
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "virtual_overlay" | "overlay" => Some(Self::VirtualOverlay),
            "touch_controller" | "touchcontroller" => Some(Self::TouchController),
            _ => None,
        }
    }
}

/// In-game Android physical gamepad input routing mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AndroidGamepadInGameMode {
    /// Automatically pick native GLFW gamepad passthrough when supported, else keyboard/mouse emulation.
    #[default]
    Auto,
    /// Zero-mod controller-to-GLFW keyboard & mouse emulation (works with pure Vanilla).
    KeyboardMouseEmulation,
    /// Native GLFW gamepad state passthrough (for Controlify / MidnightControls modpacks).
    NativeGamepad,
}

impl AndroidGamepadInGameMode {
    /// Canonical lowercase identifier for JSON and bridge DTOs.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::KeyboardMouseEmulation => "keyboard_mouse_emulation",
            Self::NativeGamepad => "native_gamepad",
        }
    }

    /// Parses an Android in-game gamepad mode identifier.
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "keyboard_mouse_emulation" | "kb_mouse" | "emulation" => {
                Some(Self::KeyboardMouseEmulation)
            }
            "native_gamepad" | "native" => Some(Self::NativeGamepad),
            _ => None,
        }
    }
}

/// Global Android Java runtime & control defaults stored under [`crate::JavaSettings`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AndroidRuntimeDefaults {
    /// Default OpenGL-to-GLES renderer (`"mobileglues"`, `"gl4es"`, or plugin ID).
    pub renderer_id: AndroidRendererId,
    /// Default surface resolution scale percentage (`50..=100`, default `100`).
    pub resolution_scale_pct: u8,
    /// Default in-game touchscreen control mode.
    pub touch_control_mode: AndroidTouchControlMode,
    /// Default in-game physical gamepad routing mode.
    pub gamepad_in_game_mode: AndroidGamepadInGameMode,
}

impl Default for AndroidRuntimeDefaults {
    fn default() -> Self {
        Self {
            renderer_id: AndroidRendererId::default(),
            resolution_scale_pct: DEFAULT_ANDROID_RESOLUTION_SCALE_PCT,
            touch_control_mode: AndroidTouchControlMode::default(),
            gamepad_in_game_mode: AndroidGamepadInGameMode::default(),
        }
    }
}

impl AndroidRuntimeDefaults {
    /// Returns [`Self::resolution_scale_pct`] clamped safely into `50..=100`.
    pub const fn clamped_resolution_scale_pct(&self) -> u8 {
        clamp_android_resolution_scale_pct(self.resolution_scale_pct)
    }
}

/// Per-instance Android runtime & control overrides nested inside [`JavaInstanceConfig`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AndroidInstanceOverride {
    /// Optional per-instance renderer override (`None` inherits global Android default).
    pub renderer_id: Option<AndroidRendererId>,
    /// Optional per-instance resolution scale percentage (`50..=100`).
    pub resolution_scale_pct: Option<u8>,
    /// Optional per-instance touch control mode override.
    pub touch_control_mode: Option<AndroidTouchControlMode>,
    /// Optional per-instance in-game gamepad mode override.
    pub gamepad_in_game_mode: Option<AndroidGamepadInGameMode>,
}

impl AndroidInstanceOverride {
    /// Returns `true` when every override field is `None`.
    pub const fn is_empty(&self) -> bool {
        self.renderer_id.is_none()
            && self.resolution_scale_pct.is_none()
            && self.touch_control_mode.is_none()
            && self.gamepad_in_game_mode.is_none()
    }
}

/// Effective Android launch configuration after merging global defaults and instance overrides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedAndroidLaunchConfig {
    /// Effective renderer identifier.
    pub renderer_id: AndroidRendererId,
    /// Effective resolution scale percentage clamped to `50..=100`.
    pub resolution_scale_pct: u8,
    /// Effective touchscreen control mode.
    pub touch_control_mode: AndroidTouchControlMode,
    /// Effective in-game physical gamepad mode.
    pub gamepad_in_game_mode: AndroidGamepadInGameMode,
}

impl ResolvedAndroidLaunchConfig {
    /// Resolves effective Android launch preferences by overlaying `override_cfg` onto `defaults`.
    pub fn resolve(
        defaults: &AndroidRuntimeDefaults,
        override_cfg: Option<&AndroidInstanceOverride>,
    ) -> Self {
        let renderer_id = override_cfg
            .and_then(|o| o.renderer_id.clone())
            .unwrap_or_else(|| defaults.renderer_id.clone());
        let resolution_scale_pct = clamp_android_resolution_scale_pct(
            override_cfg
                .and_then(|o| o.resolution_scale_pct)
                .unwrap_or(defaults.resolution_scale_pct),
        );
        let touch_control_mode = override_cfg
            .and_then(|o| o.touch_control_mode)
            .unwrap_or(defaults.touch_control_mode);
        let gamepad_in_game_mode = override_cfg
            .and_then(|o| o.gamepad_in_game_mode)
            .unwrap_or(defaults.gamepad_in_game_mode);
        Self {
            renderer_id,
            resolution_scale_pct,
            touch_control_mode,
            gamepad_in_game_mode,
        }
    }
}

/// Java Edition per-instance launch overrides.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct JavaInstanceConfig {
    /// Optional minimum JVM heap in MiB (`-Xms`).
    pub memory_min_mb: Option<u32>,
    /// Optional maximum JVM heap in MiB (`-Xmx`).
    pub memory_max_mb: Option<u32>,
    /// Optional per-instance Java executable override.
    pub java_override_path: Option<PathBuf>,
    /// Additional user-supplied JVM flags.
    pub extra_jvm_args: Vec<String>,
    /// Additional user-supplied Minecraft game arguments.
    pub extra_game_args: Vec<String>,
    /// Optional initial game window width in pixels.
    pub window_width: Option<u32>,
    /// Optional initial game window height in pixels.
    pub window_height: Option<u32>,
    /// Optional fullscreen launch toggle.
    pub fullscreen: Option<bool>,
    /// Custom environment variables (e.g., `DRI_PRIME=1` on Linux/Steam Deck).
    pub env_vars: BTreeMap<String, String>,
    /// Optional command wrapper (e.g., `gamemoderun` or `mangohud` on SteamOS).
    pub wrapper_command: Option<String>,
    /// Optional Android-only renderer, resolution scale, and control overrides.
    pub android_override: Option<AndroidInstanceOverride>,
}

/// Bedrock Edition per-instance configuration placeholder (Post-MVP).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BedrockInstanceConfig {
    /// Reserved note/target platform profile for future Bedrock adapters.
    pub profile_tag: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_renderer_and_control_enums_round_trip_and_clamp() {
        assert_eq!(
            AndroidRendererId::default().as_str(),
            ANDROID_RENDERER_MOBILEGLUES
        );
        assert!(AndroidRendererId::mobileglues().is_builtin());
        assert!(AndroidRendererId::gl4es().is_builtin());
        assert_eq!(
            AndroidRendererId::parse_str("  MG "),
            Some(AndroidRendererId::mobileglues())
        );
        assert_eq!(
            AndroidRendererId::parse_str("gl4es"),
            Some(AndroidRendererId::gl4es())
        );
        let plugin = AndroidRendererId::parse_str("plugin:org.example.zink");
        assert!(plugin.is_some());
        if let Some(p) = plugin {
            assert!(!p.is_builtin());
            assert_eq!(p.as_str(), "plugin:org.example.zink");
        }
        assert!(AndroidRendererId::parse_str("   ").is_none());
        assert!(AndroidRendererId::parse_str("bad id").is_none());

        for mode in [
            AndroidTouchControlMode::Auto,
            AndroidTouchControlMode::VirtualOverlay,
            AndroidTouchControlMode::TouchController,
        ] {
            assert_eq!(
                AndroidTouchControlMode::parse_str(mode.as_str()),
                Some(mode)
            );
        }

        for mode in [
            AndroidGamepadInGameMode::Auto,
            AndroidGamepadInGameMode::KeyboardMouseEmulation,
            AndroidGamepadInGameMode::NativeGamepad,
        ] {
            assert_eq!(
                AndroidGamepadInGameMode::parse_str(mode.as_str()),
                Some(mode)
            );
        }

        assert_eq!(clamp_android_resolution_scale_pct(10), 50);
        assert_eq!(clamp_android_resolution_scale_pct(75), 75);
        assert_eq!(clamp_android_resolution_scale_pct(150), 100);

        let defaults = AndroidRuntimeDefaults::default();
        let ov = AndroidInstanceOverride {
            renderer_id: Some(AndroidRendererId::gl4es()),
            resolution_scale_pct: Some(30),
            touch_control_mode: Some(AndroidTouchControlMode::TouchController),
            gamepad_in_game_mode: Some(AndroidGamepadInGameMode::NativeGamepad),
        };
        let resolved = ResolvedAndroidLaunchConfig::resolve(&defaults, Some(&ov));
        assert_eq!(resolved.renderer_id, AndroidRendererId::gl4es());
        assert_eq!(resolved.resolution_scale_pct, 50);
        assert_eq!(
            resolved.touch_control_mode,
            AndroidTouchControlMode::TouchController
        );
        assert_eq!(
            resolved.gamepad_in_game_mode,
            AndroidGamepadInGameMode::NativeGamepad
        );
    }
}
