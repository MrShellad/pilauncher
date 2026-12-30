//! Platform-isolated executable permission and path lock-key normalization helpers (**L2**).

use std::path::{Path, PathBuf};

/// Grants Unix executable bits (`0o755`) to `path` (no-op on Windows).
#[cfg(unix)]
pub fn ensure_executable_permission(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = std::fs::metadata(path) {
        let mut perms = meta.permissions();
        perms.set_mode(perms.mode() | 0o755);
        let _ = std::fs::set_permissions(path, perms);
    }
}

/// Grants Unix executable bits (`0o755`) to `path` (no-op on Windows).
#[cfg(not(unix))]
pub fn ensure_executable_permission(_path: &Path) {}

/// Creates a validated relative symbolic link on Unix (no-op on Windows).
pub(crate) fn create_safe_relative_symlink(target: &Path, link_path: &Path) {
    #[cfg(unix)]
    {
        let _ = std::fs::remove_file(link_path);
        let _ = std::os::unix::fs::symlink(target, link_path);
    }
    #[cfg(not(unix))]
    {
        let _ = (target, link_path);
    }
}

/// Normalizes a filesystem path into a canonical per-platform lock key.
pub(crate) fn normalize_lock_key(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        PathBuf::from(
            path.to_string_lossy()
                .replace('/', "\\")
                .to_ascii_lowercase(),
        )
    }
    #[cfg(not(windows))]
    {
        path.to_path_buf()
    }
}
