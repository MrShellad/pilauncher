//! Type-safe `JsObject` DTOs for `media`.

use nsh_core::prelude::*;
use ore_domain::{
    AudioRuntimeSnapshot, BackdropRuntimeSnapshot, InstanceScreenshot, PanoramaPackInfo,
    ScreenshotDeleteOutcome, ScreenshotExportOutcome,
};

/// Sanitized launcher background audio runtime snapshot exposed to TSX.
///
/// Intentionally omits physical disk paths and SHA-1 hashes for official Minecraft assets.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct AudioStateDto {
    /// Active music source (`"off"` | `"local_game_menu"` | `"custom_folder"`).
    pub source: String,
    /// Playback status (`"stopped"` | `"playing"` | `"paused_by_user"` | `"paused_by_game"` | `"paused_by_host_background"`).
    pub playback_status: String,
    /// Optional blocking reason preventing playback, if any.
    pub block_reason: Option<String>,
    /// Whether at least one Microsoft official account is signed in.
    pub has_microsoft_account: bool,
    /// Whether the user accepted the current read-only official menu music notice.
    pub consent_accepted: bool,
    /// Number of locally discovered Minecraft Java Edition main menu `.ogg` tracks.
    pub local_game_menu_track_count: u32,
    /// Number of locally discovered custom-folder audio tracks.
    pub custom_folder_track_count: u32,
    /// Configured custom folder display path, if set.
    pub custom_folder_path: Option<String>,
    /// Active output volume (`0.0..=1.0`).
    pub volume: f64,
    /// Whether launcher music auto-pauses when any game instance is running.
    pub pause_when_game_running: bool,
    /// Sanitized logical ID of the currently loaded track, if any.
    pub current_track_id: Option<String>,
    /// Human-readable display title of the currently loaded track, if any.
    pub current_track_title: Option<String>,
    /// Number of playable tracks in the active source's queue.
    pub active_track_count: u32,
}

impl From<&AudioRuntimeSnapshot> for AudioStateDto {
    fn from(value: &AudioRuntimeSnapshot) -> Self {
        Self {
            source: value.source.as_str().to_owned(),
            playback_status: value.playback_status.as_str().to_owned(),
            block_reason: value.block_reason.map(|r| r.as_str().to_owned()),
            has_microsoft_account: value.has_microsoft_account,
            consent_accepted: value.consent_accepted,
            local_game_menu_track_count: value.local_game_menu_track_count as u32,
            custom_folder_track_count: value.custom_folder_track_count as u32,
            custom_folder_path: value.custom_folder_path.clone(),
            volume: f64::from(value.volume),
            pause_when_game_running: value.pause_when_game_running,
            current_track_id: value.current_track.as_ref().map(|t| t.id.clone()),
            current_track_title: value.current_track.as_ref().map(|t| t.title.clone()),
            active_track_count: value.active_track_count as u32,
        }
    }
}

/// Partial update input for launcher background audio configuration from TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct UpdateAudioConfigInputDto {
    /// Updated source (`"off"` | `"local_game_menu"` | `"custom_folder"`).
    pub source: Option<String>,
    /// Updated custom music folder path (`""` clears).
    pub custom_folder_path: Option<String>,
    /// Updated volume (`0.0..=1.0`).
    pub volume: Option<f64>,
    /// Updated auto-mute while a game instance is running.
    pub pause_when_game_running: Option<bool>,
}

/// Sanitized installed Minecraft panorama version entry exposed to Settings UI.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct PanoramaPackDto {
    /// Stable identifier (e.g. `"1.21.4"`).
    pub id: String,
    /// Human-readable display label (e.g. `"Minecraft 1.21.4"`).
    pub label: String,
    /// Source category (`"follow_selected_instance"` | `"installed_version"` | `"custom_path"`).
    pub source_kind: String,
    /// Whether an optional `panorama_overlay.png` exists alongside the 6 cubemap faces.
    pub has_overlay: bool,
}

impl From<&PanoramaPackInfo> for PanoramaPackDto {
    fn from(value: &PanoramaPackInfo) -> Self {
        Self {
            id: value.id.clone(),
            label: value.label.clone(),
            source_kind: value.source_kind.as_str().to_owned(),
            has_overlay: value.has_overlay,
        }
    }
}

