//! Single-file transfer orchestration: lock -> local cache check -> candidate routing
//! (mirror / fallback + host fencing) -> multi-part or single-stream transfer -> post-action.

mod http;
mod multipart;
mod staging;
mod stream;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use ore_domain::{DownloadError, OreError, OreResult, StorageError, TaskRunState, TaskStage};
use ore_ports::{DownloadJob, MirrorProvider};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;
use tracing::{debug, warn};

use crate::core::checksum::verify_existing_file_blocking;
use crate::core::extract::{ensure_executable_permission, run_post_action_blocking};
use crate::core::mirror::build_candidate_urls;
use crate::core::retry::{compute_backoff_delay, is_mirror_url};
use crate::host_guard::HostGuard;
use crate::path_lock::PathLockTable;
use crate::progress::ProgressTracker;

use http::{
    acquire_cancellable, extract_retry_hint, is_error_retryable_for_attempt, sleep_cancellable,
};
use multipart::{should_try_multipart, try_multipart_transfer};
use staging::{cleanup_multipart_artifacts, cleanup_resume_artifacts};
use stream::transfer_single_stream;

/// Outcome of executing a single [`DownloadJob`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferOutcome {
    /// File already existed locally with matching size and checksums.
    Skipped,
    /// File was transferred over the network, verified, and atomically installed.
    Downloaded {
        /// Bytes transferred over the network for this file.
        bytes_transferred: u64,
    },
}

/// Shared execution context passed to single-file transfers.
pub(crate) struct TransferContext<'a> {
    pub(crate) client: &'a reqwest::Client,
    pub(crate) mirror: &'a dyn MirrorProvider,
    pub(crate) net_semaphore: &'a Arc<Semaphore>,
    pub(crate) io_semaphore: &'a Arc<Semaphore>,
    pub(crate) path_locks: &'a PathLockTable,
    pub(crate) host_guard: &'a HostGuard,
    pub(crate) parts_dir: &'a Path,
    pub(crate) max_retries: u32,
    pub(crate) options: &'a ore_ports::DownloadOptions,
    pub(crate) tracker: &'a Arc<ProgressTracker>,
}

/// Executes a single [`DownloadJob`] end-to-end (lock -> cache check -> mirror/fallback transfer -> verify -> post-action).
pub(crate) async fn execute_job(
    ctx: &TransferContext<'_>,
    job: &DownloadJob,
    cancel: &CancellationToken,
) -> OreResult<TransferOutcome> {
    if cancel.is_cancelled() {
        return Err(OreError::Cancelled);
    }

    let path_lock = ctx.path_locks.lock_for(&job.dest_path);
    let _path_guard = path_lock.lock().await;

    if cancel.is_cancelled() {
        return Err(OreError::Cancelled);
    }

    let display_name = job
        .dest_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&job.id)
        .to_owned();
    ctx.tracker.set_active_file(display_name);

    // 1. Fast local cache hit check (under io_semaphore on blocking pool).
    if check_local_hit(ctx.io_semaphore, job).await? {
        if let Some(size) = job.expected_size {
            ctx.tracker.add_downloaded_bytes(size);
        }
        finalize_installed_file(ctx, job, cancel).await?;
        return Ok(TransferOutcome::Skipped);
    }

    // 2. Build ordered candidate URL list (mirror -> official -> explicit fallbacks).
    let candidates =
        build_candidate_urls(ctx.mirror, &job.url, &job.fallback_urls, job.resource_kind)?;

    let mut total_attempts: u32 = 0;
    let mut last_error: Option<OreError> = None;

    for (cand_idx, url) in candidates.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(OreError::Cancelled);
        }

        let host = HostGuard::host_key(url);
        let has_remaining_fallback = cand_idx + 1 < candidates.len();
        let is_mirror = is_mirror_url(url, &job.url);

        if has_remaining_fallback
            && let Some(ref h) = host
            && ctx.host_guard.is_fenced(h)
        {
            debug!(url = %url, host = %h, "Skipping fenced host in favor of fallback candidate");
            continue;
        }

        if should_try_multipart(job, ctx.options) {
            match try_multipart_transfer(ctx, job, url, is_mirror, has_remaining_fallback, cancel)
                .await
            {
                Ok(Some(bytes)) => {
                    if let Some(ref h) = host {
                        ctx.host_guard.record_success(h);
                    }
                    finalize_installed_file(ctx, job, cancel).await?;
                    return Ok(TransferOutcome::Downloaded {
                        bytes_transferred: bytes,
                    });
                }
                Ok(None) => {}
                Err(OreError::Cancelled) => return Err(OreError::Cancelled),
                Err(err @ OreError::Integrity { .. }) => {
                    warn!(
                        job_id = %job.id,
                        url = %url,
                        err = %err,
                        "Multi-part checksum verification failed; trying next source"
                    );
                    cleanup_multipart_artifacts(ctx.parts_dir, &job.dest_path).await;
                    total_attempts = total_attempts.saturating_add(1);
                    last_error = Some(err);
                    continue;
                }
                Err(err) => {
                    warn!(
                        job_id = %job.id,
                        url = %url,
                        err = %err,
                        "Multi-part transfer failed; falling back to single-stream download"
                    );
                }
            }
        }

        if let Some(outcome) = try_single_stream_with_retries(
            ctx,
            job,
            url,
            host.as_deref(),
            is_mirror,
            has_remaining_fallback,
            &mut total_attempts,
            &mut last_error,
            cancel,
        )
        .await?
        {
            return Ok(outcome);
        }
    }

    match last_error {
        Some(err @ OreError::Integrity { .. }) => Err(err),
        Some(err) => Err(OreError::Download(DownloadError::AllSourcesFailed {
            job_id: job.id.clone(),
            attempts: total_attempts,
            last_error: err.to_string(),
        })),
        None => Err(OreError::Download(DownloadError::AllSourcesFailed {
            job_id: job.id.clone(),
            attempts: total_attempts,
            last_error: "no reachable download candidates".to_owned(),
        })),
    }
}

