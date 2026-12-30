//! `wgpu` pipeline, adaptive SSAA/MSAA target allocation, and texture bind-group helpers.

use nsh_gpu::wgpu;

use super::decoder::generate_procedural_skin;
use super::mesh::build_character_meshes;
use super::shader::{DOWNSAMPLE_SHADER_WGSL, SKIN_SHADER_WGSL};
use super::{
    ADAPTIVE_SSAA_MAX_INPUT_DIM, MAX_SSAA_DIM, MSAA_SAMPLES, SkinPose, VERTEX_STRIDE_BYTES,
};

pub(super) struct SsaaResolveTarget {
    pub(super) view: wgpu::TextureView,
    pub(super) blit_bind_group: wgpu::BindGroup,
}

pub(super) struct GpuState {
    pub(super) format: wgpu::TextureFormat,
    pub(super) bind_group_layout: wgpu::BindGroupLayout,
    pub(super) blit_bind_group_layout: wgpu::BindGroupLayout,
    pub(super) pipeline_base: wgpu::RenderPipeline,
    pub(super) pipeline_overlay: wgpu::RenderPipeline,
    pub(super) pipeline_downsample: wgpu::RenderPipeline,
    pub(super) uniform_buf: wgpu::Buffer,
    pub(super) sampler: wgpu::Sampler,
    pub(super) base_vertex_buf: wgpu::Buffer,
    pub(super) base_vertex_capacity: usize,
    pub(super) overlay_vertex_buf: wgpu::Buffer,
    pub(super) overlay_vertex_capacity: usize,
    pub(super) cape_vertex_buf: wgpu::Buffer,
    pub(super) cape_vertex_capacity: usize,
    pub(super) bind_group_classic: wgpu::BindGroup,
    pub(super) bind_group_slim: wgpu::BindGroup,
    pub(super) bind_group_custom_skin: Option<wgpu::BindGroup>,
    pub(super) bind_group_cape: Option<wgpu::BindGroup>,
    pub(super) target_size: (u32, u32),
    pub(super) render_size: (u32, u32),
    pub(super) msaa_color_view: wgpu::TextureView,
    pub(super) depth_view: wgpu::TextureView,
    pub(super) ssaa_resolve: Option<SsaaResolveTarget>,
}

/// Computes the adaptive offscreen render dimensions for a target viewport `(width, height)`.
///
/// Low-DPI / handheld viewports (e.g. Steam Deck 1280×800 or 1080p desktop, `<= 520px` per side)
/// render at `2×` supersampled resolution (capped at `MAX_SSAA_DIM`) with 4× MSAA, while HiDPI
/// `2×`/`3×` viewports already have high physical density and render natively at `1×` + 4× MSAA.
pub(super) fn compute_render_size(width: u32, height: u32) -> (u32, u32) {
    let w = width.max(1);
    let h = height.max(1);
    if w.max(h) <= ADAPTIVE_SSAA_MAX_INPUT_DIM {
        ((w * 2).min(MAX_SSAA_DIM), (h * 2).min(MAX_SSAA_DIM))
    } else {
        (w, h)
    }
}

pub(super) fn ensure_vertex_buffer(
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

pub(super) fn build_gpu_state(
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
pub(super) fn create_texture_bind_group(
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

pub(super) fn create_msaa_color_view(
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

pub(super) fn create_ssaa_resolve_target(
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

pub(super) fn create_depth_view(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> wgpu::TextureView {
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
