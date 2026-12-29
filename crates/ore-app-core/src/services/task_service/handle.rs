//! RAII [`TaskHandle`] lifecycle guard and progress-bridging adapters.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ore_domain::{TaskPhase, TaskProgressSnapshot, TaskRunState, TaskStage, TaskStepState};
use ore_event::{EventBus, OreEvent};
use ore_ports::ProgressCallback;
use parking_lot::RwLock;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::ManagedTaskEntry;
use super::steps::{activate_step, mark_all_steps_completed, mark_current_step_failed};

/// RAII handle governing one multi-stage managed task inside [`super::TaskService`].
///
/// Dropping a [`TaskHandle`] without explicitly calling [`Self::complete`], [`Self::fail`],
/// or [`Self::cancel`] automatically transitions the task to `Cancelled` (if its token was
/// cancelled) or `Failed`, ensuring no zombie tasks ever linger in the Task Manager.
pub struct TaskHandle {
    task_id: Uuid,
    cancel: CancellationToken,
    tasks: Arc<RwLock<HashMap<Uuid, ManagedTaskEntry>>>,
    events: EventBus,
    finished: AtomicBool,
}

impl TaskHandle {
    pub(super) fn new(
        task_id: Uuid,
        cancel: CancellationToken,
        tasks: Arc<RwLock<HashMap<Uuid, ManagedTaskEntry>>>,
        events: EventBus,
        finished: AtomicBool,
    ) -> Self {
        Self {
            task_id,
            cancel,
            tasks,
            events,
            finished,
        }
    }

    /// Returns this task's unique UUID.
    pub fn task_id(&self) -> Uuid {
        self.task_id
    }

    /// Returns a clone of this task's [`CancellationToken`] for passing into child IO operations.
    pub fn cancel_token(&self) -> CancellationToken {
        self.cancel.clone()
    }

    /// Returns `true` if cancellation has been requested for this task.
    pub fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    /// Advances the task to `step_idx`, automatically marking earlier pending/running steps
    /// as [`TaskStepState::Completed`], updating `stage` and `phase`, and publishing a snapshot.
    pub fn start_step(&self, step_idx: usize, stage: TaskStage, status_message: Option<String>) {
        if self.finished.load(Ordering::Acquire) {
            return;
        }
        let snapshot = {
            let mut map = self.tasks.write();
            let Some(entry) = map.get_mut(&self.task_id) else {
                return;
            };
            activate_step(&mut entry.snapshot, step_idx, stage, status_message);
            entry.snapshot.clone()
        };
        self.events
            .publish(OreEvent::TaskProgress(Box::new(snapshot)));
    }

    /// Marks `step_idx` as skipped (e.g., when a runtime or file was already cached).
    pub fn skip_step(&self, step_idx: usize, reason: Option<String>) {
        if self.finished.load(Ordering::Acquire) {
            return;
        }
        let snapshot = {
            let mut map = self.tasks.write();
            let Some(entry) = map.get_mut(&self.task_id) else {
                return;
            };
            if let Some(step) = entry.snapshot.steps.get_mut(step_idx) {
                step.state = TaskStepState::Skipped;
                step.detail = reason;
            }
            entry.snapshot.clone()
        };
        self.events
            .publish(OreEvent::TaskProgress(Box::new(snapshot)));
    }

    /// Updates discrete unit progress (e.g., extracted archive entries or verified files) on `step_idx`.
    pub fn update_step_units(
        &self,
        step_idx: usize,
        completed: u64,
        total: u64,
        active_file: Option<String>,
        status_message: Option<String>,
    ) {
        if self.finished.load(Ordering::Acquire) {
            return;
        }
        let snapshot = {
            let mut map = self.tasks.write();
            let Some(entry) = map.get_mut(&self.task_id) else {
                return;
            };
            if let Some(step) = entry.snapshot.steps.get_mut(step_idx) {
                step.state = TaskStepState::Running;
                step.completed_units = completed;
                step.total_units = total;
                if active_file.is_some() {
                    step.detail.clone_from(&active_file);
                }
            }
            if active_file.is_some() {
                entry.snapshot.active_file = active_file;
            }
            if status_message.is_some() {
                entry.snapshot.status_message = status_message;
            }
            entry.snapshot.clone()
        };
        self.events
            .publish(OreEvent::TaskProgress(Box::new(snapshot)));
    }

