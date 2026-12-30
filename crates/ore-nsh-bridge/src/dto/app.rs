//! Type-safe `JsObject` DTOs for `app`.

use nsh_core::prelude::*;
use ore_domain::{HostMemoryBudget, LocalizedText};

/// Runtime host and platform environment summary exposed to TSX on startup.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct PlatformSummaryDto {
    /// Semantic launcher version.
    pub version: String,
    /// Host operating system (`"windows"`, `"linux"`, `"macos"`, `"android"`).
    pub os: String,
    /// Host CPU architecture (`"x86_64"`, `"aarch64"`, ...).
    pub arch: String,
    /// Whether SteamOS / Steam Deck / Gamescope was detected.
    pub is_steam_deck: bool,
    /// Whether the launcher is running inside SteamOS Gaming Mode's Gamescope compositor.
    pub is_gamescope_session: bool,
    /// Whether an Azure App Client ID (`ORE_MSA_CLIENT_ID`) is configured.
    pub msa_client_configured: bool,
    /// Whether `ORE_FORCE_ONBOARDING` explicitly requested showing the onboarding flow on launch.
    pub force_onboarding: bool,
}

/// Live host physical memory snapshot and occupancy-aware safe JVM allocation bounds (MiB).
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct HostMemoryBudgetDto {
    /// Actual installed physical RAM reported by the host OS (MiB).
    pub total_mb: u32,
    /// Currently available physical RAM reported by the host OS (MiB).
    pub available_mb: u32,
    /// Currently occupied physical RAM (`total_mb - available_mb`, MiB).
    pub used_mb: u32,
    /// Memory reserved for OS, GPU, OreLauncher, and current background occupancy (MiB).
    pub reserved_mb: u32,
    /// Minimum selectable `-Xmx` slider bound (MiB).
    pub min_allocatable_mb: u32,
    /// Safe maximum selectable `-Xmx` slider bound snapped to `step_mb` (MiB).
    pub max_allocatable_mb: u32,
    /// Clean step increment for `-Xmx` sliders (MiB).
    pub step_mb: u32,
    /// Safe maximum selectable `-Xms` slider bound (MiB, `<= 4096`).
    pub min_heap_ceiling_mb: u32,
    /// Recommended default `-Xmx` allocation on this host (MiB).
    pub recommended_mb: u32,
}

impl From<HostMemoryBudget> for HostMemoryBudgetDto {
    fn from(value: HostMemoryBudget) -> Self {
        Self {
            total_mb: value.total_mb,
            available_mb: value.available_mb,
            used_mb: value.used_mb,
            reserved_mb: value.reserved_mb,
            min_allocatable_mb: value.min_allocatable_mb,
            max_allocatable_mb: value.max_allocatable_mb,
            step_mb: value.step_mb,
            min_heap_ceiling_mb: value.min_heap_ceiling_mb,
            recommended_mb: value.recommended_mb,
        }
    }
}

/// Batched native input snapshot returned by `LauncherInput.pollState()`.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InputPollStateDto {
    /// Last active modality (`"keyboard_mouse"` | `"gamepad"` | `"touch"`).
    pub modality: String,
    /// Active gamepad glyph style (`"xbox"` | `"steam_deck"` | `"playstation"` | `"nintendo"`).
    pub glyph_style: String,
    /// Display name of the currently connected gamepad, if any.
    pub connected_gamepad: Option<String>,
    /// Whether native gamepad polling is suspended (e.g. while Minecraft is running).
    pub is_suspended: bool,
    /// Active routing strategy (`"auto"` | `"gamepad_only"` | `"keyboard_steam_input"`).
    pub routing_mode: String,
    /// Queued semantic navigation actions drained since the previous poll.
    pub actions: Vec<String>,
}

/// Normalized mobile gyroscope parallax tilt target returned by `LauncherInput.pollGyroParallax()`.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct GyroParallaxDto {
    /// Horizontal normalized tilt target in `-1.0..=1.0`.
    pub x: f64,
    /// Vertical normalized tilt target in `-1.0..=1.0`.
    pub y: f64,
    /// Whether the host platform has an active hardware motion sensor (or test override).
    pub available: bool,
}

/// Named interpolation parameter for [`LocalizedTextDto`].
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct LocalizedParamDto {
    /// Placeholder key matching `%{key}` in `ui/locales/*.json`.
    pub key: String,
    /// Rendered parameter value.
    pub value: String,
}

/// Structured localization payload bridged from Rust to NSH `nsh/i18n`.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct LocalizedTextDto {
    /// Canonical translation key in `ui/locales/{zh-CN,en}.json`.
    pub key: String,
    /// Named interpolation parameters.
    pub params: Vec<LocalizedParamDto>,
    /// English fallback text when no dictionary entry exists.
    pub fallback: String,
}

impl From<&LocalizedText> for LocalizedTextDto {
    fn from(value: &LocalizedText) -> Self {
        Self {
            key: value.key.clone(),
            params: value
                .params
                .iter()
                .map(|(k, v)| LocalizedParamDto {
                    key: k.clone(),
                    value: v.clone(),
                })
                .collect(),
            fallback: value.fallback.clone(),
        }
    }
}
