//! Hardware-accelerated 3D Minecraft character skin renderer (`ore.skin3d`) using `nsh-gpu` (`wgpu`).
//!
//! Features:
//! - Articulated 6-part Minecraft humanoid (Head, Body, Right/Left Arms, Right/Left Legs)
//!   supporting both Classic (4px) and Slim/Alex (3px) arm models;
//! - Full 6-part second-layer Overlay (Hat, Jacket, Left/Right Sleeves, Left/Right Pants)
//!   rendered double-sided with alpha cutout (`discard`) and front-facing normal flip;
//! - Optional Mojang Cape (`10×16×1`) anchored to the upper back with gentle pose-aware sway;
//! - Asynchronous off-thread PNG decoding (`64×64`, legacy `64×32` auto-conversion with mirrored
//!   left limbs, and HD skins up to `1024×1024`) woken cleanly via `GpuWaker`;
//! - Adaptive 2× SSAA (auto-enabled on 1× DPI / Steam Deck viewports, 1× on HiDPI) +
//!   4× MSAA silhouette antialiasing with analytical sharp pixel-art texture filtering (`fwidth`
//!   with per-face UV island clamping to prevent atlas bleeding), premultiplied alpha sRGB output,
//!   and on-demand rendering (`animating()` pauses when static).
//! - 100% safe Rust (`unsafe_code = "forbid"`).

use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use nsh_core::JsonValue;
use nsh_gpu::{GpuContext, GpuFrame, GpuRenderer, GpuWaker, wgpu};

const MSAA_SAMPLES: u32 = 4;
/// Viewports whose largest physical dimension is at or below this threshold (e.g. Steam Deck
/// 1280×800 or 1080p 100%–150% DPI) automatically render at 2× SSAA + 4× MSAA, while HiDPI
/// 2×/3× viewports already have high physical density and stay at 1× + 4× MSAA.
const ADAPTIVE_SSAA_MAX_INPUT_DIM: u32 = 520;
const MAX_SSAA_DIM: u32 = 1040;
const MAX_TEXTURE_DIM: u32 = 1024;
const MAX_CACHED_TEXTURES: usize = 64;
const VERTEX_STRIDE_BYTES: usize = 48;

/// Process-wide decoded RGBA texture caches shared across HomePage and WardrobePage
/// `Skin3DCanvas` mounts so switching pages renders the exact real skin & cape on frame 0
/// with zero dummy-model flicker and zero redundant PNG decoding.
static DECODED_SKIN_CACHE: OnceLock<Mutex<HashMap<String, DecodedRgbaImage>>> = OnceLock::new();
static DECODED_CAPE_CACHE: OnceLock<Mutex<HashMap<String, DecodedRgbaImage>>> = OnceLock::new();

fn skin_cache() -> &'static Mutex<HashMap<String, DecodedRgbaImage>> {
    DECODED_SKIN_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cape_cache() -> &'static Mutex<HashMap<String, DecodedRgbaImage>> {
    DECODED_CAPE_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn lookup_cached_texture(
    cache: &Mutex<HashMap<String, DecodedRgbaImage>>,
    path: &str,
) -> Option<DecodedRgbaImage> {
    cache.lock().ok()?.get(path).cloned()
}

fn insert_cached_texture(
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

const SKIN_SHADER_WGSL: &str = r#"
struct Uniforms {
    mvp: mat4x4<f32>,
    model_rot: mat4x4<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var skin_tex: texture_2d<f32>;
@group(0) @binding(2) var skin_sampler: sampler;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) uv_bounds: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) @interpolate(flat) uv_bounds: vec4<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var out: VsOut;
    out.clip_pos = u.mvp * vec4<f32>(in.pos, 1.0);
    out.world_normal = normalize((u.model_rot * vec4<f32>(in.normal, 0.0)).xyz);
    out.uv = in.uv;
    out.uv_bounds = in.uv_bounds;
    return out;
}

fn compute_shade(normal: vec3<f32>) -> f32 {
    let key_light = normalize(vec3<f32>(0.45, 0.72, 0.52));
    let fill_light = normalize(vec3<f32>(-0.55, 0.25, -0.35));
    let n = normalize(normal);
    let diff_key = max(dot(n, key_light), 0.0) * 0.42;
    let diff_fill = max(dot(n, fill_light), 0.0) * 0.14;
    return clamp(0.62 + diff_key + diff_fill, 0.46, 1.12);
}

// Analytical sharp pixel-art anti-aliasing: keeps Minecraft texel interiors 100% crisp and
// unblurred while smoothly anti-aliasing ~1 screen pixel across texel seams, strictly clamped
// inside the face's UV island bounds to prevent 64x64 atlas cross-bleeding.
fn sample_sharp_opaque(uv: vec2<f32>, bounds: vec4<f32>) -> vec4<f32> {
    let tex_size = vec2<f32>(textureDimensions(skin_tex));
    let uv_texel = uv * tex_size;
    let fw = max(fwidth(uv_texel), vec2<f32>(1e-5));
    let seam = floor(uv_texel + vec2<f32>(0.5));
    let aa_texel = seam + clamp((uv_texel - seam) / fw, vec2<f32>(-0.5), vec2<f32>(0.5));
    let half_texel = vec2<f32>(0.5) / tex_size;
    let min_uv = bounds.xy + half_texel;
    let max_uv = max(min_uv, bounds.zw - half_texel);
    let clamped_uv = clamp(aa_texel / tex_size, min_uv, max_uv);
    return textureSample(skin_tex, skin_sampler, clamped_uv);
}

// Premultiplied-alpha sharp pixel-art sampling for 2nd-layer overlay (Hat/Hair/Jacket/Sleeves):
// evaluates in premultiplied space via integer texel loads so transparent pixels with dirty RGB
// never bleed dark/magenta fringes into opaque hair/clothing edges.
fn sample_sharp_overlay_premul(uv: vec2<f32>, bounds: vec4<f32>) -> vec4<f32> {
    let dims = vec2<i32>(textureDimensions(skin_tex));
    let tex_size = vec2<f32>(dims);
    let uv_texel = uv * tex_size;
    let fw = max(fwidth(uv_texel), vec2<f32>(1e-5));
    let seam = floor(uv_texel + vec2<f32>(0.5));
    let frac_t = clamp((uv_texel - seam) / fw, vec2<f32>(-0.5), vec2<f32>(0.5)) + vec2<f32>(0.5);

    let min_idx = clamp(vec2<i32>(floor(bounds.xy * tex_size + vec2<f32>(1e-3))), vec2<i32>(0), dims - vec2<i32>(1));
    let max_idx = clamp(vec2<i32>(ceil(bounds.zw * tex_size - vec2<f32>(1e-3))) - vec2<i32>(1), min_idx, dims - vec2<i32>(1));

    let i1 = vec2<i32>(seam);
    let i0 = i1 - vec2<i32>(1);
    let c00_i = clamp(i0, min_idx, max_idx);
    let c10_i = clamp(vec2<i32>(i1.x, i0.y), min_idx, max_idx);
    let c01_i = clamp(vec2<i32>(i0.x, i1.y), min_idx, max_idx);
    let c11_i = clamp(i1, min_idx, max_idx);

    let t00 = textureLoad(skin_tex, c00_i, 0);
    let t10 = textureLoad(skin_tex, c10_i, 0);
    let t01 = textureLoad(skin_tex, c01_i, 0);
    let t11 = textureLoad(skin_tex, c11_i, 0);

    let p00 = vec4<f32>(t00.rgb * t00.a, t00.a);
    let p10 = vec4<f32>(t10.rgb * t10.a, t10.a);
    let p01 = vec4<f32>(t01.rgb * t01.a, t01.a);
    let p11 = vec4<f32>(t11.rgb * t11.a, t11.a);

    let top = mix(p00, p10, frac_t.x);
    let bot = mix(p01, p11, frac_t.x);
    return mix(top, bot, frac_t.y);
}

@fragment
fn fs_base(in: VsOut) -> @location(0) vec4<f32> {
    let texel = sample_sharp_opaque(in.uv, in.uv_bounds);
    let shade = compute_shade(in.world_normal);
    let rgb = clamp(texel.rgb * shade, vec3<f32>(0.0), vec3<f32>(1.0));
    // Inner base body layer is always opaque per Minecraft skin specification.
    return vec4<f32>(rgb, 1.0);
}

@fragment
fn fs_overlay(in: VsOut, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let premul = sample_sharp_overlay_premul(in.uv, in.uv_bounds);
    if (premul.a < 0.05) {
        discard;
    }
    let n = select(-in.world_normal, in.world_normal, is_front);
    let shade = compute_shade(n);
    let unpremul = premul.rgb / max(premul.a, 1e-4);
    let rgb = clamp(unpremul * shade, vec3<f32>(0.0), vec3<f32>(1.0));
    // Premultiplied alpha sRGB output as required by nsh-gpu compositing.
    return vec4<f32>(rgb * premul.a, premul.a);
}
"#;

