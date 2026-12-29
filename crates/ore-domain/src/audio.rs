//! Audio settings, playback state, compliance block reasons, and sanitized track metadata.
//!
//! All types here are pure domain data (L0) with zero filesystem or audio device IO.
//! Notice that [`MusicTrackInfo`] intentionally omits physical disk paths and SHA-1 object
//! hashes so frontend layers can never export or unpack local Minecraft audio assets.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Current consent notice schema version for read-only local official game menu music.
pub const CURRENT_GAME_MUSIC_CONSENT_VERSION: u32 = 1;

/// Default calm launcher background music volume (`35%`).
pub const DEFAULT_AUDIO_VOLUME: f32 = 0.35;

/// Selected launcher background music source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MusicSourceKind {
    /// Background music disabled (default).
    #[default]
    Off,
    /// Read-only playback of locally installed Minecraft Java Edition main menu music
    /// (`minecraft/sounds/music/menu/*.ogg`). Requires Microsoft official account,
    /// explicit user consent, and existing local assets.
    LocalGameMenu,
    /// User-selected local music folder (`.ogg`, `.mp3`, `.flac`, `.wav`).
    CustomFolder,
}

impl MusicSourceKind {
    /// Returns the canonical lowercase identifier stored in `settings.json` and sent to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::LocalGameMenu => "local_game_menu",
            Self::CustomFolder => "custom_folder",
        }
    }

    /// Parses a source string (`"off"`, `"local_game_menu"`, `"custom_folder"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "off" => Some(Self::Off),
            "local_game_menu" => Some(Self::LocalGameMenu),
            "custom_folder" => Some(Self::CustomFolder),
            _ => None,
        }
    }
}

/// Persisted audio configuration stored inside `settings.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    /// Active music source (`off` | `local_game_menu` | `custom_folder`).
    pub source: MusicSourceKind,
    /// Whether the user explicitly accepted the local read-only official menu music notice.
    pub game_music_consent_accepted: bool,
    /// Version of the consent notice accepted by the user (`0` when not accepted).
    pub game_music_consent_version: u32,
    /// UTC timestamp when consent was accepted.
    pub game_music_consent_accepted_at: Option<DateTime<Utc>>,
    /// Optional user-selected local music directory for [`MusicSourceKind::CustomFolder`].
    pub custom_folder_path: Option<PathBuf>,
    /// Output volume multiplier clamped to `0.0..=1.0`.
    pub volume: f32,
    /// Automatically mute/pause launcher music while any Minecraft instance is running.
    pub pause_when_game_running: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            source: MusicSourceKind::Off,
            game_music_consent_accepted: false,
            game_music_consent_version: 0,
            game_music_consent_accepted_at: None,
            custom_folder_path: None,
            volume: DEFAULT_AUDIO_VOLUME,
            pause_when_game_running: true,
        }
    }
}

impl AudioSettings {
    /// Returns `true` when the user has accepted the current consent notice version.
    pub const fn has_valid_game_music_consent(&self) -> bool {
        self.game_music_consent_accepted
            && self.game_music_consent_version >= CURRENT_GAME_MUSIC_CONSENT_VERSION
    }

    /// Clamps `volume` into the valid `0.0..=1.0` range.
    pub fn clamped_volume(&self) -> f32 {
        if self.volume.is_finite() {
            self.volume.clamp(0.0, 1.0)
        } else {
            DEFAULT_AUDIO_VOLUME
        }
    }
}

/// Reason why launcher background music cannot currently play.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioBlockReason {
    /// Background music source is set to `off`.
    Disabled,
    /// `local_game_menu` requires at least one signed-in Microsoft official account.
    MicrosoftAccountRequired,
    /// `local_game_menu` requires explicit user consent confirmation.
    ConsentRequired,
    /// No local Minecraft Java main menu `.ogg` files were found in `assets/objects`.
    NoLocalGameMusicFound,
    /// `custom_folder` has no folder path configured yet.
    CustomFolderNotConfigured,
    /// Configured `custom_folder` does not exist or contains no supported audio files.
    CustomFolderEmpty,
    /// Host audio output device could not be opened.
    AudioDeviceUnavailable,
}

