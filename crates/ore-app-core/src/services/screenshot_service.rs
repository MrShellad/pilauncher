//! Per-instance filesystem screenshot management use-case service (**L3**).
//!
//! Pure filesystem management over `instances/<slug>/screenshots/` (zero SQLite table):
//! - Scans `.png`, `.jpg`, `.jpeg`, `.webp` images and parses dimensions directly from file headers;
//! - Generates lightweight cached `<= 480px` gallery thumbnails under `<data_root>/cache/screenshot-thumbs/`
//!   keyed by `(slug, file_name, size, mtime_ns)` so large galleries scroll smoothly while Lightbox
//!   renders the full-resolution original;
//! - Supports desktop export (single & batch with safe filename deduplication), safe deletion,
//!   clipboard data-URI encoding, and one-click "Set as Launcher Wallpaper" via [`BackdropService`].

use std::fs::{self, File};
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use base64::Engine as _;
use chrono::{Local, NaiveDateTime, TimeZone};
use ore_domain::{
    BackdropMode, BackdropRuntimeSnapshot, InstanceScreenshot, OreError, OreResult,
    ScreenshotDeleteOutcome, ScreenshotExportOutcome, StorageError,
};
use ore_ports::InstanceRepository;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::paths::AppPaths;
use crate::services::backdrop_service::{BackdropService, BackdropSettingsPatch};
use crate::services::instance_service::logs_export::resolve_user_desktop_dir;

/// Maximum target thumbnail width in pixels for gallery cards.
const THUMB_MAX_WIDTH: u32 = 480;
/// Maximum uncompressed source PNG size eligible for thumbnail downsampling (`32 MiB`).
const MAX_THUMB_SOURCE_BYTES: u64 = 32 * 1024 * 1024;
/// Maximum source image size allowed for clipboard base64 encoding (`32 MiB`).
const MAX_CLIPBOARD_IMAGE_BYTES: u64 = 32 * 1024 * 1024;
/// Defensive ceiling on decoded pixel count during thumbnail generation (~64 MP).
const MAX_DECODE_PIXELS: u64 = 64 * 1024 * 1024;

/// Returns whether a filename extension is a supported screenshot image format.
pub fn is_supported_screenshot_ext(file_name: &str) -> bool {
    let ext = Path::new(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());
    matches!(ext.as_deref(), Some("png" | "jpg" | "jpeg" | "webp"))
}

/// Validates that `file_name` is a single safe screenshot filename with zero path traversal.
pub fn validate_screenshot_file_name(file_name: &str) -> OreResult<()> {
    let trimmed = file_name.trim();
    if trimmed.is_empty()
        || trimmed != file_name
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.starts_with('.')
        || !is_supported_screenshot_ext(trimmed)
    {
        return Err(OreError::Validation(format!(
            "Invalid screenshot file name: {file_name}"
        )));
    }
    Ok(())
}

/// Converts a local filesystem path into a properly escaped `file://` URI.
pub fn local_path_to_file_uri(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    let normalized = stripped.replace('\\', "/");
    let mut encoded = String::with_capacity(normalized.len() + 12);
    if normalized.starts_with('/') {
        encoded.push_str("file://");
    } else {
        encoded.push_str("file:///");
    }
    for ch in normalized.chars() {
        match ch {
            '%' => encoded.push_str("%25"),
            ' ' => encoded.push_str("%20"),
            '#' => encoded.push_str("%23"),
            '?' => encoded.push_str("%3F"),
            _ => encoded.push(ch),
        }
    }
    encoded
}

/// Orchestrates pure-filesystem per-instance screenshot scanning, thumbnails, export, deletion,
/// clipboard encoding, and one-click custom launcher wallpaper activation.
pub struct ScreenshotService {
    instances: Arc<dyn InstanceRepository>,
    backdrop: Arc<BackdropService>,
    paths: AppPaths,
}

impl ScreenshotService {
    /// Creates a new [`ScreenshotService`].
    pub fn new(
        instances: Arc<dyn InstanceRepository>,
        backdrop: Arc<BackdropService>,
        paths: AppPaths,
    ) -> Self {
        Self {
            instances,
            backdrop,
            paths,
        }
    }

