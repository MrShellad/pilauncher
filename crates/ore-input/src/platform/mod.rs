//! Platform-isolated native gamepad backends (desktop `gilrs` vs Android/headless no-op).

#[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
pub(crate) mod desktop_gilrs;
pub(crate) mod noop;

use std::sync::Arc;

use crate::config::InputConfig;
use crate::service::SharedInputState;

/// Spawns the active platform's background gamepad ingestion worker (if supported).
pub(crate) fn spawn_platform_backend(state: Arc<SharedInputState>, config: InputConfig) {
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    {
        desktop_gilrs::spawn_gilrs_worker(state, config);
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        noop::init_noop_backend(state, config);
    }
}
