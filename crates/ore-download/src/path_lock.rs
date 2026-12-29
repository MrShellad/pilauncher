//! Per-destination asynchronous mutex table preventing concurrent writes to the same path.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

use parking_lot::Mutex;

/// Serializes concurrent downloads targeting the same destination path
/// (such as shared `assets/objects/` or `libraries/` entries) with automatic cleanup.
#[derive(Default)]
pub struct PathLockTable {
    locks: Mutex<HashMap<PathBuf, Weak<tokio::sync::Mutex<()>>>>,
}

impl PathLockTable {
    /// Returns a shared async mutex for `path`. Entries are pruned automatically when dropped.
    pub fn lock_for(&self, path: &Path) -> Arc<tokio::sync::Mutex<()>> {
        let key = normalize_lock_key(path);
        let mut table = self.locks.lock();
        if let Some(existing) = table.get(&key).and_then(Weak::upgrade) {
            return existing;
        }
        // Opportunistically prune dead weak entries when the table grows.
        if table.len() > 256 {
            table.retain(|_, weak| weak.strong_count() > 0);
        }
        let fresh = Arc::new(tokio::sync::Mutex::new(()));
        table.insert(key, Arc::downgrade(&fresh));
        fresh
    }
}

fn normalize_lock_key(path: &Path) -> PathBuf {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_path_shares_lock_and_releases_when_dropped() {
        let table = PathLockTable::default();
        let a = table.lock_for(Path::new("assets/ab/abcdef"));
        let b = table.lock_for(Path::new("assets/ab/abcdef"));
        assert!(Arc::ptr_eq(&a, &b));
        drop(a);
        drop(b);
        let c = table.lock_for(Path::new("assets/ab/abcdef"));
        assert_eq!(Arc::strong_count(&c), 1);
    }
}