/// Complete layered backdrop & Minecraft 3D panorama runtime snapshot exposed to TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct BackdropStateDto {
    /// Active backdrop rendering mode (`"off"` | `"scenic"` | `"panorama"` | `"custom_image"`).
    pub mode: String,
    /// Active panorama asset source (`"follow_selected_instance"` | `"installed_version"` | `"custom_path"`).
    pub panorama_source: String,
    /// Optional pinned Minecraft version ID when `panorama_source == "installed_version"`.
    pub panorama_version_id: Option<String>,
    /// Optional custom folder or `.zip` path when `panorama_source == "custom_path"`.
    pub panorama_custom_path: Option<String>,
    /// Optional local custom static wallpaper file path when `mode == "custom_image"`.
    pub custom_wallpaper_path: Option<String>,
    /// Optional local `file://` URI for the custom static wallpaper when the file exists on disk.
    pub custom_wallpaper_uri: Option<String>,
    /// Prefer enabled resource pack panoramas inside the selected instance.
    pub panorama_use_resource_pack: bool,
    /// Camera horizontal spin speed multiplier (`0.0..=2.0`).
    pub panorama_rotation_speed: f64,
    /// Real-time GPU mipmap blur intensity (`0.0..=1.0`).
    pub panorama_blur: f64,
    /// Multi-layer parallax toggle.
    pub parallax_enabled: bool,
    /// Parallax displacement strength (`0.0..=1.0`).
    pub parallax_strength: f64,
    /// Mobile gyroscope / motion-sensor parallax toggle (default `true`).
    pub parallax_gyro_enabled: bool,
    /// Whether at least one Microsoft official account is signed in.
    pub has_microsoft_account: bool,
    /// Whether the user accepted the current read-only official panorama notice.
    pub consent_accepted: bool,
    /// Optional blocking reason preventing 3D panorama rendering (UI falls back to layered `scenic`).
    pub block_reason: Option<String>,
    /// Locally discovered installed Minecraft versions with complete 6-face panoramas.
    pub installed_versions: Vec<PanoramaPackDto>,
    /// Display label of the currently active panorama source, if resolved.
    pub active_label: Option<String>,
    /// Backing storage format (`"dir"` | `"zip"`) passed to `ore.panorama`, if resolved.
    pub active_archive_kind: Option<String>,
    /// Backing local directory or `.jar`/`.zip` path passed to `ore.panorama`, if resolved.
    pub active_source_path: Option<String>,
    /// Archive-internal prefix passed to `ore.panorama`, if resolved.
    pub active_entry_prefix: Option<String>,
}

impl From<&BackdropRuntimeSnapshot> for BackdropStateDto {
    fn from(value: &BackdropRuntimeSnapshot) -> Self {
        let custom_wallpaper_path = value
            .settings
            .custom_wallpaper_path
            .as_ref()
            .map(|p| p.display().to_string());
        let custom_wallpaper_uri = value
            .settings
            .custom_wallpaper_path
            .as_deref()
            .filter(|p| p.is_file())
            .map(ore_app_core::local_path_to_file_uri);
        Self {
            mode: value.settings.mode.as_str().to_owned(),
            panorama_source: value.settings.panorama_source.as_str().to_owned(),
            panorama_version_id: value.settings.panorama_version_id.clone(),
            panorama_custom_path: value
                .settings
                .panorama_custom_path
                .as_ref()
                .map(|p| p.display().to_string()),
            custom_wallpaper_path,
            custom_wallpaper_uri,
            panorama_use_resource_pack: value.settings.panorama_use_resource_pack,
            panorama_rotation_speed: f64::from(value.settings.clamped_rotation_speed()),
            panorama_blur: f64::from(value.settings.clamped_blur()),
            parallax_enabled: value.settings.parallax_enabled,
            parallax_strength: f64::from(value.settings.clamped_parallax_strength()),
            parallax_gyro_enabled: value.settings.parallax_gyro_enabled,
            has_microsoft_account: value.has_microsoft_account,
            consent_accepted: value.consent_accepted,
            block_reason: value.block_reason.map(|r| r.as_str().to_owned()),
            installed_versions: value
                .installed_versions
                .iter()
                .map(PanoramaPackDto::from)
                .collect(),
            active_label: value.active_panorama.as_ref().map(|p| p.info.label.clone()),
            active_archive_kind: value
                .active_panorama
                .as_ref()
                .map(|p| p.archive_kind.as_str().to_owned()),
            active_source_path: value
                .active_panorama
                .as_ref()
                .map(|p| p.source_path.display().to_string()),
            active_entry_prefix: value
                .active_panorama
                .as_ref()
                .map(|p| p.entry_prefix.clone()),
        }
    }
}

