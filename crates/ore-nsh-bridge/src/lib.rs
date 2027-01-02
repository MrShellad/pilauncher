//! NSH 0.12 native module bridge (**L4**) exporting `"ore/launcher"` to TSX.
//!
//! This is the **only** backend crate permitted to depend on `nsh-core`. All domain
//! logic lives in `ore-app-core` and is mapped here into minimal `JsObject` DTOs.

pub mod dto;
mod embedded_fonts;
pub mod modules;
mod platform;
mod runtime;
mod test_support;

use nsh_core::prelude::*;
use nsh_gpu::GpuRegistry;

pub use dto::*;
pub use modules::{
    LauncherAccounts, LauncherApp, LauncherAudio, LauncherBackdrop, LauncherDiagnostics,
    LauncherDownloads, LauncherInput, LauncherInstances, LauncherJava, LauncherMarket,
    LauncherMods, LauncherPackTransfer, LauncherPacks, LauncherScreenshots, LauncherSettings,
    LauncherStorage, LauncherTasks, LauncherVersions,
};
#[doc(hidden)]
pub use test_support::*;

/// Generates exact TypeScript declarations (`.d.ts`) for `"ore/launcher"` from the Rust SSOT.
#[cfg(feature = "declarations")]
pub fn typescript_declarations() -> String {
    format!(
        "// Generated from ore-nsh-bridge Rust SSOT — do not edit manually.\n{}",
        nsh_core::element::declarations(&registry(), &[])
    )
}

/// The OreLauncher NSH native module imported in TSX as `import { ... } from "ore/launcher"`.
#[native_module("ore/launcher")]
fn native(registry: &mut Registry) {
    registry
        .module::<LauncherApp>()
        .module::<LauncherInput>()
        .module::<LauncherInstances>()
        .module::<LauncherMods>()
        .module::<LauncherPacks>()
        .module::<LauncherPackTransfer>()
        .module::<LauncherScreenshots>()
        .module::<LauncherMarket>()
        .module::<LauncherAccounts>()
        .module::<LauncherSettings>()
        .module::<LauncherAudio>()
        .module::<LauncherBackdrop>()
        .module::<LauncherDiagnostics>()
        .module::<LauncherTasks>()
        .module::<LauncherDownloads>()
        .module::<LauncherVersions>()
        .module::<LauncherJava>()
        .module::<LauncherStorage>()
        .gpu_renderer("ore.skin3d", ore_gpu_renderers::Skin3DRenderer::default)
        .gpu_renderer("ore.panorama", ore_gpu_renderers::PanoramaRenderer::default);
}
