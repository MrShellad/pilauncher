//! Platform-isolated Java process execution boundary (desktop `tokio::process` vs Android runtime stub).

#[cfg(target_os = "android")]
mod android;
#[cfg(not(target_os = "android"))]
mod desktop;

use std::sync::Arc;

use ore_ports::JavaProcessSpawner;

/// Returns the default [`JavaProcessSpawner`] for the active compile target.
pub fn default_process_spawner() -> Arc<dyn JavaProcessSpawner> {
    #[cfg(not(target_os = "android"))]
    {
        Arc::new(desktop::DesktopProcessSpawner)
    }
    #[cfg(target_os = "android")]
    {
        Arc::new(android::AndroidUnsupportedSpawner)
    }
}