const DOWNSAMPLE_SHADER_WGSL: &str = r#"
@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var src_sampler: sampler;

struct BlitVsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_blit(@builtin(vertex_index) vid: u32) -> BlitVsOut {
    var out: BlitVsOut;
    let x = f32((vid & 1u) << 2u) - 1.0;
    let y = f32((vid & 2u) << 1u) - 1.0;
    out.clip_pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(x * 0.5 + 0.5, 0.5 - y * 0.5);
    return out;
}

@fragment
fn fs_blit(in: BlitVsOut) -> @location(0) vec4<f32> {
    // At exact 2x->1x scale, pixel centers land halfway between each 2x2 source texel quad,
    // so hardware linear sampling performs an exact premultiplied-alpha 2x2 box resolve.
    return textureSample(src_tex, src_sampler, in.uv);
}
"#;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SkinPose {
    Idle,
    Walk,
    Wave,
}

impl SkinPose {
    fn from_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "walk" => Self::Walk,
            "wave" => Self::Wave,
            _ => Self::Idle,
        }
    }
}

#[derive(Clone, Copy)]
struct Vertex {
    pos: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    /// Exact UV island bounds `[u_min, v_min, u_max, v_max]` for this quad face.
    uv_bounds: [f32; 4],
}

#[derive(Clone)]
struct DecodedRgbaImage {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

struct PendingTextureUpdate {
    generation: u64,
    image: Option<DecodedRgbaImage>,
}

struct SsaaResolveTarget {
    view: wgpu::TextureView,
    blit_bind_group: wgpu::BindGroup,
}

struct GpuState {
    format: wgpu::TextureFormat,
    bind_group_layout: wgpu::BindGroupLayout,
    blit_bind_group_layout: wgpu::BindGroupLayout,
    pipeline_base: wgpu::RenderPipeline,
    pipeline_overlay: wgpu::RenderPipeline,
    pipeline_downsample: wgpu::RenderPipeline,
    uniform_buf: wgpu::Buffer,
    sampler: wgpu::Sampler,
    base_vertex_buf: wgpu::Buffer,
    base_vertex_capacity: usize,
    overlay_vertex_buf: wgpu::Buffer,
    overlay_vertex_capacity: usize,
    cape_vertex_buf: wgpu::Buffer,
    cape_vertex_capacity: usize,
    bind_group_classic: wgpu::BindGroup,
    bind_group_slim: wgpu::BindGroup,
    bind_group_custom_skin: Option<wgpu::BindGroup>,
    bind_group_cape: Option<wgpu::BindGroup>,
    target_size: (u32, u32),
    render_size: (u32, u32),
    msaa_color_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    ssaa_resolve: Option<SsaaResolveTarget>,
}

/// Computes the adaptive offscreen render dimensions for a target viewport `(width, height)`.
///
/// Low-DPI / handheld viewports (e.g. Steam Deck 1280×800 or 1080p desktop, `<= 520px` per side)
/// render at `2×` supersampled resolution (capped at `MAX_SSAA_DIM`) with 4× MSAA, while HiDPI
/// `2×`/`3×` viewports already have high physical density and render natively at `1×` + 4× MSAA.
fn compute_render_size(width: u32, height: u32) -> (u32, u32) {
    let w = width.max(1);
    let h = height.max(1);
    if w.max(h) <= ADAPTIVE_SSAA_MAX_INPUT_DIM {
        ((w * 2).min(MAX_SSAA_DIM), (h * 2).min(MAX_SSAA_DIM))
    } else {
        (w, h)
    }
}

/// Interactive 3D Minecraft skin renderer registered as `"ore.skin3d"`.
pub(crate) struct Skin3DRenderer {
    yaw_deg: f32,
    pitch_deg: f32,
    slim: bool,
    auto_rotate: bool,
    animate: bool,
    show_overlay: bool,
    show_cape: bool,
    pose: SkinPose,
    skin_path: Option<String>,
    cape_path: Option<String>,
    skin_generation: u64,
    cape_generation: u64,
    pending_skin: Arc<Mutex<Option<PendingTextureUpdate>>>,
    pending_cape: Arc<Mutex<Option<PendingTextureUpdate>>>,
    waker: Option<GpuWaker>,
    gpu: Option<GpuState>,
}

impl Default for Skin3DRenderer {
    fn default() -> Self {
        Self {
            yaw_deg: -24.0,
            pitch_deg: 8.0,
            slim: false,
            auto_rotate: true,
            animate: true,
            show_overlay: true,
            show_cape: true,
            pose: SkinPose::Idle,
            skin_path: None,
            cape_path: None,
            skin_generation: 0,
            cape_generation: 0,
            pending_skin: Arc::new(Mutex::new(None)),
            pending_cape: Arc::new(Mutex::new(None)),
            waker: None,
            gpu: None,
        }
    }
}

impl Skin3DRenderer {
    fn schedule_skin_load(&mut self, next_path: Option<String>) {
        if self.skin_path == next_path {
            return;
        }
        self.skin_path = next_path.clone();
        self.skin_generation = self.skin_generation.wrapping_add(1);
        let generation = self.skin_generation;

        let Some(path) = next_path.filter(|p| !p.trim().is_empty()) else {
            if let Ok(mut slot) = self.pending_skin.lock() {
                *slot = Some(PendingTextureUpdate {
                    generation,
                    image: None,
                });
            }
            if let Some(waker) = &self.waker {
                waker.wake();
            }
            return;
        };

        // Fast path: reuse already-decoded RGBA pixels from the process-wide cache on frame 0
        // (zero flicker when switching between HomePage and WardrobePage).
        if let Some(cached) = lookup_cached_texture(skin_cache(), &path) {
            if let Ok(mut guard) = self.pending_skin.lock() {
                *guard = Some(PendingTextureUpdate {
                    generation,
                    image: Some(cached),
                });
            }
            if let Some(waker) = &self.waker {
                waker.wake();
            }
            return;
        }

        let slot = Arc::clone(&self.pending_skin);
        let waker = self.waker.clone();
        std::thread::spawn(move || {
            let decoded = load_and_normalize_skin_png(Path::new(&path));
            if let Some(ref img) = decoded {
                insert_cached_texture(skin_cache(), path.clone(), img.clone());
            }
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(PendingTextureUpdate {
                    generation,
                    image: decoded,
                });
            }
            if let Some(w) = waker {
                w.wake();
            }
        });
    }

    fn schedule_cape_load(&mut self, next_path: Option<String>) {
        if self.cape_path == next_path {
            return;
        }
        self.cape_path = next_path.clone();
        self.cape_generation = self.cape_generation.wrapping_add(1);
        let generation = self.cape_generation;

        let Some(path) = next_path.filter(|p| !p.trim().is_empty()) else {
            if let Ok(mut slot) = self.pending_cape.lock() {
                *slot = Some(PendingTextureUpdate {
                    generation,
                    image: None,
                });
            }
            if let Some(waker) = &self.waker {
                waker.wake();
            }
            return;
        };

        if let Some(cached) = lookup_cached_texture(cape_cache(), &path) {
            if let Ok(mut guard) = self.pending_cape.lock() {
                *guard = Some(PendingTextureUpdate {
                    generation,
                    image: Some(cached),
                });
            }
            if let Some(waker) = &self.waker {
                waker.wake();
            }
            return;
        }

        let slot = Arc::clone(&self.pending_cape);
        let waker = self.waker.clone();
        std::thread::spawn(move || {
            let decoded = load_and_normalize_cape_png(Path::new(&path));
            if let Some(ref img) = decoded {
                insert_cached_texture(cape_cache(), path.clone(), img.clone());
            }
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(PendingTextureUpdate {
                    generation,
                    image: decoded,
                });
            }
            if let Some(w) = waker {
                w.wake();
            }
        });
    }

    fn apply_pending_textures(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };

        let skin_update = self.pending_skin.lock().ok().and_then(|mut g| g.take());
        if let Some(update) = skin_update
            && update.generation == self.skin_generation
        {
            gpu.bind_group_custom_skin = update.image.map(|img| {
                create_texture_bind_group(
                    device,
                    queue,
                    &gpu.bind_group_layout,
                    &gpu.uniform_buf,
                    &gpu.sampler,
                    img.width,
                    img.height,
                    &img.rgba,
                    "custom-skin",
                )
            });
        }

        let cape_update = self.pending_cape.lock().ok().and_then(|mut g| g.take());
        if let Some(update) = cape_update
            && update.generation == self.cape_generation
        {
            gpu.bind_group_cape = update.image.map(|img| {
                create_texture_bind_group(
                    device,
                    queue,
                    &gpu.bind_group_layout,
                    &gpu.uniform_buf,
                    &gpu.sampler,
                    img.width,
                    img.height,
                    &img.rgba,
                    "custom-cape",
                )
            });
        }
    }
}

