//! Universal concurrent download engine implementing [`ore_ports::Downloader`].

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use async_trait::async_trait;
use futures::stream::{self, StreamExt};
use ore_domain::{
    DownloadError, DownloadSettings, MAX_CONCURRENT_WRITES, MAX_DOWNLOAD_CONCURRENCY,
    MIN_CONCURRENT_WRITES, MIN_DOWNLOAD_CONCURRENCY, NetworkError, OreError, OreResult,
    ResourceKind, TaskKind, TaskPhase, TaskRunState, TaskStepSnapshot, TaskStepState,
};
use ore_event::EventBus;
use ore_ports::{
    ConnectivityProbeReport, ConnectivityProbeRequest, DownloadJob, DownloadOptions, DownloadPlan,
    DownloadReport, Downloader, FailedDownloadItem, FetchRequest, FetchResponse, MirrorProvider,
    ProgressCallback,
};
use parking_lot::RwLock;
use reqwest::header::{CONTENT_TYPE, ETAG, IF_NONE_MATCH, RETRY_AFTER};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};

use crate::config::build_http_client;
use crate::core::mirror::{build_candidate_urls, mirror_from_settings};
use crate::core::retry::{
    compute_backoff_delay, is_mirror_url, parse_retry_after, should_retry_http_status,
};
use crate::host_guard::HostGuard;
use crate::path_lock::PathLockTable;
use crate::probe::run_connectivity_probe;
use crate::progress::ProgressTracker;
use crate::transfer::{TransferContext, TransferOutcome, execute_job};

struct RuntimeState {
    settings: DownloadSettings,
    client: reqwest::Client,
    mirror: Arc<dyn MirrorProvider>,
    net_semaphore: Arc<Semaphore>,
    io_semaphore: Arc<Semaphore>,
}

/// Production-ready universal download engine shared across Minecraft core, assets,
/// mod loaders, mods/modpacks, metadata, and managed Java runtimes.
pub struct UniversalDownloader {
    runtime: RwLock<Arc<RuntimeState>>,
    parts_dir: PathBuf,
    events: EventBus,
    path_locks: PathLockTable,
    host_guard: HostGuard,
}

impl UniversalDownloader {
    /// Creates a new [`UniversalDownloader`] initialized with `settings` and resumable cache under `cache_dir/parts`.
    pub fn new(
        settings: DownloadSettings,
        cache_dir: impl AsRef<Path>,
        events: EventBus,
    ) -> OreResult<Self> {
        let state = build_runtime_state(settings)?;
        Ok(Self {
            runtime: RwLock::new(Arc::new(state)),
            parts_dir: cache_dir.as_ref().join("parts"),
            events,
            path_locks: PathLockTable::default(),
            host_guard: HostGuard::default(),
        })
    }

    /// Returns the resumable `.part` staging directory managed by this engine.
    pub fn parts_dir(&self) -> &Path {
        &self.parts_dir
    }

    /// Removes temporary `.part` and chunk staging files under `parts_dir`, returning freed bytes.
    pub async fn clear_temp_cache(&self) -> OreResult<u64> {
        let dir = self.parts_dir.clone();
        if !tokio::fs::try_exists(&dir).await.unwrap_or(false) {
            return Ok(0);
        }
        tokio::task::spawn_blocking(move || remove_dir_contents_counting_bytes(&dir))
            .await
            .map_err(|err| {
                OreError::Storage(ore_domain::StorageError::Io {
                    path: self.parts_dir.clone(),
                    message: format!("cache cleanup join error: {err}"),
                })
            })?
    }

    fn snapshot_runtime(&self) -> Arc<RuntimeState> {
        self.runtime.read().clone()
    }
}

fn build_runtime_state(settings: DownloadSettings) -> OreResult<RuntimeState> {
    let client = build_http_client(&settings)?;
    let mirror = mirror_from_settings(&settings);
    let net_permits = (settings.max_concurrency as usize).clamp(
        MIN_DOWNLOAD_CONCURRENCY as usize,
        MAX_DOWNLOAD_CONCURRENCY as usize,
    );
    let io_permits = (settings.max_concurrent_writes as usize).clamp(
        MIN_CONCURRENT_WRITES as usize,
        MAX_CONCURRENT_WRITES as usize,
    );
    Ok(RuntimeState {
        settings,
        client,
        mirror,
        net_semaphore: Arc::new(Semaphore::new(net_permits)),
        io_semaphore: Arc::new(Semaphore::new(io_permits)),
    })
}

