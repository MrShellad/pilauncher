//! Instance lifecycle and creation specification models.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{EditionInstanceConfig, GameEdition, ModLoaderKind};

/// Lifecycle state machine for a launcher instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum InstanceStatus {
    /// Record created, assets not yet downloaded.
    #[default]
    Draft,
    /// Assets, libraries, or runtime are actively being prepared.
    Installing,
    /// Instance is verified and ready to launch.
    Ready,
    /// Previous installation or verification failed; repair recommended.
    Broken,
    /// An active game process is currently running for this instance.
    Running,
}

impl InstanceStatus {
    /// Stable lowercase identifier for SQLite and DTO serialization.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Installing => "installing",
            Self::Ready => "ready",
            Self::Broken => "broken",
            Self::Running => "running",
        }
    }
}

/// Core launcher instance entity persisted in SQLite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Instance {
    /// Unique identifier.
    pub id: Uuid,
    /// Filesystem-safe directory name under `instances/<slug>/`.
    pub slug: String,
    /// Display name shown in the UI.
    pub name: String,
    /// Target Minecraft edition.
    pub edition: GameEdition,
    /// Target Minecraft version identifier (e.g., `"1.21.4"`).
    pub game_version: String,
    /// Mod loader type (`Vanilla` in MVP).
    pub loader_kind: ModLoaderKind,
    /// Optional mod loader version (`None` for Vanilla).
    pub loader_version: Option<String>,
    /// Optional icon reference (bundled key or local cached path).
    pub icon_ref: Option<String>,
    /// Current lifecycle state.
    pub status: InstanceStatus,
    /// Edition-scoped configuration payload.
    pub edition_config: EditionInstanceConfig,
    /// Accumulated play time in seconds.
    pub total_play_secs: u64,
    /// Timestamp of the last launch session.
    pub last_played_at: Option<DateTime<Utc>>,
    /// Creation timestamp (UTC).
    pub created_at: DateTime<Utc>,
    /// Last modification timestamp (UTC).
    pub updated_at: DateTime<Utc>,
}

/// Input specification for creating a new launcher instance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateInstanceSpec {
    /// User-supplied or auto-prefilled display name (controller-friendly).
    pub name: String,
    /// Optional custom directory name under `instances/<folder_name>/`.
    /// When omitted or blank, a cross-platform safe slug is derived automatically.
    pub folder_name: Option<String>,
    /// Target edition (`GameEdition::Java` in MVP).
    pub edition: GameEdition,
    /// Minecraft version identifier.
    pub game_version: String,
    /// Loader kind (`ModLoaderKind::Vanilla`, `NeoForge`, `Fabric`, `Forge`, `Quilt`).
    pub loader_kind: ModLoaderKind,
    /// Optional loader version (`None` for Vanilla).
    pub loader_version: Option<String>,
    /// Optional icon reference.
    pub icon_ref: Option<String>,
}

/// Mutable Java Edition instance fields updated from the Instance Detail view.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateInstanceSpec {
    /// Updated display name (must be non-empty after trim).
    pub name: Option<String>,
    /// `Some(None)` clears override (inherits global default); `Some(Some(mb))` sets explicit `-Xmx`.
    pub memory_max_mb: Option<Option<u32>>,
    /// `Some(None)` clears custom Java path (auto-detect); `Some(Some(path))` overrides Java binary.
    pub java_override_path: Option<Option<std::path::PathBuf>>,
    /// Replaces extra JVM arguments when provided.
    pub extra_jvm_args: Option<Vec<String>>,
    /// `Some(None)` resets window width; `Some(Some(w))` sets explicit width.
    pub window_width: Option<Option<u32>>,
    /// `Some(None)` resets window height; `Some(Some(h))` sets explicit height.
    pub window_height: Option<Option<u32>>,
    /// `Some(None)` clears fullscreen override (inherits global); `Some(Some(b))` sets explicit value.
    pub fullscreen: Option<Option<bool>>,
    /// `Some(None)` clears command wrapper; `Some(Some(cmd))` sets e.g. `gamemoderun`.
    pub wrapper_command: Option<Option<String>>,
    /// `Some(None)` clears per-instance Android renderer/scale/control overrides (inherits global);
    /// `Some(Some(ov))` applies explicit Android overrides isolated inside Java Edition.
    #[serde(default)]
    pub android_override: Option<Option<crate::AndroidInstanceOverride>>,
}
