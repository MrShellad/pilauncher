//! Build script for `ore-nsh-bridge`.
//!
//! Compresses the bundled UI fonts (`OPPOSans4.ttf` and
//! `fusion-pixel-12px-proportional-zh_hans.ttf`) with raw DEFLATE into `OUT_DIR`
//! so every desktop and mobile binary embeds its UI fonts directly without
//! shipping loose `assets/fonts/` files next to the executable.

use std::error::Error;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::DeflateEncoder;

const FONT_ASSETS: [(&str, &str); 2] = [
    (
        "../../ui/assets/fonts/fusion-pixel-12px-proportional-zh_hans.ttf",
        "fusion_pixel_12px.ttf.deflate",
    ),
    (
        "../../ui/assets/fonts/OPPOSans4.ttf",
        "oppo_sans_4.ttf.deflate",
    ),
];

fn is_fresh(src: &Path, dst: &Path) -> bool {
    let Ok(src_meta) = fs::metadata(src) else {
        return false;
    };
    let Ok(dst_meta) = fs::metadata(dst) else {
        return false;
    };
    if dst_meta.len() == 0 {
        return false;
    }
    match (src_meta.modified(), dst_meta.modified()) {
        (Ok(src_time), Ok(dst_time)) => dst_time >= src_time,
        _ => false,
    }
}

fn compress_asset(src: &Path, dst: &Path) -> Result<(), Box<dyn Error>> {
    if is_fresh(src, dst) {
        return Ok(());
    }
    let mut input = File::open(src)?;
    let output = File::create(dst)?;
    let mut encoder = DeflateEncoder::new(output, Compression::best());
    io::copy(&mut input, &mut encoder)?;
    let mut finished = encoder.finish()?;
    finished.flush()?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=build.rs");

    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);
    let out_dir = PathBuf::from(std::env::var("OUT_DIR")?);

    for (rel_src, out_name) in FONT_ASSETS {
        let src_path = manifest_dir.join(rel_src);
        println!("cargo:rerun-if-changed={}", src_path.display());
        let dst_path = out_dir.join(out_name);
        compress_asset(&src_path, &dst_path)?;
    }

    Ok(())
}
