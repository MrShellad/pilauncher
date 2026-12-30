//! NSH `#[module]` surface for `diagnostics`.

use nsh_core::prelude::*;

use super::host_data_root;
use crate::dto::{DiagnosticReportExportDto, LauncherLogEntryDto};
use crate::runtime::{block_on_core, get_or_init_context, spawn_on_core};

/// Diagnostics and sanitized report export bridge module.
#[module]
pub struct LauncherDiagnostics;

#[module]
impl LauncherDiagnostics {
    /// Builds a guaranteed-redacted diagnostic report string.
    pub fn build_report() -> Result<String, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.build_diagnostic_report()
                .await
                .map_err(|err| err.to_string())
        })
    }

    /// Copies a diagnostic report or log transcript to the OS clipboard after enforcing redaction.
    pub async fn copy_report(content: String) -> Result<bool, String> {
        let sanitized = ore_diagnostics::redact_sensitive_text(&content);
        let outcome = nsh_core::element::set_clipboard_text(sanitized).await;
        Ok(!matches!(
            outcome,
            nsh_core::element::ClipboardWrite::Failed
        ))
    }

    /// Atomically exports a guaranteed-redacted diagnostic report `.txt` file to the user's
    /// Desktop (or an explicit `dest_dir` override).
    pub async fn export_report(
        dest_dir: Option<String>,
    ) -> Result<DiagnosticReportExportDto, String> {
        let root = host_data_root();
        let override_dir = dest_dir
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .map(std::path::PathBuf::from);
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let outcome = ctx
                .export_diagnostic_report(override_dir)
                .await
                .map_err(|err| err.to_string())?;
            Ok(DiagnosticReportExportDto::from(&outcome))
        })
        .await
    }

    /// Returns up to `limit` newest sanitized live launcher log entries.
    pub fn recent_logs(limit: Option<u32>) -> Result<Vec<LauncherLogEntryDto>, String> {
        let cap = limit.unwrap_or(200).clamp(1, 1000) as usize;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let entries = ctx.recent_launcher_logs(cap);
            Ok(entries.iter().map(LauncherLogEntryDto::from).collect())
        })
    }

    /// Clears the in-memory live launcher log ring buffers.
    pub fn clear_logs() -> Result<bool, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            Ok(ctx.clear_launcher_logs())
        })
    }

    /// Returns the canonical `THIRD_PARTY_NOTICES.md` license & attribution document embedded at compile time.
    pub fn third_party_notices() -> Result<String, String> {
        Ok(include_str!("../../../../THIRD_PARTY_NOTICES.md").to_owned())
    }
}
