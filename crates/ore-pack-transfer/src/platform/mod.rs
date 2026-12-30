//! OS-specific default external launcher installation directory discovery.
//!
//! All `#[cfg(target_os = ...)]` branches in `ore-pack-transfer` are isolated strictly inside
//! this module.

use std::path::PathBuf;

use ore_domain::ExternalLauncherKind;

/// Candidate root installation directory returned by OS path discovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateLauncherRoot {
    /// Display label (e.g. `"Prism Launcher (Flatpak)"`).
    pub label: String,
    /// Candidate root directory path on disk.
    pub root_path: PathBuf,
    /// Whether this candidate lives in a Linux/SteamOS Flatpak sandbox.
    pub is_flatpak: bool,
}

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

/// Returns candidate root directories to probe for `kind` on the current operating system.
pub fn candidate_launcher_roots(kind: ExternalLauncherKind) -> Vec<CandidateLauncherRoot> {
    #[cfg(target_os = "windows")]
    {
        windows::candidate_roots(kind)
    }
    #[cfg(target_os = "linux")]
    {
        linux::candidate_roots(kind)
    }
    #[cfg(target_os = "macos")]
    {
        macos::candidate_roots(kind)
    }
    #[cfg(target_os = "android")]
    {
        android::candidate_roots(kind)
    }
    #[cfg(not(any(
        target_os = "windows",
        target_os = "linux",
        target_os = "macos",
        target_os = "android"
    )))]
    {
        let _ = kind;
        Vec::new()
    }
}
