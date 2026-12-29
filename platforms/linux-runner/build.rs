//! Build script for `pilauncher-linux`.
//!
//! When compiled with `--features standalone`, compresses the pre-built release UI bundle
//! (`embedded-nsh/bundle.js`) with DEFLATE into `OUT_DIR` so the Linux binary runs as a
//! self-contained executable inside Flatpak or standalone desktop distributions.

use std::error::Error;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::DeflateEncoder;

fn compress_bundle(src: &Path, dst: &Path) -> Result<(), Box<dyn Error>> {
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

    if std::env::var_os("CARGO_FEATURE_STANDALONE").is_none() {
        return Ok(());
    }

    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);
    let out_dir = PathBuf::from(std::env::var("OUT_DIR")?);

    let bundle_src = manifest_dir.join("embedded-nsh").join("bundle.js");
    println!("cargo:rerun-if-changed={}", bundle_src.display());

    if !bundle_src.is_file() {
        return Err(format!(
            "missing standalone UI bundle at {}; run `cargo run --manifest-path platforms/linux-runner/Cargo.toml --no-default-features --features bundle-gen --bin bundle-ui` first",
            bundle_src.display()
        )
        .into());
    }

    let bundle_dst = out_dir.join("bundle.js.deflate");
    let needs_rebuild = match (fs::metadata(&bundle_src), fs::metadata(&bundle_dst)) {
        (Ok(s), Ok(d)) if d.len() > 0 => match (s.modified(), d.modified()) {
            (Ok(st), Ok(dt)) => dt < st,
            _ => true,
        },
        _ => true,
    };

    if needs_rebuild {
        compress_bundle(&bundle_src, &bundle_dst)?;
    }

    Ok(())
}
