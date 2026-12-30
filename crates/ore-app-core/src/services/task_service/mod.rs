//! Unified application-level task management center (**L3**) decomposed by responsibility:
//! - [`mod`]: `TaskStepSpec`, `TaskSpec`, `TaskService` registry, query, cancel, and standalone download tracking.
//! - [`handle`]: RAII `TaskHandle` lifecycle protection and inner progress bridge adapters.
//! - [`steps`]: Pure step-state transition helpers and download plan step builders.

mod handle;
mod steps;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use ore_domain::{
    LocalizedText, OreError, OreResult, ResourceKind, TaskKind, TaskPhase, TaskProgressSnapshot,
    TaskRunState, TaskStage, TaskStepSnapshot, TaskStepState,
};
use ore_event::{EventBus, OreEvent};
use ore_ports::{
    DownloadOptions, DownloadPlan, DownloadStagePlan, FailedDownloadItem, ProgressCallback,
};
use parking_lot::RwLock;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};
use uuid::Uuid;

pub use handle::TaskHandle;

use steps::{
    build_download_plan_steps, infer_task_kind, mark_all_steps_completed, mark_current_step_failed,
    upsert_external_snapshot,
};

/// Declarative specification of one step inside a multi-stage task pipeline.
#[derive(Debug, Clone)]
pub struct TaskStepSpec {
    /// Stable identifier within the parent task (e.g., `"resolve"`, `"download"`, `"extract"`).
    pub id: String,
    /// Concise user-facing step label (English fallback when `label_i18n` is set).
    pub label: String,
    /// Optional structured localization payload for [`Self::label`].
    pub label_i18n: Option<LocalizedText>,
    /// Coarse phase driving UI telemetry rendering for this step.
    pub phase: TaskPhase,
}

impl TaskStepSpec {
    /// Creates a new [`TaskStepSpec`].
    pub fn new(id: impl Into<String>, label: impl Into<String>, phase: TaskPhase) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            label_i18n: None,
            phase,
        }
    }

    /// Creates a localized [`TaskStepSpec`] backed by `ui/locales/*.json` with an English fallback.
    pub fn localized(
        id: impl Into<String>,
        i18n_key: impl Into<String>,
        fallback: impl Into<String>,
        phase: TaskPhase,
    ) -> Self {
        let fallback_str = fallback.into();
        Self {
            id: id.into(),
            label_i18n: Some(LocalizedText::new(i18n_key, fallback_str.clone())),
            label: fallback_str,
            phase,
        }
    }
}

/// Creation parameters for registering a managed multi-stage task in [`TaskService`].
#[derive(Debug, Clone)]
pub struct TaskSpec {
    /// Optional explicit task UUID (`None` generates a fresh v4 UUID).
    pub task_id: Option<Uuid>,
    /// Optional associated game instance ID.
    pub instance_id: Option<Uuid>,
    /// Human-readable task title shown in the Task Manager drawer.
    pub title: String,
    /// Optional structured localization payload for [`Self::title`].
    pub title_i18n: Option<LocalizedText>,
    /// Semantic business category of this task.
    pub task_kind: TaskKind,
    /// Primary resource category associated with this task.
    pub resource_kind: ResourceKind,
    /// Initial pipeline stage.
    pub initial_stage: TaskStage,
    /// Ordered step definitions for the task pipeline.
    pub steps: Vec<TaskStepSpec>,
    /// Whether this task supports user cancellation.
    pub cancellable: bool,
}

impl TaskSpec {
    /// Creates a new [`TaskSpec`] with sensible defaults.
    pub fn new(
        title: impl Into<String>,
        task_kind: TaskKind,
        resource_kind: ResourceKind,
        initial_stage: TaskStage,
        steps: Vec<TaskStepSpec>,
    ) -> Self {
        Self {
            task_id: None,
            instance_id: None,
            title: title.into(),
            title_i18n: None,
            task_kind,
            resource_kind,
            initial_stage,
            steps,
            cancellable: true,
        }
    }

    /// Creates a new [`TaskSpec`] carrying a structured [`LocalizedText`] title.
    pub fn new_localized(
        title_i18n: LocalizedText,
        task_kind: TaskKind,
        resource_kind: ResourceKind,
        initial_stage: TaskStage,
        steps: Vec<TaskStepSpec>,
    ) -> Self {
        Self {
            task_id: None,
            instance_id: None,
            title: title_i18n.fallback.clone(),
            title_i18n: Some(title_i18n),
            task_kind,
            resource_kind,
            initial_stage,
            steps,
            cancellable: true,
        }
    }

