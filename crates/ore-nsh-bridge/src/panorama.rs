//! Hardware-accelerated 3D Minecraft cubemap panorama renderer (`ore.panorama`) using `nsh-gpu` (`wgpu`).
//!
//! Features:
//! - Fullscreen-triangle ray-cast sampling into a `texture_cube<f32>` (zero vertex buffers,
//!   zero depth buffer, zero MSAA overhead, hardware seamless cubemap filtering);
//! - Exact Minecraft Java Edition 6-face coordinate alignment (`panorama_0..5.png`), ~85°
//!   vertical FOV, smooth horizontal spin, and subtle sinusoidal pitch breathing;
//! - Real-time adjustable bokeh blur via pre-generated CPU 2D mipmap chains + lightweight
//!   5-tap tangent-space jittered `textureSampleLevel` (zero extra render passes);
//! - Native 3D camera parallax (`parallaxX`, `parallaxY`) mapping normalized pointer/focus
//!   motion into gentle yaw/pitch offsets without 2D cropping;
//! - Streaming asynchronous PNG decoding directly from local folders or `.jar`/`.zip` archives
//!   (zero temp file extraction), woken cleanly via `GpuWaker`, with smooth fade-in and
//!   bounded single-entry process cache;
//! - Smart power-saving: `animating()` pauses automatically when `reducedMotion`, `paused`
//!   (non-home pages or running game), or `rotationSpeed == 0` with settled fade/parallax;
//! - 100% safe Rust (`unsafe_code = "forbid"`).

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use nsh_core::JsonValue;
use nsh_gpu::{GpuContext, GpuFrame, GpuRenderer, GpuWaker, wgpu};
use ore_app_core::{MC_ASSET_PANORAMA_PREFIX, PANORAMA_FACE_NAMES};
use tracing::{info, warn};
use zip::ZipArchive;

/// Base horizontal spin speed matching Minecraft Java Edition title screen (~2.2 deg/s at 1.0×).
const BASE_SPIN_DEG_PER_SEC: f32 = 2.2;
/// Base vertical camera pitch looking slightly downward across the Minecraft horizon (deg).
const BASE_PITCH_DEG: f32 = 8.0;
/// Subtle vertical breathing amplitude (deg).
const PITCH_WAVE_AMP_DEG: f32 = 2.5;
/// Maximum horizontal 3D camera parallax yaw offset (deg) at `|parallaxX| == 1.0`.
const MAX_PARALLAX_YAW_DEG: f32 = 4.5;
/// Maximum vertical 3D camera parallax pitch offset (deg) at `|parallaxY| == 1.0`.
const MAX_PARALLAX_PITCH_DEG: f32 = 2.5;
/// Maximum per-face dimension accepted after optional downscale (caps VRAM & decode cost).
const MAX_FACE_DIM: u32 = 1024;
/// Smooth fade-in duration when a newly decoded cubemap uploads (seconds).
const FADE_IN_DURATION_SECS: f32 = 0.32;

/// Maps WGSL `texture_cube` array layers (`0..6` = `+X, -X, +Y, -Y, +Z, -Z`) to
/// Minecraft Java Edition `panorama_0..5.png` indices:
/// - Layer 0 (`+X`, Right)  <- `panorama_1.png`
/// - Layer 1 (`-X`, Left)   <- `panorama_3.png`
/// - Layer 2 (`+Y`, Top)    <- `panorama_4.png`
/// - Layer 3 (`-Y`, Bottom) <- `panorama_5.png`
/// - Layer 4 (`+Z`, Front)  <- `panorama_0.png`
/// - Layer 5 (`-Z`, Back)   <- `panorama_2.png`
pub(crate) const CUBE_LAYER_TO_MC_FACE: [usize; 6] = [1, 3, 4, 5, 0, 2];

const PANORAMA_SHADER_WGSL: &str = r#"
struct Uniforms {
    aspect: f32,
    tan_half_fov: f32,
    yaw_rad: f32,
    pitch_rad: f32,
    blur_lod: f32,
    blur_radius: f32,
    fade_alpha: f32,
    _pad: f32,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var cube_tex: texture_cube<f32>;
@group(0) @binding(2) var cube_sampler: sampler;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let pos = positions[idx];
    var out: VsOut;
    out.clip_pos = vec4<f32>(pos, 0.0, 1.0);
    out.ndc = pos;
    return out;
}

