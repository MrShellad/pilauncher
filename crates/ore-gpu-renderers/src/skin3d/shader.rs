//! WGSL shaders for the 3D Minecraft character renderer and adaptive SSAA downsample pass.

pub(super) const SKIN_SHADER_WGSL: &str = r#"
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

pub(super) const DOWNSAMPLE_SHADER_WGSL: &str = r#"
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