    /// Builds a [`ProgressCallback`] bridging an inner [`ore_ports::Downloader`] (or multi-phase
    /// installer like `ore-java`) into this parent task's step pipeline.
    pub fn bridge_download_progress(
        &self,
        download_step_idx: usize,
        verify_or_extract_step_idx: Option<usize>,
        install_step_idx: Option<usize>,
    ) -> ProgressCallback {
        self.bridge_stage_progress(Arc::new(move |_stage, phase| match phase {
            TaskPhase::Verifying | TaskPhase::Extracting => {
                verify_or_extract_step_idx.unwrap_or(download_step_idx)
            }
            TaskPhase::Installing => install_step_idx
                .or(verify_or_extract_step_idx)
                .unwrap_or(download_step_idx),
            _ => download_step_idx,
        }))
    }

    /// Builds a [`ProgressCallback`] routing inner [`TaskProgressSnapshot`] updates to the step
    /// selected by `map_step(stage, phase)`.
    pub fn bridge_stage_progress(
        &self,
        map_step: Arc<dyn Fn(TaskStage, TaskPhase) -> usize + Send + Sync>,
    ) -> ProgressCallback {
        let task_id = self.task_id;
        let tasks = self.tasks.clone();
        let events = self.events.clone();

        Arc::new(move |inner: TaskProgressSnapshot| {
            let snapshot = {
                let mut map = tasks.write();
                let Some(entry) = map.get_mut(&task_id) else {
                    return;
                };
                if entry.snapshot.state.is_terminal() {
                    return;
                }
                let target_idx = map_step(inner.stage, inner.phase);
                apply_inner_progress(&mut entry.snapshot, target_idx, inner);
                entry.snapshot.clone()
            };
            events.publish(OreEvent::TaskProgress(Box::new(snapshot)));
        })
    }

    /// Marks the entire managed task as cleanly completed and marks all remaining steps done.
    pub fn complete(self, summary: Option<String>) {
        self.finish_with(TaskRunState::Completed, summary);
    }

    /// Marks the task as failed with a sanitized error description.
    pub fn fail(self, error: impl Into<String>) {
        let msg = error.into();
        self.finish_with(TaskRunState::Failed(msg.clone()), Some(msg));
    }

    /// Marks the task as cleanly cancelled.
    pub fn cancel(self) {
        self.cancel_with_message("任务已取消");
    }

    /// Marks the task as cleanly cancelled with a custom status summary.
    pub fn cancel_with_message(self, message: impl Into<String>) {
        self.cancel.cancel();
        self.finish_with(TaskRunState::Cancelled, Some(message.into()));
    }

    fn finish_with(&self, final_state: TaskRunState, status_message: Option<String>) {
        if self.finished.swap(true, Ordering::AcqRel) {
            return;
        }
        let snapshot = {
            let mut map = self.tasks.write();
            let Some(entry) = map.get_mut(&self.task_id) else {
                return;
            };
            entry.cancel = None;
            entry.snapshot.cancellable = false;
            entry.snapshot.speed_bytes_per_sec = 0;
            entry.snapshot.eta_secs = None;
            if status_message.is_some() {
                entry.snapshot.status_message = status_message;
            }
            match &final_state {
                TaskRunState::Completed => {
                    entry.snapshot.phase = TaskPhase::Completed;
                    mark_all_steps_completed(&mut entry.snapshot.steps);
                    if !entry.snapshot.steps.is_empty() {
                        entry.snapshot.current_step_index = (entry.snapshot.steps.len() - 1) as u32;
                    }
                }
                TaskRunState::Cancelled => {
                    entry.snapshot.phase = TaskPhase::Cancelled;
                }
                TaskRunState::Failed(msg) => {
                    entry.snapshot.phase = TaskPhase::Failed;
                    mark_current_step_failed(
                        &mut entry.snapshot.steps,
                        entry.snapshot.current_step_index as usize,
                        msg.clone(),
                    );
                }
                _ => {}
            }
            entry.snapshot.state = final_state;
            entry.snapshot.clone()
        };
        self.events
            .publish(OreEvent::TaskProgress(Box::new(snapshot)));
    }
}