fn rotate_camera_ray(local_dir: vec3<f32>, yaw: f32, pitch: f32) -> vec3<f32> {
    let cp = cos(pitch);
    let sp = sin(pitch);
    // Pitch downward around +X when pitch > 0: +Z tilts toward -Y.
    let x1 = local_dir.x;
    let y1 = local_dir.y * cp - local_dir.z * sp;
    let z1 = local_dir.y * sp + local_dir.z * cp;

    let cy = cos(yaw);
    let sy = sin(yaw);
    // Clockwise yaw from above (+Z -> +X -> -Z -> -X = panorama_0 -> 1 -> 2 -> 3).
    return vec3<f32>(
        x1 * cy + z1 * sy,
        y1,
        -x1 * sy + z1 * cy,
    );
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if (u.fade_alpha <= 0.001) {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }

    let local_dir = normalize(vec3<f32>(
        in.ndc.x * u.aspect * u.tan_half_fov,
        in.ndc.y * u.tan_half_fov,
        1.0,
    ));
    let dir = normalize(rotate_camera_ray(local_dir, u.yaw_rad, u.pitch_rad));

    var rgb: vec3<f32>;
    if (u.blur_lod <= 0.01) {
        rgb = textureSampleLevel(cube_tex, cube_sampler, dir, 0.0).rgb;
    } else {
        // Lightweight 5-tap tangent-space smoothing over mipmap LOD removes coarse texel blocks
        // while keeping zero extra render passes for Steam Deck & Android GPU efficiency.
        let up_ref = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(dir.y) > 0.92);
        let t1 = normalize(cross(up_ref, dir));
        let t2 = cross(dir, t1);
        let r = u.blur_radius;
        let lod = u.blur_lod;

        let c0 = textureSampleLevel(cube_tex, cube_sampler, dir, lod).rgb * 0.36;
        let c1 = textureSampleLevel(cube_tex, cube_sampler, normalize(dir + t1 * r), lod).rgb * 0.16;
        let c2 = textureSampleLevel(cube_tex, cube_sampler, normalize(dir - t1 * r), lod).rgb * 0.16;
        let c3 = textureSampleLevel(cube_tex, cube_sampler, normalize(dir + t2 * r), lod).rgb * 0.16;
        let c4 = textureSampleLevel(cube_tex, cube_sampler, normalize(dir - t2 * r), lod).rgb * 0.16;
        rgb = c0 + c1 + c2 + c3 + c4;
    }

    let a = clamp(u.fade_alpha, 0.0, 1.0);
    // Premultiplied alpha sRGB output as required by nsh-gpu compositing.
    return vec4<f32>(rgb * a, a);
}
"#;

#[derive(Clone)]
struct MipLevel {
    size: u32,
    rgba: Vec<u8>,
}

/// Complete 6-face decoded cubemap with pre-generated mipmap chains in WGSL layer order.
#[derive(Clone)]
struct DecodedCubemap {
    face_size: u32,
    mip_count: u32,
    /// Indexed by WGSL cubemap layer (`0..6`), each holding `mip_count` levels from `face_size` down.
    layers: Vec<Vec<MipLevel>>,
}

