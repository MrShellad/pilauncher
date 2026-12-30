//! Read-only local audio catalog scanners and cross-platform playback backends (**L2**).
//!
//! Provides:
//! - [`LocalJavaMenuMusicSource`]: strictly reads already-downloaded Minecraft Java Edition
//!   main menu music (`minecraft/sounds/music/menu/*.ogg`) without downloading or copying files.
//! - [`CustomFolderMusicSource`]: reads user-selected local audio folders (`.ogg`, `.mp3`, `.flac`, `.wav`).
//! - [`RodioAudioBackend`]: pure-Rust `rodio` + `symphonia` playback engine.
//! - [`NullAudioBackend`]: deterministic headless/CI playback backend.

pub mod backend_null;
pub mod backend_rodio;
pub mod catalog;

pub use backend_null::NullAudioBackend;
pub use backend_rodio::RodioAudioBackend;
pub use catalog::{
    CustomFolderMusicSource, DefaultMusicCatalogScanner, LocalJavaMenuMusicSource,
    humanize_track_title,
};