    async fn resolve_instance_slug(&self, instance_id: Uuid) -> OreResult<String> {
        let inst = self
            .instances
            .get(instance_id)
            .await?
            .ok_or_else(|| OreError::NotFound {
                entity: "instance",
                id: instance_id.to_string(),
            })?;
        Ok(inst.slug)
    }

    async fn resolve_screenshots_dir(&self, instance_id: Uuid) -> OreResult<(String, PathBuf)> {
        let slug = self.resolve_instance_slug(instance_id).await?;
        let dir = self.paths.instance_dir(&slug).join("screenshots");
        Ok((slug, dir))
    }

    fn thumb_cache_dir(&self) -> PathBuf {
        self.paths.cache_dir.join("screenshot-thumbs")
    }

    /// Ensures `instances/<slug>/screenshots/` exists on disk and returns its path.
    pub async fn ensure_screenshots_dir(&self, instance_id: Uuid) -> OreResult<PathBuf> {
        let (_, dir) = self.resolve_screenshots_dir(instance_id).await?;
        tokio::fs::create_dir_all(&dir).await.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: dir.clone(),
                message: err.to_string(),
            })
        })?;
        Ok(dir)
    }

    /// Resolves and verifies that a single screenshot file exists inside `screenshots/`.
    pub async fn resolve_screenshot_path(
        &self,
        instance_id: Uuid,
        file_name: &str,
    ) -> OreResult<PathBuf> {
        validate_screenshot_file_name(file_name)?;
        let (_, dir) = self.resolve_screenshots_dir(instance_id).await?;
        let path = dir.join(file_name);
        if !tokio::fs::try_exists(&path).await.unwrap_or(false) {
            return Err(OreError::NotFound {
                entity: "screenshot",
                id: file_name.to_owned(),
            });
        }
        Ok(path)
    }

    /// Scans `instances/<slug>/screenshots/` directly on a blocking worker, parses image headers,
    /// generates/reuses cached thumbnails, and returns entries sorted newest-first.
    pub async fn list_screenshots(&self, instance_id: Uuid) -> OreResult<Vec<InstanceScreenshot>> {
        let (slug, dir) = self.resolve_screenshots_dir(instance_id).await?;
        let thumb_dir = self.thumb_cache_dir();
        let err_dir = dir.clone();

        tokio::task::spawn_blocking(move || scan_screenshots_blocking(&slug, &dir, &thumb_dir))
            .await
            .map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: err_dir,
                    message: format!("screenshot scan worker failed: {err}"),
                })
            })?
    }

    /// Reads an image screenshot into a `data:image/<mime>;base64,...` URI for system clipboard copy.
    pub async fn read_screenshot_data_uri(
        &self,
        instance_id: Uuid,
        file_name: &str,
    ) -> OreResult<String> {
        let path = self.resolve_screenshot_path(instance_id, file_name).await?;
        let meta = tokio::fs::metadata(&path).await.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: path.clone(),
                message: err.to_string(),
            })
        })?;
        if meta.len() > MAX_CLIPBOARD_IMAGE_BYTES {
            return Err(OreError::Validation(format!(
                "Screenshot exceeds the 32 MB clipboard limit: {file_name}"
            )));
        }
        let bytes = tokio::fs::read(&path).await.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: path.clone(),
                message: err.to_string(),
            })
        })?;
        let mime = mime_for_file_name(file_name);
        let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
        Ok(format!("data:{mime};base64,{encoded}"))
    }

    /// Copies one or more screenshots atomically to the user's Desktop (or `dest_dir_override`)
    /// without overwriting existing files.
    pub async fn export_screenshots_to_desktop(
        &self,
        instance_id: Uuid,
        file_names: &[String],
        dest_dir_override: Option<PathBuf>,
    ) -> OreResult<ScreenshotExportOutcome> {
        if file_names.is_empty() {
            return Err(OreError::Validation(
                "No screenshots selected for export.".to_owned(),
            ));
        }
        for name in file_names {
            validate_screenshot_file_name(name)?;
        }
        let (_, dir) = self.resolve_screenshots_dir(instance_id).await?;
        let fallback = self.paths.root.clone();
        let target_dir = dest_dir_override.unwrap_or_else(|| resolve_user_desktop_dir(&fallback));

        tokio::fs::create_dir_all(&target_dir)
            .await
            .map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: target_dir.clone(),
                    message: err.to_string(),
                })
            })?;

        let mut exported_paths = Vec::with_capacity(file_names.len());
        for name in file_names {
            let src = dir.join(name);
            if !tokio::fs::try_exists(&src).await.unwrap_or(false) {
                return Err(OreError::NotFound {
                    entity: "screenshot",
                    id: name.clone(),
                });
            }
            let dst = unique_export_destination(&target_dir, name);
            let tmp = dst.with_extension("ore-export.part");
            tokio::fs::copy(&src, &tmp).await.map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: tmp.clone(),
                    message: err.to_string(),
                })
            })?;
            tokio::fs::rename(&tmp, &dst).await.map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: dst.clone(),
                    message: err.to_string(),
                })
            })?;
            exported_paths.push(dst);
        }

        Ok(ScreenshotExportOutcome {
            target_dir,
            exported_count: exported_paths.len() as u32,
            exported_paths,
        })
    }

    /// Safely deletes one or more screenshots from disk and removes any stale cached thumbnails.
    pub async fn delete_screenshots(
        &self,
        instance_id: Uuid,
        file_names: &[String],
    ) -> OreResult<ScreenshotDeleteOutcome> {
        if file_names.is_empty() {
            return Ok(ScreenshotDeleteOutcome {
                deleted_count: 0,
                deleted_files: Vec::new(),
            });
        }
        for name in file_names {
            validate_screenshot_file_name(name)?;
        }
        let (slug, dir) = self.resolve_screenshots_dir(instance_id).await?;
        let thumb_dir = self.thumb_cache_dir();

        let mut deleted_files = Vec::new();
        for name in file_names {
            let path = dir.join(name);
            let meta = tokio::fs::metadata(&path).await.ok();
            if meta.is_some() {
                tokio::fs::remove_file(&path).await.map_err(|err| {
                    OreError::Storage(StorageError::Io {
                        path: path.clone(),
                        message: err.to_string(),
                    })
                })?;
                if let Some(m) = meta {
                    let mtime_ns = modified_nanos(&m);
                    let thumb_path = thumb_file_path(&thumb_dir, &slug, name, m.len(), mtime_ns);
                    let _ = tokio::fs::remove_file(&thumb_path).await;
                }
                deleted_files.push(name.clone());
            }
        }

        Ok(ScreenshotDeleteOutcome {
            deleted_count: deleted_files.len() as u32,
            deleted_files,
        })
    }

    /// Sets the specified screenshot as OreLauncher's active custom static wallpaper immediately.
    pub async fn set_as_launcher_wallpaper(
        &self,
        instance_id: Uuid,
        file_name: &str,
        selected_instance_id: Option<Uuid>,
    ) -> OreResult<BackdropRuntimeSnapshot> {
        let path = self.resolve_screenshot_path(instance_id, file_name).await?;
        self.backdrop
            .update_config(
                BackdropSettingsPatch {
                    mode: Some(BackdropMode::CustomImage),
                    custom_wallpaper_path: Some(Some(path)),
                    ..Default::default()
                },
                selected_instance_id,
            )
            .await
    }
}

