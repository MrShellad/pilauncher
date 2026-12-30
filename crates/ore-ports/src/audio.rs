//! Audio catalog scanning and playback backend port traits (**L1**).
//!
//! Decouples `ore-app-core`'s `AudioService` from concrete local file index parsers,
//! custom folder scanners, and OS audio backends (`rodio` / `null`).

use std::path::{Path, PathBuf};

use ore_domain::{MusicSourceKind, MusicTrackInfo, OreResult};

/// Internal catalog entry linking sanitized UI metadata to a read-only local audio file.
///
/// This type stops at the service/backend boundary and is never serialized to frontend DTOs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioTrackEntry {
    /// Sanitized metadata safe for UI presentation.
    pub info: MusicTrackInfo,
    /// Read-only local filesystem path opened strictly for streaming playback.
    pub local_path: PathBuf,
}

/// Pluggable read-only audio catalog source (e.g. local Minecraft main menu assets or
/// a user-selected custom music folder).
pub trait MusicCatalogSource: Send + Sync {
    /// Source category represented by this catalog adapter.
    fn source_kind(&self) -> MusicSourceKind;

    /// Scans the local source read-only and returns playable tracks present on disk.
    fn scan(&self) -> OreResult<Vec<AudioTrackEntry>>;
}

/// Port coordinating read-only scanning of both local game menu music and user custom folders,
/// keeping `ore-app-core`'s `AudioService` decoupled from concrete `ore-audio` catalog types.
pub trait MusicCatalogScanner: Send + Sync {
    /// Scans read-only local Minecraft Java Edition main menu music assets.
    fn scan_local_game_menu(&self) -> OreResult<Vec<AudioTrackEntry>>;

    /// Scans a user-selected custom music folder (returns empty when `folder` is `None`).
    fn scan_custom_folder(&self, folder: Option<&Path>) -> OreResult<Vec<AudioTrackEntry>>;
}

/// Pluggable low-level audio playback engine (`rodio` in production, `null` in headless tests).
pub trait AudioPlaybackBackend: Send + Sync {
    /// Starts streaming `path` from the beginning at `volume` (`0.0..=1.0`), replacing any
    /// previously playing track with a smooth transition.
    fn play_file(&self, path: &Path, volume: f32) -> OreResult<()>;

    /// Smoothly pauses active playback without discarding the current stream position.
    fn pause(&self) -> OreResult<()>;

    /// Resumes previously paused playback at the current volume.
    fn resume(&self) -> OreResult<()>;

    /// Stops playback and immediately releases open file handles so disk files are never locked.
    fn stop(&self) -> OreResult<()>;

    /// Updates output volume (`0.0..=1.0`) smoothly.
    fn set_volume(&self, volume: f32) -> OreResult<()>;

    /// Returns `true` when the active track has reached natural end-of-stream (or nothing is playing).
    fn is_finished(&self) -> bool;

    /// Returns `false` when the host audio output device could not be opened.
    fn is_device_available(&self) -> bool;
}