#[derive(Clone, PartialEq, Eq)]
struct PanoramaSourceKey {
    archive_kind: String,
    source_path: String,
    entry_prefix: String,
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

fn lookup_cached_cubemap(key: &PanoramaSourceKey) -> Option<Arc<DecodedCubemap>> {
    let guard = panorama_cache().lock().ok()?;
    let entry = guard.as_ref()?;
    if &entry.key == key {
        Some(Arc::clone(&entry.cubemap))
    } else {
        None
    }
}

fn store_cached_cubemap(key: PanoramaSourceKey, cubemap: Arc<DecodedCubemap>) {
    if let Ok(mut guard) = panorama_cache().lock() {
        *guard = Some(CachedCubemapEntry { key, cubemap });
    }
}

struct PendingCubemapUpdate {
    generation: u64,
    cubemap: Option<Arc<DecodedCubemap>>,
}

struct GpuState {
    format: wgpu::TextureFormat,
    bind_group_layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    uniform_buf: wgpu::Buffer,
    sampler: wgpu::Sampler,
    bind_group: Option<wgpu::BindGroup>,
    max_mip_lod: f32,
}

/// Hardware-accelerated Minecraft cubemap panorama renderer registered as `"ore.panorama"`.
pub(crate) struct PanoramaRenderer {
    source_kind: Option<String>,
    source_path: Option<String>,
    entry_prefix: String,
    source_dirty: bool,
    active_key: Option<PanoramaSourceKey>,
    rotation_speed: f32,
    blur: f32,
    fov_deg: f32,
    paused: bool,
    reduced_motion: bool,
    parallax_x: f32,
    parallax_y: f32,
    spin_deg: f32,
    wave_secs: f32,
    last_frame_secs: Option<f32>,
    fade_alpha: f32,
    has_uploaded_cubemap: bool,
    generation: u64,
    pending_cubemap: Arc<Mutex<Option<PendingCubemapUpdate>>>,
    waker: Option<GpuWaker>,
    gpu: Option<GpuState>,
}

impl Default for PanoramaRenderer {
    fn default() -> Self {
        Self {
            source_kind: None,
            source_path: None,
            entry_prefix: String::new(),
            source_dirty: false,
            active_key: None,
            rotation_speed: 1.0,
            blur: 0.20,
            fov_deg: 85.0,
            paused: false,
            reduced_motion: false,
            parallax_x: 0.0,
            parallax_y: 0.0,
            spin_deg: 0.0,
            wave_secs: 0.0,
            last_frame_secs: None,
            fade_alpha: 0.0,
            has_uploaded_cubemap: false,
            generation: 0,
            pending_cubemap: Arc::new(Mutex::new(None)),
            waker: None,
            gpu: None,
        }
    }
}

impl PanoramaRenderer {
    fn current_source_key(&self) -> Option<PanoramaSourceKey> {
        let kind = self.source_kind.as_deref()?.trim();
        let path = self.source_path.as_deref()?.trim();
        if kind.is_empty() || path.is_empty() {
            return None;
        }
        Some(PanoramaSourceKey {
            archive_kind: kind.to_owned(),
            source_path: path.to_owned(),
            entry_prefix: self.entry_prefix.clone(),
        })
    }

    fn sync_source_load(&mut self) {
        let next_key = self.current_source_key();
        if self.active_key == next_key {
            return;
        }
        self.active_key = next_key.clone();
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;

        let Some(key) = next_key else {
            if let Ok(mut slot) = self.pending_cubemap.lock() {
                *slot = Some(PendingCubemapUpdate {
                    generation,
                    cubemap: None,
                });
            }
            if let Some(waker) = &self.waker {
                waker.wake();
            }
            return;
        };

        // Fast path: reuse cached decoded cubemap on frame 0 without blocking or re-decoding.
        if let Some(cached) = lookup_cached_cubemap(&key) {
            if let Ok(mut slot) = self.pending_cubemap.lock() {
                *slot = Some(PendingCubemapUpdate {
                    generation,
                    cubemap: Some(cached),
                });
            }
            if let Some(waker) = &self.waker {
                waker.wake();
            }
            return;
        }

        let slot = Arc::clone(&self.pending_cubemap);
        let waker = self.waker.clone();
        std::thread::spawn(move || {
            let decoded = load_and_decode_cubemap(&key).map(Arc::new);
            match &decoded {
                Some(cube) => {
                    info!(
                        archive_kind = %key.archive_kind,
                        face_size = cube.face_size,
                        mip_count = cube.mip_count,
                        "Decoded Minecraft panorama cubemap"
                    );
                    store_cached_cubemap(key, Arc::clone(cube));
                }
                None => {
                    warn!(
                        archive_kind = %key.archive_kind,
                        path = %key.source_path,
                        "Failed to decode Minecraft panorama cubemap"
                    );
                }
            }
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(PendingCubemapUpdate {
                    generation,
                    cubemap: decoded,
                });
            }
            if let Some(w) = waker {
                w.wake();
            }
        });
    }

    fn apply_pending_cubemap(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };
        let update = self.pending_cubemap.lock().ok().and_then(|mut g| g.take());
        let Some(update) = update else {
            return;
        };
        if update.generation != self.generation {
            return;
        }