    /// Associates this task with a specific game instance ID.
    pub fn with_instance_id(mut self, instance_id: Uuid) -> Self {
        self.instance_id = Some(instance_id);
        self
    }

    /// Sets whether the task can be cancelled by the user.
    pub fn with_cancellable(mut self, cancellable: bool) -> Self {
        self.cancellable = cancellable;
        self
    }
}

struct ManagedTaskEntry {
    seq: u64,
    snapshot: TaskProgressSnapshot,
    cancel: Option<CancellationToken>,
    managed_by_handle: bool,
    failed_jobs: Vec<FailedDownloadItem>,
    original_title: String,
    instance_id: Option<Uuid>,
    resource_kind: ResourceKind,
    retry_stage: TaskStage,
}

/// Global application-level task manager tracking active, queued, and recently finished
/// multi-stage workflows (Java runtime installs, game downloads, extractions, integrity checks, etc.).
pub struct TaskService {
    events: EventBus,
    tasks: Arc<RwLock<HashMap<Uuid, ManagedTaskEntry>>>,
    seq_counter: Arc<AtomicU64>,
}

impl TaskService {
    /// Creates a new [`TaskService`] and listens for standalone [`OreEvent::TaskProgress`] updates
    /// emitted by lower layers (e.g., direct [`ore_ports::Downloader`] plans).
    pub fn new(events: EventBus) -> Self {
        let tasks = Arc::new(RwLock::new(HashMap::<Uuid, ManagedTaskEntry>::new()));
        let seq_counter = Arc::new(AtomicU64::new(1));

        let tasks_listener = tasks.clone();
        let seq_listener = seq_counter.clone();
        let mut rx = events.subscribe();
        tokio::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(OreEvent::TaskProgress(snapshot)) => {
                        upsert_external_snapshot(&tasks_listener, &seq_listener, *snapshot);
                    }
                    Ok(_) => {}
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });

        Self {
            events,
            tasks,
            seq_counter,
        }
    }

    /// Registers a new managed multi-stage task and returns a RAII [`TaskHandle`] that
    /// guarantees clean terminalization (preventing zombie tasks on early `?` returns or panics).
    pub fn begin_task(&self, spec: TaskSpec) -> TaskHandle {
        let task_id = spec.task_id.unwrap_or_else(Uuid::new_v4);
        let cancel = CancellationToken::new();
        let seq = self.seq_counter.fetch_add(1, Ordering::Relaxed);

        let steps: Vec<TaskStepSnapshot> = spec
            .steps
            .into_iter()
            .enumerate()
            .map(|(idx, step)| TaskStepSnapshot {
                id: step.id,
                label: step.label,
                label_i18n: step.label_i18n,
                phase: step.phase,
                state: if idx == 0 {
                    TaskStepState::Running
                } else {
                    TaskStepState::Pending
                },
                completed_units: 0,
                total_units: 0,
                detail: None,
                detail_i18n: None,
            })
            .collect();

        let initial_phase = steps
            .first()
            .map(|s| s.phase)
            .unwrap_or_else(|| spec.initial_stage.phase());

        let snapshot = TaskProgressSnapshot {
            task_id,
            instance_id: spec.instance_id,
            title: spec.title.clone(),
            title_i18n: spec.title_i18n,
            task_kind: spec.task_kind,
            resource_kind: spec.resource_kind,
            phase: initial_phase,
            stage: spec.initial_stage,
            current_step_index: 0,
            steps,
            status_message: None,
            status_i18n: None,
            completed_items: 0,
            total_items: 0,
            failed_items: 0,
            downloaded_bytes: 0,
            total_bytes: 0,
            speed_bytes_per_sec: 0,
            eta_secs: None,
            active_file: None,
            cancellable: spec.cancellable,
            state: TaskRunState::Running,
        };

        {
            let mut map = self.tasks.write();
            map.insert(
                task_id,
                ManagedTaskEntry {
                    seq,
                    snapshot: snapshot.clone(),
                    cancel: if spec.cancellable {
                        Some(cancel.clone())
                    } else {
                        None
                    },
                    managed_by_handle: true,
                    failed_jobs: Vec::new(),
                    original_title: spec.title,
                    instance_id: spec.instance_id,
                    resource_kind: spec.resource_kind,
                    retry_stage: spec.initial_stage,
                },
            );
        }

        self.events
            .publish(OreEvent::TaskProgress(Box::new(snapshot)));

        TaskHandle::new(
            task_id,
            cancel,
            self.tasks.clone(),
            self.events.clone(),
            AtomicBool::new(false),
        )
    }

    /// Registers a pending standalone [`DownloadPlan`] so it appears immediately as queued and
    /// supports user cancellation and partial failed-item retry.
    pub(crate) fn register_pending_download(&self, plan: &DownloadPlan, cancel: CancellationToken) {
        let seq = self.seq_counter.fetch_add(1, Ordering::Relaxed);
        let initial_stage = plan
            .stages
            .first()
            .map(|s| s.stage)
            .unwrap_or(plan.options.stage);
        let task_kind = infer_task_kind(plan.options.resource_kind);
        let steps = build_download_plan_steps(plan);
        let waiting_loc =
            LocalizedText::new("tasks.msg.waiting_slot", "Waiting for worker slot...");
        let snapshot = TaskProgressSnapshot {
            task_id: plan.options.task_id,
            instance_id: plan.options.instance_id,
            title: plan.options.title.clone(),
            title_i18n: plan.options.title_i18n.clone(),
            task_kind,
            resource_kind: plan.options.resource_kind,
            phase: TaskPhase::Queued,
            stage: TaskStage::Queued,
            current_step_index: 0,
            steps,
            status_message: Some(waiting_loc.fallback.clone()),
            status_i18n: Some(waiting_loc),
            completed_items: 0,
            total_items: plan.total_jobs(),
            failed_items: 0,
            downloaded_bytes: 0,
            total_bytes: plan.total_known_bytes(),
            speed_bytes_per_sec: 0,
            eta_secs: None,
            active_file: None,
            cancellable: true,
            state: TaskRunState::Queued,
        };
        let mut map = self.tasks.write();
        map.insert(
            plan.options.task_id,
            ManagedTaskEntry {
                seq,
                snapshot: snapshot.clone(),
                cancel: Some(cancel),
                managed_by_handle: false,
                failed_jobs: Vec::new(),
                original_title: plan.options.title.clone(),
                instance_id: plan.options.instance_id,
                resource_kind: plan.options.resource_kind,
                retry_stage: initial_stage,
            },
        );
        self.events
            .publish(OreEvent::TaskProgress(Box::new(snapshot)));
    }

    /// Builds a synchronous [`ProgressCallback`] that keeps a standalone download task updated
    /// immediately before `EventBus` delivery.
    pub(crate) fn make_download_sync_callback(&self) -> ProgressCallback {
        let tasks = self.tasks.clone();
        let seq_counter = self.seq_counter.clone();
        Arc::new(move |snapshot: TaskProgressSnapshot| {
            upsert_external_snapshot(&tasks, &seq_counter, snapshot);
        })
    }

    /// Records failed items and terminal cleanup after a standalone download finishes.
    pub(crate) fn finalize_standalone_download(
        &self,
        task_id: Uuid,
        result: &OreResult<ore_ports::DownloadReport>,
    ) {
        let mut map = self.tasks.write();
        let Some(entry) = map.get_mut(&task_id) else {
            return;
        };
        entry.cancel = None;
        match result {
            Ok(report) => {
                entry.failed_jobs.clone_from(&report.failed_jobs);
                if !entry.snapshot.state.is_terminal() {
                    if report.failed_jobs.is_empty() {
                        entry.snapshot.state = TaskRunState::Completed;
                        entry.snapshot.phase = TaskPhase::Completed;
                        mark_all_steps_completed(&mut entry.snapshot.steps);
                    } else {
                        let failed_count = report.failed_jobs.len();
                        let msg_loc = LocalizedText::new(
                            "tasks.msg.download_failed_count",
                            format!("{failed_count} file(s) failed to download"),
                        )
                        .with_param("count", failed_count);
                        let msg = msg_loc.fallback.clone();
                        entry.snapshot.state = TaskRunState::Failed(msg.clone());
                        entry.snapshot.phase = TaskPhase::Failed;
                        entry.snapshot.status_message = Some(msg.clone());
                        entry.snapshot.status_i18n = Some(msg_loc.clone());
                        mark_current_step_failed(
                            &mut entry.snapshot.steps,
                            entry.snapshot.current_step_index as usize,
                            msg,
                            Some(msg_loc),
                        );
                    }
                    entry.snapshot.cancellable = false;
                    entry.snapshot.speed_bytes_per_sec = 0;
                    entry.snapshot.eta_secs = None;
                    self.events
                        .publish(OreEvent::TaskProgress(Box::new(entry.snapshot.clone())));
                }
            }
            Err(OreError::Cancelled) => {
                if !entry.snapshot.state.is_terminal() {
                    entry.snapshot.state = TaskRunState::Cancelled;
                    entry.snapshot.phase = TaskPhase::Cancelled;
                    entry.snapshot.cancellable = false;
                    entry.snapshot.speed_bytes_per_sec = 0;
                    entry.snapshot.eta_secs = None;
                    self.events
                        .publish(OreEvent::TaskProgress(Box::new(entry.snapshot.clone())));
                }
            }
            Err(err) => {
                warn!(%task_id, %err, "Standalone download task failed");
                if !entry.snapshot.state.is_terminal() {
                    let msg = err.to_string();
                    entry.snapshot.state = TaskRunState::Failed(msg.clone());
                    entry.snapshot.phase = TaskPhase::Failed;
                    entry.snapshot.cancellable = false;
                    entry.snapshot.speed_bytes_per_sec = 0;
                    entry.snapshot.eta_secs = None;
                    mark_current_step_failed(
                        &mut entry.snapshot.steps,
                        entry.snapshot.current_step_index as usize,
                        msg,
                        None,
                    );
                    self.events
                        .publish(OreEvent::TaskProgress(Box::new(entry.snapshot.clone())));
                }
            }
        }
    }

    /// Builds a targeted retry [`DownloadPlan`] containing only the failed items of `task_id`.
    pub(crate) fn build_retry_plan(&self, task_id: Uuid) -> OreResult<DownloadPlan> {
        let map = self.tasks.read();
        let entry = map.get(&task_id).ok_or_else(|| OreError::NotFound {
            entity: "task",
            id: task_id.to_string(),
        })?;
        if entry.failed_jobs.is_empty() {
            return Err(OreError::Validation(
                "this task has no failed download items to retry".to_owned(),
            ));
        }
        let jobs = entry
            .failed_jobs
            .iter()
            .map(|item| item.job.clone())
            .collect();
        let retry_title_loc = LocalizedText::new(
            "tasks.title.retry_failed",
            format!("{} (Retry Failed)", entry.original_title),
        )
        .with_param("title", entry.original_title.clone());
        let options = DownloadOptions {
            task_id: Uuid::new_v4(),
            instance_id: entry.instance_id,
            title: retry_title_loc.fallback.clone(),
            title_i18n: Some(retry_title_loc),
            resource_kind: entry.resource_kind,
            stage: entry.retry_stage,
            ..DownloadOptions::default()
        };
        Ok(DownloadPlan {
            options,
            stages: vec![DownloadStagePlan {
                stage: entry.retry_stage,
                jobs,
            }],
        })
    }

    /// Records an arbitrary snapshot directly into the task table (useful for testing or external hooks).
    pub fn record_snapshot(&self, snapshot: TaskProgressSnapshot) {
        upsert_external_snapshot(&self.tasks, &self.seq_counter, snapshot.clone());
        self.events
            .publish(OreEvent::TaskProgress(Box::new(snapshot)));
    }

    /// Returns all tracked tasks ordered with active/queued tasks first, then newest finished.
    pub fn list_tasks(&self) -> Vec<TaskProgressSnapshot> {
        let map = self.tasks.read();
        let mut entries: Vec<&ManagedTaskEntry> = map.values().collect();
        entries.sort_by(|a, b| {
            let a_active = !a.snapshot.state.is_terminal();
            let b_active = !b.snapshot.state.is_terminal();
            b_active.cmp(&a_active).then_with(|| b.seq.cmp(&a.seq))
        });
        entries.into_iter().map(|e| e.snapshot.clone()).collect()
    }

    /// Returns the latest snapshot of a single task by `task_id`, if present.
    pub fn get_task(&self, task_id: Uuid) -> Option<TaskProgressSnapshot> {
        self.tasks.read().get(&task_id).map(|e| e.snapshot.clone())
    }

    /// Requests cancellation of an active or queued task. Returns `true` if signalled.
    pub fn cancel_task(&self, task_id: Uuid) -> bool {
        let map = self.tasks.read();
        if let Some(entry) = map.get(&task_id)
            && let Some(ref token) = entry.cancel
        {
            token.cancel();
            info!(%task_id, "Requested cancellation for managed task");
            return true;
        }
        false
    }

    /// Removes completed, cancelled, and failed tasks from the live queue list.
    pub fn clear_finished(&self) -> u32 {
        let mut map = self.tasks.write();
        let before = map.len();
        map.retain(|_, entry| !entry.snapshot.state.is_terminal());
        (before.saturating_sub(map.len())) as u32
    }
}
