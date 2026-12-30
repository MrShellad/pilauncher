//! Log file retention pruning for launcher `logs/` directories.

use std::path::Path;
use std::time::{Duration, SystemTime};

/// Summary returned after pruning expired log files under the launcher `logs/` directory.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LogPruneOutcome {
    /// Number of expired log files removed.
    pub removed_files: u32,
    /// Total bytes freed on disk.
    pub freed_bytes: u64,
}

/// Removes `.log` and `.txt` files inside `logs_dir` whose last-modified timestamp is older
/// than `retention_days` days. Non-existent directories and non-log files are ignored safely.
pub fn prune_expired_logs(logs_dir: &Path, retention_days: u16) -> LogPruneOutcome {
    if !logs_dir.is_dir() || retention_days == 0 {
        return LogPruneOutcome::default();
    }
    let max_age = Duration::from_secs(u64::from(retention_days) * 86_400);
    let now = SystemTime::now();
    let mut outcome = LogPruneOutcome::default();

    let Ok(entries) = std::fs::read_dir(logs_dir) else {
        return outcome;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_log_file = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("log") || ext.eq_ignore_ascii_case("txt"));
        if !is_log_file {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let Ok(modified) = meta.modified() else {
            continue;
        };
        let Ok(age) = now.duration_since(modified) else {
            continue;
        };
        if age > max_age && std::fs::remove_file(&path).is_ok() {
            outcome.removed_files = outcome.removed_files.saturating_add(1);
            outcome.freed_bytes = outcome.freed_bytes.saturating_add(meta.len());
        }
    }

    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prune_expired_logs_ignores_fresh_and_missing_dirs() {
        let missing = std::env::temp_dir().join("ore-diag-missing-dir-does-not-exist");
        assert_eq!(prune_expired_logs(&missing, 7), LogPruneOutcome::default());

        let dir = std::env::temp_dir().join(format!(
            "ore-diag-prune-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::create_dir_all(&dir);
        let fresh = dir.join("latest.log");
        let _ = std::fs::write(&fresh, b"fresh log line");
        let res = prune_expired_logs(&dir, 7);
        assert_eq!(res.removed_files, 0);
        assert!(fresh.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
