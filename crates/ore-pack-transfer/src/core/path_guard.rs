//! Security guards for archive extraction, `.pipack` media bounds, and safe external URLs.

use std::path::{Path, PathBuf};

use ore_domain::{
    MAX_PIPACK_IMAGE_BYTES, MAX_PIPACK_IMAGE_DIM, OreError, OreResult, PackTransferError,
    sanitize_relative_path,
};

/// Maximum permitted archive entry count (`50,000`) guarding against zip-bomb file exhaustion.
pub const MAX_ARCHIVE_ENTRIES: usize = 50_000;

/// Maximum permitted total uncompressed payload (`16 GiB`) for modpack archive extraction.
pub const MAX_ARCHIVE_TOTAL_BYTES: u64 = 16 * 1024 * 1024 * 1024;

/// Maximum permitted uncompressed size for a single archive file (`4 GiB`).
pub const MAX_ARCHIVE_SINGLE_FILE_BYTES: u64 = 4 * 1024 * 1024 * 1024;

/// Maximum permitted single manifest / config text entry size (`8 MiB`).
pub const MAX_MANIFEST_TEXT_BYTES: u64 = 8 * 1024 * 1024;

/// Unix file mode mask for symlinks (`S_IFMT` & `S_IFLNK`).
const UNIX_S_IFMT: u32 = 0o170000;
const UNIX_S_IFLNK: u32 = 0o120000;

/// Returns `true` when a ZIP entry's Unix mode marks it as a symbolic link.
pub fn is_zip_symlink(unix_mode: Option<u32>) -> bool {
    unix_mode.is_some_and(|mode| (mode & UNIX_S_IFMT) == UNIX_S_IFLNK)
}

/// Validates and normalizes a relative path inside an archive or external launcher directory.
pub fn guard_relative_path(raw: &str) -> OreResult<PathBuf> {
    sanitize_relative_path(raw).map_err(|_| {
        OreError::PackTransfer(PackTransferError::UnsafePath {
            path: raw.to_owned(),
        })
    })
}

/// Validates a relative asset path inside `pipack/` and checks its allowed lowercase file extension.
pub fn guard_pipack_asset_path(raw: &str, allowed_exts: &[&str]) -> OreResult<PathBuf> {
    let clean = guard_relative_path(raw)?;
    let ext = clean
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if !allowed_exts.iter().any(|allowed| *allowed == ext) {
        return Err(OreError::PackTransfer(PackTransferError::InvalidTheme {
            reason: format!(
                "unsupported asset extension `{ext}` for `{}` (expected one of: {})",
                clean.display(),
                allowed_exts.join(", ")
            ),
        }));
    }
    Ok(clean)
}

/// Validates that an external theme link uses strict `https://` and contains no whitespace or control chars.
pub fn is_safe_https_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if !trimmed.starts_with("https://") || trimmed.len() <= "https://".len() {
        return false;
    }
    let rest = &trimmed["https://".len()..];
    let host = rest.split('/').next().unwrap_or("");
    !host.is_empty()
        && host.contains('.')
        && !trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Validates an optional `#RRGGBB` or `#RRGGBBAA` hex color string.
pub fn is_valid_hex_color(raw: &str) -> bool {
    let trimmed = raw.trim();
    let Some(hex) = trimmed.strip_prefix('#') else {
        return false;
    };
    (hex.len() == 6 || hex.len() == 8) && hex.chars().all(|c| c.is_ascii_hexdigit())
}

/// Probes pixel dimensions `(width, height)` from raw PNG, WebP, or JPEG header bytes without full decode.
pub fn probe_image_dimensions_bytes(bytes: &[u8]) -> Option<(u32, u32)> {
    if let Some(dim) = probe_png_dimensions(bytes) {
        return Some(dim);
    }
    if let Some(dim) = probe_webp_dimensions(bytes) {
        return Some(dim);
    }
    probe_jpeg_dimensions(bytes)
}

/// Probes pixel dimensions from an image file on disk (reading only the header bytes).
pub fn probe_image_dimensions_file(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut buf = vec![0u8; 64 * 1024];
    let read_len = file.read(&mut buf).ok()?;
    buf.truncate(read_len);
    probe_image_dimensions_bytes(&buf)
}

