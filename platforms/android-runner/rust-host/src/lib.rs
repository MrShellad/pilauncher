//! Android native `libnsh.so` host library for OreLauncher.
//!
//! Exports `nsh_app_ui_sets` via [`nsh_platform_android::ui_sets!`] so the embedded
//! `com.longbridge.nsh.NshView` inside `LauncherActivity` serves `nsh-base`,
//! `nsh-oreui`, and `ore-nsh-bridge` (`"ore/launcher"` + `"ore.skin3d"` + `"ore.panorama"`).

#[cfg(target_os = "android")]
pub use nsh_android::*;

#[cfg(target_os = "android")]
nsh_android::ui_sets!({
    ore_diagnostics::init_tracing("info");
    vec![
        nsh_base::registry(),
        nsh_oreui::registry(),
        ore_nsh_bridge::registry(),
    ]
});