/// Partial update input for layered backdrop & Minecraft panorama settings from TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct UpdateBackdropConfigInputDto {
    /// Updated backdrop mode (`"off"` | `"scenic"` | `"panorama"` | `"custom_image"`).
    pub mode: Option<String>,
    /// Updated panorama source (`"follow_selected_instance"` | `"installed_version"` | `"custom_path"`).
    pub panorama_source: Option<String>,
    /// Updated pinned installed version ID (`""` clears).
    pub panorama_version_id: Option<String>,
    /// Updated custom folder or `.zip` archive path (`""` clears).
    pub panorama_custom_path: Option<String>,
    /// Updated custom static wallpaper image file path (`""` clears).
    pub custom_wallpaper_path: Option<String>,
    /// Whether to prefer enabled resource pack panoramas inside the selected instance.
    pub panorama_use_resource_pack: Option<bool>,
    /// Updated camera rotation speed multiplier (`0.0..=2.0`).
    pub panorama_rotation_speed: Option<f64>,
    /// Updated GPU mipmap blur intensity (`0.0..=1.0`).
    pub panorama_blur: Option<f64>,
    /// Updated multi-layer parallax toggle.
    pub parallax_enabled: Option<bool>,
    /// Updated parallax intensity (`0.0..=1.0`).
    pub parallax_strength: Option<f64>,
    /// Updated mobile gyroscope / motion-sensor parallax toggle.
    pub parallax_gyro_enabled: Option<bool>,
}

/// Filesystem-backed per-instance screenshot entry exposed to TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InstanceScreenshotDto {
    /// Filename inside `screenshots/` (e.g. `"2026-12-27_21.14.08.png"`).
    pub file_name: String,
    /// Display name without file extension.
    pub display_name: String,
    /// Absolute local filesystem path.
    pub file_path: String,
    /// Full-resolution `file://` URI for Lightbox preview.
    pub image_uri: String,
    /// Cached gallery thumbnail `file://` URI (falls back to `image_uri` for compact images).
    pub thumbnail_uri: String,
    /// Image width in pixels (`0` if unavailable).
    pub width: u32,
    /// Image height in pixels (`0` if unavailable).
    pub height: u32,
    /// File size on disk in bytes.
    pub size_bytes: f64,
    /// Capture timestamp in Unix milliseconds.
    pub captured_at_ms: f64,
}

impl From<&InstanceScreenshot> for InstanceScreenshotDto {
    fn from(value: &InstanceScreenshot) -> Self {
        Self {
            file_name: value.file_name.clone(),
            display_name: value.display_name.clone(),
            file_path: value.file_path.display().to_string(),
            image_uri: value.image_uri.clone(),
            thumbnail_uri: value.thumbnail_uri.clone(),
            width: value.width,
            height: value.height,
            size_bytes: value.size_bytes as f64,
            captured_at_ms: value.captured_at_ms as f64,
        }
    }
}

/// Summary returned after exporting one or more screenshots to Desktop.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ScreenshotExportOutcomeDto {
    /// Directory where files were written.
    pub target_dir: String,
    /// Number of exported files.
    pub exported_count: u32,
    /// Absolute paths of exported files.
    pub exported_paths: Vec<String>,
}

impl From<&ScreenshotExportOutcome> for ScreenshotExportOutcomeDto {
    fn from(value: &ScreenshotExportOutcome) -> Self {
        Self {
            target_dir: value.target_dir.display().to_string(),
            exported_count: value.exported_count,
            exported_paths: value
                .exported_paths
                .iter()
                .map(|p| p.display().to_string())
                .collect(),
        }
    }
}

/// Summary returned after deleting one or more screenshots from disk.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ScreenshotDeleteOutcomeDto {
    /// Number of deleted files.
    pub deleted_count: u32,
    /// Deleted filenames.
    pub deleted_files: Vec<String>,
}

impl From<&ScreenshotDeleteOutcome> for ScreenshotDeleteOutcomeDto {
    fn from(value: &ScreenshotDeleteOutcome) -> Self {
        Self {
            deleted_count: value.deleted_count,
            deleted_files: value.deleted_files.clone(),
        }
    }
}
