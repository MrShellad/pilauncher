//! Platform-isolated filesystem helpers for SQLite vault key protection (**L2**).

use std::path::Path;

/// Restricts the local vault key file to owner read/write (`0600`) on Unix platforms.
#[cfg(unix)]
pub(crate) fn restrict_key_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}

/// No-op on non-Unix platforms where user-profile ACLs protect the data directory.
#[cfg(not(unix))]
pub(crate) fn restrict_key_permissions(_path: &Path) {}
