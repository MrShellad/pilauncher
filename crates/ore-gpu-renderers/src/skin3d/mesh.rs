//! Articulated 6-part Minecraft humanoid and cape mesh builders.

use super::math::{mat4_mul, mat4_rot_x, mat4_rot_y, mat4_rot_z, transform_dir};
use super::{SkinPose, VERTEX_STRIDE_BYTES, Vertex};

pub(super) fn vertices_to_bytes(verts: &[Vertex]) -> Vec<u8> {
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

pub(super) struct CharacterMeshes {
    pub(super) base: Vec<Vertex>,
    pub(super) overlay: Vec<Vertex>,
}

/// Builds the 6-part inner body mesh and optional 6-part second-layer overlay mesh
/// (32 pixels tall scaled to 2.0 world units).
pub(super) fn build_character_meshes(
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
pub(super) fn build_cape_mesh(pose: SkinPose, time: f32) -> Vec<Vertex> {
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
