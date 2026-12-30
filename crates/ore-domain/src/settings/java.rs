//! Global Java runtime defaults, GC presets, launch hooks, and JVM/env parsing.
//!
//! Default game launch hooks (`LaunchHooks`) and `KEY=VALUE` environment variable
//! semantics are adapted from Modrinth App (`packages/app-lib/src/state/settings.rs`,
//! licensed under GNU GPL v3.0-only).

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::edition::AndroidRuntimeDefaults;

/// Default JVM garbage collector preset for Minecraft Java Edition launches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GcPreset {
    /// Use Minecraft / JVM default garbage collector without extra GC flags.
    #[default]
    Default,
    /// Tuned G1GC flags suitable for most Vanilla and modded Java 17/21 instances.
    G1gc,
    /// Generational ZGC flags for low-latency pauses on Java 21+ with ample RAM.
    Zgc,
}

impl GcPreset {
    /// Returns the canonical lowercase identifier stored in JSON and sent to UI.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::G1gc => "g1gc",
            Self::Zgc => "zgc",
        }
    }

    /// Parses a preset string (`"default"`, `"g1gc"`, `"zgc"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "default" => Some(Self::Default),
            "g1gc" => Some(Self::G1gc),
            "zgc" => Some(Self::Zgc),
            _ => None,
        }
    }

    /// Returns recommended JVM flags emitted by this GC preset at launch time.
    pub const fn jvm_flags(self) -> &'static [&'static str] {
        match self {
            Self::Default => &[],
            Self::G1gc => &[
                "-XX:+UseG1GC",
                "-XX:+ParallelRefProcEnabled",
                "-XX:MaxGCPauseMillis=200",
                "-XX:+UnlockExperimentalVMOptions",
                "-XX:G1NewSizePercent=20",
                "-XX:G1ReservePercent=20",
                "-XX:G1HeapRegionSize=32M",
            ],
            Self::Zgc => &["-XX:+UseZGC", "-XX:+ZGenerational"],
        }
    }
}

/// Default process lifecycle hooks executed around a Minecraft launch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct LaunchHooks {
    /// Command executed before starting the game process.
    pub pre_launch: Option<String>,
    /// Wrapper command prepended to the game launch command (e.g. `gamemoderun`).
    pub wrapper: Option<String>,
    /// Command executed after the game process exits.
    pub post_exit: Option<String>,
}

/// Parses whitespace-separated JVM arguments into owned argument tokens.
pub fn parse_jvm_args(raw: &str) -> Vec<String> {
    raw.split_whitespace().map(str::to_owned).collect()
}

/// Parses multi-line (`KEY=VALUE` per line) or whitespace-separated `KEY=VALUE`
/// environment variable text into ordered key-value pairs, skipping blank or comment lines.
pub fn parse_env_vars(raw: &str) -> Vec<(String, String)> {
    let mut vars = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = trimmed.split_once('=') {
            let key = key.trim();
            if !key.is_empty() && !key.chars().any(char::is_whitespace) {
                vars.push((key.to_owned(), value.trim().to_owned()));
            }
        }
    }
    vars
}

/// Formats ordered `(KEY, VALUE)` environment variables into newline-separated text.
pub fn format_env_vars(vars: &[(String, String)]) -> String {
    vars.iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Global Java runtime and default game launch configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct JavaSettings {
    /// Default minimum heap allocation in MiB (`-Xms`).
    pub default_memory_min_mb: u32,
    /// Default maximum heap allocation in MiB (`-Xmx`).
    pub default_memory_max_mb: u32,
    /// Optional legacy global override Java binary path.
    pub default_java_path: Option<PathBuf>,
    /// Per-major Java runtime path overrides (e.g. `8`, `17`, `21`, `25`).
    #[serde(default)]
    pub java_paths_by_major: BTreeMap<u32, PathBuf>,
    /// Automatically download missing managed JREs when needed.
    pub auto_download_jre: bool,
    /// Default JVM garbage collector preset.
    #[serde(default)]
    pub default_gc_preset: GcPreset,
    /// Default extra JVM arguments inherited by instances following global settings.
    #[serde(default)]
    pub default_jvm_args: Vec<String>,
    /// Default custom environment variables (`KEY=VALUE` pairs) passed to the game process.
    #[serde(default)]
    pub default_env_vars: Vec<(String, String)>,
    /// Default process lifecycle hooks (`pre_launch`, `wrapper`, `post_exit`).
    #[serde(default)]
    pub default_hooks: LaunchHooks,
    /// Default fullscreen launch preference.
    #[serde(default)]
    pub default_fullscreen: bool,
    /// Optional default game window width in pixels (`None` = Minecraft default).
    #[serde(default)]
    pub default_window_width: Option<u32>,
    /// Optional default game window height in pixels (`None` = Minecraft default).
    #[serde(default)]
    pub default_window_height: Option<u32>,
    /// Enable Feral GameMode (`gamemoderun`) on Linux / Steam Deck.
    #[serde(default)]
    pub enable_gamemode: bool,
    /// Enable MangoHud (`mangohud`) performance overlay on Linux / Steam Deck.
    #[serde(default)]
    pub enable_mangohud: bool,
    /// Android Java runtime renderer, resolution scale, and in-game control defaults.
    #[serde(default)]
    pub android: AndroidRuntimeDefaults,
}

impl Default for JavaSettings {
    fn default() -> Self {
        Self {
            default_memory_min_mb: 512,
            default_memory_max_mb: 4096,
            default_java_path: None,
            java_paths_by_major: BTreeMap::new(),
            auto_download_jre: true,
            default_gc_preset: GcPreset::Default,
            default_jvm_args: Vec::new(),
            default_env_vars: Vec::new(),
            default_hooks: LaunchHooks::default(),
            default_fullscreen: false,
            default_window_width: None,
            default_window_height: None,
            enable_gamemode: false,
            enable_mangohud: false,
            android: AndroidRuntimeDefaults::default(),
        }
    }
}

impl JavaSettings {
    /// Resets default game launch parameters (memory, window, GC, JVM args, env vars,
    /// hooks, Linux performance toggles, Android runtime defaults) back to safe defaults
    /// while preserving bound Java paths.
    pub fn reset_game_defaults(&mut self) {
        let defaults = Self::default();
        self.default_memory_min_mb = defaults.default_memory_min_mb;
        self.default_memory_max_mb = defaults.default_memory_max_mb;
        self.default_gc_preset = defaults.default_gc_preset;
        self.default_jvm_args = defaults.default_jvm_args;
        self.default_env_vars = defaults.default_env_vars;
        self.default_hooks = defaults.default_hooks;
        self.default_fullscreen = defaults.default_fullscreen;
        self.default_window_width = defaults.default_window_width;
        self.default_window_height = defaults.default_window_height;
        self.enable_gamemode = defaults.enable_gamemode;
        self.enable_mangohud = defaults.enable_mangohud;
        self.android = defaults.android;
    }
}
