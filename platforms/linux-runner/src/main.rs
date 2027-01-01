//! Native GTK 4 Linux / SteamOS Desktop Runner for PiLauncher.
//!
//! Supports two build modes:
//! - Default (`dev-live-compile`): compiles `ui/App.tsx` on launch for fast local Linux iteration.
//! - Standalone release (`--no-default-features --features standalone`): embeds the release UI
//!   bundle, hero logo, and parallax wallpaper planes directly inside the `pilauncher` binary
//!   for Flatpak and portable Linux distributions.

use std::process::ExitCode;

#[cfg(target_os = "linux")]
use std::path::PathBuf;

#[cfg(target_os = "linux")]
const APP_ID: &str = "com.pilauncher.PiLauncher";

#[cfg(target_os = "linux")]
const APP_TITLE: &str = "PiLauncher";

#[cfg(target_os = "linux")]
const APP_DATA_DIR_NAME: &str = "com.pilauncher";

#[cfg(target_os = "linux")]
fn default_linux_data_dir() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(xdg).join(APP_DATA_DIR_NAME));
    }
    std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(|home| {
            PathBuf::from(home)
                .join(".local")
                .join("share")
                .join(APP_DATA_DIR_NAME)
        })
}

#[cfg(all(target_os = "linux", feature = "standalone"))]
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
        std::fs::write(&tmp, bytes).map_err(|err| {
            format!("failed to write {label} temp file {}: {err}", tmp.display())
        })?;
        if std::fs::rename(&tmp, target).is_err() {
            let _ = std::fs::remove_file(&tmp);
            std::fs::write(target, bytes).map_err(|err| {
                format!("failed to write {label} asset {}: {err}", target.display())
            })?;
        }
        Ok(())
    }

    pub(super) fn load_embedded_bundle_source() -> Result<String, String> {
        let mut decoder = DeflateDecoder::new(EMBEDDED_BUNDLE_JS_DEFLATE);
        let mut raw = Vec::new();
        decoder
            .read_to_end(&mut raw)
            .map_err(|err| format!("failed to inflate embedded UI bundle: {err}"))?;
        String::from_utf8(raw)
            .map_err(|err| format!("embedded UI bundle is not valid UTF-8: {err}"))
    }

    pub(super) fn ensure_runtime_asset_base(data_dir: Option<&Path>) -> Result<PathBuf, String> {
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

        write_asset_if_changed(&hero_target, EMBEDDED_HERO_LOGO_PNG, "hero logo")?;
        for (file_name, bytes) in EMBEDDED_WALLPAPER_LAYERS {
            write_asset_if_changed(&wallpaper_dir.join(file_name), bytes, file_name)?;
        }

        Ok(base_root)
    }
}

#[cfg(target_os = "linux")]
fn to_std_exit_code(code: nsh_platform_linux::gtk4::glib::ExitCode) -> ExitCode {
    let raw: i32 = code.into();
    if raw == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(u8::try_from(raw).unwrap_or(1))
    }
}

#[cfg(all(target_os = "linux", feature = "standalone"))]
fn launch_native_window() -> ExitCode {
    use nsh_core::prelude::Appearance;
    use nsh_platform_linux::{AppOptions, AppSource, AssetBase, Bundle, Limits, run_app, set_ui_sets};

    ore_diagnostics::init_tracing("info");

    let js_source = match standalone_assets::load_embedded_bundle_source() {
        Ok(src) => src,
        Err(err) => {
            eprintln!("[pilauncher-linux] Failed to load embedded UI bundle: {err}");
            return ExitCode::FAILURE;
        }
    };

    let data_dir = default_linux_data_dir();
    let asset_base = match standalone_assets::ensure_runtime_asset_base(data_dir.as_deref()) {
        Ok(dir) => dir,
        Err(err) => {
            eprintln!("[pilauncher-linux] Failed to initialize runtime assets: {err}");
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
        asset_base: Some(AssetBase::Directory(asset_base)),
        app_id: APP_ID.into(),
        title: APP_TITLE.into(),
        size: (1280, 800),
        appearance: Appearance::Dark,
        limits: Limits::standalone(),
        data_dir,
        schemes: vec!["pilauncher".into(), "orelauncher".into()],
        single_instance: true,
        ..AppOptions::default()
    };

    to_std_exit_code(run_app(AppSource::Bundle(bundle), options))
}

#[cfg(all(
    target_os = "linux",
    not(feature = "standalone"),
    feature = "dev-live-compile"
))]
fn resolve_ui_asset_root() -> PathBuf {
    use std::path::Path;

    let dev_ui_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui");
    if dev_ui_dir.is_dir() {
        return std::fs::canonicalize(&dev_ui_dir).unwrap_or(dev_ui_dir);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let adjacent_ui = dir.join("ui");
        if adjacent_ui.is_dir() {
            return std::fs::canonicalize(&adjacent_ui).unwrap_or(adjacent_ui);
        }
        return dir.to_path_buf();
    }
    dev_ui_dir
}

#[cfg(all(
    target_os = "linux",
    not(feature = "standalone"),
    feature = "dev-live-compile"
))]
fn launch_native_window() -> ExitCode {
    use nsh_core::prelude::Appearance;
    use nsh_platform_linux::{AppOptions, AppSource, AssetBase, Limits, run_app, set_ui_sets};

    ore_diagnostics::init_tracing("info");

    let sets = vec![
        nsh_base::registry(),
        nsh_oreui::registry(),
        ore_nsh_bridge::registry(),
    ];
    let asset_root = resolve_ui_asset_root();
    let entry = asset_root.join("App.tsx");
    eprintln!(
        "[pilauncher-linux] Compiling {} (asset_base={}) ...",
        entry.display(),
        asset_root.display()
    );

    let mut bundle = match nsh_testing::compile_tsx(&entry, &sets) {
        Ok(b) => b,
        Err(err) => {
            eprintln!(
                "[pilauncher-linux] Failed to compile {}: {err:?}",
                entry.display()
            );
            return ExitCode::FAILURE;
        }
    };
    bundle.app_id = Some(APP_DATA_DIR_NAME.to_owned());

    set_ui_sets(vec![
        nsh_base::registry(),
        nsh_oreui::registry(),
        ore_nsh_bridge::registry(),
    ]);

    let options = AppOptions {
        asset_base: Some(AssetBase::Directory(asset_root)),
        app_id: APP_ID.into(),
        title: APP_TITLE.into(),
        size: (1280, 800),
        appearance: Appearance::Dark,
        limits: Limits::standalone(),
        data_dir: default_linux_data_dir(),
        schemes: vec!["pilauncher".into(), "orelauncher".into()],
        single_instance: true,
        ..AppOptions::default()
    };

    to_std_exit_code(run_app(AppSource::Bundle(bundle), options))
}

#[cfg(all(
    target_os = "linux",
    not(feature = "standalone"),
    not(feature = "dev-live-compile")
))]
fn launch_native_window() -> ExitCode {
    eprintln!("pilauncher-linux requires either `dev-live-compile` or `standalone` feature.");
    ExitCode::FAILURE
}

#[cfg(not(target_os = "linux"))]
fn launch_native_window() -> ExitCode {
    eprintln!(
        "pilauncher-linux targets Linux (nsh-platform-linux GTK 4). On Windows, run `platforms/desktop-runner`."
    );
    ExitCode::FAILURE
}

fn main() -> ExitCode {
    launch_native_window()
}
