//! Thread-safe bounded in-memory log ring buffer for in-app diagnostics viewing.

use std::collections::VecDeque;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use parking_lot::Mutex;

use crate::redact_sensitive_text;

/// Single sanitized log record stored in memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    /// Timestamp (UTC).
    pub timestamp: DateTime<Utc>,
    /// Severity level (`INFO`, `WARN`, `ERROR`, `DEBUG`).
    pub level: String,
    /// Module or subsystem target.
    pub target: String,
    /// Redacted message body.
    pub message: String,
}

/// Bounded ring buffer keeping the latest `capacity` sanitized log entries.
#[derive(Debug, Clone)]
pub struct LogRingBuffer {
    capacity: usize,
    entries: Arc<Mutex<VecDeque<LogEntry>>>,
}

impl Default for LogRingBuffer {
    fn default() -> Self {
        Self::new(1000)
    }
}

impl LogRingBuffer {
    /// Creates a new ring buffer holding at most `capacity` entries.
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self {
            capacity: cap,
            entries: Arc::new(Mutex::new(VecDeque::with_capacity(cap))),
        }
    }

    /// Appends a log entry after redacting sensitive tokens.
    pub fn push(&self, level: impl Into<String>, target: impl Into<String>, message: &str) {
        let mut guard = self.entries.lock();
        if guard.len() >= self.capacity {
            guard.pop_front();
        }
        guard.push_back(LogEntry {
            timestamp: Utc::now(),
            level: level.into(),
            target: target.into(),
            message: redact_sensitive_text(message),
        });
    }

    /// Returns a cloned snapshot of the newest `limit` entries in chronological order.
    pub fn recent(&self, limit: usize) -> Vec<LogEntry> {
        let guard = self.entries.lock();
        let len = guard.len();
        let skip = len.saturating_sub(limit);
        guard.iter().skip(skip).cloned().collect()
    }

    /// Clears all buffered log entries and returns whether any entries were removed.
    pub fn clear(&self) -> bool {
        let mut guard = self.entries.lock();
        let had_any = !guard.is_empty();
        guard.clear();
        had_any
    }

    /// Returns the number of entries currently stored in the ring buffer.
    pub fn len(&self) -> usize {
        self.entries.lock().len()
    }

    /// Returns `true` when the ring buffer holds zero entries.
    pub fn is_empty(&self) -> bool {
        self.entries.lock().is_empty()
    }
}
