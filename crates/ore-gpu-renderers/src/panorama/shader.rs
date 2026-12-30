//! WGSL fullscreen ray-cast shader for the Minecraft 6-face cubemap panorama.

pub(super) const PANORAMA_SHADER_WGSL: &str = r#"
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