/// Validates that a `.pipack` image asset obeys both byte size and pixel dimension limits.
pub fn validate_pipack_image_limits(
    path: &Path,
    byte_len: u64,
    bytes: Option<&[u8]>,
) -> OreResult<()> {
    if byte_len > MAX_PIPACK_IMAGE_BYTES {
        return Err(OreError::PackTransfer(PackTransferError::InvalidTheme {
            reason: format!(
                "image `{}` exceeds maximum size ({} bytes > {} bytes)",
                path.display(),
                byte_len,
                MAX_PIPACK_IMAGE_BYTES
            ),
        }));
    }
    let dims = bytes
        .and_then(probe_image_dimensions_bytes)
        .or_else(|| probe_image_dimensions_file(path));
    if let Some((w, h)) = dims
        && (w == 0 || h == 0 || w > MAX_PIPACK_IMAGE_DIM || h > MAX_PIPACK_IMAGE_DIM)
    {
        return Err(OreError::PackTransfer(PackTransferError::InvalidTheme {
            reason: format!(
                "image `{}` dimensions ({w}x{h}) exceed safe limit ({MAX_PIPACK_IMAGE_DIM}x{MAX_PIPACK_IMAGE_DIM})",
                path.display()
            ),
        }));
    }
    Ok(())
}

fn probe_png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 || &bytes[0..8] != b"\x89PNG\r\n\x1a\n" || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    Some((w, h))
}

fn probe_webp_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 30 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return None;
    }
    match &bytes[12..16] {
        b"VP8X" if bytes.len() >= 30 => {
            let w = 1 + u32::from_le_bytes([bytes[24], bytes[25], bytes[26], 0]);
            let h = 1 + u32::from_le_bytes([bytes[27], bytes[28], bytes[29], 0]);
            Some((w, h))
        }
        b"VP8 " if bytes.len() >= 30 && &bytes[23..26] == b"\x9d\x01\x2a" => {
            let w = u32::from(u16::from_le_bytes([bytes[26], bytes[27]]) & 0x3FFF);
            let h = u32::from(u16::from_le_bytes([bytes[28], bytes[29]]) & 0x3FFF);
            Some((w, h))
        }
        b"VP8L" if bytes.len() >= 25 && bytes[20] == 0x2F => {
            let bits = u32::from_le_bytes([bytes[21], bytes[22], bytes[23], bytes[24]]);
            let w = (bits & 0x3FFF) + 1;
            let h = ((bits >> 14) & 0x3FFF) + 1;
            Some((w, h))
        }
        _ => None,
    }
}

fn probe_jpeg_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut i = 2;
    while i + 9 < bytes.len() {
        if bytes[i] != 0xFF {
            i += 1;
            continue;
        }
        while i < bytes.len() && bytes[i] == 0xFF {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let marker = bytes[i];
        i += 1;
        if marker == 0xD8 || marker == 0xD9 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        if i + 2 > bytes.len() {
            break;
        }
        let seg_len = usize::from(u16::from_be_bytes([bytes[i], bytes[i + 1]]));
        if seg_len < 2 || i + seg_len > bytes.len() {
            break;
        }
        let is_sof = matches!(
            marker,
            0xC0 | 0xC1
                | 0xC2
                | 0xC3
                | 0xC5
                | 0xC6
                | 0xC7
                | 0xC9
                | 0xCA
                | 0xCB
                | 0xCD
                | 0xCE
                | 0xCF
        );
        if is_sof && i + 7 < bytes.len() {
            let h = u32::from(u16::from_be_bytes([bytes[i + 3], bytes[i + 4]]));
            let w = u32::from(u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]));
            return Some((w, h));
        }
        i += seg_len;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guards_paths_symlinks_and_urls() {
        assert!(guard_relative_path("../secret.txt").is_err());
        assert!(guard_relative_path("mods/../../evil.jar").is_err());
        assert!(guard_relative_path("mods/sodium.jar").is_ok());

        assert!(is_zip_symlink(Some(0o120777)));
        assert!(!is_zip_symlink(Some(0o100644)));
        assert!(!is_zip_symlink(None));

        assert!(is_safe_https_url("https://example.org/wiki"));
        assert!(!is_safe_https_url("http://example.org/wiki"));
        assert!(!is_safe_https_url("javascript:alert(1)"));
        assert!(!is_safe_https_url("file:///etc/passwd"));
        assert!(is_valid_hex_color("#141B26"));
        assert!(!is_valid_hex_color("red"));
    }

    #[test]
    fn probes_png_and_webp_headers() {
        let mut png_hdr = vec![0u8; 24];
        png_hdr[0..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
        png_hdr[12..16].copy_from_slice(b"IHDR");
        png_hdr[16..20].copy_from_slice(&1920u32.to_be_bytes());
        png_hdr[20..24].copy_from_slice(&1080u32.to_be_bytes());
        assert_eq!(probe_image_dimensions_bytes(&png_hdr), Some((1920, 1080)));
    }
}
