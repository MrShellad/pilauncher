//! Low-level transfer helpers: atomic `.part` replacement, HTTP error classification,
//! retry predicates, cancellable concurrency primitives, and staging cleanup.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use ore_domain::{NetworkError, OreError, OreResult};
use ore_ports::DownloadJob;
use reqwest::header::RETRY_AFTER;
use sha2::{Digest as _, Sha256};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::core::checksum::io_storage_err;
use crate::core::retry::{parse_retry_after, should_retry_http_status};
use crate::host_guard::HostGuard;

pub(super) async fn atomic_install_part(part_path: &Path, dest_path: &Path) -> OreResult<()> {
    match tokio::fs::rename(part_path, dest_path).await {
        Ok(()) => Ok(()),
        Err(rename_err) => {
            let staging = ephemeral_part_path(dest_path);
            if let Err(copy_err) = tokio::fs::copy(part_path, &staging).await {
                let _ = tokio::fs::remove_file(&staging).await;
                return Err(io_storage_err(
                    dest_path,
                    std::io::Error::other(format!(
                        "rename failed ({rename_err}) and cross-device copy failed ({copy_err})"
                    )),
                ));
            }
            if let Err(final_err) = tokio::fs::rename(&staging, dest_path).await {
                let _ = tokio::fs::remove_file(&staging).await;
                return Err(io_storage_err(dest_path, final_err));
            }
            let _ = tokio::fs::remove_file(part_path).await;
            Ok(())
        }
    }
}

pub(super) fn apply_job_headers(
    mut req: reqwest::RequestBuilder,
    job: &DownloadJob,
) -> reqwest::RequestBuilder {
    for (name, value) in &job.headers {
        req = req.header(name.as_str(), value.expose().as_str());
    }
    req
}

pub(super) fn map_http_error(
    url: &str,
    status: u16,
    headers: &reqwest::header::HeaderMap,
    host_guard: &HostGuard,
) -> OreError {
    if let Some(host) = HostGuard::host_key(url) {
        if status == 429 {
            let hint = headers
                .get(RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| parse_retry_after(v, SystemTime::now()))
                .unwrap_or(Duration::from_secs(5));
            host_guard.record_rate_limit(&host, hint);
        } else if status >= 500 {
            host_guard.record_server_error(&host);
        }
    }

    let retry_after_hint = headers
        .get(RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .map(|v| format!(" (Retry-After: {v})"))
        .unwrap_or_default();

    OreError::Network(NetworkError::HttpStatus {
        status,
        url: url.to_owned(),
        message: format!("upstream returned HTTP {status}{retry_after_hint}"),
    })
}

pub(super) fn is_error_retryable_for_attempt(
    err: &OreError,
    is_mirror: bool,
    has_remaining_fallback: bool,
    attempt: u32,
    max_attempts: u32,
) -> bool {
    if attempt >= max_attempts {
        return false;
    }
    match err {
        OreError::Network(NetworkError::Transport { .. }) => true,
        OreError::Network(NetworkError::HttpStatus { status, .. }) => should_retry_http_status(
            *status,
            is_mirror,
            has_remaining_fallback,
            attempt,
            max_attempts,
        ),
        _ => false,
    }
}

pub(super) fn extract_retry_hint(
    err: &OreError,
    host: Option<&str>,
    host_guard: &HostGuard,
) -> Option<Duration> {
    if let OreError::Network(NetworkError::HttpStatus { status: 429, .. }) = err
        && let Some(h) = host
    {
        return host_guard.rate_limit_remaining(h);
    }
    None
}

pub(super) async fn acquire_cancellable(
    sem: &Arc<Semaphore>,
    cancel: &CancellationToken,
) -> OreResult<tokio::sync::OwnedSemaphorePermit> {
    tokio::select! {
        _ = cancel.cancelled() => Err(OreError::Cancelled),
        permit = sem.clone().acquire_owned() => permit.map_err(|_| OreError::Cancelled),
    }
}

pub(super) async fn sleep_cancellable(
    duration: Duration,
    cancel: &CancellationToken,
) -> OreResult<()> {
    tokio::select! {
        _ = cancel.cancelled() => Err(OreError::Cancelled),
        _ = tokio::time::sleep(duration) => Ok(()),
    }
}

pub(super) fn ephemeral_part_path(dest: &Path) -> PathBuf {
    let name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("artifact");
    dest.with_file_name(format!("{name}.part.{}", Uuid::new_v4()))
}

pub(super) fn deterministic_part_key(dest: &Path) -> String {
    let digest = Sha256::digest(dest.to_string_lossy().as_bytes());
    hex::encode(&digest[..12])
}

pub(super) async fn cleanup_resume_artifacts(parts_dir: &Path, dest: &Path) {
    let key = deterministic_part_key(dest);
    let _ = tokio::fs::remove_file(parts_dir.join(format!("{key}.part"))).await;
    let _ = tokio::fs::remove_file(parts_dir.join(format!("{key}.meta.json"))).await;
}

pub(super) async fn cleanup_multipart_artifacts(parts_dir: &Path, dest: &Path) {
    let key = deterministic_part_key(dest);
    let _ = tokio::fs::remove_dir_all(parts_dir.join(format!("{key}.chunks"))).await;
}
