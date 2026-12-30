//! Interactive 3D Minecraft character `GpuRenderer` implementation.

use std::path::Path;
use std::sync::{Arc, Mutex};

use nsh_core::JsonValue;
use nsh_gpu::{GpuContext, GpuFrame, GpuRenderer, GpuWaker, wgpu};

#[cfg(test)]
use super::DecodedRgbaImage;
#[cfg(test)]
use super::decoder::{decode_png_rgba, normalize_cape_rgba, normalize_skin_rgba};
use super::decoder::{load_and_normalize_cape_png, load_and_normalize_skin_png};
use super::math::{mat4_mul, mat4_perspective, mat4_rot_x, mat4_rot_y, mat4_translate};
use super::mesh::{build_cape_mesh, build_character_meshes, vertices_to_bytes};
use super::pipeline::{
    GpuState, build_gpu_state, compute_render_size, create_depth_view, create_msaa_color_view,
    create_ssaa_resolve_target, create_texture_bind_group, ensure_vertex_buffer,
};
use super::{
    PendingTextureUpdate, SkinPose, cape_cache, insert_cached_texture, lookup_cached_texture,
    skin_cache,
};

/// Interactive 3D Minecraft skin renderer registered as `"ore.skin3d"`.
pub struct Skin3DRenderer {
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
            let resolve_view = gpu.ssaa_resolve.as_ref().map_or(&target, |ssaa| &ssaa.view);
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
        let rt = tokio::runtime::Builder::new_current_thread().build().ok();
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