impl GpuRenderer for Skin3DRenderer {
    fn prepare(&mut self, cx: &GpuContext<'_>) {
        self.waker = Some(cx.waker());
    }

    fn set_prop(&mut self, name: &str, value: Option<&JsonValue>) {
        match name {
            "yaw" => {
                if let Some(v) = value.and_then(JsonValue::as_f64) {
                    self.yaw_deg = v as f32;
                }
            }
            "pitch" => {
                if let Some(v) = value.and_then(JsonValue::as_f64) {
                    self.pitch_deg = (v as f32).clamp(-45.0, 45.0);
                }
            }
            "slim" => {
                self.slim = value.and_then(JsonValue::as_bool).unwrap_or(false);
            }
            "autoRotate" => {
                self.auto_rotate = value.and_then(JsonValue::as_bool).unwrap_or(true);
            }
            "animate" => {
                self.animate = value.and_then(JsonValue::as_bool).unwrap_or(true);
            }
            "showOverlay" => {
                self.show_overlay = value.and_then(JsonValue::as_bool).unwrap_or(true);
            }
            "showCape" => {
                self.show_cape = value.and_then(JsonValue::as_bool).unwrap_or(true);
            }
            "pose" => {
                if let Some(raw) = value.and_then(JsonValue::as_str) {
                    self.pose = SkinPose::from_str(raw);
                }
            }
            "skinPath" => {
                let next = value
                    .and_then(JsonValue::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned);
                self.schedule_skin_load(next);
            }
            "capePath" => {
                let next = value
                    .and_then(JsonValue::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned);
                self.schedule_cape_load(next);
            }
            _ => {}
        }
    }

    fn animating(&self) -> bool {
        self.auto_rotate || self.animate
    }

    fn render(&mut self, frame: &mut GpuFrame<'_>) {
        let width = frame.width().max(1);
        let height = frame.height().max(1);
        let format = frame.format();

        let needs_rebuild = self.gpu.as_ref().is_none_or(|g| g.format != format);
        if needs_rebuild {
            self.gpu = Some(build_gpu_state(
                frame.device(),
                frame.queue(),
                format,
                (width, height),
            ));
            // Re-upload custom textures if GPU device was recreated after background suspension.
            let current_skin = self.skin_path.take();
            let current_cape = self.cape_path.take();
            if current_skin.is_some() {
                self.schedule_skin_load(current_skin);
            }
            if current_cape.is_some() {
                self.schedule_cape_load(current_cape);
            }
        }

        self.apply_pending_textures(frame.device(), frame.queue());

        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };

        if gpu.target_size != (width, height) {
            let next_render_size = compute_render_size(width, height);
            gpu.msaa_color_view = create_msaa_color_view(
                frame.device(),
                format,
                next_render_size.0,
                next_render_size.1,
            );
            gpu.depth_view =
                create_depth_view(frame.device(), next_render_size.0, next_render_size.1);
            gpu.ssaa_resolve = if next_render_size != (width, height) {
                Some(create_ssaa_resolve_target(
                    frame.device(),
                    format,
                    next_render_size.0,
                    next_render_size.1,
                    &gpu.blit_bind_group_layout,
                    &gpu.sampler,
                ))
            } else {
                None
            };
            gpu.target_size = (width, height);
            gpu.render_size = next_render_size;
        }

        let t = if self.animate {
            frame.time().as_secs_f32()
        } else {
            0.0
        };
        let mesh = build_character_meshes(self.slim, self.pose, t, self.show_overlay);

        let base_bytes = vertices_to_bytes(&mesh.base);
        ensure_vertex_buffer(
            frame.device(),
            frame.queue(),
            &mut gpu.base_vertex_buf,
            &mut gpu.base_vertex_capacity,
            mesh.base.len(),
            &base_bytes,
            "ore-skin3d-base-verts",
        );

        let overlay_bytes = if !mesh.overlay.is_empty() {
            let bytes = vertices_to_bytes(&mesh.overlay);
            ensure_vertex_buffer(
                frame.device(),
                frame.queue(),
                &mut gpu.overlay_vertex_buf,
                &mut gpu.overlay_vertex_capacity,
                mesh.overlay.len(),
                &bytes,
                "ore-skin3d-overlay-verts",
            );
            Some(bytes.len() as u64)
        } else {
            None
        };

        let draw_cape = self.show_cape && gpu.bind_group_cape.is_some();
        let cape_bytes = if draw_cape {
            let cape_verts = build_cape_mesh(self.pose, t);
            let bytes = vertices_to_bytes(&cape_verts);
            ensure_vertex_buffer(
                frame.device(),
                frame.queue(),
                &mut gpu.cape_vertex_buf,
                &mut gpu.cape_vertex_capacity,
                cape_verts.len(),
                &bytes,
                "ore-skin3d-cape-verts",
            );
            Some((cape_verts.len() as u32, bytes.len() as u64))
        } else {
            None
        };

        let spin = if self.auto_rotate {
            (frame.time().as_secs_f32() * 0.45).sin() * 0.42
        } else {
            0.0
        };
        let yaw_rad = self.yaw_deg.to_radians() + spin;
        let pitch_rad = self.pitch_deg.to_radians();

        let aspect = width as f32 / height as f32;
        let proj = mat4_perspective(36.0_f32.to_radians(), aspect, 0.1, 100.0);
        let view = mat4_translate(0.0, -0.05, -4.45);
        let rot = mat4_mul(mat4_rot_x(pitch_rad), mat4_rot_y(yaw_rad));
        let mvp = mat4_mul(proj, mat4_mul(view, rot));

        let mut uniform_bytes = Vec::with_capacity(128);
        for v in mvp.iter().chain(rot.iter()) {
            uniform_bytes.extend_from_slice(&v.to_ne_bytes());
        }
        frame
            .queue()
            .write_buffer(&gpu.uniform_buf, 0, &uniform_bytes);

        let skin_bind_group = gpu.bind_group_custom_skin.as_ref().unwrap_or(if self.slim {
            &gpu.bind_group_slim
        } else {
            &gpu.bind_group_classic
        });

        let target = frame.target().clone();
        {
            let resolve_view = gpu
                .ssaa_resolve
                .as_ref()
                .map_or(&target, |ssaa| &ssaa.view);
            let mut pass = frame
                .encoder()
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("ore-skin3d-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &gpu.msaa_color_view,
                        depth_slice: None,
                        resolve_target: Some(resolve_view),
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Discard,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &gpu.depth_view,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(1.0),
                            store: wgpu::StoreOp::Discard,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });

            // 1. Opaque inner body parts (back-face culled)
            pass.set_pipeline(&gpu.pipeline_base);
            pass.set_bind_group(0, skin_bind_group, &[]);
            pass.set_vertex_buffer(0, gpu.base_vertex_buf.slice(..base_bytes.len() as u64));
            pass.draw(0..mesh.base.len() as u32, 0..1);

            // 2. Optional equipped Mojang cape
            if let (Some((cape_vert_count, cape_byte_len)), Some(cape_bg)) =
                (cape_bytes, gpu.bind_group_cape.as_ref())
            {
                pass.set_pipeline(&gpu.pipeline_base);
                pass.set_bind_group(0, cape_bg, &[]);
                pass.set_vertex_buffer(0, gpu.cape_vertex_buf.slice(..cape_byte_len));
                pass.draw(0..cape_vert_count, 0..1);
            }

            // 3. Double-sided second-layer overlay (Hat, Jacket, Sleeves, Pants) with sharp premul AA
            if let Some(overlay_byte_len) = overlay_bytes {
                pass.set_pipeline(&gpu.pipeline_overlay);
                pass.set_bind_group(0, skin_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.overlay_vertex_buf.slice(..overlay_byte_len));
                pass.draw(0..mesh.overlay.len() as u32, 0..1);
            }
        }

        // 4. Adaptive 2× -> 1× premultiplied-alpha hardware box downsample pass when SSAA is active.
        if let Some(ssaa) = gpu.ssaa_resolve.as_ref() {
            let mut blit_pass = frame
                .encoder()
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("ore-skin3d-ssaa-downsample"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &target,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            blit_pass.set_pipeline(&gpu.pipeline_downsample);
            blit_pass.set_bind_group(0, &ssaa.blit_bind_group, &[]);
            blit_pass.draw(0..3, 0..1);
        }
    }
}

