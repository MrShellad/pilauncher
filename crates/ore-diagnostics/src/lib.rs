//! Observability, structured logging, bounded log buffer, runtime log-level hot reload,
//! log file retention pruning, and guaranteed-redacted diagnostic report generation (**L2**).

pub mod redact;
pub mod report;
pub mod retention;
pub mod ring_buffer;
pub mod subscriber;

pub use redact::redact_sensitive_text;
pub use report::{DiagnosticContext, build_diagnostic_report, is_steam_deck_env};
pub use retention::{LogPruneOutcome, prune_expired_logs};
pub use ring_buffer::{LogEntry, LogRingBuffer};
pub use subscriber::{
    clear_global_logs, global_log_buffer, init_tracing, recent_global_logs, set_runtime_log_level,
};
