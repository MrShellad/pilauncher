# `ore-diagnostics` (L2)

Structured `tracing` subscriber initialization, runtime log-level hot reload, bounded redacted in-memory log ring buffer, expired log pruning, and diagnostic report builder.

- **Layer**: L2 Infrastructure Adapter.
- **Public Contract**: `init_tracing`, `set_runtime_log_level`, `global_log_buffer`, `recent_global_logs`, `clear_global_logs`, `prune_expired_logs`, `build_diagnostic_report`, `DiagnosticContext`, `is_steam_deck_env`, and `redact_sensitive_text` re-export.
- **Dependency Boundary**: Depends on `ore-domain`, `tracing`, `tracing-subscriber`, and `chrono`. Guarantees token redaction on all captured and exported logs; forbids cross-L2 dependencies and UI crates.