#[async_trait]
impl Downloader for UniversalDownloader {
    async fn download_batch(
        &self,
        jobs: Vec<DownloadJob>,
        options: DownloadOptions,
        cancel: CancellationToken,
        on_progress: Option<ProgressCallback>,
    ) -> OreResult<DownloadReport> {
        let stage = options.stage;
        let plan = DownloadPlan {
            options,
            stages: if jobs.is_empty() {
                Vec::new()
            } else {
                vec![ore_ports::DownloadStagePlan { stage, jobs }]
            },
        };
        self.download_plan(plan, cancel, on_progress).await
    }

    async fn download_plan(
        &self,
        plan: DownloadPlan,
        cancel: CancellationToken,
        on_progress: Option<ProgressCallback>,
    ) -> OreResult<DownloadReport> {
        let started = Instant::now();
        let total_items = plan.total_jobs();
        let total_known_bytes = plan.total_known_bytes();

        if total_items == 0 {
            return Ok(DownloadReport::default());
        }

        let initial_stage = plan
            .stages
            .first()
            .map(|s| s.stage)
            .unwrap_or(plan.options.stage);
        let emit_terminal = plan.options.emit_terminal_state;
        let publish_events = plan.options.publish_events;
        let task_kind = infer_task_kind(plan.options.resource_kind);
        let initial_steps = build_default_steps(&plan);

        let (tracker, ticker) = ProgressTracker::start(
            plan.options.task_id,
            plan.options.instance_id,
            plan.options.title.clone(),
            plan.options.title_i18n.clone(),
            task_kind,
            plan.options.resource_kind,
            initial_stage,
            initial_steps,
            total_items,
            total_known_bytes,
            self.events.clone(),
            publish_events,
            on_progress,
        );

        let rt = self.snapshot_runtime();
        let concurrency = plan
            .options
            .max_concurrency
            .unwrap_or(rt.settings.max_concurrency as usize)
            .clamp(
                MIN_DOWNLOAD_CONCURRENCY as usize,
                MAX_DOWNLOAD_CONCURRENCY as usize,
            );
        let io_semaphore = match plan.options.max_concurrent_writes {
            Some(limit) => Arc::new(Semaphore::new(limit.clamp(
                MIN_CONCURRENT_WRITES as usize,
                MAX_CONCURRENT_WRITES as usize,
            ))),
            None => rt.io_semaphore.clone(),
        };
        let max_retries = plan
            .options
            .max_retries
            .unwrap_or(rt.settings.max_retries)
            .clamp(1, 10);

        let mut report = DownloadReport::default();

        for stage_plan in plan.stages {
            if cancel.is_cancelled() {
                if emit_terminal {
                    ticker.finish(TaskRunState::Cancelled).await;
                } else {
                    ticker.stop_silently().await;
                }
                return Err(OreError::Cancelled);
            }

            tracker.set_stage(stage_plan.stage);
            let fail_fast = plan.options.fail_fast;
            let stage_cancel = cancel.child_token();

            let mut job_stream = stream::iter(stage_plan.jobs)
                .map(|job| {
                    let rt_ref = rt.clone();
                    let io_sem = io_semaphore.clone();
                    let tracker_ref = tracker.clone();
                    let job_cancel = stage_cancel.clone();
                    let opts_ref = &plan.options;
                    async move {
                        let ctx = TransferContext {
                            client: &rt_ref.client,
                            mirror: rt_ref.mirror.as_ref(),
                            net_semaphore: &rt_ref.net_semaphore,
                            io_semaphore: &io_sem,
                            path_locks: &self.path_locks,
                            host_guard: &self.host_guard,
                            parts_dir: &self.parts_dir,
                            max_retries,
                            options: opts_ref,
                            tracker: &tracker_ref,
                        };
                        let outcome = execute_job(&ctx, &job, &job_cancel).await;
                        if outcome.is_err()
                            && fail_fast
                            && !matches!(outcome, Err(OreError::Cancelled))
                        {
                            job_cancel.cancel();
                        }
                        (job, outcome)
                    }
                })
                .buffer_unordered(concurrency);

            let mut first_fail_fast_err: Option<OreError> = None;
            let mut stage_cancelled = false;

            while let Some((job, outcome)) = job_stream.next().await {
                match outcome {
                    Ok(TransferOutcome::Skipped) => {
                        report.skipped_files = report.skipped_files.saturating_add(1);
                        tracker.inc_completed_item();
                    }
                    Ok(TransferOutcome::Downloaded { bytes_transferred }) => {
                        report.downloaded_files = report.downloaded_files.saturating_add(1);
                        report.bytes_transferred =
                            report.bytes_transferred.saturating_add(bytes_transferred);
                        tracker.inc_completed_item();
                    }
                    Err(OreError::Cancelled) if fail_fast && first_fail_fast_err.is_some() => {}
                    Err(OreError::Cancelled) => {
                        stage_cancelled = true;
                        stage_cancel.cancel();
                    }
                    Err(err) => {
                        tracker.inc_failed_item();
                        report.failed_jobs.push(FailedDownloadItem {
                            job,
                            error: err.to_string(),
                        });
                        if fail_fast && first_fail_fast_err.is_none() {
                            first_fail_fast_err = Some(err);
                        }
                    }
                }
            }

            if cancel.is_cancelled() || stage_cancelled {
                if emit_terminal {
                    ticker.finish(TaskRunState::Cancelled).await;
                } else {
                    ticker.stop_silently().await;
                }
                return Err(OreError::Cancelled);
            }

            if let Some(err) = first_fail_fast_err {
                if emit_terminal {
                    ticker.finish(TaskRunState::Failed(err.to_string())).await;
                } else {
                    ticker.stop_silently().await;
                }
                return Err(err);
            }
        }

        report.elapsed_ms = started.elapsed().as_millis() as u64;

        if report.failed_jobs.is_empty() {
            if emit_terminal {
                ticker.finish(TaskRunState::Completed).await;
            } else {
                ticker.stop_silently().await;
            }
            info!(
                task_id = %plan.options.task_id,
                downloaded = report.downloaded_files,
                skipped = report.skipped_files,
                bytes = report.bytes_transferred,
                elapsed_ms = report.elapsed_ms,
                "Download plan completed cleanly"
            );
            Ok(report)
        } else {
            let sample = report
                .failed_jobs
                .iter()
                .take(3)
                .map(|f| format!("{}: {}", f.job.id, f.error))
                .collect::<Vec<_>>()
                .join("; ");
            let msg = format!(
                "{} / {} file(s) failed ({sample})",
                report.failed_jobs.len(),
                total_items
            );
            warn!(task_id = %plan.options.task_id, failed = report.failed_jobs.len(), "{msg}");
            if emit_terminal {
                ticker.finish(TaskRunState::Failed(msg)).await;
            } else {
                ticker.stop_silently().await;
            }
            Ok(report)
        }
    }

