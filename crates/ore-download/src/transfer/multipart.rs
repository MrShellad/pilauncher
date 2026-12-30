//! Concurrent HTTP `Range` multi-part chunk downloader and streaming-hash merger.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use futures::{StreamExt, stream};
use ore_domain::{NetworkError, OreError, OreResult, TaskRunState, TaskStage};
use ore_ports::{DownloadJob, DownloadOptions};
use reqwest::header::{ACCEPT_RANGES, CONTENT_LENGTH, ETAG, IF_RANGE, RANGE};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

use crate::config::MIN_MULTIPART_CHUNK_BYTES;
use crate::core::checksum::{StreamingHasher, io_storage_err};
use crate::core::retry::{compute_backoff_delay, should_retry_http_status};

use super::TransferContext;
use super::http::{acquire_cancellable, apply_job_headers, map_http_error, sleep_cancellable};
use super::staging::{deterministic_part_key, ephemeral_part_path};

pub(super) fn should_try_multipart(job: &DownloadJob, options: &DownloadOptions) -> bool {
    if !job.allow_resume || options.multipart_chunks <= 1 {
        return false;
    }
    match job.expected_size {
        Some(size) => size >= options.multipart_threshold_bytes,
        None => true,
    }
}

/// Probes HEAD for `Accept-Ranges: bytes` + `Content-Length >= threshold`, then downloads
/// chunks concurrently into per-chunk `.part` files and merges + hashes atomically.
pub(super) async fn try_multipart_transfer(
    ctx: &TransferContext<'_>,
    job: &DownloadJob,
    url: &str,
    is_mirror: bool,
    has_remaining_fallback: bool,
    cancel: &CancellationToken,
) -> OreResult<Option<u64>> {
    let probe_res = {
        let _permit = acquire_cancellable(ctx.net_semaphore, cancel).await?;
        let mut req = ctx.client.head(url);
        req = apply_job_headers(req, job);
        req.send().await
    };

    let resp = match probe_res {
        Ok(r) if r.status().is_success() => r,
        _ => return Ok(None),
    };

    let accepts_bytes = resp
        .headers()
        .get(ACCEPT_RANGES)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.to_ascii_lowercase().contains("bytes"));
    if !accepts_bytes {
        return Ok(None);
    }

    let total_size = resp
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .or(job.expected_size);

    let Some(total_size) = total_size else {
        return Ok(None);
    };
    if total_size < ctx.options.multipart_threshold_bytes {
        return Ok(None);
    }
    if job.expected_size.is_none() {
        ctx.tracker.add_total_bytes(total_size);
    }

    let max_by_size = (total_size / MIN_MULTIPART_CHUNK_BYTES).max(1) as usize;
    let chunk_count = ctx.options.multipart_chunks.min(max_by_size).max(2);
    let chunk_size = total_size.div_ceil(chunk_count as u64);

    let etag = resp
        .headers()
        .get(ETAG)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);

    let base_key = deterministic_part_key(&job.dest_path);
    let chunk_dir = ctx.parts_dir.join(format!("{base_key}.chunks"));
    tokio::fs::create_dir_all(&chunk_dir)
        .await
        .map_err(|err| io_storage_err(&chunk_dir, err))?;

    let mut ranges = Vec::with_capacity(chunk_count);
    let mut start = 0_u64;
    let mut idx = 0_usize;
    while start < total_size {
        let end = (start.saturating_add(chunk_size).saturating_sub(1)).min(total_size - 1);
        ranges.push((idx, start, end));
        start = end.saturating_add(1);
        idx += 1;
    }

    let mut transferred_total = 0_u64;
    let max_chunk_retries = ctx.max_retries.max(1);
    let results = stream::iter(ranges.iter().copied())
        .map(|(chunk_idx, range_start, range_end)| {
            let chunk_path = chunk_dir.join(format!("chunk-{chunk_idx:03}.part"));
            let etag_ref = etag.clone();
            async move {
                download_single_chunk(
                    ctx,
                    job,
                    url,
                    is_mirror,
                    has_remaining_fallback,
                    &chunk_path,
                    range_start,
                    range_end,
                    etag_ref.as_deref(),
                    max_chunk_retries,
                    cancel,
                )
                .await
            }
        })
        .buffer_unordered(chunk_count)
        .collect::<Vec<_>>()
        .await;

    for res in results {
        match res {
            Ok(bytes) => transferred_total = transferred_total.saturating_add(bytes),
            Err(OreError::Cancelled) => {
                let _ = tokio::fs::remove_dir_all(&chunk_dir).await;
                return Err(OreError::Cancelled);
            }
            Err(err) => return Err(err),
        }
    }

    if cancel.is_cancelled() {
        let _ = tokio::fs::remove_dir_all(&chunk_dir).await;
        return Err(OreError::Cancelled);
    }

    merge_and_install_chunks(ctx, job, &chunk_dir, ranges.len(), total_size, cancel).await?;
    Ok(Some(transferred_total))
}

