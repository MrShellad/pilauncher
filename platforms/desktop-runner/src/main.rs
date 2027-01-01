//! Native GPU Windows Desktop Runner for OreLauncher.
//!
//! Supports two build modes:
//! - Default (`dev-live-compile`): compiles `ui/App.tsx` on launch for fast desktop iteration.
//! - Single-file release (`--no-default-features --features standalone`): embeds the release
//!   UI bundle, hero logo, fonts, and version cover artworks directly inside `OreLauncher.exe`
//!   so a single standalone executable runs anywhere with zero external files.

#![cfg_attr(all(windows, feature = "standalone"), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::process::ExitCode;

#[cfg(windows)]
const APP_DATA_DIR_NAME: &str = "com.pilauncher";

#[cfg(windows)]
fn default_windows_data_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .filter(|v| !v.is_empty())
        .map(|base| PathBuf::from(base).join(APP_DATA_DIR_NAME))
}

#[cfg(all(windows, feature = "standalone"))]
mod standalone_assets {
    use std::io::Read;
    use std::path::{Path, PathBuf};

    use flate2::read::DeflateDecoder;

    static EMBEDDED_BUNDLE_JS_DEFLATE: &[u8] =
        include_bytes!(concat!(env!("OUT_DIR"), "/bundle.js.deflate"));

    static EMBEDDED_HERO_LOGO_PNG: &[u8] =
        include_bytes!("../../../ui/assets/herologo/minecraft_title.png");

    static EMBEDDED_WALLPAPER_LAYERS: &[(&str, &[u8])] = &[
        (
            "layer_1_sky.webp",
            include_bytes!("../../../ui/assets/wallpaper/winter-parallax/layer_1_sky.webp"),
        ),
        (
            "layer_2_hills.webp",
            include_bytes!("../../../ui/assets/wallpaper/winter-parallax/layer_2_hills.webp"),
        ),
        (
            "layer_3_cabin.webp",
            include_bytes!("../../../ui/assets/wallpaper/winter-parallax/layer_3_cabin.webp"),
        ),
        (
            "layer_4_camp.webp",
            include_bytes!("../../../ui/assets/wallpaper/winter-parallax/layer_4_camp.webp"),
        ),
        (
            "layer_5_frame.webp",
            include_bytes!("../../../ui/assets/wallpaper/winter-parallax/layer_5_frame.webp"),
        ),
    ];

    static EMBEDDED_APP_ICON_ICO: &[u8] = include_bytes!("../assets/icon.ico");

    pub(super) struct MaterializedAssets {
        pub(super) asset_base: PathBuf,
        pub(super) icon_path: PathBuf,
    }

    fn write_asset_if_changed(target: &Path, bytes: &[u8], label: &str) -> Result<(), String> {
        let already_valid = std::fs::metadata(target)
            .is_ok_and(|m| m.is_file() && m.len() == bytes.len() as u64)
            && std::fs::read(target).ok().as_deref() == Some(bytes);
        if already_valid {
            return Ok(());
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|err| {
                format!(
                    "failed to create runtime asset dir {}: {err}",
                    parent.display()
                )
            })?;
        }
        let tmp = target.with_extension("tmp");
        std::fs::write(&tmp, bytes)
            .map_err(|err| format!("failed to write {label} temp file {}: {err}", tmp.display()))?;
        if std::fs::rename(&tmp, target).is_err() {
            let _ = std::fs::remove_file(&tmp);
            std::fs::write(target, bytes)
                .map_err(|err| format!("failed to write {label} asset {}: {err}", target.display()))?;
        }
        Ok(())
    }

    /// Inflates the compile-time embedded release JS bundle into a UTF-8 string.
    pub(super) fn load_embedded_bundle_source() -> Result<String, String> {
        let mut decoder = DeflateDecoder::new(EMBEDDED_BUNDLE_JS_DEFLATE);
        let mut raw = Vec::new();
        decoder
            .read_to_end(&mut raw)
            .map_err(|err| format!("failed to inflate embedded UI bundle: {err}"))?;
        String::from_utf8(raw)
            .map_err(|err| format!("embedded UI bundle is not valid UTF-8: {err}"))
    }

    /// Idempotently materializes static `asset:/` files (Hero Logo PNG, 5-layer winter parallax
    /// WebP wallpaper planes, and app icon `.ico`) into `<data_dir>/runtime-assets` so
    /// `AssetBase::Directory` and Windows toast notifications work with zero files placed beside
    /// the standalone executable.
    pub(super) fn ensure_runtime_asset_base(
        data_dir: Option<&Path>,
    ) -> Result<MaterializedAssets, String> {
        let base_root = match data_dir {
            Some(dir) => dir.join("runtime-assets"),
            None => std::env::temp_dir()
                .join(super::APP_DATA_DIR_NAME)
                .join("runtime-assets"),
        };
        let hero_target = base_root
            .join("assets")
            .join("herologo")
            .join("minecraft_title.png");
        let wallpaper_dir = base_root
            .join("assets")
            .join("wallpaper")
            .join("winter-parallax");
        let icon_target = base_root.join("icon.ico");

        write_asset_if_changed(&hero_target, EMBEDDED_HERO_LOGO_PNG, "hero logo")?;
        for (file_name, bytes) in EMBEDDED_WALLPAPER_LAYERS {
            write_asset_if_changed(&wallpaper_dir.join(file_name), bytes, file_name)?;
        }
        write_asset_if_changed(&icon_target, EMBEDDED_APP_ICON_ICO, "app icon")?;

        Ok(MaterializedAssets {
            asset_base: base_root,
            icon_path: icon_target,
        })
    }
}

