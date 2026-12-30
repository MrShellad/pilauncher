//! Async cubemap face loading, PNG decoding, resampling, and CPU 2D mipmap generation.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use ore_domain::{MC_ASSET_PANORAMA_PREFIX, PANORAMA_FACE_NAMES};
use zip::ZipArchive;

use super::{CUBE_LAYER_TO_MC_FACE, DecodedCubemap, MAX_FACE_DIM, MipLevel, PanoramaSourceKey};

pub(super) fn load_and_decode_cubemap(key: &PanoramaSourceKey) -> Option<DecodedCubemap> {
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

pub(super) fn resample_rgba_bilinear(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    dst_w: u32,
    dst_h: u32,
) -> Vec<u8> {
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

pub(super) fn build_mip_chain(base_rgba: Vec<u8>, base_size: u32) -> Vec<MipLevel> {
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