fn mime_for_file_name(file_name: &str) -> &'static str {
    match Path::new(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        _ => "image/png",
    }
}

fn unique_export_destination(dir: &Path, file_name: &str) -> PathBuf {
    let direct = dir.join(file_name);
    if !direct.exists() {
        return direct;
    }
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("screenshot");
    let ext = Path::new(file_name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("png");
    for idx in 1..=9999 {
        let candidate = dir.join(format!("{stem}_{idx}.{ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(format!("{stem}_{}.{ext}", Uuid::new_v4().simple()))
}

fn modified_nanos(meta: &fs::Metadata) -> u128 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

fn thumb_file_path(
    thumb_dir: &Path,
    slug: &str,
    file_name: &str,
    size_bytes: u64,
    mtime_ns: u128,
) -> PathBuf {
    let mut hasher = Sha256::new();
    hasher.update(slug.as_bytes());
    hasher.update(b":");
    hasher.update(file_name.as_bytes());
    hasher.update(b":");
    hasher.update(size_bytes.to_le_bytes());
    hasher.update(b":");
    hasher.update(mtime_ns.to_le_bytes());
    let digest = hex::encode(hasher.finalize());
    thumb_dir.join(format!("{}.png", &digest[..24]))
}

/// Parses Minecraft's canonical `YYYY-MM-DD_HH.MM.SS` screenshot filename prefix into Unix ms.
pub fn parse_minecraft_filename_timestamp_ms(file_name: &str) -> Option<i64> {
    let stem = Path::new(file_name).file_stem()?.to_str()?;
    let candidate = stem.get(..19)?;
    let naive = NaiveDateTime::parse_from_str(candidate, "%Y-%m-%d_%H.%M.%S").ok()?;
    let local_dt = Local
        .from_local_datetime(&naive)
        .earliest()
        .or_else(|| Local.from_local_datetime(&naive).latest())?;
    Some(local_dt.timestamp_millis())
}

fn resolve_capture_timestamp_ms(file_name: &str, meta: &fs::Metadata) -> i64 {
    if let Some(ms) = parse_minecraft_filename_timestamp_ms(file_name) {
        return ms;
    }
    meta.modified()
        .or_else(|_| meta.created())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Parses image `(width, height)` directly from PNG, JPEG, or WebP headers without full decoding.
pub fn parse_image_dimensions(path: &Path) -> Option<(u32, u32)> {
    let mut file = File::open(path).ok()?;
    let mut head = [0u8; 32];
    let n = file.read(&mut head).ok()?;
    if n < 12 {
        return None;
    }

    // PNG: 8-byte signature + 4-byte length + "IHDR" + u32be width + u32be height
    if n >= 24
        && head[..8] == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]
        && &head[12..16] == b"IHDR"
    {
        let w = u32::from_be_bytes([head[16], head[17], head[18], head[19]]);
        let h = u32::from_be_bytes([head[20], head[21], head[22], head[23]]);
        return (w > 0 && h > 0).then_some((w, h));
    }

    // WebP: "RIFF" <len> "WEBP" ("VP8X" | "VP8L" | "VP8 ")
    if n >= 30 && &head[0..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        if &head[12..16] == b"VP8X" {
            let w = 1 + u32::from_le_bytes([head[24], head[25], head[26], 0]);
            let h = 1 + u32::from_le_bytes([head[27], head[28], head[29], 0]);
            return (w > 0 && h > 0).then_some((w, h));
        }
        if &head[12..16] == b"VP8L" && head[20] == 0x2F {
            let bits = u32::from_le_bytes([head[21], head[22], head[23], head[24]]);
            let w = (bits & 0x3FFF) + 1;
            let h = ((bits >> 14) & 0x3FFF) + 1;
            return (w > 0 && h > 0).then_some((w, h));
        }
        if &head[12..16] == b"VP8 " && head[23] == 0x9D && head[24] == 0x01 && head[25] == 0x2A {
            let w = u32::from(u16::from_le_bytes([head[26], head[27]]) & 0x3FFF);
            let h = u32::from(u16::from_le_bytes([head[28], head[29]]) & 0x3FFF);
            return (w > 0 && h > 0).then_some((w, h));
        }
    }

    // JPEG: SOI (FF D8) -> scan markers for SOF0..SOF3 / SOF5..SOF7 / SOF9..SOF11 / SOF13..SOF15
    if head[0] == 0xFF && head[1] == 0xD8 {
        file.seek(SeekFrom::Start(2)).ok()?;
        let mut reader = BufReader::new(file);
        let mut marker_buf = [0u8; 2];
        for _ in 0..512 {
            // Skip any fill 0xFF bytes before marker code.
            let mut byte = [0u8; 1];
            reader.read_exact(&mut byte).ok()?;
            while byte[0] != 0xFF {
                reader.read_exact(&mut byte).ok()?;
            }
            while byte[0] == 0xFF {
                reader.read_exact(&mut byte).ok()?;
            }
            let marker = byte[0];
            if marker == 0xD9 || marker == 0xDA {
                break;
            }
            if matches!(marker, 0x01 | 0xD0..=0xD7) {
                continue;
            }
            reader.read_exact(&mut marker_buf).ok()?;
            let seg_len = u16::from_be_bytes(marker_buf) as usize;
            if seg_len < 2 {
                break;
            }
            let is_sof = matches!(
                marker,
                0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
            );
            if is_sof && seg_len >= 7 {
                let mut sof = [0u8; 5];
                reader.read_exact(&mut sof).ok()?;
                let h = u32::from(u16::from_be_bytes([sof[1], sof[2]]));
                let w = u32::from(u16::from_be_bytes([sof[3], sof[4]]));
                return (w > 0 && h > 0).then_some((w, h));
            }
            let skip = (seg_len - 2) as i64;
            reader.seek(SeekFrom::Current(skip)).ok()?;
        }
    }

    None
}

/// Ensures a cached `<= 480px`-wide PNG thumbnail exists for large PNG screenshots.
/// Returns `None` when the original image is already compact or thumbnailing is skipped.
fn ensure_png_thumbnail(
    src_path: &Path,
    thumb_path: &Path,
    width: u32,
    height: u32,
    size_bytes: u64,
) -> Option<PathBuf> {
    if width <= THUMB_MAX_WIDTH
        || height == 0
        || size_bytes > MAX_THUMB_SOURCE_BYTES
        || u64::from(width).saturating_mul(u64::from(height)) > MAX_DECODE_PIXELS
    {
        return None;
    }
    if !src_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
    {
        return None;
    }
    if thumb_path.is_file() {
        return Some(thumb_path.to_path_buf());
    }

    let file = File::open(src_path).ok()?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let info = reader.info();
    let src_w = info.width;
    let src_h = info.height;
    if src_w <= THUMB_MAX_WIDTH || src_h == 0 {
        return None;
    }

    let buf_size = reader.output_buffer_size()?;
    let mut raw = vec![0u8; buf_size];
    let frame = reader.next_frame(&mut raw).ok()?;
    let src_bytes = &raw[..frame.buffer_size()];
    let channels: usize = match frame.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        png::ColorType::Indexed => return None,
    };

    let dst_w = THUMB_MAX_WIDTH;
    let dst_h = ((u64::from(src_h) * u64::from(dst_w)) / u64::from(src_w)).max(1) as u32;
    let mut dst_rgba = vec![0u8; (dst_w as usize) * (dst_h as usize) * 4];

    for dy in 0..dst_h {
        let sy0 = ((u64::from(dy) * u64::from(src_h)) / u64::from(dst_h)) as usize;
        let sy1 = (((u64::from(dy + 1) * u64::from(src_h)) / u64::from(dst_h)) as usize)
            .max(sy0 + 1)
            .min(src_h as usize);
        for dx in 0..dst_w {
            let sx0 = ((u64::from(dx) * u64::from(src_w)) / u64::from(dst_w)) as usize;
            let sx1 = (((u64::from(dx + 1) * u64::from(src_w)) / u64::from(dst_w)) as usize)
                .max(sx0 + 1)
                .min(src_w as usize);

            let (mut r, mut g, mut b, mut a, mut count) = (0u64, 0u64, 0u64, 0u64, 0u64);
            for sy in sy0..sy1 {
                let row_off = sy * (src_w as usize) * channels;
                for sx in sx0..sx1 {
                    let off = row_off + sx * channels;
                    if off + channels > src_bytes.len() {
                        continue;
                    }
                    match channels {
                        4 => {
                            r += u64::from(src_bytes[off]);
                            g += u64::from(src_bytes[off + 1]);
                            b += u64::from(src_bytes[off + 2]);
                            a += u64::from(src_bytes[off + 3]);
                        }
                        3 => {
                            r += u64::from(src_bytes[off]);
                            g += u64::from(src_bytes[off + 1]);
                            b += u64::from(src_bytes[off + 2]);
                            a += 255;
                        }
                        2 => {
                            let l = u64::from(src_bytes[off]);
                            r += l;
                            g += l;
                            b += l;
                            a += u64::from(src_bytes[off + 1]);
                        }
                        _ => {
                            let l = u64::from(src_bytes[off]);
                            r += l;
                            g += l;
                            b += l;
                            a += 255;
                        }
                    }
                    count += 1;
                }
            }
            let out_off = ((dy as usize) * (dst_w as usize) + (dx as usize)) * 4;
            if let (Some(cr), Some(cg), Some(cb), Some(ca)) = (
                r.checked_div(count),
                g.checked_div(count),
                b.checked_div(count),
                a.checked_div(count),
            ) {
                dst_rgba[out_off] = cr as u8;
                dst_rgba[out_off + 1] = cg as u8;
                dst_rgba[out_off + 2] = cb as u8;
                dst_rgba[out_off + 3] = ca as u8;
            }
        }
    }

    if let Some(parent) = thumb_path.parent() {
        fs::create_dir_all(parent).ok()?;
    }
    let tmp_path = thumb_path.with_extension("part");
    {
        let out_file = File::create(&tmp_path).ok()?;
        let mut encoder = png::Encoder::new(out_file, dst_w, dst_h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&dst_rgba).ok()?;
    }
    if fs::rename(&tmp_path, thumb_path).is_err() {
        let _ = fs::remove_file(&tmp_path);
        return None;
    }
    Some(thumb_path.to_path_buf())
}

fn scan_screenshots_blocking(
    slug: &str,
    dir: &Path,
    thumb_dir: &Path,
) -> OreResult<Vec<InstanceScreenshot>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }

    let entries = fs::read_dir(dir).map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: dir.to_path_buf(),
            message: err.to_string(),
        })
    })?;

    let mut items = Vec::new();
    for entry_res in entries {
        let Ok(entry) = entry_res else {
            continue;
        };
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(file_name) = entry.file_name().to_str().map(ToOwned::to_owned) else {
            continue;
        };
        if validate_screenshot_file_name(&file_name).is_err() {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };

        let size_bytes = meta.len();
        let mtime_ns = modified_nanos(&meta);
        let captured_at_ms = resolve_capture_timestamp_ms(&file_name, &meta);
        let (width, height) = parse_image_dimensions(&path).unwrap_or((0, 0));
        let image_uri = local_path_to_file_uri(&path);
        let thumb_candidate = thumb_file_path(thumb_dir, slug, &file_name, size_bytes, mtime_ns);
        let thumbnail_uri =
            ensure_png_thumbnail(&path, &thumb_candidate, width, height, size_bytes)
                .map(|p| local_path_to_file_uri(&p))
                .unwrap_or_else(|| image_uri.clone());

        let display_name = Path::new(&file_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&file_name)
            .to_owned();

        items.push(InstanceScreenshot {
            file_name,
            display_name,
            file_path: path,
            image_uri,
            thumbnail_uri,
            width,
            height,
            size_bytes,
            captured_at_ms,
        });
    }

    items.sort_by(|a, b| {
        b.captured_at_ms
            .cmp(&a.captured_at_ms)
            .then_with(|| b.file_name.cmp(&a.file_name))
    });
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::{InMemoryAppSecretStore, SettingsService};
    use crate::settings_store::InMemorySettingsRepository;
    use ore_domain::{
        EditionInstanceConfig, GameEdition, Instance, InstanceStatus, JavaInstanceConfig,
        ModLoaderKind,
    };
    use ore_edition_java::LocalPanoramaCatalog;
    use ore_event::EventBus;
    use ore_storage_sqlite::SqliteDatabase;

    fn write_test_png(
        path: &Path,
        width: u32,
        height: u32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let file = File::create(path)?;
        let mut enc = png::Encoder::new(file, width, height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header()?;
        let data = vec![128u8; (width as usize) * (height as usize) * 4];
        writer.write_image_data(&data)?;
        Ok(())
    }

    #[test]
    fn validates_screenshot_names_and_rejects_traversal() {
        assert!(validate_screenshot_file_name("2026-12-27_21.14.08.png").is_ok());
        assert!(validate_screenshot_file_name("sunset.JPG").is_ok());
        assert!(validate_screenshot_file_name("cave.webp").is_ok());
        assert!(validate_screenshot_file_name("../escape.png").is_err());
        assert!(validate_screenshot_file_name("sub/shot.png").is_err());
        assert!(validate_screenshot_file_name(".hidden.png").is_err());
        assert!(validate_screenshot_file_name("readme.txt").is_err());
    }

    #[test]
    fn parses_minecraft_filename_timestamp() {
        let ts = parse_minecraft_filename_timestamp_ms("2026-12-27_21.14.08.png");
        assert!(ts.is_some());
        let ts2 = parse_minecraft_filename_timestamp_ms("2026-12-27_21.14.08_2.png");
        assert_eq!(ts, ts2);
        assert!(parse_minecraft_filename_timestamp_ms("custom_shot.png").is_none());
    }

    #[tokio::test]
    async fn lists_thumbnails_exports_sets_wallpaper_and_deletes_screenshots()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = std::env::temp_dir().join(format!("ore-shot-svc-{}", Uuid::new_v4().simple()));
        let paths = AppPaths::from_root(&tmp);
        let db = Arc::new(SqliteDatabase::open_in_memory().await?);
        let events = EventBus::default();
        let settings = Arc::new(SettingsService::new(
            Arc::new(InMemorySettingsRepository::default()),
            Arc::new(InMemoryAppSecretStore::default()),
            events.clone(),
        ));
        let catalog = Arc::new(LocalPanoramaCatalog::new(
            paths.versions_dir.clone(),
            paths.assets_dir.clone(),
            paths.instances_dir.clone(),
        ));
        let backdrop = Arc::new(BackdropService::new(
            catalog,
            db.clone(),
            db.clone(),
            settings.clone(),
            events,
        ));
        let svc = ScreenshotService::new(db.clone(), backdrop.clone(), paths.clone());

        let inst_id = Uuid::new_v4();
        let now = chrono::Utc::now();
        db.upsert(&Instance {
            id: inst_id,
            slug: "shot-test".to_owned(),
            name: "Shot Test".to_owned(),
            edition: GameEdition::Java,
            game_version: "1.21.4".to_owned(),
            loader_kind: ModLoaderKind::Vanilla,
            loader_version: None,
            edition_config: EditionInstanceConfig::Java(JavaInstanceConfig::default()),
            status: InstanceStatus::Ready,
            icon_ref: None,
            total_play_secs: 0,
            last_played_at: None,
            created_at: now,
            updated_at: now,
        })
        .await?;

        let shot_dir = svc.ensure_screenshots_dir(inst_id).await?;
        write_test_png(&shot_dir.join("2026-12-27_21.14.08.png"), 640, 360)?;
        write_test_png(&shot_dir.join("2026-12-26_10.00.00.png"), 320, 180)?;
        fs::write(shot_dir.join("ignore.txt"), b"not an image")?;

        let list = svc.list_screenshots(inst_id).await?;
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].file_name, "2026-12-27_21.14.08.png");
        assert_eq!((list[0].width, list[0].height), (640, 360));
        assert_ne!(
            list[0].thumbnail_uri, list[0].image_uri,
            "640px PNG must generate a cached <=480px thumbnail"
        );
        assert_eq!(list[1].file_name, "2026-12-26_10.00.00.png");
        assert_eq!((list[1].width, list[1].height), (320, 180));
        assert_eq!(
            list[1].thumbnail_uri, list[1].image_uri,
            "320px compact PNG should reuse original URI without extra thumbnail"
        );

        let data_uri = svc
            .read_screenshot_data_uri(inst_id, "2026-12-27_21.14.08.png")
            .await?;
        assert!(data_uri.starts_with("data:image/png;base64,"));

        let export_dir = tmp.join("desktop-export");
        let export_res = svc
            .export_screenshots_to_desktop(
                inst_id,
                &["2026-12-27_21.14.08.png".to_owned()],
                Some(export_dir.clone()),
            )
            .await?;
        assert_eq!(export_res.exported_count, 1);
        assert!(export_res.exported_paths[0].is_file());

        let snap = svc
            .set_as_launcher_wallpaper(inst_id, "2026-12-27_21.14.08.png", Some(inst_id))
            .await?;
        assert_eq!(snap.settings.mode, BackdropMode::CustomImage);
        assert_eq!(
            snap.settings.custom_wallpaper_path,
            Some(shot_dir.join("2026-12-27_21.14.08.png"))
        );

        let del_res = svc
            .delete_screenshots(inst_id, &["2026-12-26_10.00.00.png".to_owned()])
            .await?;
        assert_eq!(del_res.deleted_count, 1);
        assert_eq!(svc.list_screenshots(inst_id).await?.len(), 1);

        let _ = fs::remove_dir_all(&tmp);
        Ok(())
    }
}