#[cfg(all(windows, feature = "standalone"))]
fn launch_native_window() -> ExitCode {
    use nsh_core::prelude::Appearance;
    use nsh_platform_windows::{
        AppOptions, AppSource, AssetBase, Bundle, Limits, fatal_error, run_app, set_ui_sets,
    };

    ore_diagnostics::init_tracing("info");

    let js_source = match standalone_assets::load_embedded_bundle_source() {
        Ok(src) => src,
        Err(err) => {
            fatal_error(&format!("PiLauncher 启动失败（内置前端包损坏）：\n{err}"));
            return ExitCode::FAILURE;
        }
    };

    let data_dir = default_windows_data_dir();
    let materialized = match standalone_assets::ensure_runtime_asset_base(data_dir.as_deref()) {
        Ok(assets) => assets,
        Err(err) => {
            fatal_error(&format!("PiLauncher 启动失败（内置资源初始化失败）：\n{err}"));
            return ExitCode::FAILURE;
        }
    };

    let mut bundle = Bundle::source(js_source);
    bundle.app_id = Some(APP_DATA_DIR_NAME.to_owned());

    set_ui_sets(vec![
        nsh_base::registry(),
        nsh_oreui::registry(),
        ore_nsh_bridge::registry(),
    ]);

    let options = AppOptions {
        asset_base: Some(AssetBase::Directory(materialized.asset_base)),
        app_id: "com.pilauncher".into(),
        title: "PiLauncher".into(),
        icon: Some(materialized.icon_path),
        size: (1280, 800),
        appearance: Appearance::Dark,
        limits: Limits::standalone(),
        data_dir,
        schemes: vec!["pilauncher".into(), "orelauncher".into()],
        ..AppOptions::default()
    };

    run_app(AppSource::Bundle(bundle), options)
}

#[cfg(all(windows, not(feature = "standalone"), feature = "dev-live-compile"))]
fn strip_windows_verbatim_prefix(path: PathBuf) -> PathBuf {
    path.to_str()
        .and_then(|s| s.strip_prefix(r"\\?\"))
        .map(PathBuf::from)
        .unwrap_or(path)
}

#[cfg(all(windows, not(feature = "standalone"), feature = "dev-live-compile"))]
fn resolve_ui_asset_root() -> PathBuf {
    use std::path::Path;

    let dev_ui_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui");
    if dev_ui_dir.is_dir() {
        return std::fs::canonicalize(&dev_ui_dir)
            .map(strip_windows_verbatim_prefix)
            .unwrap_or(dev_ui_dir);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let adjacent_ui = dir.join("ui");
        if adjacent_ui.is_dir() {
            return std::fs::canonicalize(&adjacent_ui)
                .map(strip_windows_verbatim_prefix)
                .unwrap_or(adjacent_ui);
        }
        return dir.to_path_buf();
    }
    dev_ui_dir
}

#[cfg(all(windows, not(feature = "standalone"), feature = "dev-live-compile"))]
fn resolve_dev_icon_path() -> Option<PathBuf> {
    use std::path::Path;

    let dev_icon = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join("icon.ico");
    if dev_icon.is_file() {
        return Some(
            std::fs::canonicalize(&dev_icon)
                .map(strip_windows_verbatim_prefix)
                .unwrap_or(dev_icon),
        );
    }
    None
}

#[cfg(all(windows, not(feature = "standalone"), feature = "dev-live-compile"))]
fn launch_native_window() -> ExitCode {
    use nsh_core::prelude::Appearance;
    use nsh_platform_windows::{AppOptions, AppSource, AssetBase, Limits, run_app, set_ui_sets};

    ore_diagnostics::init_tracing("info");

    let sets = vec![
        nsh_base::registry(),
        nsh_oreui::registry(),
        ore_nsh_bridge::registry(),
    ];
    let asset_root = resolve_ui_asset_root();
    let entry = asset_root.join("App.tsx");
    eprintln!(
        "[orelauncher-desktop] Compiling {} (asset_base={}) ...",
        entry.display(),
        asset_root.display()
    );

    let mut bundle = match nsh_testing::compile_tsx(&entry, &sets) {
        Ok(b) => b,
        Err(err) => {
            eprintln!(
                "[orelauncher-desktop] Failed to compile {}: {err:?}",
                entry.display()
            );
            return ExitCode::FAILURE;
        }
    };
    bundle.app_id = Some(APP_DATA_DIR_NAME.to_owned());

    eprintln!("[orelauncher-desktop] Launching Win32 + Direct2D + wgpu 3D window...");
    set_ui_sets(vec![
        nsh_base::registry(),
        nsh_oreui::registry(),
        ore_nsh_bridge::registry(),
    ]);

    let options = AppOptions {
        asset_base: Some(AssetBase::Directory(asset_root)),
        app_id: "com.pilauncher".into(),
        title: "PiLauncher".into(),
        icon: resolve_dev_icon_path(),
        size: (1280, 800),
        appearance: Appearance::Dark,
        limits: Limits::standalone(),
        data_dir: default_windows_data_dir(),
        schemes: vec!["pilauncher".into(), "orelauncher".into()],
        ..AppOptions::default()
    };

    run_app(AppSource::Bundle(bundle), options)
}

#[cfg(all(windows, not(feature = "standalone"), not(feature = "dev-live-compile")))]
fn launch_native_window() -> ExitCode {
    eprintln!("orelauncher-desktop requires either `dev-live-compile` or `standalone` feature.");
    ExitCode::FAILURE
}

#[cfg(not(windows))]
fn launch_native_window() -> ExitCode {
    eprintln!(
        "orelauncher-desktop currently targets Windows (nsh-platform-windows). Use `nsh run ui` on Linux/macOS."
    );
    ExitCode::FAILURE
}

fn main() -> ExitCode {
    launch_native_window()
}
