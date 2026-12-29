//! Compile-time DEFLATE-compressed UI font assets (`OPPOSans4.ttf` and
//! `fusion-pixel-12px-proportional-zh_hans.ttf`) embedded directly into the binary.
//!
//! Eliminates external `assets/fonts/` file dependencies across Windows single-file
//! executables, macOS/Linux bundles, and Android APKs.

use std::io::Read;
use std::sync::OnceLock;

use flate2::read::DeflateDecoder;

static EMBEDDED_PIXEL_FONT_DEFLATE: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/fusion_pixel_12px.ttf.deflate"));
static EMBEDDED_OPPO_FONT_DEFLATE: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/oppo_sans_4.ttf.deflate"));

static PIXEL_FONT_BYTES: OnceLock<Vec<u8>> = OnceLock::new();
static OPPO_FONT_BYTES: OnceLock<Vec<u8>> = OnceLock::new();

fn inflate_font(compressed: &[u8], label: &str) -> Result<Vec<u8>, String> {
    let mut decoder = DeflateDecoder::new(compressed);
    let mut out = Vec::new();
    decoder
        .read_to_end(&mut out)
        .map_err(|err| format!("failed to inflate embedded {label} font: {err}"))?;
    Ok(out)
}

/// Returns the decompressed Fusion Pixel 12px Proportional TTF bytes, caching the result
/// in process memory after first inflation.
pub(crate) async fn pixel_font_bytes() -> Result<Vec<u8>, String> {
    if let Some(cached) = PIXEL_FONT_BYTES.get() {
        return Ok(cached.clone());
    }
    let decoded =
        tokio::task::spawn_blocking(|| inflate_font(EMBEDDED_PIXEL_FONT_DEFLATE, "pixel"))
            .await
            .map_err(|err| format!("font decode task panicked: {err}"))??;
    let _ = PIXEL_FONT_BYTES.set(decoded.clone());
    Ok(decoded)
}

/// Returns the decompressed OPPO Sans 4.0 TTF bytes, caching the result in process memory
/// after first inflation.
pub(crate) async fn oppo_font_bytes() -> Result<Vec<u8>, String> {
    if let Some(cached) = OPPO_FONT_BYTES.get() {
        return Ok(cached.clone());
    }
    let decoded =
        tokio::task::spawn_blocking(|| inflate_font(EMBEDDED_OPPO_FONT_DEFLATE, "OPPO Sans"))
            .await
            .map_err(|err| format!("font decode task panicked: {err}"))??;
    let _ = OPPO_FONT_BYTES.set(decoded.clone());
    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_valid_sfnt_header(bytes: &[u8]) -> bool {
        bytes.len() > 12
            && matches!(
                &bytes[..4],
                [0x00, 0x01, 0x00, 0x00] | b"OTTO" | b"true" | b"ttcf"
            )
    }

    #[test]
    fn embedded_fonts_inflate_to_valid_truetype_headers() {
        let pixel = inflate_font(EMBEDDED_PIXEL_FONT_DEFLATE, "pixel");
        assert!(pixel.is_ok(), "pixel font inflation failed: {pixel:?}");
        if let Ok(bytes) = pixel {
            assert!(is_valid_sfnt_header(&bytes), "invalid pixel font header");
        }

        let oppo = inflate_font(EMBEDDED_OPPO_FONT_DEFLATE, "OPPO Sans");
        assert!(oppo.is_ok(), "OPPO Sans inflation failed: {oppo:?}");
        if let Ok(bytes) = oppo {
            assert!(is_valid_sfnt_header(&bytes), "invalid OPPO Sans header");
        }
    }
}
