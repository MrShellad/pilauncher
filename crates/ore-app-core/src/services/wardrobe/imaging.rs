//! Pure Minecraft skin PNG pixel validation, Classic/Slim arm-geometry detection,
//! and crisp pixel-art head/cape thumbnail rendering.

use std::io::Cursor;

use ore_domain::{OreError, OreResult};

use super::MAX_PNG_DIM;

pub(super) fn validate_and_detect_skin_slim(bytes: &[u8]) -> OreResult<bool> {
    let (w, h, rgba) = decode_png_to_rgba8(bytes)
        .ok_or_else(|| OreError::Validation("Skin file is not a valid PNG image.".to_owned()))?;
    let valid_square = w == h && w >= 64 && w.is_multiple_of(64);
    let valid_legacy = w == h.saturating_mul(2) && w >= 64 && w.is_multiple_of(64);
    if !valid_square && !valid_legacy {
        return Err(OreError::Validation(format!(
            "Unsupported skin dimensions {w}×{h}. Please import a 64×64, 64×32, or HD scaled PNG skin."
        )));
    }
    Ok(detect_skin_is_slim_rgba(w, h, &rgba))
}

/// Detects whether a decoded Minecraft skin PNG uses Slim (3px) or Classic (4px) arm geometry
/// by inspecting the unused right-edge arm columns in the 64×64 UV layout (scaled for HD skins).
///
/// - Legacy `64×32` (2:1) skins are always Classic (`false`).
/// - In a `64×64` (1:1) skin, Classic arms occupy columns `40..56` (right arm) and `32..48`
///   (left arm), whereas Slim arms are 2px narrower across front+back so columns `54..56, y=20..32`
///   (right arm) and `46..48, y=52..64` (left arm) remain fully transparent (`alpha == 0`).
pub fn detect_skin_is_slim_from_png(bytes: &[u8]) -> Option<bool> {
    let (w, h, rgba) = decode_png_to_rgba8(bytes)?;
    Some(detect_skin_is_slim_rgba(w, h, &rgba))
}

pub(super) fn detect_skin_is_slim_rgba(width: u32, height: u32, rgba: &[u8]) -> bool {
    // Legacy 64×32 skins predate the Slim (Alex) arm model.
    if width != height || width < 64 || !width.is_multiple_of(64) {
        return false;
    }
    let scale = width / 64;

    let region_is_transparent = |x0: u32, y0: u32, rw: u32, rh: u32| -> bool {
        let sx = x0 * scale;
        let sy = y0 * scale;
        let ex = (x0 + rw) * scale;
        let ey = (y0 + rh) * scale;
        for y in sy..ey {
            for x in sx..ex {
                let idx = ((y * width + x) * 4 + 3) as usize;
                if rgba.get(idx).copied().unwrap_or(0) > 10 {
                    return false;
                }
            }
        }
        true
    };

    let region_has_opaque_pixels =
        |x0: u32, y0: u32, rw: u32, rh: u32| -> bool { !region_is_transparent(x0, y0, rw, rh) };

    // Require actual arm texture pixels inside the Slim arm region so a blank/empty image
    // doesn't falsely classify as Slim.
    let right_arm_core_present = region_has_opaque_pixels(44, 20, 3, 12);
    if !right_arm_core_present {
        return false;
    }

    // Classic-only rightmost 2×12 columns of right arm (54..56, 20..32) and left arm (46..48, 52..64).
    let right_classic_strip_empty = region_is_transparent(54, 20, 2, 12);
    let left_arm_core_present = region_has_opaque_pixels(36, 52, 3, 12);
    let left_classic_strip_empty = !left_arm_core_present || region_is_transparent(46, 52, 2, 12);

    right_classic_strip_empty && left_classic_strip_empty
}