#[allow(clippy::too_many_arguments)]
async fn try_single_stream_with_retries(
    ctx: &TransferContext<'_>,
    job: &DownloadJob,
    url: &str,
    host: Option<&str>,
    is_mirror: bool,
    has_remaining_fallback: bool,
    total_attempts: &mut u32,
    last_error: &mut Option<OreError>,
    cancel: &CancellationToken,
) -> OreResult<Option<TransferOutcome>> {
    let max_attempts = ctx.max_retries.max(1);
    for attempt in 1..=max_attempts {
        if cancel.is_cancelled() {
            return Err(OreError::Cancelled);
        }
        *total_attempts = total_attempts.saturating_add(1);

        if let Some(h) = host
            && let Some(wait) = ctx.host_guard.rate_limit_remaining(h)
        {
            if has_remaining_fallback && wait > Duration::from_secs(5) {
                break;
            }
            sleep_cancellable(wait, cancel).await?;
        }

        match transfer_single_stream(ctx, job, url, cancel).await {
            Ok(bytes) => {
                if let Some(h) = host {
                    ctx.host_guard.record_success(h);
                }
                finalize_installed_file(ctx, job, cancel).await?;
                return Ok(Some(TransferOutcome::Downloaded {
                    bytes_transferred: bytes,
                }));
            }
            Err(OreError::Cancelled) => return Err(OreError::Cancelled),
            Err(err @ OreError::Integrity { .. }) => {
                warn!(
                    job_id = %job.id,
                    url = %url,
                    err = %err,
                    "Checksum mismatch detected; switching download candidate"
                );
                cleanup_resume_artifacts(ctx.parts_dir, &job.dest_path).await;
                *last_error = Some(err);
                if has_remaining_fallback {
                    break;
                }
                if attempt < max_attempts {
                    sleep_cancellable(compute_backoff_delay(attempt, None), cancel).await?;
                }
            }
            Err(err) => {
                let retry_hint = extract_retry_hint(&err, host, ctx.host_guard);
                let should_retry = is_error_retryable_for_attempt(
                    &err,
                    is_mirror,
                    has_remaining_fallback,
                    attempt,
                    max_attempts,
                );
                *last_error = Some(err);
                if !should_retry {
                    break;
                }
                let delay = compute_backoff_delay(attempt, retry_hint);
                debug!(
                    job_id = %job.id,
                    url = %url,
                    attempt,
                    is_mirror,
                    has_remaining_fallback,
                    delay_ms = delay.as_millis() as u64,
                    "Retrying transient download failure"
                );
                sleep_cancellable(delay, cancel).await?;
            }
        }
    }
    Ok(None)
}

async fn check_local_hit(io_sem: &Arc<Semaphore>, job: &DownloadJob) -> OreResult<bool> {
    if !tokio::fs::try_exists(&job.dest_path).await.unwrap_or(false) {
        return Ok(false);
    }
    let _io_permit = io_sem.acquire().await.map_err(|_| OreError::Cancelled)?;
    let path = job.dest_path.clone();
    let expected_size = job.expected_size;
    let checksums = job.checksums.clone();
    tokio::task::spawn_blocking(move || {
        verify_existing_file_blocking(&path, expected_size, &checksums)
    })
    .await
    .map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: job.dest_path.clone(),
            message: format!("hash verification task failed: {err}"),
        })
    })?
}

async fn finalize_installed_file(
    ctx: &TransferContext<'_>,
    job: &DownloadJob,
    cancel: &CancellationToken,
) -> OreResult<()> {
    if job.executable {
        let dest = job.dest_path.clone();
        let _ = tokio::task::spawn_blocking(move || ensure_executable_permission(&dest)).await;
    }
    if let Some(ref action) = job.post_action {
        let _io_permit = acquire_cancellable(ctx.io_semaphore, cancel).await?;
        let prev_stage = ctx.tracker.current_stage();
        let archive_name = job
            .dest_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&job.id)
            .to_owned();
        ctx.tracker.set_stage(TaskStage::ExtractingArchive);
        ctx.tracker.set_active_file(archive_name);
        ctx.tracker.set_status_i18n(ore_domain::LocalizedText::new(
            "tasks.msg.extracting_archive",
            "Download complete, extracting archive...",
        ));
        ctx.tracker.emit(TaskRunState::Running);

        let archive_path = job.dest_path.clone();
        let action_owned = action.clone();
        let cancel_clone = cancel.clone();
        let tracker_clone = Arc::clone(ctx.tracker);

        let extract_res = tokio::task::spawn_blocking(move || {
            run_post_action_blocking(
                &archive_path,
                &action_owned,
                &cancel_clone,
                |done, total, entry| {
                    tracker_clone.set_extraction_progress(done, total, entry);
                },
            )
        })
        .await
        .map_err(|err| {
            OreError::Download(DownloadError::ArchiveExtraction {
                path: job.dest_path.clone(),
                message: format!("extraction task join error: {err}"),
            })
        })?;

        ctx.tracker.set_status_message(None);
        ctx.tracker.set_stage(prev_stage);
        extract_res?;
    }
    Ok(())
}