        match update.cubemap {
            Some(cube) => {
                let bg = upload_cubemap_bind_group(
                    device,
                    queue,
                    &gpu.bind_group_layout,
                    &gpu.uniform_buf,
                    &gpu.sampler,
                    &cube,
                );
                gpu.bind_group = Some(bg);
                gpu.max_mip_lod = (cube.mip_count.saturating_sub(1)) as f32;
                let was_empty = !self.has_uploaded_cubemap;
                self.has_uploaded_cubemap = true;
                self.fade_alpha = if self.reduced_motion || self.paused {
                    1.0
                } else if was_empty {
                    0.15
                } else {
                    0.30
                };
                if self.fade_alpha < 1.0
                    && let Some(waker) = &self.waker
                {
                    waker.wake();
                }
            }
            None => {
                gpu.bind_group = None;
                gpu.max_mip_lod = 0.0;
                self.has_uploaded_cubemap = false;
                self.fade_alpha = 0.0;
            }
        }
    }
}

impl GpuRenderer for PanoramaRenderer {
    fn prepare(&mut self, cx: &GpuContext<'_>) {
        self.waker = Some(cx.waker());
    }

    fn set_prop(&mut self, name: &str, value: Option<&JsonValue>) {
        match name {
            "sourceKind" => {
                self.source_kind = value
                    .and_then(JsonValue::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned);
                self.source_dirty = true;
            }
            "sourcePath" => {
                self.source_path = value
                    .and_then(JsonValue::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned);
                self.source_dirty = true;
            }
            "entryPrefix" => {
                self.entry_prefix = value
                    .and_then(JsonValue::as_str)
                    .unwrap_or_default()
                    .to_owned();
                self.source_dirty = true;
            }
            "rotationSpeed" => {
                if let Some(v) = value.and_then(JsonValue::as_f64) {
                    self.rotation_speed = (v as f32).clamp(0.0, 2.0);
                }
            }
            "blur" => {
                if let Some(v) = value.and_then(JsonValue::as_f64) {
                    self.blur = (v as f32).clamp(0.0, 1.0);
                }
            }
            "fov" => {
                if let Some(v) = value.and_then(JsonValue::as_f64) {
                    self.fov_deg = (v as f32).clamp(55.0, 110.0);
                }
            }
            "paused" => {
                let next = value.and_then(JsonValue::as_bool).unwrap_or(false);
                if next && !self.paused {
                    self.last_frame_secs = None;
                }
                self.paused = next;
            }
            "reducedMotion" => {
                let next = value.and_then(JsonValue::as_bool).unwrap_or(false);
                if next {
                    self.last_frame_secs = None;
                    if self.has_uploaded_cubemap {
                        self.fade_alpha = 1.0;
                    }
                }
                self.reduced_motion = next;
            }
            "parallaxX" => {
                if let Some(v) = value.and_then(JsonValue::as_f64) {
                    self.parallax_x = (v as f32).clamp(-1.0, 1.0);
                }
            }
            "parallaxY" => {
                if let Some(v) = value.and_then(JsonValue::as_f64) {
                    self.parallax_y = (v as f32).clamp(-1.0, 1.0);
                }
            }
            _ => {}
        }
    }

    fn animating(&self) -> bool {
        if !self.has_uploaded_cubemap {
            return false;
        }
        if !self.reduced_motion && self.fade_alpha < 0.999 {
            return true;
        }
        !self.paused && !self.reduced_motion && self.rotation_speed > 0.001
    }

