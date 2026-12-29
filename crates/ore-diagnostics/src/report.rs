//! Sanitized diagnostic bundle builder and SteamOS / Gamescope environment detection.

use std::fmt::Write;

use chrono::Utc;

use crate::{LogEntry, redact_sensitive_text};

/// Detects whether OreLauncher appears to run inside Steam Deck / SteamOS / Gamescope.
pub fn is_steam_deck_env() -> bool {
    std::env::var("SteamDeck").is_ok_and(|v| v == "1")
        || std::env::var("GAMESCOPE_WAYLAND_DISPLAY").is_ok()
        || std::env::var("XDG_CURRENT_DESKTOP")
            .is_ok_and(|v| v.to_ascii_lowercase().contains("gamescope"))
}

/// Summary inputs for generating a human-readable, redacted diagnostic report.
#[derive(Debug, Clone)]
pub struct DiagnosticContext {
    /// Launcher version string.
    pub launcher_version: String,
    /// Configured `ui_scale`.
    pub ui_scale: f32,
    /// Active theme mode (`dark` | `light` | `system`).
    pub theme: String,
    /// Active download mirror mode (`official` | `bmclapi` | `auto_fallback` | `custom`).
    pub mirror_mode: String,
    /// Active proxy mode (`system` | `direct` | `http` | `socks5`).
    pub proxy_mode: String,
    /// Active structured log level (`info` | `debug`).
    pub log_level: String,
    /// Configured historical log retention period in days.
    pub log_retention_days: u16,
    /// Whether Alpha developer mode is enabled.
    pub developer_mode: bool,
    /// Number of saved instances.
    pub instance_count: usize,
    /// Number of discovered Java runtimes.
    pub java_runtime_count: usize,
    /// Whether `ORE_MSA_CLIENT_ID` is configured (boolean only, never the ID value).
    pub msa_client_configured: bool,
    /// Recent launcher log entries.
    pub recent_logs: Vec<LogEntry>,
}

/// Produces a sanitized plain-text diagnostic report suitable for issue reports.
pub fn build_diagnostic_report(ctx: &DiagnosticContext) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "=== OreLauncher Diagnostic Report ===");
    let _ = writeln!(out, "Generated (UTC): {}", Utc::now().to_rfc3339());
    let _ = writeln!(out, "Version: {}", ctx.launcher_version);
    let _ = writeln!(
        out,
        "Platform: {} / {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let _ = writeln!(out, "SteamOS/Gamescope Detected: {}", is_steam_deck_env());
    let _ = writeln!(out, "UI Scale: {:.2}", ctx.ui_scale);
    let _ = writeln!(out, "Theme: {}", ctx.theme);
    let _ = writeln!(
        out,
        "Network: mirror={} proxy={}",
        ctx.mirror_mode, ctx.proxy_mode
    );
    let _ = writeln!(
        out,
        "Diagnostics: log_level={} retention_days={} developer_mode={}",
        ctx.log_level, ctx.log_retention_days, ctx.developer_mode
    );
    let _ = writeln!(out, "Instances: {}", ctx.instance_count);
    let _ = writeln!(out, "Java Runtimes Cached: {}", ctx.java_runtime_count);
    let _ = writeln!(
        out,
        "MSA Client ID Configured: {}",
        ctx.msa_client_configured
    );
    let _ = writeln!(out, "\n--- Recent Logs ({}) ---", ctx.recent_logs.len());

    for entry in &ctx.recent_logs {
        let _ = writeln!(
            out,
            "[{} {} {}] {}",
            entry.timestamp.to_rfc3339(),
            entry.level,
            entry.target,
            entry.message
        );
    }

    redact_sensitive_text(&out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LogRingBuffer;

    #[test]
    fn diagnostic_report_never_leaks_tokens() {
        let buffer = LogRingBuffer::new(16);
        buffer.push(
            "INFO",
            "ore_auth",
            "token response {\"refresh_token\":\"super_secret_refresh\"}",
        );
        let report = build_diagnostic_report(&DiagnosticContext {
            launcher_version: "0.1.0-alpha.1".to_owned(),
            ui_scale: 1.15,
            theme: "dark".to_owned(),
            mirror_mode: "official".to_owned(),
            proxy_mode: "system".to_owned(),
            log_level: "info".to_owned(),
            log_retention_days: 7,
            developer_mode: false,
            instance_count: 2,
            java_runtime_count: 1,
            msa_client_configured: true,
            recent_logs: buffer.recent(10),
        });
        assert!(!report.contains("super_secret_refresh"));
        assert!(report.contains("***REDACTED***"));
        assert!(report.contains("OreLauncher Diagnostic Report"));
        assert!(report.contains("Diagnostics: log_level=info retention_days=7"));
    }
}
