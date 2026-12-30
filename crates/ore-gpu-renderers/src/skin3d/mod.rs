//! Hardware-accelerated 3D Minecraft character skin renderer (`ore.skin3d`).

mod decoder;
mod math;
mod mesh;
mod pipeline;
mod renderer;
mod shader;

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

pub use renderer::Skin3DRenderer;

pub(super) const MSAA_SAMPLES: u32 = 4;
/// Viewports whose largest physical dimension is at or below this threshold (e.g. Steam Deck
/// 1280×800 or 1080p 100%–150% DPI) automatically render at 2× SSAA + 4× MSAA, while HiDPI
/// 2×/3× viewports already have high physical density and stay at 1× + 4× MSAA.
pub(super) const ADAPTIVE_SSAA_MAX_INPUT_DIM: u32 = 520;
pub(super) const MAX_SSAA_DIM: u32 = 1040;
pub(super) const MAX_TEXTURE_DIM: u32 = 1024;
const MAX_CACHED_TEXTURES: usize = 64;
pub(super) const VERTEX_STRIDE_BYTES: usize = 48;

/// Process-wide decoded RGBA texture caches shared across HomePage and WardrobePage
/// `Skin3DCanvas` mounts so switching pages renders the exact real skin & cape on frame 0
/// with zero dummy-model flicker and zero redundant PNG decoding.
static DECODED_SKIN_CACHE: OnceLock<Mutex<HashMap<String, DecodedRgbaImage>>> = OnceLock::new();
static DECODED_CAPE_CACHE: OnceLock<Mutex<HashMap<String, DecodedRgbaImage>>> = OnceLock::new();

pub(super) fn skin_cache() -> &'static Mutex<HashMap<String, DecodedRgbaImage>> {
    DECODED_SKIN_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(super) fn cape_cache() -> &'static Mutex<HashMap<String, DecodedRgbaImage>> {
    DECODED_CAPE_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(super) fn lookup_cached_texture(
    cache: &Mutex<HashMap<String, DecodedRgbaImage>>,
    path: &str,
) -> Option<DecodedRgbaImage> {
    cache.lock().ok()?.get(path).cloned()
}

pub(super) fn insert_cached_texture(
    cache: &Mutex<HashMap<String, DecodedRgbaImage>>,
    path: String,
    img: DecodedRgbaImage,
) {
    if let Ok(mut map) = cache.lock() {
        if map.len() >= MAX_CACHED_TEXTURES && !map.contains_key(&path) {
            map.clear();
        }
        map.insert(path, img);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SkinPose {
    Idle,
    Walk,
    Wave,
}

impl SkinPose {
    pub(super) fn from_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "walk" => Self::Walk,
            "wave" => Self::Wave,
            _ => Self::Idle,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Vertex {
    pub(super) pos: [f32; 3],
    pub(super) normal: [f32; 3],
    pub(super) uv: [f32; 2],
    /// Exact UV island bounds `[u_min, v_min, u_max, v_max]` for this quad face.
    pub(super) uv_bounds: [f32; 4],
}

#[derive(Clone)]
pub(super) struct DecodedRgbaImage {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) rgba: Vec<u8>,
}

pub(super) struct PendingTextureUpdate {
    pub(super) generation: u64,
    pub(super) image: Option<DecodedRgbaImage>,
}