    async fn fetch_bytes(
        &self,
        request: FetchRequest,
        cancel: CancellationToken,
    ) -> OreResult<FetchResponse> {
        let rt = self.snapshot_runtime();
        let candidates = build_candidate_urls(
            rt.mirror.as_ref(),
            &request.url,
            &request.fallback_urls,
            request.resource_kind,
        )?;
        let max_attempts = rt.settings.max_retries.max(1);
        let mut total_attempts = 0_u32;
        let mut last_error: Option<OreError> = None;

        for (idx, url) in candidates.iter().enumerate() {
            let host = HostGuard::host_key(url);
            let has_fallback = idx + 1 < candidates.len();
            let is_mirror = is_mirror_url(url, &request.url);

            if has_fallback
                && let Some(ref h) = host
                && self.host_guard.is_fenced(h)
            {
                continue;
            }

            for attempt in 1..=max_attempts {
                if cancel.is_cancelled() {
                    return Err(OreError::Cancelled);
                }
                total_attempts = total_attempts.saturating_add(1);

                let _permit = tokio::select! {
                    _ = cancel.cancelled() => return Err(OreError::Cancelled),
                    p = rt.net_semaphore.clone().acquire_owned() => p.map_err(|_| OreError::Cancelled)?,
                };

                let mut req = match request.post_body {
                    Some(ref body) => rt.client.post(url).body(body.clone()),
                    None => rt.client.get(url),
                };
                if let Some(ref etag) = request.if_none_match {
                    req = req.header(IF_NONE_MATCH, etag.as_str());
                }
                for (name, val) in &request.headers {
                    req = req.header(name.as_str(), val.expose().as_str());
                }

                let resp = tokio::select! {
                    _ = cancel.cancelled() => return Err(OreError::Cancelled),
                    res = req.send() => res,
                };

                match resp {
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        if status == 304 {
                            if let Some(ref h) = host {
                                self.host_guard.record_success(h);
                            }
                            return Ok(FetchResponse {
                                resolved_url: url.clone(),
                                status,
                                etag: resp
                                    .headers()
                                    .get(ETAG)
                                    .and_then(|v| v.to_str().ok())
                                    .map(str::to_owned),
                                content_type: None,
                                body: Vec::new(),
                            });
                        }

                        if resp.status().is_success() {
                            let etag = resp
                                .headers()
                                .get(ETAG)
                                .and_then(|v| v.to_str().ok())
                                .map(str::to_owned);
                            let content_type = resp
                                .headers()
                                .get(CONTENT_TYPE)
                                .and_then(|v| v.to_str().ok())
                                .map(str::to_owned);
                            let body = tokio::select! {
                                _ = cancel.cancelled() => return Err(OreError::Cancelled),
                                b = resp.bytes() => b.map_err(|err| OreError::Network(NetworkError::Transport {
                                    url: url.clone(),
                                    attempts: attempt,
                                    message: err.to_string(),
                                }))?,
                            };
                            if let Some(ref h) = host {
                                self.host_guard.record_success(h);
                            }
                            return Ok(FetchResponse {
                                resolved_url: url.clone(),
                                status,
                                etag,
                                content_type,
                                body: body.to_vec(),
                            });
                        }

                        let retry_hint = if status == 429 {
                            let hint = resp
                                .headers()
                                .get(RETRY_AFTER)
                                .and_then(|v| v.to_str().ok())
                                .and_then(|v| parse_retry_after(v, SystemTime::now()));
                            if let Some(ref h) = host {
                                self.host_guard
                                    .record_rate_limit(h, hint.unwrap_or_default());
                            }
                            hint
                        } else {
                            if status >= 500
                                && let Some(ref h) = host
                            {
                                self.host_guard.record_server_error(h);
                            }
                            None
                        };

                        last_error = Some(OreError::Network(NetworkError::HttpStatus {
                            status,
                            url: url.clone(),
                            message: format!("HTTP {status}"),
                        }));

                        if !should_retry_http_status(
                            status,
                            is_mirror,
                            has_fallback,
                            attempt,
                            max_attempts,
                        ) {
                            break;
                        }
                        let delay = compute_backoff_delay(attempt, retry_hint);
                        tokio::select! {
                            _ = cancel.cancelled() => return Err(OreError::Cancelled),
                            _ = tokio::time::sleep(delay) => {}
                        }
                    }
                    Err(err) => {
                        debug!(url = %url, attempt, err = %err, "Metadata fetch transport error");
                        last_error = Some(OreError::Network(NetworkError::Transport {
                            url: url.clone(),
                            attempts: attempt,
                            message: err.to_string(),
                        }));
                        if attempt < max_attempts {
                            let delay = compute_backoff_delay(attempt, None);
                            tokio::select! {
                                _ = cancel.cancelled() => return Err(OreError::Cancelled),
                                _ = tokio::time::sleep(delay) => {}
                            }
                        }
                    }
                }
            }
        }

