//! Pure-Rust release UI bundler for `pilauncher-linux`.
//!
//! Invokes `nsh_bundler::bundle` against the exact Rust UI sets served by `pilauncher`
//! (`nsh-base`, `nsh-oreui`, `ore-nsh-bridge`) and writes `embedded-nsh/bundle.js` so CI
//! and Flatpak builds require zero Node.js or external `nsh-cli` binaries.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use nsh_core::element::Registry;
use nsh_core::element::description::SetDescription;

fn run() -> Result<(), String> {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let ui_entry = manifest_dir.join("../../ui/App.tsx");
    let canonical_entry = fs::canonicalize(&ui_entry).unwrap_or(ui_entry);

    let out_file = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("embedded-nsh").join("bundle.js"));

    let registries = [
        nsh_base::registry(),
        nsh_oreui::registry(),
        ore_nsh_bridge::registry(),
    ];
    let ui_sets: Vec<SetDescription> = registries
        .iter()
        .flat_map(Registry::sets)
        .map(SetDescription::from)
        .collect();

    eprintln!(
        "[bundle-ui] Bundling {} -> {} ...",
        canonical_entry.display(),
        out_file.display()
    );

    let bundle = nsh_bundler::bundle(&nsh_bundler::BundleOptions {
        entry: canonical_entry,
        minify: true,
        development: false,
        split: false,
        ui_sets,
        ..Default::default()
    })
    .map_err(|err| format!("failed to bundle UI: {err}"))?;

    if let Some(parent) = out_file.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create {}: {err}", parent.display()))?;
    }
    fs::write(&out_file, bundle.code.as_bytes())
        .map_err(|err| format!("failed to write {}: {err}", out_file.display()))?;

    eprintln!(
        "[bundle-ui] Wrote {} ({} bytes)",
        out_file.display(),
        bundle.code.len()
    );
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("[bundle-ui] Error: {err}");
            ExitCode::FAILURE
        }
    }
}