impl AudioBlockReason {
    /// Returns the canonical lowercase identifier exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::MicrosoftAccountRequired => "microsoft_account_required",
            Self::ConsentRequired => "consent_required",
            Self::NoLocalGameMusicFound => "no_local_game_music_found",
            Self::CustomFolderNotConfigured => "custom_folder_not_configured",
            Self::CustomFolderEmpty => "custom_folder_empty",
            Self::AudioDeviceUnavailable => "audio_device_unavailable",
        }
    }
}

/// Live playback state of the launcher background music engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MusicPlaybackStatus {
    /// Music is stopped (disabled, blocked, or idle).
    #[default]
    Stopped,
    /// Actively streaming audio through the playback backend.
    Playing,
    /// Explicitly paused by the user.
    PausedByUser,
    /// Automatically muted/paused because a Minecraft instance is launching or running.
    PausedByGame,
    /// Automatically paused because the host app moved to background (e.g. Android).
    PausedByHostBackground,
}

impl MusicPlaybackStatus {
    /// Returns the canonical lowercase identifier exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stopped => "stopped",
            Self::Playing => "playing",
            Self::PausedByUser => "paused_by_user",
            Self::PausedByGame => "paused_by_game",
            Self::PausedByHostBackground => "paused_by_host_background",
        }
    }
}

/// Sanitized track metadata safe for UI presentation (never exposes physical paths or hashes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicTrackInfo {
    /// Stable logical track identifier (e.g. `"menu/menu1"` or `"custom/0"`).
    pub id: String,
    /// Human-readable display title shown in the settings player bar.
    pub title: String,
    /// Source category that produced this track.
    pub source: MusicSourceKind,
}

/// Read-only runtime audio status snapshot exposed across service and bridge boundaries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioRuntimeSnapshot {
    /// Configured music source.
    pub source: MusicSourceKind,
    /// Current playback state.
    pub playback_status: MusicPlaybackStatus,
    /// Blocking gate preventing playback, if any.
    pub block_reason: Option<AudioBlockReason>,
    /// Whether at least one Microsoft official account is currently signed in.
    pub has_microsoft_account: bool,
    /// Whether the user has accepted the current official game music consent notice.
    pub consent_accepted: bool,
    /// Number of valid local Java main menu `.ogg` tracks discovered on disk.
    pub local_game_menu_track_count: usize,
    /// Number of valid custom-folder tracks discovered on disk.
    pub custom_folder_track_count: usize,
    /// Configured custom folder display path (empty when unset).
    pub custom_folder_path: Option<String>,
    /// Active volume (`0.0..=1.0`).
    pub volume: f32,
    /// Whether launcher music auto-pauses when a game instance starts.
    pub pause_when_game_running: bool,
    /// Currently loaded or playing track, if any.
    pub current_track: Option<MusicTrackInfo>,
    /// Number of playable tracks in the active source's queue.
    pub active_track_count: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_settings_defaults_are_safe_and_disabled() {
        let defaults = AudioSettings::default();
        assert_eq!(defaults.source, MusicSourceKind::Off);
        assert!(!defaults.game_music_consent_accepted);
        assert!(!defaults.has_valid_game_music_consent());
        assert!(defaults.pause_when_game_running);
        assert!((defaults.clamped_volume() - DEFAULT_AUDIO_VOLUME).abs() < f32::EPSILON);
    }

    #[test]
    fn music_source_kind_round_trip() {
        for kind in [
            MusicSourceKind::Off,
            MusicSourceKind::LocalGameMenu,
            MusicSourceKind::CustomFolder,
        ] {
            assert_eq!(MusicSourceKind::parse_str(kind.as_str()), Some(kind));
        }
        assert_eq!(MusicSourceKind::parse_str("invalid"), None);
    }
}