        Err(last_error.unwrap_or_else(|| {
            OreError::Download(DownloadError::AllSourcesFailed {
                job_id: request.url,
                attempts: total_attempts,
                last_error: "all metadata sources failed".to_owned(),
            })
        }))
    }

    fn reconfigure(&self, settings: &DownloadSettings) -> OreResult<()> {
        let next = build_runtime_state(settings.clone())?;
        *self.runtime.write() = Arc::new(next);
        info!(
            mirror = settings.mirror_mode.as_str(),
            proxy = settings.proxy_mode.as_str(),
            max_concurrency = settings.max_concurrency,
            max_concurrent_writes = settings.max_concurrent_writes,
            max_retries = settings.max_retries,
            "Reconfigured universal download engine"
        );
        Ok(())
    }

    async fn probe_connectivity(
        &self,
        settings: &DownloadSettings,
        request: ConnectivityProbeRequest,
        cancel: CancellationToken,
    ) -> OreResult<ConnectivityProbeReport> {
        run_connectivity_probe(settings, request, cancel).await
    }
}

fn remove_dir_contents_counting_bytes(dir: &Path) -> OreResult<u64> {
    let mut freed = 0_u64;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(0);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            freed = freed.saturating_add(remove_dir_contents_counting_bytes(&path)?);
            let _ = std::fs::remove_dir(&path);
        } else if let Ok(meta) = entry.metadata() {
            let len = meta.len();
            if std::fs::remove_file(&path).is_ok() {
                freed = freed.saturating_add(len);
            }
        }
    }
    Ok(freed)
}