    fn render(&mut self, frame: &mut GpuFrame<'_>) {
        let width = frame.width().max(1);
        let height = frame.height().max(1);
        let format = frame.format();

        let needs_rebuild = self.gpu.as_ref().is_none_or(|g| g.format != format);
        if needs_rebuild {
            self.gpu = Some(build_gpu_state(frame.device(), format));
            self.active_key = None;
            self.has_uploaded_cubemap = false;
            self.source_dirty = true;
        }

        if self.source_dirty {
            self.source_dirty = false;
            self.sync_source_load();
        }

        self.apply_pending_cubemap(frame.device(), frame.queue());

        let now_secs = frame.time().as_secs_f32();
        let dt = match self.last_frame_secs {
            Some(prev) => (now_secs - prev).clamp(0.0, 0.1),
            None => 0.0,
        };
        self.last_frame_secs = Some(now_secs);

        if self.has_uploaded_cubemap {
            if self.reduced_motion {
                self.fade_alpha = 1.0;
            } else if self.fade_alpha < 1.0 {
                let step = if dt > 0.0 { dt } else { 1.0 / 60.0 };
                self.fade_alpha = (self.fade_alpha + step / FADE_IN_DURATION_SECS).min(1.0);
            }
        }

        if !self.paused && !self.reduced_motion && self.rotation_speed > 0.001 {
            self.spin_deg =
                (self.spin_deg + dt * BASE_SPIN_DEG_PER_SEC * self.rotation_speed) % 360.0;
            self.wave_secs += dt * self.rotation_speed;
        }

        let Some(gpu) = self.gpu.as_ref() else {
            return;
        };

        if gpu.bind_group.is_some() {
            let parallax_yaw = if self.reduced_motion {
                0.0
            } else {
                self.parallax_x * MAX_PARALLAX_YAW_DEG
            };
            let parallax_pitch = if self.reduced_motion {
                0.0
            } else {
                self.parallax_y * MAX_PARALLAX_PITCH_DEG
            };
            let pitch_wave = if self.reduced_motion {
                0.0
            } else {
                (self.wave_secs * 0.14).sin() * PITCH_WAVE_AMP_DEG
            };

            let yaw_rad = (self.spin_deg + parallax_yaw).to_radians();
            let pitch_rad = (BASE_PITCH_DEG + pitch_wave + parallax_pitch)
                .clamp(-40.0, 40.0)
                .to_radians();
            let aspect = width as f32 / height as f32;
            let tan_half_fov = (self.fov_deg.to_radians() * 0.5).tan();
            let blur_lod = (self.blur * gpu.max_mip_lod.min(5.2)).clamp(0.0, gpu.max_mip_lod);
            let blur_radius = self.blur * 0.032;

            let uniforms: [f32; 8] = [
                aspect,
                tan_half_fov,
                yaw_rad,
                pitch_rad,
                blur_lod,
                blur_radius,
                self.fade_alpha,
                0.0,
            ];
            let mut uniform_bytes = [0u8; 32];
            for (idx, val) in uniforms.iter().enumerate() {
                uniform_bytes[idx * 4..(idx + 1) * 4].copy_from_slice(&val.to_ne_bytes());
            }
            frame
                .queue()
                .write_buffer(&gpu.uniform_buf, 0, &uniform_bytes);
        }

        let target = frame.target().clone();
        let mut pass = frame
            .encoder()
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ore-panorama-pass"),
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

        let Some(bind_group) = gpu.bind_group.as_ref() else {
            return;
        };

        pass.set_pipeline(&gpu.pipeline);
        pass.set_bind_group(0, bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn build_gpu_state(device: &wgpu::Device, format: wgpu::TextureFormat) -> GpuState {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("ore-panorama-shader"),
        source: wgpu::ShaderSource::Wgsl(PANORAMA_SHADER_WGSL.into()),
    });

    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("ore-panorama-bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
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
                    view_dimension: wgpu::TextureViewDimension::Cube,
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

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("ore-panorama-layout"),
        bind_group_layouts: &[Some(&bind_group_layout)],
        immediate_size: 0,
    });

    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ore-panorama-pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            front_face: wgpu::FrontFace::Ccw,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState {
            count: 1,
            mask: !0,
            alpha_to_coverage_enabled: false,
        },
        multiview_mask: None,
        cache: None,
    });

    let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ore-panorama-uniforms"),
        size: 32,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("ore-panorama-linear-sampler"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..wgpu::SamplerDescriptor::default()
    });

    GpuState {
        format,
        bind_group_layout,
        pipeline,
        uniform_buf,
        sampler,
        bind_group: None,
        max_mip_lod: 0.0,
    }
}

