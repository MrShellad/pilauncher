//! Process-wide `tracing` subscriber setup, bounded in-memory log capture, and runtime filter hot-reload.

use std::fmt;
use std::sync::OnceLock;

use ore_domain::LogLevel;
use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::{EnvFilter, Layer, Registry, reload};

use crate::ring_buffer::{LogEntry, LogRingBuffer};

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
    let subscriber = Registry::default()
        .with(filter_layer)
        .with(fmt_layer)
        .with(RingBufferLayer);

    // Use `set_global_default` directly instead of `SubscriberInitExt::try_init` so platforms
    // where the host already registered a `log::Log` logger (such as `nsh-platform-android`
    // forwarding `log` to Android logcat) do not fail with `SetLoggerError` and skip installing
    // `RingBufferLayer` / `LOG_FILTER_HANDLE`.
    if tracing::subscriber::set_global_default(subscriber).is_ok() {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_tracing_and_hot_reload_capture_debug_events() {
        init_tracing("info");
        clear_global_logs();

        assert!(set_runtime_log_level(LogLevel::Debug));
        tracing::debug!("android_debug_hot_reload_probe");

        let entries = recent_global_logs(50);
        assert!(
            entries
                .iter()
                .any(|e| e.message.contains("android_debug_hot_reload_probe")),
            "expected debug probe log to be captured after hot-reloading Debug level"
        );

        let _ = set_runtime_log_level(LogLevel::Info);
    }
}