fn infer_task_kind(resource_kind: ResourceKind) -> TaskKind {
    match resource_kind {
        ResourceKind::MinecraftClient
        | ResourceKind::MinecraftLibrary
        | ResourceKind::MinecraftAsset
        | ResourceKind::NativeLibrary => TaskKind::InstallInstance,
        ResourceKind::JavaRuntime => TaskKind::InstallJava,
        ResourceKind::ModLoader => TaskKind::InstallModLoader,
        ResourceKind::Mod
        | ResourceKind::ResourcePack
        | ResourceKind::ShaderPack
        | ResourceKind::DataPack
        | ResourceKind::Modpack => TaskKind::InstallContent,
        ResourceKind::Metadata | ResourceKind::Generic => TaskKind::Download,
    }
}

fn build_default_steps(plan: &DownloadPlan) -> Vec<TaskStepSnapshot> {
    let has_checksums = plan
        .stages
        .iter()
        .any(|s| s.jobs.iter().any(|j| !j.checksums.is_empty()));
    let has_extraction = plan
        .stages
        .iter()
        .any(|s| s.jobs.iter().any(|j| j.post_action.is_some()));

    let mut steps = vec![TaskStepSnapshot {
        id: "download".to_owned(),
        label: "Download".to_owned(),
        label_i18n: Some(ore_domain::LocalizedText::new(
            "tasks.steps.download",
            "Download",
        )),
        phase: TaskPhase::Downloading,
        state: TaskStepState::Running,
        completed_units: 0,
        total_units: plan.total_jobs(),
        detail: None,
        detail_i18n: None,
    }];
    if has_checksums {
        steps.push(TaskStepSnapshot {
            id: "verify".to_owned(),
            label: "Verify".to_owned(),
            label_i18n: Some(ore_domain::LocalizedText::new(
                "tasks.steps.verify",
                "Verify",
            )),
            phase: TaskPhase::Verifying,
            state: TaskStepState::Pending,
            completed_units: 0,
            total_units: 0,
            detail: None,
            detail_i18n: None,
        });
    }
    if has_extraction {
        steps.push(TaskStepSnapshot {
            id: "extract".to_owned(),
            label: "Extract".to_owned(),
            label_i18n: Some(ore_domain::LocalizedText::new(
                "tasks.steps.extract",
                "Extract",
            )),
            phase: TaskPhase::Extracting,
            state: TaskStepState::Pending,
            completed_units: 0,
            total_units: 0,
            detail: None,
            detail_i18n: None,
        });
    }
    steps
}
