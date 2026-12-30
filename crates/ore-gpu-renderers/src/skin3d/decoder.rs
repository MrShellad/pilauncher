//! Off-thread Minecraft skin & cape PNG decoding, legacy 64×32 mirroring, and procedural fallback.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use super::{DecodedRgbaImage, MAX_TEXTURE_DIM};

/// Decodes a local PNG file into RGBA8 pixels and normalizes legacy `64×32` (2:1) skins into
/// modern `64×64` (1:1) layout with mirrored left limbs.
pub(super) fn load_and_normalize_skin_png(path: &Path) -> Option<DecodedRgbaImage> {
    let file = File::open(path).ok()?;
    let decoded = decode_png_rgba(BufReader::new(file))?;
    normalize_skin_rgba(decoded)
}

/// Decodes a local Mojang cape PNG file into standard `64×32` (or proportional HD 2:1) RGBA8 pixels.
pub(super) fn load_and_normalize_cape_png(path: &Path) -> Option<DecodedRgbaImage> {
    let file = File::open(path).ok()?;
    let decoded = decode_png_rgba(BufReader::new(file))?;
    normalize_cape_rgba(decoded)
}

pub(super) fn decode_png_rgba<R: std::io::BufRead + std::io::Seek>(
    reader: R,
) -> Option<DecodedRgbaImage> {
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
pub(super) fn normalize_skin_rgba(img: DecodedRgbaImage) -> Option<DecodedRgbaImage> {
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
pub(super) fn normalize_cape_rgba(img: DecodedRgbaImage) -> Option<DecodedRgbaImage> {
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
pub(super) fn generate_procedural_skin(slim: bool) -> Vec<u8> {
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
