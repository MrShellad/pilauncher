//! Single-stream HTTP downloader with optional `Range`/`If-Range` resume, streaming
//! multi-hash verification, and atomic `.part` destination replacement.

use futures::StreamExt;
use ore_domain::{NetworkError, OreError, OreResult, TaskStage};
use ore_ports::DownloadJob;
use reqwest::header::{ETAG, IF_RANGE, RANGE};
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

use crate::config::RESUME_MIN_SIZE_BYTES;
use crate::core::checksum::{StreamingHasher, io_storage_err};

use super::TransferContext;
use super::http::{acquire_cancellable, apply_job_headers, map_http_error};
use super::staging::{atomic_install_part, deterministic_part_key, ephemeral_part_path};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ResumeMeta {
    url: String,
    etag: Option<String>,
    total_size: Option<u64>,
}

pub(super) async fn transfer_single_stream(
    ctx: &TransferContext<'_>,
    job: &DownloadJob,
    url: &str,
    cancel: &CancellationToken,
) -> OreResult<u64> {
    let keep_resumable = job.allow_resume
        && job
            .expected_size
            .is_none_or(|size| size >= RESUME_MIN_SIZE_BYTES);

    let (part_path, meta_path) = if keep_resumable {
        tokio::fs::create_dir_all(ctx.parts_dir)
            .await
            .map_err(|err| io_storage_err(ctx.parts_dir, err))?;
        let key = deterministic_part_key(&job.dest_path);
        (
            ctx.parts_dir.join(format!("{key}.part")),
            Some(ctx.parts_dir.join(format!("{key}.meta.json"))),
        )
    } else {
        if let Some(parent) = job.dest_path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|err| io_storage_err(parent, err))?;
        }
        (ephemeral_part_path(&job.dest_path), None)
    };

    let mut resume_offset = 0_u64;
    let mut resume_etag: Option<String> = None;

    if keep_resumable
        && let Ok(meta) = tokio::fs::metadata(&part_path).await
        && meta.is_file()
        && meta.len() > 0
    {
        if let Some(ref mp) = meta_path
            && let Ok(raw) = tokio::fs::read_to_string(mp).await
            && let Ok(saved) = serde_json::from_str::<ResumeMeta>(&raw)
            && saved.url == url
        {
            resume_offset = meta.len();
            resume_etag = saved.etag;
        } else {
            let _ = tokio::fs::remove_file(&part_path).await;
        }
    }

    let _net_permit = acquire_cancellable(ctx.net_semaphore, cancel).await?;
    let mut req = ctx.client.get(url);
    req = apply_job_headers(req, job);
    if resume_offset > 0 {
        req = req.header(RANGE, format!("bytes={resume_offset}-"));
        if let Some(ref tag) = resume_etag {
            req = req.header(IF_RANGE, tag.as_str());
        }
    }

    let resp = req.send().await.map_err(|err| {
        OreError::Network(NetworkError::Transport {
            url: url.to_owned(),
            attempts: 1,
            message: err.to_string(),
        })
    })?;

    let status = resp.status().as_u16();
    if status == 416 && resume_offset > 0 {
        let _ = tokio::fs::remove_file(&part_path).await;
        if let Some(ref mp) = meta_path {
            let _ = tokio::fs::remove_file(mp).await;
        }
        return Err(OreError::Network(NetworkError::Transport {
            url: url.to_owned(),
            attempts: 1,
            message: "HTTP 416 range mismatch; cleared stale partial file for clean retry"
                .to_owned(),
        }));
    }

    if !resp.status().is_success() {
        return Err(map_http_error(url, status, resp.headers(), ctx.host_guard));
    }

    let is_partial = status == 206 && resume_offset > 0;
    let response_etag = resp
        .headers()
        .get(ETAG)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let content_len = resp.content_length();

    if job.expected_size.is_none()
        && let Some(cl) = content_len
    {
        ctx.tracker
            .add_total_bytes(if is_partial { resume_offset + cl } else { cl });
    }

    if keep_resumable && let Some(ref mp) = meta_path {
        let meta = ResumeMeta {
            url: url.to_owned(),
            etag: response_etag,
            total_size: content_len.map(|cl| if is_partial { resume_offset + cl } else { cl }),
        };
        if let Ok(json) = serde_json::to_string(&meta) {
            let _ = tokio::fs::write(mp, json).await;
        }
    }

    let mut hasher = if is_partial {
        let prefix_path = part_path.clone();
        let checksums = job.checksums.clone();
        ctx.tracker.add_downloaded_bytes(resume_offset);
        tokio::task::spawn_blocking(move || -> OreResult<StreamingHasher> {
            let mut h = StreamingHasher::for_checksums(&checksums);
            h.update_from_file(&prefix_path)
                .map_err(|err| io_storage_err(&prefix_path, err))?;
            Ok(h)
        })
        .await
        .map_err(|err| io_storage_err(&part_path, std::io::Error::other(err.to_string())))??
    } else {
        StreamingHasher::for_checksums(&job.checksums)
    };

    let mut file = if is_partial {
        tokio::fs::OpenOptions::new()
            .append(true)
            .open(&part_path)
            .await
            .map_err(|err| io_storage_err(&part_path, err))?
    } else {
        tokio::fs::File::create(&part_path)
            .await
            .map_err(|err| io_storage_err(&part_path, err))?
    };

    let mut stream = resp.bytes_stream();
    let mut transferred = 0_u64;

    while let Some(next_chunk) = tokio::select! {
        _ = cancel.cancelled() => {
            let _ = file.flush().await;
            drop(file);
            let _ = tokio::fs::remove_file(&part_path).await;
            if let Some(ref mp) = meta_path {
                let _ = tokio::fs::remove_file(mp).await;
            }
            return Err(OreError::Cancelled);
        }
        item = stream.next() => item,
    } {
        let chunk = match next_chunk {
            Ok(b) => b,
            Err(err) => {
                let _ = file.flush().await;
                drop(file);
                if !keep_resumable {
                    let _ = tokio::fs::remove_file(&part_path).await;
                }
                return Err(OreError::Network(NetworkError::Transport {
                    url: url.to_owned(),
                    attempts: 1,
                    message: err.to_string(),
                }));
            }
        };

        file.write_all(&chunk)
            .await
            .map_err(|err| io_storage_err(&part_path, err))?;
        hasher.update(&chunk);
        let len = chunk.len() as u64;
        transferred = transferred.saturating_add(len);
        ctx.tracker.add_downloaded_bytes(len);
    }

    file.flush()
        .await
        .map_err(|err| io_storage_err(&part_path, err))?;
    drop(file);

    if let Some(expected_size) = job.expected_size
        && hasher.bytes_hashed() != expected_size
    {
        let _ = tokio::fs::remove_file(&part_path).await;
        if let Some(ref mp) = meta_path {
            let _ = tokio::fs::remove_file(mp).await;
        }
        return Err(OreError::Network(NetworkError::Transport {
            url: url.to_owned(),
            attempts: 1,
            message: format!(
                "downloaded size mismatch: expected {expected_size} bytes, got {} bytes",
                hasher.bytes_hashed()
            ),
        }));
    }

    if !job.checksums.is_empty() {
        let prev_stage = ctx.tracker.current_stage();
        ctx.tracker.set_stage(TaskStage::VerifyingIntegrity);
        ctx.tracker.set_status_i18n(ore_domain::LocalizedText::new(
            "tasks.msg.verifying_integrity",
            "Download complete, verifying integrity...",
        ));
        let verify_res = hasher.verify(&job.dest_path, &job.checksums);
        ctx.tracker.set_status_message(None);
        ctx.tracker.set_stage(prev_stage);
        if let Err(err) = verify_res {
            let _ = tokio::fs::remove_file(&part_path).await;
            if let Some(ref mp) = meta_path {
                let _ = tokio::fs::remove_file(mp).await;
            }
            return Err(err);
        }
    }

    let _io_permit = acquire_cancellable(ctx.io_semaphore, cancel).await?;
    if let Some(parent) = job.dest_path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|err| io_storage_err(parent, err))?;
    }
    atomic_install_part(&part_path, &job.dest_path).await?;
    if let Some(ref mp) = meta_path {
        let _ = tokio::fs::remove_file(mp).await;
    }

    Ok(transferred)
}