fn upload_cubemap_bind_group(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    uniform_buf: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
    cubemap: &DecodedCubemap,
) -> wgpu::BindGroup {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ore-panorama-cubemap"),
        size: wgpu::Extent3d {
            width: cubemap.face_size,
            height: cubemap.face_size,
            depth_or_array_layers: 6,
        },
        mip_level_count: cubemap.mip_count,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });

    for (layer_idx, mip_chain) in cubemap.layers.iter().enumerate() {
        for (mip_level, mip) in mip_chain.iter().enumerate() {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &tex,
                    mip_level: mip_level as u32,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: layer_idx as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &mip.rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(mip.size * 4),
                    rows_per_image: Some(mip.size),
                },
                wgpu::Extent3d {
                    width: mip.size,
                    height: mip.size,
                    depth_or_array_layers: 1,
                },
            );
        }
    }

    let view = tex.create_view(&wgpu::TextureViewDescriptor {
        label: Some("ore-panorama-cubemap-view"),
        dimension: Some(wgpu::TextureViewDimension::Cube),
        array_layer_count: Some(6),
        ..wgpu::TextureViewDescriptor::default()
    });

    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ore-panorama-bg"),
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

fn load_and_decode_cubemap(key: &PanoramaSourceKey) -> Option<DecodedCubemap> {
    let raw_faces: Vec<(u32, u32, Vec<u8>)> = match key.archive_kind.as_str() {
        "dir" => load_faces_from_dir(Path::new(&key.source_path), &key.entry_prefix)?,
        "zip" => load_faces_from_zip(Path::new(&key.source_path), &key.entry_prefix)?,
        "asset_index" => {
            load_faces_from_asset_index(Path::new(&key.source_path), Path::new(&key.entry_prefix))?
        }
        _ => return None,
    };
    if raw_faces.len() != 6 {
        return None;
    }

    // Choose a consistent square face dimension bounded by MAX_FACE_DIM (downscaling HD packs).
    let target_size = raw_faces
        .iter()
        .map(|(w, h, _)| (*w).min(*h))
        .min()?
        .clamp(16, MAX_FACE_DIM);

    let normalized_mc_faces: Vec<Vec<u8>> = raw_faces
        .into_iter()
        .map(|(w, h, rgba)| {
            if w == target_size && h == target_size {
                rgba
            } else {
                resample_rgba_bilinear(&rgba, w, h, target_size, target_size)
            }
        })
        .collect();

    // Build mipmap chains mapped into exact WGSL cubemap layer order (+X, -X, +Y, -Y, +Z, -Z).
    let mut layers = Vec::with_capacity(6);
    for mc_idx in CUBE_LAYER_TO_MC_FACE {
        let base_rgba = normalized_mc_faces.get(mc_idx)?.clone();
        layers.push(build_mip_chain(base_rgba, target_size));
    }

    let mip_count = layers.first().map_or(1, Vec::len) as u32;
    Some(DecodedCubemap {
        face_size: target_size,
        mip_count,
        layers,
    })
}

fn load_faces_from_dir(dir: &Path, prefix: &str) -> Option<Vec<(u32, u32, Vec<u8>)>> {
    let base = if prefix.is_empty() {
        dir.to_path_buf()
    } else {
        dir.join(prefix)
    };
    let mut faces = Vec::with_capacity(6);
    for name in PANORAMA_FACE_NAMES {
        let file = File::open(base.join(name)).ok()?;
        let decoded = decode_png_to_rgba(BufReader::new(file))?;
        faces.push(decoded);
    }
    Some(faces)
}

fn load_faces_from_asset_index(
    index_path: &Path,
    objects_dir: &Path,
) -> Option<Vec<(u32, u32, Vec<u8>)>> {
    #[derive(serde::Deserialize)]
    struct IndexFile {
        #[serde(default)]
        objects: BTreeMap<String, IndexObj>,
    }
    #[derive(serde::Deserialize)]
    struct IndexObj {
        hash: String,
    }

    let raw = std::fs::read_to_string(index_path).ok()?;
    let parsed: IndexFile = serde_json::from_str(&raw).ok()?;
    let mut faces = Vec::with_capacity(6);
    for name in PANORAMA_FACE_NAMES {
        let key = format!("{MC_ASSET_PANORAMA_PREFIX}{name}");
        let obj = parsed.objects.get(&key)?;
        let hash = obj.hash.trim().to_ascii_lowercase();
        if hash.len() < 4 {
            return None;
        }
        let obj_path = objects_dir.join(&hash[..2]).join(&hash);
        let file = File::open(obj_path).ok()?;
        let decoded = decode_png_to_rgba(BufReader::new(file))?;
        faces.push(decoded);
    }
    Some(faces)
}

