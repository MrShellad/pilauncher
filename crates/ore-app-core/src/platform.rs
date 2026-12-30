//! Platform-isolated filesystem path comparison and user Desktop directory resolution (**L3**).

use std::path::{Component, Path, PathBuf};

/// Platform-specific path separator used for canonical prefix containment checks.
pub(crate) const PATH_COMPARE_SEP: char = if cfg!(windows) { '\\' } else { '/' };

/// Resolves the host user's Desktop directory cross-platform without platform-specific crates.
pub fn resolve_user_desktop_dir(fallback_dir: &Path) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            let direct = PathBuf::from(&profile).join("Desktop");
            if direct.is_dir() {
                return direct;
            }
            let onedrive = PathBuf::from(&profile).join("OneDrive").join("Desktop");
            if onedrive.is_dir() {
                return onedrive;
            }
        }
        if let Ok(onedrive_root) = std::env::var("OneDrive") {
            let desktop = PathBuf::from(onedrive_root).join("Desktop");
            if desktop.is_dir() {
                return desktop;
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(xdg_desktop) = std::env::var("XDG_DESKTOP_DIR") {
            let trimmed = xdg_desktop.trim();
            if !trimmed.is_empty() {
                let p = PathBuf::from(trimmed);
                if p.is_dir() {
                    return p;
                }
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            let desktop = PathBuf::from(home).join("Desktop");
            if desktop.is_dir() {
                return desktop;
            }
        }
    }

    fallback_dir.to_path_buf()
}

pub(crate) fn clean_lexical_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push(comp.as_os_str());
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Normalizes a filesystem path into a platform-aware comparison key.
pub(crate) fn normalize_compare_key(path: &Path) -> String {
    let cleaned = clean_lexical_path(path);
    let raw = cleaned.to_string_lossy();
    #[cfg(windows)]
    {
        raw.replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase()
    }
    #[cfg(not(windows))]
    {
        let trimmed = raw.trim_end_matches('/');
        if trimmed.is_empty() && raw.starts_with('/') {
            "/".to_owned()
        } else {
            trimmed.to_owned()
        }
    }
}
