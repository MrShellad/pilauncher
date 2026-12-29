//! Pure domain types for per-instance filesystem screenshot management (**L0**).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Filesystem-backed screenshot entry discovered inside `instances/<slug>/screenshots/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstanceScreenshot {
    /// Safe filename basename inside `screenshots/` (e.g. `"2026-12-27_21.14.08.png"`).
    pub file_name: String,
    /// Display stem without extension (e.g. `"2026-12-27_21.14.08"`).
    pub display_name: String,
    /// Absolute local path to the original screenshot image.
    pub file_path: PathBuf,
    /// `file://` URI pointing to the original full-resolution screenshot image.
    pub image_uri: String,
    /// `file://` URI pointing to the cached gallery thumbnail (falls back to `image_uri`
    /// when the original image is already compact or thumbnail generation is skipped).
    pub thumbnail_uri: String,
    /// Image width in pixels parsed from the file header (`0` if unavailable).
    pub width: u32,
    /// Image height in pixels parsed from the file header (`0` if unavailable).
    pub height: u32,
    /// Original file size on disk in bytes.
    pub size_bytes: u64,
    /// Capture timestamp in Unix milliseconds (prefers Minecraft filename timestamp,
    /// falling back cleanly to filesystem modification time).
    pub captured_at_ms: i64,
}

/// Summary returned after copying one or more screenshots to the user's Desktop or target directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenshotExportOutcome {
    /// Directory where exported screenshots were written.
    pub target_dir: PathBuf,
    /// Number of screenshot files successfully exported.
    pub exported_count: u32,
    /// Absolute paths of written files.
    pub exported_paths: Vec<PathBuf>,
}

/// Summary returned after deleting one or more screenshots from disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenshotDeleteOutcome {
    /// Number of screenshot files removed from disk.
    pub deleted_count: u32,
    /// Filenames that were successfully deleted.
    pub deleted_files: Vec<String>,
}