fn load_faces_from_zip(zip_path: &Path, prefix: &str) -> Option<Vec<(u32, u32, Vec<u8>)>> {
    let file = File::open(zip_path).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;
    let mut faces = Vec::with_capacity(6);
    for name in PANORAMA_FACE_NAMES {
        let key = format!("{prefix}{name}");
        let mut entry = archive.by_name(&key).ok()?;
        let mut bytes = Vec::with_capacity(entry.size().min(16 * 1024 * 1024) as usize);
        entry.read_to_end(&mut bytes).ok()?;
        let decoded = decode_png_to_rgba(std::io::Cursor::new(bytes.as_slice()))?;
        faces.push(decoded);
    }
    Some(faces)
}

fn decode_png_to_rgba<R: std::io::BufRead + std::io::Seek>(
    reader: R,
) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(reader);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut png_reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; png_reader.output_buffer_size()?];
    let info = png_reader.next_frame(&mut buf).ok()?;
    let width = info.width;
    let height = info.height;
    if width == 0 || height == 0 || width > 4096 || height > 4096 {
        return None;
    }
    let src = &buf[..info.buffer_size()];
    let pixel_count = (width as usize).checked_mul(height as usize)?;
    let mut rgba = Vec::with_capacity(pixel_count * 4);
    match info.color_type {
        png::ColorType::Rgba => {
            rgba.extend_from_slice(src);
        }
        png::ColorType::Rgb => {
            for px in src.chunks_exact(3) {
                rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for px in src.chunks_exact(2) {
                rgba.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
            }
        }
        png::ColorType::Grayscale => {
            for &g in src {
                rgba.extend_from_slice(&[g, g, g, 255]);
            }
        }
        png::ColorType::Indexed => return None,
    }
    if rgba.len() != pixel_count * 4 {
        return None;
    }
    Some((width, height, rgba))
}

