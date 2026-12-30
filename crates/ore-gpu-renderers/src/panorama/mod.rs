//! Hardware-accelerated 3D Minecraft cubemap panorama renderer (`ore.panorama`).

mod loader;
mod renderer;
mod shader;

use std::sync::{Arc, Mutex, OnceLock};

pub use renderer::PanoramaRenderer;

/// Base horizontal spin speed matching Minecraft Java Edition title screen (~2.2 deg/s at 1.0×).
pub(super) const BASE_SPIN_DEG_PER_SEC: f32 = 2.2;
/// Base vertical camera pitch looking slightly downward across the Minecraft horizon (deg).
pub(super) const BASE_PITCH_DEG: f32 = 8.0;
/// Subtle vertical breathing amplitude (deg).
pub(super) const PITCH_WAVE_AMP_DEG: f32 = 2.5;
/// Maximum horizontal 3D camera parallax yaw offset (deg) at `|parallaxX| == 1.0`.
pub(super) const MAX_PARALLAX_YAW_DEG: f32 = 4.5;
/// Maximum vertical 3D camera parallax pitch offset (deg) at `|parallaxY| == 1.0`.
pub(super) const MAX_PARALLAX_PITCH_DEG: f32 = 2.5;
/// Maximum per-face dimension accepted after optional downscale (caps VRAM & decode cost).
pub(super) const MAX_FACE_DIM: u32 = 1024;
/// Smooth fade-in duration when a newly decoded cubemap uploads (seconds).
pub(super) const FADE_IN_DURATION_SECS: f32 = 0.32;

/// Maps WGSL `texture_cube` array layers (`0..6` = `+X, -X, +Y, -Y, +Z, -Z`) to
/// Minecraft Java Edition `panorama_0..5.png` indices:
/// - Layer 0 (`+X`, Right)  <- `panorama_1.png`
/// - Layer 1 (`-X`, Left)   <- `panorama_3.png`
/// - Layer 2 (`+Y`, Top)    <- `panorama_4.png`
/// - Layer 3 (`-Y`, Bottom) <- `panorama_5.png`
/// - Layer 4 (`+Z`, Front)  <- `panorama_0.png`
/// - Layer 5 (`-Z`, Back)   <- `panorama_2.png`
pub(crate) const CUBE_LAYER_TO_MC_FACE: [usize; 6] = [1, 3, 4, 5, 0, 2];

#[derive(Clone)]
pub(super) struct MipLevel {
    pub(super) size: u32,
    pub(super) rgba: Vec<u8>,
}

/// Complete 6-face decoded cubemap with pre-generated mipmap chains in WGSL layer order.
#[derive(Clone)]
pub(super) struct DecodedCubemap {
    pub(super) face_size: u32,
    pub(super) mip_count: u32,
    /// Indexed by WGSL cubemap layer (`0..6`), each holding `mip_count` levels from `face_size` down.
    pub(super) layers: Vec<Vec<MipLevel>>,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct PanoramaSourceKey {
    pub(super) archive_kind: String,
    pub(super) source_path: String,
    pub(super) entry_prefix: String,
}

struct CachedCubemapEntry {
    key: PanoramaSourceKey,
    cubemap: Arc<DecodedCubemap>,
}

/// Bounded single-entry process-wide decoded cubemap cache so page transitions & ThemeProvider
/// remounts reuse the active decoded panorama on frame 0 without retaining multiple ~24MB sets.
static DECODED_PANORAMA_CACHE: OnceLock<Mutex<Option<CachedCubemapEntry>>> = OnceLock::new();

fn panorama_cache() -> &'static Mutex<Option<CachedCubemapEntry>> {
    DECODED_PANORAMA_CACHE.get_or_init(|| Mutex::new(None))
}

pub(super) fn lookup_cached_cubemap(key: &PanoramaSourceKey) -> Option<Arc<DecodedCubemap>> {
    let guard = panorama_cache().lock().ok()?;
    let entry = guard.as_ref()?;
    if &entry.key == key {
        Some(Arc::clone(&entry.cubemap))
    } else {
        None
    }
}

pub(super) fn store_cached_cubemap(key: PanoramaSourceKey, cubemap: Arc<DecodedCubemap>) {
    if let Ok(mut guard) = panorama_cache().lock() {
        *guard = Some(CachedCubemapEntry { key, cubemap });
    }
}