fn ensure_vertex_buffer(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    buf: &mut wgpu::Buffer,
    capacity: &mut usize,
    vert_count: usize,
    bytes: &[u8],
    label: &str,
) {
    if vert_count > *capacity {
        *buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: (bytes.len().max(VERTEX_STRIDE_BYTES)) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        *capacity = vert_count;
    }
    if !bytes.is_empty() {
        queue.write_buffer(buf, 0, bytes);
    }
}

fn build_gpu_state(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    size: (u32, u32),
) -> GpuState {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("ore-skin3d-shader"),
        source: wgpu::ShaderSource::Wgsl(SKIN_SHADER_WGSL.into()),
    });
    let downsample_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("ore-skin3d-downsample-shader"),
        source: wgpu::ShaderSource::Wgsl(DOWNSAMPLE_SHADER_WGSL.into()),
    });

    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("ore-skin3d-bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });

    let blit_bind_group_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ore-skin3d-blit-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("ore-skin3d-layout"),
        bind_group_layouts: &[Some(&bind_group_layout)],
        immediate_size: 0,
    });
    let blit_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("ore-skin3d-blit-layout"),
        bind_group_layouts: &[Some(&blit_bind_group_layout)],
        immediate_size: 0,
    });

    let vertex_attributes = [
        wgpu::VertexAttribute {
            offset: 0,
            shader_location: 0,
            format: wgpu::VertexFormat::Float32x3,
        },
        wgpu::VertexAttribute {
            offset: 12,
            shader_location: 1,
            format: wgpu::VertexFormat::Float32x3,
        },
        wgpu::VertexAttribute {
            offset: 24,
            shader_location: 2,
            format: wgpu::VertexFormat::Float32x2,
        },
        wgpu::VertexAttribute {
            offset: 32,
            shader_location: 3,
            format: wgpu::VertexFormat::Float32x4,
        },
    ];
    let vertex_layout = wgpu::VertexBufferLayout {
        array_stride: VERTEX_STRIDE_BYTES as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &vertex_attributes,
    };

    let make_pipeline =
        |label: &str, fs_entry: &str, cull_mode: Option<wgpu::Face>, blend: wgpu::BlendState| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[Some(vertex_layout.clone())],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs_entry),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(blend),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode,
                    front_face: wgpu::FrontFace::Ccw,
                    ..wgpu::PrimitiveState::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth24Plus,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: MSAA_SAMPLES,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview_mask: None,
                cache: None,
            })
        };

    let pipeline_base = make_pipeline(
        "ore-skin3d-pipeline-base",
        "fs_base",
        Some(wgpu::Face::Back),
        wgpu::BlendState::REPLACE,
    );
    let pipeline_overlay = make_pipeline(
        "ore-skin3d-pipeline-overlay",
        "fs_overlay",
        None,
        wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
    );
    let pipeline_downsample = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ore-skin3d-pipeline-downsample"),
        layout: Some(&blit_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &downsample_shader,
            entry_point: Some("vs_blit"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &downsample_shader,
            entry_point: Some("fs_blit"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::REPLACE),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ore-skin3d-uniforms"),
        size: 128,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let initial_mesh = build_character_meshes(false, SkinPose::Idle, 0.0, true);
    let base_vertex_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ore-skin3d-base-verts"),
        size: (initial_mesh.base.len() * VERTEX_STRIDE_BYTES) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let overlay_vertex_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ore-skin3d-overlay-verts"),
        size: (initial_mesh.overlay.len() * VERTEX_STRIDE_BYTES) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let cape_vertex_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ore-skin3d-cape-verts"),
        size: (36 * VERTEX_STRIDE_BYTES) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("ore-skin3d-sharp-linear"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Nearest,
        ..wgpu::SamplerDescriptor::default()
    });

    let classic_pixels = generate_procedural_skin(false);
    let slim_pixels = generate_procedural_skin(true);
    let bind_group_classic = create_texture_bind_group(
        device,
        queue,
        &bind_group_layout,
        &uniform_buf,
        &sampler,
        64,
        64,
        &classic_pixels,
        "classic",
    );
    let bind_group_slim = create_texture_bind_group(
        device,
        queue,
        &bind_group_layout,
        &uniform_buf,
        &sampler,
        64,
        64,
        &slim_pixels,
        "slim",
    );

    let render_size = compute_render_size(size.0, size.1);
    let msaa_color_view = create_msaa_color_view(device, format, render_size.0, render_size.1);
    let depth_view = create_depth_view(device, render_size.0, render_size.1);
    let ssaa_resolve = if render_size != size {
        Some(create_ssaa_resolve_target(
            device,
            format,
            render_size.0,
            render_size.1,
            &blit_bind_group_layout,
            &sampler,
        ))
    } else {
        None
    };

    GpuState {
        format,
        bind_group_layout,
        blit_bind_group_layout,
        pipeline_base,
        pipeline_overlay,
        pipeline_downsample,
        uniform_buf,
        sampler,
        base_vertex_buf,
        base_vertex_capacity: initial_mesh.base.len(),
        overlay_vertex_buf,
        overlay_vertex_capacity: initial_mesh.overlay.len(),
        cape_vertex_buf,
        cape_vertex_capacity: 36,
        bind_group_classic,
        bind_group_slim,
        bind_group_custom_skin: None,
        bind_group_cape: None,
        target_size: size,
        render_size,
        msaa_color_view,
        depth_view,
        ssaa_resolve,
    }
}

#[allow(clippy::too_many_arguments)]
fn create_texture_bind_group(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    uniform_buf: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
    width: u32,
    height: u32,
    rgba: &[u8],
    tag: &str,
) -> wgpu::BindGroup {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(&format!("ore-skin3d-tex-{tag}")),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });

    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );

    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(&format!("ore-skin3d-bg-{tag}")),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

fn create_msaa_color_view(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ore-skin3d-msaa-color"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: MSAA_SAMPLES,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

fn create_ssaa_resolve_target(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
    blit_layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
) -> SsaaResolveTarget {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ore-skin3d-ssaa-resolve"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    let blit_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ore-skin3d-ssaa-blit-bg"),
        layout: blit_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    });
    SsaaResolveTarget {
        view,
        blit_bind_group,
    }
}

fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ore-skin3d-depth"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: MSAA_SAMPLES,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth24Plus,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

fn vertices_to_bytes(verts: &[Vertex]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(verts.len() * VERTEX_STRIDE_BYTES);
    for v in verts {
        for f in v
            .pos
            .iter()
            .chain(v.normal.iter())
            .chain(v.uv.iter())
            .chain(v.uv_bounds.iter())
        {
            bytes.extend_from_slice(&f.to_ne_bytes());
        }
    }
    bytes
}

struct CharacterMeshes {
    base: Vec<Vertex>,
    overlay: Vec<Vertex>,
}

