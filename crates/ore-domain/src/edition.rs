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

/// Java Edition per-instance launch overrides.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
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
}

/// Bedrock Edition per-instance configuration placeholder (Post-MVP).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BedrockInstanceConfig {
    /// Reserved note/target platform profile for future Bedrock adapters.
    pub profile_tag: Option<String>,
}
