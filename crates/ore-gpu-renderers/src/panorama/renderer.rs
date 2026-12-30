//! Hardware-accelerated Minecraft cubemap panorama `GpuRenderer` implementation.

use std::sync::{Arc, Mutex};

use nsh_core::JsonValue;
use nsh_gpu::{GpuContext, GpuFrame, GpuRenderer, GpuWaker, wgpu};
use tracing::{info, warn};

#[cfg(test)]
use super::CUBE_LAYER_TO_MC_FACE;
#[cfg(test)]
use super::loader::build_mip_chain;
use super::loader::load_and_decode_cubemap;
use super::shader::PANORAMA_SHADER_WGSL;
use super::{
    BASE_PITCH_DEG, BASE_SPIN_DEG_PER_SEC, DecodedCubemap, FADE_IN_DURATION_SECS,
    MAX_PARALLAX_PITCH_DEG, MAX_PARALLAX_YAW_DEG, PITCH_WAVE_AMP_DEG, PanoramaSourceKey,
    lookup_cached_cubemap, store_cached_cubemap,
};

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
pub struct PanoramaRenderer {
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
