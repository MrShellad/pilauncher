//! Observability, structured logging, bounded log buffer, runtime log-level hot reload,
//! log file retention pruning, and guaranteed-redacted diagnostic report generation (**L2**).

pub mod redact;
pub mod report;
pub mod ring_buffer;

pub use redact::redact_sensitive_text;
pub use report::{DiagnosticContext, build_diagnostic_report, is_steam_deck_env};
pub use ring_buffer::{LogEntry, LogRingBuffer};

use std::fmt;
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

use ore_domain::LogLevel;
use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer, Registry, reload};

type ReloadHandle = reload::Handle<EnvFilter, Registry>;

static GLOBAL_LOG_BUFFER: OnceLock<LogRingBuffer> = OnceLock::new();
static LOG_FILTER_HANDLE: OnceLock<ReloadHandle> = OnceLock::new();

/// Returns the process-wide bounded redacted log ring buffer populated by `tracing`.
pub fn global_log_buffer() -> &'static LogRingBuffer {
    GLOBAL_LOG_BUFFER.get_or_init(|| LogRingBuffer::new(1000))
}

/// Returns up to `limit` newest sanitized launcher log entries from the global tracing ring buffer.
pub fn recent_global_logs(limit: usize) -> Vec<LogEntry> {
    global_log_buffer().recent(limit)
}

/// Clears all entries currently held in the global tracing ring buffer.
pub fn clear_global_logs() -> bool {
    global_log_buffer().clear()
}

struct MessageVisitor {
    message: Option<String>,
    fields: Vec<String>,
}

impl MessageVisitor {
    fn new() -> Self {
        Self {
            message: None,
            fields: Vec::new(),
        }
    }

    fn finish(self) -> String {
        match (self.message, self.fields.is_empty()) {
            (Some(msg), true) => msg,
            (Some(msg), false) => format!("{msg} ({})", self.fields.join(", ")),
            (None, false) => self.fields.join(", "),
            (None, true) => String::new(),
        }
    }
}

impl Visit for MessageVisitor {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if field.name() == "message" {
            self.message = Some(format!("{value:?}"));
        } else {
            self.fields.push(format!("{}={value:?}", field.name()));
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.message = Some(value.to_owned());
        } else {
            self.fields.push(format!("{}={value}", field.name()));
        }
    }
}

struct RingBufferLayer;

impl<S: Subscriber> Layer<S> for RingBufferLayer {
    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
        let meta = event.metadata();
        let mut visitor = MessageVisitor::new();
        event.record(&mut visitor);
        let body = visitor.finish();
        if body.is_empty() {
            return;
        }
        global_log_buffer().push(meta.level().as_str(), meta.target(), &body);
    }
}

/// Initializes process-wide structured tracing once with both stdout formatting,
/// guaranteed-redacted in-memory ring buffer capture, and hot-reloadable log-level filtering.
/// Subsequent calls are safe no-ops.
pub fn init_tracing(default_filter: &str) {
    let _ = global_log_buffer();
    let filter_str = std::env::var("ORE_LOG")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| default_filter.to_owned());

    let env_filter = EnvFilter::try_new(&filter_str).unwrap_or_else(|_| EnvFilter::new("info"));
    let (filter_layer, reload_handle) = reload::Layer::new(env_filter);

    let fmt_layer = tracing_subscriber::fmt::layer().with_target(true);
    let init_res = Registry::default()
        .with(filter_layer)
        .with(fmt_layer)
        .with(RingBufferLayer)
        .try_init();

    if init_res.is_ok() {
        let _ = LOG_FILTER_HANDLE.set(reload_handle);
    }
}

/// Dynamically updates the active process-wide tracing verbosity filter at runtime.
/// Respects explicit `ORE_LOG` environment overrides if set; otherwise switches between `info` and `debug`.
pub fn set_runtime_log_level(level: LogLevel) -> bool {
    let Some(handle) = LOG_FILTER_HANDLE.get() else {
        return false;
    };
    let next_filter =
        EnvFilter::try_new(level.tracing_filter()).unwrap_or_else(|_| EnvFilter::new("info"));
    handle.reload(next_filter).is_ok()
}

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