impl Drop for TaskHandle {
    fn drop(&mut self) {
        if !self.finished.load(Ordering::Acquire) {
            if self.cancel.is_cancelled() {
                self.finish_with(TaskRunState::Cancelled, Some("任务已取消".to_owned()));
            } else {
                self.finish_with(
                    TaskRunState::Failed("任务意外中断".to_owned()),
                    Some("任务意外中断".to_owned()),
                );
            }
        }
    }
}

fn apply_inner_progress(
    parent: &mut TaskProgressSnapshot,
    target_idx: usize,
    inner: TaskProgressSnapshot,
) {
    match inner.phase {
        TaskPhase::Preparing => {
            activate_step(parent, target_idx, inner.stage, inner.status_message);
            parent.phase = TaskPhase::Preparing;
            parent.speed_bytes_per_sec = 0;
            parent.eta_secs = None;
        }
        TaskPhase::Downloading => {
            activate_step(parent, target_idx, inner.stage, inner.status_message);
            parent.phase = TaskPhase::Downloading;
            parent.downloaded_bytes = inner.downloaded_bytes;
            parent.total_bytes = inner.total_bytes;
            parent.completed_items = inner.completed_items;
            parent.total_items = inner.total_items;
            parent.failed_items = inner.failed_items;
            parent.speed_bytes_per_sec = inner.speed_bytes_per_sec;
            parent.eta_secs = inner.eta_secs;
            parent.active_file = inner.active_file;
            if let Some(step) = parent.steps.get_mut(target_idx) {
                step.completed_units = inner.completed_items;
                step.total_units = inner.total_items;
                step.detail.clone_from(&parent.active_file);
            }
        }
        TaskPhase::Verifying | TaskPhase::Extracting => {
            activate_step(parent, target_idx, inner.stage, inner.status_message);
            parent.phase = inner.phase;
            parent.speed_bytes_per_sec = 0;
            parent.eta_secs = None;
            if inner.active_file.is_some() {
                parent.active_file = inner.active_file;
            }
            if inner.total_bytes > 0 {
                parent.downloaded_bytes = inner.total_bytes;
                parent.total_bytes = inner.total_bytes;
            }
            if let Some(inner_step) = inner
                .steps
                .iter()
                .find(|s| s.phase == inner.phase)
                .or_else(|| inner.steps.get(inner.current_step_index as usize))
                && let Some(parent_step) = parent.steps.get_mut(target_idx)
            {
                parent_step.phase = inner.phase;
                parent_step.completed_units = inner_step.completed_units;
                parent_step.total_units = inner_step.total_units;
                parent_step.detail.clone_from(&parent.active_file);
            }
        }
        TaskPhase::Installing => {
            activate_step(parent, target_idx, inner.stage, inner.status_message);
            parent.phase = TaskPhase::Installing;
            parent.speed_bytes_per_sec = 0;
            parent.eta_secs = None;
            if inner.active_file.is_some() {
                parent.active_file = inner.active_file;
            }
            if let Some(inner_step) = inner
                .steps
                .iter()
                .find(|s| s.phase == inner.phase)
                .or_else(|| inner.steps.get(inner.current_step_index as usize))
                && let Some(parent_step) = parent.steps.get_mut(target_idx)
            {
                parent_step.completed_units = inner_step.completed_units;
                parent_step.total_units = inner_step.total_units;
                parent_step.detail.clone_from(&parent.active_file);
            }
        }
        // Terminal states are strictly owned by the outer TaskHandle.
        TaskPhase::Queued | TaskPhase::Completed | TaskPhase::Cancelled | TaskPhase::Failed => {}
    }
}