/// Builds the 6-part inner body mesh and optional 6-part second-layer overlay mesh
/// (32 pixels tall scaled to 2.0 world units).
fn build_character_meshes(
    slim: bool,
    pose: SkinPose,
    time: f32,
    include_overlay: bool,
) -> CharacterMeshes {
    let mut base = Vec::with_capacity(6 * 36);
    let mut overlay = if include_overlay {
        Vec::with_capacity(6 * 36)
    } else {
        Vec::new()
    };

    let arm_w = if slim { 3.0 } else { 4.0 };
    let arm_offset_x = 4.0 + arm_w * 0.5;

    let (head_euler, right_arm_euler, left_arm_euler, right_leg_euler, left_leg_euler) = match pose
    {
        SkinPose::Idle => {
            let breath = (time * 2.1).sin() * 0.035;
            let arm_swing = (time * 1.6).sin() * 0.12;
            let leg_swing = (time * 1.6).sin() * 0.06;
            let head_nod = (time * 1.1).sin() * 0.04;
            let head_turn = (time * 0.7).sin() * 0.10;
            (
                [head_nod, head_turn, 0.0],
                [arm_swing, 0.0, -0.05 - breath],
                [-arm_swing, 0.0, 0.05 + breath],
                [-leg_swing, 0.0, 0.0],
                [leg_swing, 0.0, 0.0],
            )
        }
        SkinPose::Walk => {
            let stride = (time * 4.2).sin();
            let head_bob = (time * 4.2).cos().abs() * 0.04;
            (
                [head_bob, (time * 1.2).sin() * 0.08, 0.0],
                [stride * 0.55, 0.0, -0.04],
                [-stride * 0.55, 0.0, 0.04],
                [-stride * 0.52, 0.0, 0.0],
                [stride * 0.52, 0.0, 0.0],
            )
        }
        SkinPose::Wave => {
            let wave = (time * 5.2).sin() * 0.34;
            let breath = (time * 2.0).sin() * 0.03;
            (
                [-0.06 + (time * 1.5).sin() * 0.04, -0.14, 0.04],
                [-2.45, 0.0, -0.35 + wave],
                [0.06, 0.0, 0.06 + breath],
                [0.04, 0.0, 0.0],
                [-0.04, 0.0, 0.0],
            )
        }
    };

    // 1. Head (8×8×8, Hat overlay inflated +0.5px per side -> 9×9×9)
    push_mc_box(
        &mut base,
        [8.0, 8.0, 8.0],
        [8.0, 8.0, 8.0],
        [0.0, 4.0, 0.0],
        [0.0, 8.0, 0.0],
        head_euler,
        (0, 0),
        (64.0, 64.0),
    );
    if include_overlay {
        push_mc_box(
            &mut overlay,
            [9.0, 9.0, 9.0],
            [8.0, 8.0, 8.0],
            [0.0, 4.0, 0.0],
            [0.0, 8.0, 0.0],
            head_euler,
            (32, 0),
            (64.0, 64.0),
        );
    }

    // 2. Torso (8×12×4, Jacket overlay inflated +0.25px per side -> 8.5×12.5×4.5)
    push_mc_box(
        &mut base,
        [8.0, 12.0, 4.0],
        [8.0, 12.0, 4.0],
        [0.0, 0.0, 0.0],
        [0.0, 2.0, 0.0],
        [0.0, 0.0, 0.0],
        (16, 16),
        (64.0, 64.0),
    );
    if include_overlay {
        push_mc_box(
            &mut overlay,
            [8.5, 12.5, 4.5],
            [8.0, 12.0, 4.0],
            [0.0, 0.0, 0.0],
            [0.0, 2.0, 0.0],
            [0.0, 0.0, 0.0],
            (16, 32),
            (64.0, 64.0),
        );
    }

    // 3. Right Arm (pivot at shoulder y=6px)
    push_mc_box(
        &mut base,
        [arm_w, 12.0, 4.0],
        [arm_w, 12.0, 4.0],
        [0.0, -4.0, 0.0],
        [-arm_offset_x, 6.0, 0.0],
        right_arm_euler,
        (40, 16),
        (64.0, 64.0),
    );
    if include_overlay {
        push_mc_box(
            &mut overlay,
            [arm_w + 0.5, 12.5, 4.5],
            [arm_w, 12.0, 4.0],
            [0.0, -4.0, 0.0],
            [-arm_offset_x, 6.0, 0.0],
            right_arm_euler,
            (40, 32),
            (64.0, 64.0),
        );
    }

    // 4. Left Arm
    push_mc_box(
        &mut base,
        [arm_w, 12.0, 4.0],
        [arm_w, 12.0, 4.0],
        [0.0, -4.0, 0.0],
        [arm_offset_x, 6.0, 0.0],
        left_arm_euler,
        (32, 48),
        (64.0, 64.0),
    );
    if include_overlay {
        push_mc_box(
            &mut overlay,
            [arm_w + 0.5, 12.5, 4.5],
            [arm_w, 12.0, 4.0],
            [0.0, -4.0, 0.0],
            [arm_offset_x, 6.0, 0.0],
            left_arm_euler,
            (48, 48),
            (64.0, 64.0),
        );
    }

    // 5. Right Leg (pivot at hip y=-4px)
    push_mc_box(
        &mut base,
        [4.0, 12.0, 4.0],
        [4.0, 12.0, 4.0],
        [0.0, -6.0, 0.0],
        [-2.0, -4.0, 0.0],
        right_leg_euler,
        (0, 16),
        (64.0, 64.0),
    );
    if include_overlay {
        push_mc_box(
            &mut overlay,
            [4.5, 12.5, 4.5],
            [4.0, 12.0, 4.0],
            [0.0, -6.0, 0.0],
            [-2.0, -4.0, 0.0],
            right_leg_euler,
            (0, 32),
            (64.0, 64.0),
        );
    }

    // 6. Left Leg
    push_mc_box(
        &mut base,
        [4.0, 12.0, 4.0],
        [4.0, 12.0, 4.0],
        [0.0, -6.0, 0.0],
        [2.0, -4.0, 0.0],
        left_leg_euler,
        (16, 48),
        (64.0, 64.0),
    );
    if include_overlay {
        push_mc_box(
            &mut overlay,
            [4.5, 12.5, 4.5],
            [4.0, 12.0, 4.0],
            [0.0, -6.0, 0.0],
            [2.0, -4.0, 0.0],
            left_leg_euler,
            (0, 48),
            (64.0, 64.0),
        );
    }

    CharacterMeshes { base, overlay }
}

/// Builds a Mojang cape box (`10×16×1`) anchored at the player's upper back (`y = 7.9px, z = -2.4px`),
/// positioned cleanly behind both the base torso (`z = -2.0`) and jacket overlay (`z = -2.25`),
/// and tilted backward toward `-Z` so it never clips into the torso or legs.
fn build_cape_mesh(pose: SkinPose, time: f32) -> Vec<Vertex> {
    let mut verts = Vec::with_capacity(36);
    let tilt = match pose {
        SkinPose::Idle => 0.18 + (time * 1.5).sin().abs() * 0.05,
        SkinPose::Walk => 0.36 + (time * 4.2).sin().abs() * 0.14,
        SkinPose::Wave => 0.20 + (time * 2.2).sin().abs() * 0.05,
    };

    // Cape geometry: 10 wide, 16 tall, 1 thick. Outer visible side faces -Z (back of player).
    // With column-major `mat4_rot_x(+tilt)`, negative local Y rotates toward negative Z (backward).
    let [hx, hy, hz] = [5.0_f32, 8.0_f32, 0.5_f32];
    let local_center = [0.0_f32, -8.0_f32, -0.5_f32];
    let pivot = [0.0_f32, 7.9_f32, -2.4_f32];
    let rot = mat4_rot_x(tilt);
    let scale = 1.0 / 16.0;

    // Standard 64×32 Mojang cape texture layout:
    // Outer artwork face (-Z): (1, 1, 10, 16)
    // Inner face (+Z):         (12, 1, 10, 16)
    // Top (+Y):                (1, 0, 10, 1)
    // Bottom (-Y):             (11, 0, 10, 1)
    // Left edge (-X):          (0, 1, 1, 16)
    // Right edge (+X):         (11, 1, 1, 16)
    type BoxFace = ([[f32; 3]; 4], [f32; 3], [f32; 4]);
    let faces: [BoxFace; 6] = [
        // Outer back artwork (-Z)
        (
            [
                [hx, hy, -hz],
                [hx, -hy, -hz],
                [-hx, -hy, -hz],
                [-hx, hy, -hz],
            ],
            [0.0, 0.0, -1.0],
            [1.0, 1.0, 10.0, 16.0],
        ),
        // Inner side facing torso (+Z)
        (
            [[-hx, hy, hz], [-hx, -hy, hz], [hx, -hy, hz], [hx, hy, hz]],
            [0.0, 0.0, 1.0],
            [12.0, 1.0, 10.0, 16.0],
        ),
        // Right edge (+X)
        (
            [[hx, hy, hz], [hx, -hy, hz], [hx, -hy, -hz], [hx, hy, -hz]],
            [1.0, 0.0, 0.0],
            [11.0, 1.0, 1.0, 16.0],
        ),
        // Left edge (-X)
        (
            [
                [-hx, hy, -hz],
                [-hx, -hy, -hz],
                [-hx, -hy, hz],
                [-hx, hy, hz],
            ],
            [-1.0, 0.0, 0.0],
            [0.0, 1.0, 1.0, 16.0],
        ),
        // Top (+Y)
        (
            [[-hx, hy, -hz], [-hx, hy, hz], [hx, hy, hz], [hx, hy, -hz]],
            [0.0, 1.0, 0.0],
            [1.0, 0.0, 10.0, 1.0],
        ),
        // Bottom (-Y)
        (
            [
                [-hx, -hy, hz],
                [-hx, -hy, -hz],
                [hx, -hy, -hz],
                [hx, -hy, hz],
            ],
            [0.0, -1.0, 0.0],
            [11.0, 0.0, 10.0, 1.0],
        ),
    ];

    for (corners, normal, uv_rect) in faces {
        let [ru, rv, rw, rh] = uv_rect;
        let u_min = ru / 64.0;
        let u_max = (ru + rw) / 64.0;
        let v_min = rv / 32.0;
        let v_max = (rv + rh) / 32.0;
        let uv_bounds = [u_min, v_min, u_max, v_max];
        let uvs = [
            [u_min, v_min],
            [u_min, v_max],
            [u_max, v_max],
            [u_max, v_min],
        ];
        let n_rot = transform_dir(&rot, normal);
        let transformed: [Vertex; 4] = std::array::from_fn(|i| {
            let p_local = [
                corners[i][0] + local_center[0],
                corners[i][1] + local_center[1],
                corners[i][2] + local_center[2],
            ];
            let p_rot = transform_dir(&rot, p_local);
            Vertex {
                pos: [
                    (p_rot[0] + pivot[0]) * scale,
                    (p_rot[1] + pivot[1]) * scale,
                    (p_rot[2] + pivot[2]) * scale,
                ],
                normal: n_rot,
                uv: uvs[i],
                uv_bounds,
            }
        });
        for idx in [0, 1, 2, 0, 2, 3] {
            verts.push(transformed[idx]);
        }
    }

    verts
}

