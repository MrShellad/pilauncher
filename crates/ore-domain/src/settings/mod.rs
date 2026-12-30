//! Global launcher settings and multi-modal input/gamepad semantics.
//!
//! Default game launch hooks (`LaunchHooks`) and `KEY=VALUE` environment variable
//! semantics are adapted from Modrinth App (`packages/app-lib/src/state/settings.rs`,
//! licensed under GNU GPL v3.0-only).

mod appearance;
mod download;
mod general;
mod input;
mod java;

#[cfg(test)]
mod tests;

pub use appearance::{AppearanceSettings, BigScreenMode, ThemeMode, UiFontPreset};
pub use download::{
    DownloadSettings, MAX_CONCURRENT_WRITES, MAX_DOWNLOAD_CONCURRENCY, MIN_CONCURRENT_WRITES,
    MIN_DOWNLOAD_CONCURRENCY, MirrorSourceMode, ProxyMode,
};
pub use general::{
    ALLOWED_LOG_RETENTION_DAYS, AfterLaunchAction, DEFAULT_LOG_RETENTION_DAYS, DefaultStartPage,
    DiagnosticsSettings, GeneralSettings, InstancesSortMode, InstancesViewMode, LogLevel,
};
pub use input::{
    DEFAULT_STICK_DEADZONE_PCT, DirectionRepeatSpeed, GamepadButtonLayout, GamepadGlyphStyle,
    InputLegendMode, InputModality, InputRoutingMode, InputSettings, MAX_STICK_DEADZONE_PCT,
    MIN_STICK_DEADZONE_PCT, NavAction, SteamOsEnvironment,
};
pub use java::{
    GcPreset, JavaSettings, LaunchHooks, format_env_vars, parse_env_vars, parse_jvm_args,
};

use serde::{Deserialize, Serialize};

use crate::audio::AudioSettings;

/// Aggregated application settings persisted in `settings.json` (cached in memory).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AppSettings {
    /// General launcher startup, version filtering, and crash feedback behavior.
    pub general: GeneralSettings,
    /// Appearance, scale, and accessibility preferences.
    pub appearance: AppearanceSettings,
    /// Launcher background music configuration and consent state.
    pub audio: AudioSettings,
    /// Network and download preferences.
    pub download: DownloadSettings,
    /// Global Java runtime defaults.
    pub java: JavaSettings,
    /// Gamepad and handheld input preferences.
    pub input: InputSettings,
    /// Logging, retention policy, and Alpha developer preferences.
    pub diagnostics: DiagnosticsSettings,
}
