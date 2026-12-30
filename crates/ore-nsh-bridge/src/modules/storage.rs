//! NSH `#[module]` surface for `storage`.

use nsh_core::prelude::*;
use ore_app_core::StorageDirectoryKind;

use super::host_data_root;
use crate::dto::{CacheCleanupResultDto, StorageStatsDto, StorageSummaryDto};
use crate::runtime::{block_on_core, get_or_init_context, spawn_on_core};

/// Local storage telemetry, custom data-root selection, OS folder opening, and cache maintenance.
#[module]
pub struct LauncherStorage;

#[module]
impl LauncherStorage {
    /// Returns fast synchronous active/default/configured data root paths without traversing disk.
    pub fn summary() -> Result<StorageSummaryDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let info = ctx.storage.path_summary();
            Ok(StorageSummaryDto::from(&info))
        })
    }

    /// Asynchronously measures disk usage across instances, shared pools, managed Java, cache, and logs.
    pub async fn stats() -> Result<StorageStatsDto, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snapshot = ctx
                .storage
                .compute_stats()
                .await
                .map_err(|err| err.to_string())?;
            Ok(StorageStatsDto::from(&snapshot))
        })
        .await
    }

    /// Ensures the requested launcher directory (`"root"`, `"instances"`, `"shared_pools"`,
    /// `"libraries"`, `"versions"`, `"java"`, `"cache"`, `"logs"`) exists and opens it in the
    /// host OS file manager.
    pub async fn open_dir(kind: String) -> Result<String, String> {
        let parsed = StorageDirectoryKind::parse_str(&kind)
            .ok_or_else(|| format!("unsupported storage directory kind: {kind}"))?;
        let root = host_data_root();
        let target = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.storage
                .ensure_directory(parsed)
                .await
                .map_err(|err| err.to_string())
        })
        .await?;

        nsh_core::element::open_path(target.clone())
            .await
            .map_err(|err| format!("Failed to open directory {}: {err}", target.display()))?;

        Ok(target.display().to_string())
    }

    /// Opens the native OS folder chooser to select a new launcher data root directory, validates
    /// write access, persists `data_root.json`, and returns updated storage stats (`None` if cancelled).
    pub async fn pick_data_root() -> Result<Option<StorageStatsDto>, String> {
        let picked = nsh_core::prelude::file_dialog()
            .title(nsh_core::i18n::translate(
                "dialogs.pick_data_root_title",
                None,
                &[],
            ))
            .button_label(nsh_core::i18n::translate(
                "dialogs.pick_data_root_btn",
                None,
                &[],
            ))
            .open_folder()
            .await?;
        let Some(chosen) = picked else {
            return Ok(None);
        };
        let root = host_data_root();
        let updated = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snapshot = ctx
                .storage
                .set_custom_data_root(Some(chosen))
                .await
                .map_err(|err| err.to_string())?;
            Ok(StorageStatsDto::from(&snapshot))
        })
        .await?;
        Ok(Some(updated))
    }

    /// Persists an explicit custom data root path (or clears it back to default when `None` / empty)
    /// and returns updated storage statistics.
    pub async fn set_data_root(path: Option<String>) -> Result<StorageStatsDto, String> {
        let cleaned = path
            .map(|p| p.trim().to_owned())
            .filter(|p| !p.is_empty())
            .map(std::path::PathBuf::from);
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snapshot = ctx
                .storage
                .set_custom_data_root(cleaned)
                .await
                .map_err(|err| err.to_string())?;
            Ok(StorageStatsDto::from(&snapshot))
        })
        .await
    }

    /// Copies a path string onto the host OS clipboard (used on Android and desktop convenience actions).
    pub async fn copy_path(path: String) -> Result<bool, String> {
        let outcome = nsh_core::element::set_clipboard_text(path).await;
        Ok(!matches!(
            outcome,
            nsh_core::element::ClipboardWrite::Failed
        ))
    }

    /// Purges temporary download `.part` files, cached artwork under `cache/`, and SQLite
    /// `meta_cache` entries, returning freed bytes, deleted counts, and refreshed disk statistics.
    pub async fn clear_cache() -> Result<CacheCleanupResultDto, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let cleaned = ctx
                .storage
                .clear_caches()
                .await
                .map_err(|err| err.to_string())?;
            let stats = ctx
                .storage
                .compute_stats()
                .await
                .map_err(|err| err.to_string())?;
            Ok(CacheCleanupResultDto {
                freed_bytes: cleaned.freed_bytes,
                removed_files: cleaned.removed_files,
                cleared_meta_entries: cleaned.cleared_meta_entries,
                stats: StorageStatsDto::from(&stats),
            })
        })
        .await
    }
}