/// Emits 12 triangles (36 vertices) for a standard Minecraft UV-unwrapped box.
///
/// `geom_dims` controls the rendered 3D dimensions (inflated for overlays), while
/// `uv_dims` keeps the exact pixel-net UV dimensions so overlays map 1:1 without drift.
#[allow(clippy::too_many_arguments)]
fn push_mc_box(
    out: &mut Vec<Vertex>,
    geom_dims: [f32; 3],
    uv_dims: [f32; 3],
    local_center: [f32; 3],
    pivot: [f32; 3],
    euler_xyz: [f32; 3],
    uv_origin: (u32, u32),
    tex_size: (f32, f32),
) {
    let [gw, gh, gd] = geom_dims;
    let [uw, uh, ud] = uv_dims;
    let hx = gw * 0.5;
    let hy = gh * 0.5;
    let hz = gd * 0.5;
    let (u0, v0) = (uv_origin.0 as f32, uv_origin.1 as f32);
    let (tex_w, tex_h) = tex_size;

    // Standard Minecraft box net UV rectangles: (corners, normal, [u, v, rw, rh])
    type BoxFace = ([[f32; 3]; 4], [f32; 3], [f32; 4]);
    let faces: [BoxFace; 6] = [
        // Front (+Z)
        (
            [[-hx, hy, hz], [-hx, -hy, hz], [hx, -hy, hz], [hx, hy, hz]],
            [0.0, 0.0, 1.0],
            [u0 + ud, v0 + ud, uw, uh],
        ),
        // Back (-Z)
        (
            [
                [hx, hy, -hz],
                [hx, -hy, -hz],
                [-hx, -hy, -hz],
                [-hx, hy, -hz],
            ],
            [0.0, 0.0, -1.0],
            [u0 + ud + uw + ud, v0 + ud, uw, uh],
        ),
        // Right (+X)
        (
            [[hx, hy, hz], [hx, -hy, hz], [hx, -hy, -hz], [hx, hy, -hz]],
            [1.0, 0.0, 0.0],
            [u0 + ud + uw, v0 + ud, ud, uh],
        ),
        // Left (-X)
        (
            [
                [-hx, hy, -hz],
                [-hx, -hy, -hz],
                [-hx, -hy, hz],
                [-hx, hy, hz],
            ],
            [-1.0, 0.0, 0.0],
            [u0, v0 + ud, ud, uh],
        ),
        // Top (+Y)
        (
            [[-hx, hy, -hz], [-hx, hy, hz], [hx, hy, hz], [hx, hy, -hz]],
            [0.0, 1.0, 0.0],
            [u0 + ud, v0, uw, ud],
        ),
        // Bottom (-Y)
        (
            [
                [-hx, -hy, hz],
                [-hx, -hy, -hz],
                [hx, -hy, -hz],
                [hx, -hy, hz],
            ],
            [0.0, -1.0, 0.0],
            [u0 + ud + uw, v0, uw, ud],
        ),
    ];

    let rot = mat4_mul(
        mat4_rot_z(euler_xyz[2]),
        mat4_mul(mat4_rot_y(euler_xyz[1]), mat4_rot_x(euler_xyz[0])),
    );
    let scale = 1.0 / 16.0;

    for (corners, normal, uv_rect) in faces {
        let [ru, rv, rw, rh] = uv_rect;
        let u_min = ru / tex_w;
        let u_max = (ru + rw) / tex_w;
        let v_min = rv / tex_h;
        let v_max = (rv + rh) / tex_h;
        let uv_bounds = [u_min, v_min, u_max, v_max];
        let uvs = [
            [u_min, v_min],
            [u_min, v_max],
            [u_max, v_max],
            [u_max, v_min],
        ];

        let n_rot = transform_dir(&rot, normal);
        let transformed: [Vertex; 4] = std::array::from_fn(|i| {
            let p_local = [
                corners[i][0] + local_center[0],
                corners[i][1] + local_center[1],
                corners[i][2] + local_center[2],
            ];
            let p_rot = transform_dir(&rot, p_local);
            let pos = [
                (p_rot[0] + pivot[0]) * scale,
                (p_rot[1] + pivot[1]) * scale,
                (p_rot[2] + pivot[2]) * scale,
            ];
            Vertex {
                pos,
                normal: n_rot,
                uv: uvs[i],
                uv_bounds,
            }
        });

        for idx in [0, 1, 2, 0, 2, 3] {
            out.push(transformed[idx]);
        }
    }
}

/// Decodes a local PNG file into RGBA8 pixels and normalizes legacy `64×32` (2:1) skins into
/// modern `64×64` (1:1) layout with mirrored left limbs.
fn load_and_normalize_skin_png(path: &Path) -> Option<DecodedRgbaImage> {
    let file = File::open(path).ok()?;
    let decoded = decode_png_rgba(BufReader::new(file))?;
    normalize_skin_rgba(decoded)
}

/// Decodes a local Mojang cape PNG file into standard `64×32` (or proportional HD 2:1) RGBA8 pixels.
fn load_and_normalize_cape_png(path: &Path) -> Option<DecodedRgbaImage> {
    let file = File::open(path).ok()?;
    let decoded = decode_png_rgba(BufReader::new(file))?;
    normalize_cape_rgba(decoded)
}