pub(super) fn decode_png_to_rgba8(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let info = reader.info();
    if info.width == 0 || info.height == 0 || info.width > MAX_PNG_DIM || info.height > MAX_PNG_DIM
    {
        return None;
    }
    let buf_len = reader.output_buffer_size()?;
    let mut buf = vec![0_u8; buf_len];
    let out = reader.next_frame(&mut buf).ok()?;
    let raw = &buf[..out.buffer_size()];
    let count = (out.width as usize).checked_mul(out.height as usize)?;
    let rgba = match out.color_type {
        png::ColorType::Rgba if raw.len() >= count * 4 => raw[..count * 4].to_vec(),
        png::ColorType::Rgb if raw.len() >= count * 3 => {
            let mut v = Vec::with_capacity(count * 4);
            for p in raw[..count * 3].chunks_exact(3) {
                v.extend_from_slice(&[p[0], p[1], p[2], 255]);
            }
            v
        }
        png::ColorType::GrayscaleAlpha if raw.len() >= count * 2 => {
            let mut v = Vec::with_capacity(count * 4);
            for p in raw[..count * 2].chunks_exact(2) {
                v.extend_from_slice(&[p[0], p[0], p[0], p[1]]);
            }
            v
        }
        png::ColorType::Grayscale if raw.len() >= count => {
            let mut v = Vec::with_capacity(count * 4);
            for &g in &raw[..count] {
                v.extend_from_slice(&[g, g, g, 255]);
            }
            v
        }
        _ => return None,
    };
    Some((out.width, out.height, rgba))
}

pub(super) fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(rgba).ok()?;
    drop(writer);
    Some(out)
}

/// Crops the 8×8 front face (`8..16, 8..16`) composited with the 8×8 hat overlay (`40..48, 8..16`)
/// and nearest-neighbor scales it to a crisp 64×64 PNG for wardrobe skin cards.
pub fn render_skin_head_thumb_png(skin_png_bytes: &[u8]) -> Option<Vec<u8>> {
    let (w, h, rgba) = decode_png_to_rgba8(skin_png_bytes)?;
    if w < 64 || h < 32 {
        return None;
    }
    let scale = w / 64;
    let out_size = 64_u32;
    let mut out = vec![0_u8; (out_size * out_size * 4) as usize];

    for oy in 0..out_size {
        for ox in 0..out_size {
            let fx = (ox * 8 * scale) / out_size;
            let fy = (oy * 8 * scale) / out_size;
            let bx = 8 * scale + fx;
            let by = 8 * scale + fy;
            let b_idx = ((by * w + bx) * 4) as usize;
            let mut px = [rgba[b_idx], rgba[b_idx + 1], rgba[b_idx + 2], 255];

            let hx = 40 * scale + fx;
            let hy = 8 * scale + fy;
            if hx < w && hy < h {
                let h_idx = ((hy * w + hx) * 4) as usize;
                let a = rgba[h_idx + 3] as u16;
                if a > 0 {
                    let inv = 255 - a;
                    px[0] = ((rgba[h_idx] as u16 * a + px[0] as u16 * inv) / 255) as u8;
                    px[1] = ((rgba[h_idx + 1] as u16 * a + px[1] as u16 * inv) / 255) as u8;
                    px[2] = ((rgba[h_idx + 2] as u16 * a + px[2] as u16 * inv) / 255) as u8;
                }
            }

            let d_idx = ((oy * out_size + ox) * 4) as usize;
            out[d_idx..d_idx + 4].copy_from_slice(&px);
        }
    }
    encode_rgba_png(out_size, out_size, &out)
}

/// Crops the 10×16 front artwork region `(1, 1, 10, 16)` from a Mojang cape PNG and
/// nearest-neighbor scales it to a crisp 80×128 PNG for wardrobe cape cards.
pub fn render_cape_front_thumb_png(cape_png_bytes: &[u8]) -> Option<Vec<u8>> {
    let (w, h, rgba) = decode_png_to_rgba8(cape_png_bytes)?;
    if w < 11 || h < 17 {
        return None;
    }
    let scale = if w >= 64 && w == h.saturating_mul(2) {
        w / 64
    } else {
        1
    };
    let out_w = 80_u32;
    let out_h = 128_u32;
    let mut out = vec![0_u8; (out_w * out_h * 4) as usize];

    for oy in 0..out_h {
        for ox in 0..out_w {
            let sx = scale + (ox * 10 * scale) / out_w;
            let sy = scale + (oy * 16 * scale) / out_h;
            if sx < w && sy < h {
                let s_idx = ((sy * w + sx) * 4) as usize;
                let d_idx = ((oy * out_w + ox) * 4) as usize;
                out[d_idx..d_idx + 4].copy_from_slice(&[
                    rgba[s_idx],
                    rgba[s_idx + 1],
                    rgba[s_idx + 2],
                    255,
                ]);
            }
        }
    }
    encode_rgba_png(out_w, out_h, &out)
}
