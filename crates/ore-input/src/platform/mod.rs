//! Platform-isolated native gamepad backends (desktop `gilrs`, Android UDS bridge, or no-op).

#[cfg(target_os = "android")]
pub(crate) mod android;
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
    #[cfg(target_os = "android")]
    {
        android::spawn_android_gamepad_worker(state, config);
    }
    #[cfg(not(any(
        target_os = "windows",
        target_os = "linux",
        target_os = "macos",
        target_os = "android"
    )))]
    {
        noop::init_noop_backend(state, config);
    }
}

/// Requests the SteamOS Gaming Mode virtual keyboard (`steam://open/keyboard`) when running
/// inside a Gamescope session on Linux; returns `false` on all other platforms.
pub(crate) fn open_virtual_keyboard(is_gamescope_session: bool) -> bool {
    #[cfg(target_os = "linux")]
    {
        if is_gamescope_session {
            return std::process::Command::new("xdg-open")
                .arg("steam://open/keyboard")
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .is_ok();
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = is_gamescope_session;

    false
}