fn decode_png_rgba<R: std::io::BufRead + std::io::Seek>(reader: R) -> Option<DecodedRgbaImage> {
    let mut decoder = png::Decoder::new(reader);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut png_reader = decoder.read_info().ok()?;
    let info = png_reader.info();
    let width = info.width;
    let height = info.height;
    if width == 0 || height == 0 || width > MAX_TEXTURE_DIM || height > MAX_TEXTURE_DIM {
        return None;
    }

    let buf_len = png_reader.output_buffer_size()?;
    let mut buf = vec![0_u8; buf_len];
    let out_info = png_reader.next_frame(&mut buf).ok()?;
    let raw = &buf[..out_info.buffer_size()];
    let pixel_count = (out_info.width as usize).checked_mul(out_info.height as usize)?;

    let rgba = match out_info.color_type {
        png::ColorType::Rgba => {
            if raw.len() < pixel_count * 4 {
                return None;
            }
            raw[..pixel_count * 4].to_vec()
        }
        png::ColorType::Rgb => {
            if raw.len() < pixel_count * 3 {
                return None;
            }
            let mut out = Vec::with_capacity(pixel_count * 4);
            for px in raw[..pixel_count * 3].chunks_exact(3) {
                out.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            if raw.len() < pixel_count * 2 {
                return None;
            }
            let mut out = Vec::with_capacity(pixel_count * 4);
            for px in raw[..pixel_count * 2].chunks_exact(2) {
                out.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            if raw.len() < pixel_count {
                return None;
            }
            let mut out = Vec::with_capacity(pixel_count * 4);
            for &g in &raw[..pixel_count] {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        png::ColorType::Indexed => return None,
    };

    Some(DecodedRgbaImage {
        width: out_info.width,
        height: out_info.height,
        rgba,
    })
}

/// Converts a decoded Minecraft skin image into a square 1:1 RGBA8 texture.
///
/// - Modern `64×64` (and HD `128×128`, `256×256`, ...) square textures pass through untouched.
/// - Legacy `64×32` (and HD 2:1) textures are expanded to `width × width`, mirroring the right
///   leg and right arm nets into the modern left-leg `(16, 48)` and left-arm `(32, 48)` slots.
fn normalize_skin_rgba(img: DecodedRgbaImage) -> Option<DecodedRgbaImage> {
    if img.width == img.height {
        return Some(img);
    }
    if img.width == img.height.saturating_mul(2) && img.width >= 64 && img.width.is_multiple_of(64)
    {
        let w = img.width;
        let s = w / 64;
        let mut out = vec![0_u8; (w as usize) * (w as usize) * 4];
        // Copy top half verbatim.
        let top_bytes = (w as usize) * (img.height as usize) * 4;
        out[..top_bytes].copy_from_slice(&img.rgba[..top_bytes]);

        // Mirror right leg (0, 16) -> left leg (16, 48)
        mirror_limb_net(&img.rgba, w, &mut out, w, 0, 16, 16, 48, s);
        // Mirror right arm (40, 16) -> left arm (32, 48)
        mirror_limb_net(&img.rgba, w, &mut out, w, 40, 16, 32, 48, s);

        return Some(DecodedRgbaImage {
            width: w,
            height: w,
            rgba: out,
        });
    }
    None
}

/// Copies a 16×16 legacy limb UV net `(src_x, src_y)` to `(dst_x, dst_y)` with each face
/// horizontally flipped and left/right side faces swapped per Minecraft 1.8+ skin convention.
#[allow(clippy::too_many_arguments)]
fn mirror_limb_net(
    src: &[u8],
    src_w: u32,
    dst: &mut [u8],
    dst_w: u32,
    src_x: u32,
    src_y: u32,
    dst_x: u32,
    dst_y: u32,
    scale: u32,
) {
    // Sub-rects in base 64px coordinates relative to net origin: (sx, sy, dx, dy, rw, rh)
    let faces = [
        (4, 0, 4, 0, 4, 4),    // Top
        (8, 0, 8, 0, 4, 4),    // Bottom
        (0, 4, 8, 4, 4, 12),   // Outer/Inner side swap
        (4, 4, 4, 4, 4, 12),   // Front
        (8, 4, 0, 4, 4, 12),   // Inner/Outer side swap
        (12, 4, 12, 4, 4, 12), // Back
    ];
    for (sx, sy, dx, dy, rw, rh) in faces {
        let px_w = rw * scale;
        let px_h = rh * scale;
        let s_x0 = (src_x + sx) * scale;
        let s_y0 = (src_y + sy) * scale;
        let d_x0 = (dst_x + dx) * scale;
        let d_y0 = (dst_y + dy) * scale;
        for row in 0..px_h {
            for col in 0..px_w {
                let src_col = px_w - 1 - col;
                let s_idx = (((s_y0 + row) * src_w + (s_x0 + src_col)) * 4) as usize;
                let d_idx = (((d_y0 + row) * dst_w + (d_x0 + col)) * 4) as usize;
                dst[d_idx..d_idx + 4].copy_from_slice(&src[s_idx..s_idx + 4]);
            }
        }
    }
}

/// Normalizes a Mojang cape texture to 2:1 aspect (`64×32` or proportional HD).
/// Legacy compact `22×17` capes are placed into the top-left of a `64×32` canvas.
fn normalize_cape_rgba(img: DecodedRgbaImage) -> Option<DecodedRgbaImage> {
    if img.width == img.height.saturating_mul(2) && img.width >= 64 {
        return Some(img);
    }
    if img.width <= 64 && img.height <= 32 {
        let mut out = vec![0_u8; 64 * 32 * 4];
        for y in 0..img.height {
            let src_row = (y * img.width * 4) as usize;
            let dst_row = (y * 64 * 4) as usize;
            let len = (img.width * 4) as usize;
            out[dst_row..dst_row + len].copy_from_slice(&img.rgba[src_row..src_row + len]);
        }
        return Some(DecodedRgbaImage {
            width: 64,
            height: 32,
            rgba: out,
        });
    }
    None
}

/// Generates a faithful 64×64 Minecraft Steve (classic) or Alex (slim) RGBA texture.
fn generate_procedural_skin(slim: bool) -> Vec<u8> {
    let mut img = vec![0_u8; 64 * 64 * 4];
    let mut fill = |x0: u32, y0: u32, w: u32, h: u32, color: [u8; 4]| {
        for y in y0..(y0 + h).min(64) {
            for x in x0..(x0 + w).min(64) {
                let idx = ((y * 64 + x) * 4) as usize;
                img[idx..idx + 4].copy_from_slice(&color);
            }
        }
    };

    if !slim {
        // Classic Steve palette
        let skin = [198, 150, 114, 255];
        let skin_dark = [173, 126, 94, 255];
        let hair = [48, 32, 20, 255];
        let hair_hi = [64, 44, 28, 255];
        let eye_white = [245, 245, 248, 255];
        let eye_iris = [69, 63, 148, 255];
        let beard = [92, 61, 41, 255];
        let shirt = [0, 174, 174, 255];
        let shirt_shade = [0, 146, 146, 255];
        let pants = [58, 56, 136, 255];
        let pants_shade = [46, 44, 112, 255];
        let shoe = [104, 104, 108, 255];

        // Head base + hair + face details
        fill(0, 0, 32, 16, skin);
        fill(8, 0, 8, 8, hair);
        fill(16, 0, 8, 8, skin_dark);
        fill(0, 8, 8, 3, hair);
        fill(16, 8, 8, 3, hair);
        fill(24, 8, 8, 8, hair);
        fill(8, 8, 8, 2, hair);
        fill(8, 10, 1, 1, hair_hi);
        fill(15, 10, 1, 1, hair_hi);
        // Eyes
        fill(9, 12, 1, 1, eye_white);
        fill(10, 12, 1, 1, eye_iris);
        fill(13, 12, 1, 1, eye_iris);
        fill(14, 12, 1, 1, eye_white);
        // Nose & goatee
        fill(11, 13, 2, 1, skin_dark);
        fill(10, 14, 4, 2, beard);
        fill(11, 14, 2, 1, skin_dark);

        // Torso
        fill(16, 16, 24, 16, shirt);
        fill(20, 20, 8, 2, shirt_shade);
        fill(22, 20, 4, 1, skin); // collar V-neck
        fill(20, 30, 8, 2, shirt_shade);

        // Right & Left Arms
        fill(40, 16, 16, 16, skin);
        fill(40, 16, 16, 8, shirt);
        fill(44, 20, 4, 4, shirt_shade);
        fill(32, 48, 16, 16, skin);
        fill(32, 48, 16, 8, shirt);
        fill(36, 52, 4, 4, shirt_shade);

        // Right & Left Legs
        fill(0, 16, 16, 16, pants);
        fill(0, 29, 16, 3, shoe);
        fill(4, 20, 4, 2, pants_shade);
        fill(16, 48, 16, 16, pants);
        fill(16, 61, 16, 3, shoe);
        fill(20, 52, 4, 2, pants_shade);
    } else {
        // Slim Alex palette
        let skin = [232, 190, 158, 255];
        let hair = [196, 112, 48, 255];
        let hair_shade = [166, 90, 36, 255];
        let eye_white = [248, 248, 250, 255];
        let eye_green = [62, 132, 58, 255];
        let mouth = [196, 136, 118, 255];
        let tunic = [96, 148, 64, 255];
        let tunic_light = [118, 174, 82, 255];
        let belt = [98, 72, 48, 255];
        let pants = [88, 70, 56, 255];
        let boot = [112, 112, 116, 255];

        fill(0, 0, 32, 16, skin);
        fill(8, 0, 8, 8, hair);
        fill(0, 8, 8, 5, hair);
        fill(16, 8, 8, 5, hair);
        fill(24, 8, 8, 8, hair_shade);
        fill(8, 8, 8, 2, hair);
        fill(8, 10, 2, 1, hair);
        fill(9, 12, 1, 1, eye_white);
        fill(10, 12, 1, 1, eye_green);
        fill(13, 12, 1, 1, eye_green);
        fill(14, 12, 1, 1, eye_white);
        fill(11, 14, 2, 1, mouth);

        fill(16, 16, 24, 16, tunic);
        fill(20, 20, 8, 3, tunic_light);
        fill(16, 29, 24, 2, belt);

        fill(40, 16, 16, 16, skin);
        fill(40, 16, 16, 9, tunic);
        fill(32, 48, 16, 16, skin);
        fill(32, 48, 16, 9, tunic);

        fill(0, 16, 16, 16, pants);
        fill(0, 29, 16, 3, boot);
        fill(16, 48, 16, 16, pants);
        fill(16, 61, 16, 3, boot);
    }

    img
}

// --- Minimal column-major 4x4 matrix math (zero external math crate needed) ---

fn mat4_mul(a: [f32; 16], b: [f32; 16]) -> [f32; 16] {
    let mut out = [0.0; 16];
    for col in 0..4 {
        for row in 0..4 {
            out[col * 4 + row] = a[row] * b[col * 4]
                + a[4 + row] * b[col * 4 + 1]
                + a[8 + row] * b[col * 4 + 2]
                + a[12 + row] * b[col * 4 + 3];
        }
    }
    out
}

fn mat4_perspective(fovy: f32, aspect: f32, near: f32, far: f32) -> [f32; 16] {
    let f = 1.0 / (fovy * 0.5).tan();
    let nf = 1.0 / (near - far);
    [
        f / aspect.max(0.01),
        0.0,
        0.0,
        0.0,
        0.0,
        f,
        0.0,
        0.0,
        0.0,
        0.0,
        far * nf,
        -1.0,
        0.0,
        0.0,
        (far * near) * nf,
        0.0,
    ]
}

fn mat4_translate(x: f32, y: f32, z: f32) -> [f32; 16] {
    [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0,
    ]
}

fn mat4_rot_x(rad: f32) -> [f32; 16] {
    let (s, c) = rad.sin_cos();
    [
        1.0, 0.0, 0.0, 0.0, 0.0, c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]
}

fn mat4_rot_y(rad: f32) -> [f32; 16] {
    let (s, c) = rad.sin_cos();
    [
        c, 0.0, -s, 0.0, 0.0, 1.0, 0.0, 0.0, s, 0.0, c, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]
}

fn mat4_rot_z(rad: f32) -> [f32; 16] {
    let (s, c) = rad.sin_cos();
    [
        c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]
}

fn transform_dir(m: &[f32; 16], v: [f32; 3]) -> [f32; 3] {
    [
        m[0] * v[0] + m[4] * v[1] + m[8] * v[2],
        m[1] * v[0] + m[5] * v[1] + m[9] * v[2],
        m[2] * v[0] + m[6] * v[1] + m[10] * v[2],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_legacy_64x32_skin_by_mirroring_right_limbs_into_left_slots() {
        let mut legacy = vec![0_u8; 64 * 32 * 4];
        // Mark right-leg front top-left pixel (x=4, y=20) with bright red.
        let rleg_idx = (20 * 64 + 4) * 4;
        legacy[rleg_idx..rleg_idx + 4].copy_from_slice(&[255, 10, 20, 255]);
        // Mark right-arm front top-left pixel (x=44, y=20) with bright green.
        let rarm_idx = (20 * 64 + 44) * 4;
        legacy[rarm_idx..rarm_idx + 4].copy_from_slice(&[15, 240, 30, 255]);

        let normalized = normalize_skin_rgba(DecodedRgbaImage {
            width: 64,
            height: 32,
            rgba: legacy,
        });
        assert!(normalized.is_some());
        if let Some(img) = normalized {
            assert_eq!((img.width, img.height), (64, 64));
            // Mirrored horizontally inside the 4px-wide front face:
            // left-leg front is x=20..24, y=52..64 -> col 0 maps to col 3 (x=23, y=52).
            let lleg_idx = (52 * 64 + 23) * 4;
            assert_eq!(&img.rgba[lleg_idx..lleg_idx + 4], &[255, 10, 20, 255]);
            // left-arm front is x=36..40, y=52..64 -> col 0 maps to col 3 (x=39, y=52).
            let larm_idx = (52 * 64 + 39) * 4;
            assert_eq!(&img.rgba[larm_idx..larm_idx + 4], &[15, 240, 30, 255]);
        }
    }

    #[test]
    fn builds_base_overlay_and_cape_meshes_with_expected_vertex_counts() {
        let with_overlay = build_character_meshes(false, SkinPose::Walk, 1.25, true);
        assert_eq!(with_overlay.base.len(), 6 * 36);
        assert_eq!(with_overlay.overlay.len(), 6 * 36);

        let without_overlay = build_character_meshes(true, SkinPose::Wave, 0.5, false);
        assert_eq!(without_overlay.base.len(), 6 * 36);
        assert!(without_overlay.overlay.is_empty());

        let cape = build_cape_mesh(SkinPose::Idle, 0.3);
        assert_eq!(cape.len(), 36);

        // Cape must stay strictly behind the torso + jacket overlay (`z = -2.25 / 16.0`)
        // and flare backward toward `-Z` toward its bottom hem across all poses.
        let jacket_back_z = -2.25 / 16.0;
        for pose in [SkinPose::Idle, SkinPose::Walk, SkinPose::Wave] {
            let verts = build_cape_mesh(pose, 0.4);
            let max_z = verts
                .iter()
                .map(|v| v.pos[2])
                .fold(f32::NEG_INFINITY, f32::max);
            let min_z = verts.iter().map(|v| v.pos[2]).fold(f32::INFINITY, f32::min);
            assert!(
                max_z < jacket_back_z,
                "cape vertices must stay behind jacket back ({jacket_back_z}), got max_z={max_z}"
            );
            assert!(
                min_z < max_z - 0.1,
                "cape bottom hem must tilt backward away from the body (min_z={min_z}, max_z={max_z})"
            );
        }
    }

    #[test]
    fn decodes_encoded_png_bytes_to_rgba8_and_normalizes_compact_cape() {
        let mut png_bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png_bytes, 22, 17);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            if let Ok(mut writer) = encoder.write_header() {
                let pixels = vec![180_u8; 22 * 17 * 3];
                let _ = writer.write_image_data(&pixels);
            }
        }
        let decoded = decode_png_rgba(std::io::Cursor::new(png_bytes));
        assert!(decoded.is_some());
        if let Some(raw) = decoded {
            assert_eq!((raw.width, raw.height), (22, 17));
            let cape = normalize_cape_rgba(raw);
            assert!(cape.is_some());
            if let Some(c) = cape {
                assert_eq!((c.width, c.height), (64, 32));
                assert_eq!(&c.rgba[0..4], &[180, 180, 180, 255]);
            }
        }
    }

    #[test]
    fn pauses_animation_clock_when_both_auto_rotate_and_animate_are_disabled() {
        let mut r = Skin3DRenderer::default();
        assert!(r.animating());
        r.set_prop("autoRotate", Some(&JsonValue::Bool(false)));
        assert!(r.animating());
        r.set_prop("animate", Some(&JsonValue::Bool(false)));
        assert!(!r.animating());
    }

    #[test]
    fn adaptive_ssaa_supersamples_low_dpi_viewports_and_skips_redundant_hidpi_upscaling() {
        // Steam Deck (1280x800, 1x DPI) HomePage & WardrobePage get 2x SSAA.
        assert_eq!(compute_render_size(216, 296), (432, 592));
        assert_eq!(compute_render_size(360, 440), (720, 880));
        assert_eq!(compute_render_size(520, 520), (1040, 1040));

        // 4K 2x DPI HomePage (432x592) & Android 3x DPI (444x552) already have high physical
        // pixel density and stay at native 1x + 4x MSAA without wasting memory/bandwidth.
        assert_eq!(compute_render_size(432, 592), (432, 592));
        assert_eq!(compute_render_size(444, 552), (444, 552));
        assert_eq!(compute_render_size(0, 0), (2, 2));
    }

    #[test]
    fn every_generated_vertex_uv_stays_inside_its_valid_uv_island_bounds() {
        let meshes = build_character_meshes(false, SkinPose::Idle, 0.0, true);
        let cape = build_cape_mesh(SkinPose::Idle, 0.0);
        for v in meshes
            .base
            .iter()
            .chain(meshes.overlay.iter())
            .chain(cape.iter())
        {
            let [u_min, v_min, u_max, v_max] = v.uv_bounds;
            assert!(
                u_min < u_max && v_min < v_max,
                "invalid UV bounds: {:?}",
                v.uv_bounds
            );
            assert!(
                v.uv[0] >= u_min - 1e-6
                    && v.uv[0] <= u_max + 1e-6
                    && v.uv[1] >= v_min - 1e-6
                    && v.uv[1] <= v_max + 1e-6,
                "vertex UV {:?} fell outside its island bounds {:?}",
                v.uv,
                v.uv_bounds
            );
        }
    }

    #[test]
    fn wgsl_shaders_and_adaptive_ssaa_pipelines_compile_on_wgpu_device() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .ok();
        let Some(rt) = rt else {
            return;
        };
        let instance = wgpu::Instance::default();
        let Some(adapter) = rt
            .block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .ok()
        else {
            return;
        };
        let Ok((device, queue)) =
            rt.block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
        else {
            return;
        };

        let format = wgpu::TextureFormat::Bgra8UnormSrgb;
        // 1. Low-DPI Steam Deck viewport -> builds 2x SSAA + 4x MSAA + downsample blit pipeline.
        let low_dpi = build_gpu_state(&device, &queue, format, (216, 296));
        assert_eq!(low_dpi.render_size, (432, 592));
        assert!(low_dpi.ssaa_resolve.is_some());

        // 2. HiDPI viewport -> builds 1x + 4x MSAA without extra SSAA resolve target.
        let hidpi = build_gpu_state(&device, &queue, format, (432, 592));
        assert_eq!(hidpi.render_size, (432, 592));
        assert!(hidpi.ssaa_resolve.is_none());
    }
}
