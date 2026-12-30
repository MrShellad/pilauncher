//! Platform-isolated Java process execution boundary (desktop `tokio::process` vs Android UDS bridge).

#[cfg(target_os = "android")]
mod android;
pub mod android_bridge;
#[cfg(not(target_os = "android"))]
mod desktop;

use std::sync::Arc;

#[cfg(not(target_os = "android"))]
use async_trait::async_trait;
#[cfg(not(target_os = "android"))]
use ore_domain::OreResult;
#[cfg(not(target_os = "android"))]
use ore_ports::AndroidRendererDescriptor;
use ore_ports::{AndroidRendererCatalog, JavaHeadlessRunner, JavaProcessSpawner};

/// Returns the default [`JavaProcessSpawner`] for the active compile target.
pub fn default_process_spawner() -> Arc<dyn JavaProcessSpawner> {
    #[cfg(not(target_os = "android"))]
    {
        Arc::new(desktop::DesktopProcessSpawner)
    }
    #[cfg(target_os = "android")]
    {
        android::default_android_bridge_client()
    }
}

/// Returns the default [`JavaHeadlessRunner`] for Forge / NeoForge installer processors.
pub fn default_headless_runner() -> Arc<dyn JavaHeadlessRunner> {
    #[cfg(not(target_os = "android"))]
    {
        Arc::new(desktop::DesktopHeadlessJavaRunner)
    }
    #[cfg(target_os = "android")]
    {
        android::default_android_bridge_client()
    }
}

/// Static renderer catalog used on non-Android platforms (returns built-in descriptors).
#[cfg(not(target_os = "android"))]
struct StaticBuiltinRendererCatalog;

#[cfg(not(target_os = "android"))]
#[async_trait]
impl AndroidRendererCatalog for StaticBuiltinRendererCatalog {
    async fn list_renderers(&self) -> OreResult<Vec<AndroidRendererDescriptor>> {
        Ok(android_bridge::default_builtin_renderers())
    }
}

/// Returns the default [`AndroidRendererCatalog`] for the active compile target.
pub fn default_renderer_catalog() -> Arc<dyn AndroidRendererCatalog> {
    #[cfg(not(target_os = "android"))]
    {
        Arc::new(StaticBuiltinRendererCatalog)
    }
    #[cfg(target_os = "android")]
    {
        android::default_android_bridge_client()
    }
}

/// Grants Unix executable bits (`0o755`) to extracted native shared libraries (no-op on Windows).
pub(crate) fn set_native_permissions(path: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(path) {
            let mut perms = meta.permissions();
            perms.set_mode(perms.mode() | 0o755);
            let _ = std::fs::set_permissions(path, perms);
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// Configures a background loader-processor Java command so Windows never flashes console windows.
#[cfg(not(target_os = "android"))]
pub(crate) fn configure_hidden_command(cmd: &mut tokio::process::Command) {
    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = cmd;
}