async fn merge_and_install_chunks(
    ctx: &TransferContext<'_>,
    job: &DownloadJob,
    chunk_dir: &Path,
    chunk_count: usize,
    total_size: u64,
    cancel: &CancellationToken,
) -> OreResult<()> {
    let prev_stage = ctx.tracker.current_stage();
    ctx.tracker.set_stage(TaskStage::VerifyingIntegrity);
    ctx.tracker.set_status_i18n(ore_domain::LocalizedText::new(
        "tasks.msg.merging_and_verifying",
        "Download complete, merging and verifying integrity...",
    ));
    ctx.tracker.emit(TaskRunState::Running);

    let _io_permit = acquire_cancellable(ctx.io_semaphore, cancel).await?;
    if let Some(parent) = job.dest_path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|err| io_storage_err(parent, err))?;
    }

    let merged_part = ephemeral_part_path(&job.dest_path);
    let chunk_paths: Vec<PathBuf> = (0..chunk_count)
        .map(|i| chunk_dir.join(format!("chunk-{i:03}.part")))
        .collect();
    let checksums = job.checksums.clone();
    let dest_for_err = job.dest_path.clone();
    let merged_clone = merged_part.clone();

    let merge_res = tokio::task::spawn_blocking(move || -> OreResult<()> {
        let mut out = std::fs::File::create(&merged_clone)
            .map_err(|err| io_storage_err(&merged_clone, err))?;
        let mut hasher = StreamingHasher::for_checksums(&checksums);
        let mut buf = [0_u8; 64 * 1024];

        for chunk_path in &chunk_paths {
            let mut input =
                std::fs::File::open(chunk_path).map_err(|err| io_storage_err(chunk_path, err))?;
            loop {
                let n = input
                    .read(&mut buf)
                    .map_err(|err| io_storage_err(chunk_path, err))?;
                if n == 0 {
                    break;
                }
                out.write_all(&buf[..n])
                    .map_err(|err| io_storage_err(&merged_clone, err))?;
                hasher.update(&buf[..n]);
            }
        }
        out.flush()
            .map_err(|err| io_storage_err(&merged_clone, err))?;

        if hasher.bytes_hashed() != total_size {
            return Err(OreError::Network(NetworkError::Transport {
                url: dest_for_err.display().to_string(),
                attempts: 1,
                message: format!(
                    "merged size mismatch: expected {total_size}, got {}",
                    hasher.bytes_hashed()
                ),
            }));
        }
        hasher.verify(&dest_for_err, &checksums)?;
        Ok(())
    })
    .await
    .map_err(|err| io_storage_err(&job.dest_path, std::io::Error::other(err.to_string())))?;

    ctx.tracker.set_status_message(None);
    ctx.tracker.set_stage(prev_stage);

    if let Err(err) = merge_res {
        let _ = tokio::fs::remove_file(&merged_part).await;
        return Err(err);
    }

    if let Err(err) = tokio::fs::rename(&merged_part, &job.dest_path).await {
        let _ = tokio::fs::remove_file(&merged_part).await;
        return Err(io_storage_err(&job.dest_path, err));
    }

    let _ = tokio::fs::remove_dir_all(chunk_dir).await;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn download_single_chunk(
    ctx: &TransferContext<'_>,
    job: &DownloadJob,
    url: &str,
    is_mirror: bool,
    has_remaining_fallback: bool,
    chunk_path: &Path,
    range_start: u64,
    range_end: u64,
    etag: Option<&str>,
    max_retries: u32,
    cancel: &CancellationToken,
) -> OreResult<u64> {
    let expected_len = range_end - range_start + 1;

    if let Ok(meta) = tokio::fs::metadata(chunk_path).await
        && meta.is_file()
        && meta.len() == expected_len
    {
        ctx.tracker.add_downloaded_bytes(expected_len);
        return Ok(0);
    }

    let mut last_err = None;
    for attempt in 1..=max_retries {
        if cancel.is_cancelled() {
            return Err(OreError::Cancelled);
        }

        let _permit = acquire_cancellable(ctx.net_semaphore, cancel).await?;
        let mut req = ctx
            .client
            .get(url)
            .header(RANGE, format!("bytes={range_start}-{range_end}"));
        if let Some(tag) = etag {
            req = req.header(IF_RANGE, tag);
        }
        req = apply_job_headers(req, job);

        let resp = match req.send().await {
            Ok(r) => r,
            Err(err) => {
                last_err = Some(OreError::Network(NetworkError::Transport {
                    url: url.to_owned(),
                    attempts: attempt,
                    message: err.to_string(),
                }));
                if attempt < max_retries {
                    sleep_cancellable(compute_backoff_delay(attempt, None), cancel).await?;
                }
                continue;
            }
        };

        let status = resp.status().as_u16();
        if status != 206 {
            let err = map_http_error(url, status, resp.headers(), ctx.host_guard);
            if !should_retry_http_status(
                status,
                is_mirror,
                has_remaining_fallback,
                attempt,
                max_retries,
            ) {
                return Err(err);
            }
            last_err = Some(err);
            sleep_cancellable(compute_backoff_delay(attempt, None), cancel).await?;
            continue;
        }

        let mut file = tokio::fs::File::create(chunk_path)
            .await
            .map_err(|err| io_storage_err(chunk_path, err))?;
        let mut stream = resp.bytes_stream();
        let mut written = 0_u64;
        let mut stream_err = None;

        while let Some(next_chunk) = tokio::select! {
            _ = cancel.cancelled() => {
                let _ = file.flush().await;
                drop(file);
                let _ = tokio::fs::remove_file(chunk_path).await;
                return Err(OreError::Cancelled);
            }
            item = stream.next() => item,
        } {
            match next_chunk {
                Ok(bytes) => {
                    file.write_all(&bytes)
                        .await
                        .map_err(|err| io_storage_err(chunk_path, err))?;
                    let len = bytes.len() as u64;
                    written = written.saturating_add(len);
                    ctx.tracker.add_downloaded_bytes(len);
                }
                Err(err) => {
                    stream_err = Some(OreError::Network(NetworkError::Transport {
                        url: url.to_owned(),
                        attempts: attempt,
                        message: err.to_string(),
                    }));
                    break;
                }
            }
        }

        file.flush()
            .await
            .map_err(|err| io_storage_err(chunk_path, err))?;

        if let Some(err) = stream_err {
            let _ = tokio::fs::remove_file(chunk_path).await;
            last_err = Some(err);
            if attempt < max_retries {
                sleep_cancellable(compute_backoff_delay(attempt, None), cancel).await?;
            }
            continue;
        }

        if written != expected_len {
            let _ = tokio::fs::remove_file(chunk_path).await;
            last_err = Some(OreError::Network(NetworkError::Transport {
                url: url.to_owned(),
                attempts: attempt,
                message: format!("chunk length mismatch: expected {expected_len}, got {written}"),
            }));
            if attempt < max_retries {
                sleep_cancellable(compute_backoff_delay(attempt, None), cancel).await?;
            }
            continue;
        }

        return Ok(written);
    }

    Err(last_err.unwrap_or_else(|| {
        OreError::Network(NetworkError::Transport {
            url: url.to_owned(),
            attempts: max_retries,
            message: "chunk download failed".to_owned(),
        })
    }))
}
