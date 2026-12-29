//! Download execution, network settings hot-reconfiguration, connectivity probing,
//! and `.part` cache cleanup backed by [`ore_ports::Downloader`] and [`TaskService`].

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ore_domain::{DownloadSettings, OreError, OreResult, TaskProgressSnapshot};
use ore_ports::{
    ConnectivityProbeReport, ConnectivityProbeRequest, DownloadPlan, DownloadReport, Downloader,
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::services::TaskService;

/// Coordinates the universal [`Downloader`] adapter while registering download tasks in [`TaskService`].
pub struct DownloadService {
    downloader: Arc<dyn Downloader>,
    tasks: Arc<TaskService>,
    parts_dir: PathBuf,
}

impl DownloadService {
    /// Creates a new [`DownloadService`] wired to the shared global [`TaskService`].
    pub fn new(
        downloader: Arc<dyn Downloader>,
        tasks: Arc<TaskService>,
        cache_dir: PathBuf,
    ) -> Self {
        Self {
            downloader,
            tasks,
            parts_dir: cache_dir.join("parts"),
        }
    }

    /// Returns the underlying [`Downloader`] port implementation for injection into other services.
    pub fn downloader(&self) -> Arc<dyn Downloader> {
        self.downloader.clone()
    }

    /// Submits a [`DownloadPlan`] for asynchronous background execution and returns its `task_id`.
    pub fn submit_plan(&self, plan: DownloadPlan) -> OreResult<Uuid> {
        let plan = plan.with_standalone_events();
        let task_id = plan.options.task_id;
        let cancel = CancellationToken::new();
        self.tasks.register_pending_download(&plan, cancel.clone());

        let downloader = self.downloader.clone();
        let tasks = self.tasks.clone();

        tokio::spawn(async move {
            let cb = tasks.make_download_sync_callback();
            let result = downloader.download_plan(plan, cancel, Some(cb)).await;
            tasks.finalize_standalone_download(task_id, &result);
        });

        Ok(task_id)
    }

    /// Runs a [`DownloadPlan`] to completion while registering it in the global [`TaskService`] so
    /// the Task Manager drawer can monitor or cancel it live.
    pub async fn run_plan_and_wait(
        &self,
        plan: DownloadPlan,
        cancel: CancellationToken,
    ) -> OreResult<DownloadReport> {
        let plan = plan.with_standalone_events();
        let task_id = plan.options.task_id;
        self.tasks.register_pending_download(&plan, cancel.clone());

        let cb = self.tasks.make_download_sync_callback();
        let result = self.downloader.download_plan(plan, cancel, Some(cb)).await;
        self.tasks.finalize_standalone_download(task_id, &result);
        result
    }

    /// Returns all tracked tasks from the unified [`TaskService`].
    pub fn list_tasks(&self) -> Vec<TaskProgressSnapshot> {
        self.tasks.list_tasks()
    }

    /// Cancels an active or queued task by ID.
    pub fn cancel_task(&self, task_id: Uuid) -> bool {
        self.tasks.cancel_task(task_id)
    }

    /// Creates and submits a targeted retry task containing ONLY the failed files from `task_id`.
    pub fn retry_failed_task(&self, task_id: Uuid) -> OreResult<Uuid> {
        let retry_plan = self.tasks.build_retry_plan(task_id)?;
        self.submit_plan(retry_plan)
    }

    /// Removes completed, cancelled, and failed tasks from the live queue list.
    pub fn clear_finished(&self) -> u32 {
        self.tasks.clear_finished()
    }

    /// Hot-reconfigures the underlying universal download engine when network settings change.
    pub fn reconfigure(&self, settings: &DownloadSettings) -> OreResult<()> {
        self.downloader.reconfigure(settings)
    }

    /// Probes DNS resolution, proxy reachability, official/mirror sources, and CDN edges under `settings`.
    pub async fn probe_connectivity(
        &self,
        settings: &DownloadSettings,
        request: ConnectivityProbeRequest,
    ) -> OreResult<ConnectivityProbeReport> {
        self.downloader
            .probe_connectivity(settings, request, CancellationToken::new())
            .await
    }

    /// Clears temporary `.part` and multi-part chunk staging files under `<cache_dir>/parts`,
    /// returning total bytes freed.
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
                    message: format!("cache cleanup task failed: {err}"),
                })
            })?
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