fn resample_rgba_bilinear(src: &[u8], src_w: u32, src_h: u32, dst_w: u32, dst_h: u32) -> Vec<u8> {
    let mut out = vec![0u8; (dst_w as usize) * (dst_h as usize) * 4];
    let sx_scale = src_w as f32 / dst_w as f32;
    let sy_scale = src_h as f32 / dst_h as f32;

    for y in 0..dst_h {
        let fy = ((y as f32 + 0.5) * sy_scale - 0.5).clamp(0.0, (src_h - 1) as f32);
        let y0 = fy.floor() as u32;
        let y1 = (y0 + 1).min(src_h - 1);
        let wy = fy - y0 as f32;

        for x in 0..dst_w {
            let fx = ((x as f32 + 0.5) * sx_scale - 0.5).clamp(0.0, (src_w - 1) as f32);
            let x0 = fx.floor() as u32;
            let x1 = (x0 + 1).min(src_w - 1);
            let wx = fx - x0 as f32;

            let i00 = ((y0 * src_w + x0) * 4) as usize;
            let i10 = ((y0 * src_w + x1) * 4) as usize;
            let i01 = ((y1 * src_w + x0) * 4) as usize;
            let i11 = ((y1 * src_w + x1) * 4) as usize;
            let dst_i = ((y * dst_w + x) * 4) as usize;

            for c in 0..4 {
                let top = src[i00 + c] as f32 * (1.0 - wx) + src[i10 + c] as f32 * wx;
                let bot = src[i01 + c] as f32 * (1.0 - wx) + src[i11 + c] as f32 * wx;
                out[dst_i + c] = (top * (1.0 - wy) + bot * wy).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

fn build_mip_chain(base_rgba: Vec<u8>, base_size: u32) -> Vec<MipLevel> {
    let mut levels = Vec::new();
    let mut cur_size = base_size;
    let mut cur_rgba = base_rgba;
    levels.push(MipLevel {
        size: cur_size,
        rgba: cur_rgba.clone(),
    });

    // Generate down to 8x8 so high blur sliders remain silky smooth without excessive allocations.
    while cur_size > 8 && levels.len() < 8 {
        let next_size = (cur_size / 2).max(1);
        let next_rgba = downsample_box_2x(&cur_rgba, cur_size, next_size);
        levels.push(MipLevel {
            size: next_size,
            rgba: next_rgba.clone(),
        });
        cur_size = next_size;
        cur_rgba = next_rgba;
    }

    levels
}

fn downsample_box_2x(src: &[u8], src_size: u32, dst_size: u32) -> Vec<u8> {
    let mut dst = vec![0u8; (dst_size as usize) * (dst_size as usize) * 4];
    for y in 0..dst_size {
        let sy0 = (y * 2).min(src_size - 1);
        let sy1 = (sy0 + 1).min(src_size - 1);
        for x in 0..dst_size {
            let sx0 = (x * 2).min(src_size - 1);
            let sx1 = (sx0 + 1).min(src_size - 1);
            let p00 = ((sy0 * src_size + sx0) * 4) as usize;
            let p10 = ((sy0 * src_size + sx1) * 4) as usize;
            let p01 = ((sy1 * src_size + sx0) * 4) as usize;
            let p11 = ((sy1 * src_size + sx1) * 4) as usize;
            let di = ((y * dst_size + x) * 4) as usize;
            for c in 0..4 {
                let sum = u16::from(src[p00 + c])
                    + u16::from(src[p10 + c])
                    + u16::from(src[p01 + c])
                    + u16::from(src[p11 + c]);
                dst[di + c] = ((sum + 2) / 4) as u8;
            }
        }
    }
    dst
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rotate_ray_cpu(local: [f32; 3], yaw_deg: f32, pitch_deg: f32) -> [f32; 3] {
        let p = pitch_deg.to_radians();
        let (sp, cp) = p.sin_cos();
        let x1 = local[0];
        let y1 = local[1] * cp - local[2] * sp;
        let z1 = local[1] * sp + local[2] * cp;

        let y = yaw_deg.to_radians();
        let (sy, cy) = y.sin_cos();
        [x1 * cy + z1 * sy, y1, -x1 * sy + z1 * cy]
    }

    #[test]
    fn cubemap_rotation_sweeps_mc_faces_in_canonical_clockwise_order() {
        let forward = [0.0, 0.0, 1.0];
        // yaw = 0 -> +Z (Layer 4 = panorama_0)
        let r0 = rotate_ray_cpu(forward, 0.0, 0.0);
        assert!(r0[2] > 0.99 && CUBE_LAYER_TO_MC_FACE[4] == 0);

        // yaw = +90 -> +X (Layer 0 = panorama_1)
        let r90 = rotate_ray_cpu(forward, 90.0, 0.0);
        assert!(r90[0] > 0.99 && CUBE_LAYER_TO_MC_FACE[0] == 1);

        // yaw = +180 -> -Z (Layer 5 = panorama_2)
        let r180 = rotate_ray_cpu(forward, 180.0, 0.0);
        assert!(r180[2] < -0.99 && CUBE_LAYER_TO_MC_FACE[5] == 2);

        // yaw = +270 -> -X (Layer 1 = panorama_3)
        let r270 = rotate_ray_cpu(forward, 270.0, 0.0);
        assert!(r270[0] < -0.99 && CUBE_LAYER_TO_MC_FACE[1] == 3);

        // pitch = -90 (look up) -> +Y (Layer 2 = panorama_4)
        let up = rotate_ray_cpu(forward, 0.0, -90.0);
        assert!(up[1] > 0.99 && CUBE_LAYER_TO_MC_FACE[2] == 4);

        // pitch = +90 (look down) -> -Y (Layer 3 = panorama_5)
        let down = rotate_ray_cpu(forward, 0.0, 90.0);
        assert!(down[1] < -0.99 && CUBE_LAYER_TO_MC_FACE[3] == 5);
    }

    #[test]
    fn mip_chain_downsamples_uniform_color_and_halves_dimensions() {
        let base = [120u8, 180u8, 240u8, 255u8].repeat(32 * 32);
        let chain = build_mip_chain(base, 32);
        assert_eq!(chain.len(), 3); // 32 -> 16 -> 8
        assert_eq!(chain[0].size, 32);
        assert_eq!(chain[1].size, 16);
        assert_eq!(chain[2].size, 8);
        assert_eq!(&chain[2].rgba[..4], &[120, 180, 240, 255]);
    }
}
