//! Lock-free byte/item progress aggregation with 100ms throttled snapshot emission.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use ore_domain::{
    LocalizedText, ResourceKind, TaskKind, TaskPhase, TaskProgressSnapshot, TaskRunState,
    TaskStage, TaskStepSnapshot, TaskStepState,
};
use ore_event::{EventBus, OreEvent};
use ore_ports::ProgressCallback;
use parking_lot::Mutex;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::config::PROGRESS_THROTTLE_INTERVAL;
use crate::core::speed::{SpeedEstimator, estimate_eta_secs};

/// Thread-safe progress accumulator feeding a single 100ms throttled publisher task.
pub struct ProgressTracker {
    task_id: Uuid,
    instance_id: Option<Uuid>,
    title: String,
    title_i18n: Option<LocalizedText>,
    task_kind: TaskKind,
    resource_kind: ResourceKind,
    total_items: u64,
    completed_items: AtomicU64,
    failed_items: AtomicU64,
    downloaded_bytes: AtomicU64,
    total_bytes: AtomicU64,
    stage: Mutex<TaskStage>,
    active_file: Mutex<Option<String>>,
    status_message: Mutex<Option<String>>,
    status_i18n: Mutex<Option<LocalizedText>>,
    steps: Mutex<Vec<TaskStepSnapshot>>,
    current_step_index: AtomicU64,
    speed: Mutex<SpeedEstimator>,
    last_sample: Mutex<(Instant, u64)>,
    events: EventBus,
    publish_events: bool,
    callback: Option<ProgressCallback>,
}

/// Handle controlling the background 100ms throttle ticker.
pub struct ProgressTickerGuard {
    tracker: Arc<ProgressTracker>,
    stop_tx: Option<oneshot::Sender<()>>,
    join: Option<JoinHandle<()>>,
}

impl ProgressTracker {
    /// Creates a tracker and starts its background 100ms throttled snapshot ticker.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        task_id: Uuid,
        instance_id: Option<Uuid>,
        title: String,
        title_i18n: Option<LocalizedText>,
        task_kind: TaskKind,
        resource_kind: ResourceKind,
        initial_stage: TaskStage,
        initial_steps: Vec<TaskStepSnapshot>,
        total_items: u64,
        initial_total_bytes: u64,
        events: EventBus,
        publish_events: bool,
        callback: Option<ProgressCallback>,
    ) -> (Arc<Self>, ProgressTickerGuard) {
        let now = Instant::now();
        let tracker = Arc::new(Self {
            task_id,
            instance_id,
            title,
            title_i18n,
            task_kind,
            resource_kind,
            total_items,
            completed_items: AtomicU64::new(0),
            failed_items: AtomicU64::new(0),
            downloaded_bytes: AtomicU64::new(0),
            total_bytes: AtomicU64::new(initial_total_bytes),
            stage: Mutex::new(initial_stage),
            active_file: Mutex::new(None),
            status_message: Mutex::new(None),
            status_i18n: Mutex::new(None),
            steps: Mutex::new(initial_steps),
            current_step_index: AtomicU64::new(0),
            speed: Mutex::new(SpeedEstimator::default()),
            last_sample: Mutex::new((now, 0)),
            events,
            publish_events,
            callback,
        });

        tracker.sync_steps_for_phase(initial_stage.phase(), None, None);
        tracker.emit(TaskRunState::Running);

        let (stop_tx, mut stop_rx) = oneshot::channel();
        let tick_tracker = tracker.clone();
        let join = tokio::spawn(async move {
            let mut interval = tokio::time::interval(PROGRESS_THROTTLE_INTERVAL);
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            // Skip immediate tick since we already emitted the initial snapshot above.
            interval.tick().await;
            loop {
                tokio::select! {
                    _ = &mut stop_rx => break,
                    _ = interval.tick() => {
                        tick_tracker.emit(TaskRunState::Running);
                    }
                }
            }
        });

        (
            tracker.clone(),
            ProgressTickerGuard {
                tracker,
                stop_tx: Some(stop_tx),
                join: Some(join),
            },
        )
    }

    /// Returns the currently active stage.
    pub fn current_stage(&self) -> TaskStage {
        *self.stage.lock()
    }

    /// Updates the current stage label (used across multi-stage plans and verify/extract transitions).
    pub fn set_stage(&self, stage: TaskStage) {
        *self.stage.lock() = stage;
        self.sync_steps_for_phase(stage.phase(), None, None);
    }

    /// Updates the currently active file name shown in task progress details.
    pub fn set_active_file(&self, name: impl Into<String>) {
        *self.active_file.lock() = Some(name.into());
    }

    /// Updates the concise human-readable status message for non-transfer phases.
    pub fn set_status_message(&self, msg: Option<String>) {
        *self.status_message.lock() = msg;
        *self.status_i18n.lock() = None;
    }

    /// Updates the status message with a structured [`LocalizedText`] payload.
    pub fn set_status_i18n(&self, loc: LocalizedText) {
        *self.status_message.lock() = Some(loc.fallback.clone());
        *self.status_i18n.lock() = Some(loc);
    }

    /// Updates per-entry archive extraction progress (throttled by the 100ms ticker).
    pub fn set_extraction_progress(&self, done: u64, total: u64, entry_name: &str) {
        *self.active_file.lock() = Some(entry_name.to_owned());
        let loc = if total > 0 {
            LocalizedText::new(
                "tasks.msg.extracting_progress_total",
                format!("Download complete, extracting ({done} / {total})"),
            )
            .with_param("done", done)
            .with_param("total", total)
        } else {
            LocalizedText::new(
                "tasks.msg.extracting_progress_done",
                format!("Download complete, extracting ({done} items)"),
            )
            .with_param("done", done)
        };
        *self.status_message.lock() = Some(loc.fallback.clone());
        *self.status_i18n.lock() = Some(loc);
        self.sync_steps_for_phase(
            TaskPhase::Extracting,
            Some((done, total)),
            Some(entry_name.to_owned()),
        );
    }

    /// Adds newly discovered expected byte size (when `expected_size` was unknown upfront).
    pub fn add_total_bytes(&self, bytes: u64) {
        if bytes > 0 {
            self.total_bytes.fetch_add(bytes, Ordering::Relaxed);
        }
    }

    /// Increments downloaded bytes (hot path: single atomic add, zero locking).
    pub fn add_downloaded_bytes(&self, bytes: u64) {
        if bytes > 0 {
            self.downloaded_bytes.fetch_add(bytes, Ordering::Relaxed);
        }
    }

    /// Marks one item completed (downloaded or skipped).
    pub fn inc_completed_item(&self) {
        self.completed_items.fetch_add(1, Ordering::Relaxed);
    }

    /// Marks one item failed.
    pub fn inc_failed_item(&self) {
        self.failed_items.fetch_add(1, Ordering::Relaxed);
    }

    fn sync_steps_for_phase(
        &self,
        phase: TaskPhase,
        units: Option<(u64, u64)>,
        detail: Option<String>,
    ) {
        let mut steps = self.steps.lock();
        if steps.is_empty() {
            return;
        }
        if let Some(target_idx) = steps.iter().position(|s| s.phase == phase) {
            self.current_step_index
                .store(target_idx as u64, Ordering::Relaxed);
            for (idx, step) in steps.iter_mut().enumerate() {
                if idx < target_idx {
                    if step.state != TaskStepState::Skipped {
                        step.state = TaskStepState::Completed;
                    }
                } else if idx == target_idx {
                    step.state = TaskStepState::Running;
                    if let Some((done, total)) = units {
                        step.completed_units = done;
                        step.total_units = total;
                    }
                    if detail.is_some() {
                        step.detail.clone_from(&detail);
                    }
                }
            }
        }
    }

    fn finalize_steps(&self, state: &TaskRunState) {
        let mut steps = self.steps.lock();
        if steps.is_empty() {
            return;
        }
        match state {
            TaskRunState::Completed => {
                for step in steps.iter_mut() {
                    if step.state != TaskStepState::Skipped {
                        step.state = TaskStepState::Completed;
                    }
                }
            }
            TaskRunState::Failed(msg) => {
                let cur = self.current_step_index.load(Ordering::Relaxed) as usize;
                if let Some(step) = steps.get_mut(cur) {
                    step.state = TaskStepState::Failed;
                    step.detail = Some(msg.clone());
                }
            }
            _ => {}
        }
    }

    /// Builds and dispatches a [`TaskProgressSnapshot`].
    pub fn emit(&self, state: TaskRunState) {
        if state.is_terminal() {
            self.finalize_steps(&state);
        }

        let stage = *self.stage.lock();
        let phase = match &state {
            TaskRunState::Queued => TaskPhase::Queued,
            TaskRunState::Completed => TaskPhase::Completed,
            TaskRunState::Cancelled => TaskPhase::Cancelled,
            TaskRunState::Failed(_) => TaskPhase::Failed,
            TaskRunState::Running | TaskRunState::Paused => stage.phase(),
        };

        let downloaded = self.downloaded_bytes.load(Ordering::Relaxed);
        let total = self.total_bytes.load(Ordering::Relaxed).max(downloaded);
        let completed_items = self.completed_items.load(Ordering::Relaxed);
        let failed_items = self.failed_items.load(Ordering::Relaxed);

        let steps_snapshot = {
            let mut steps = self.steps.lock();
            if let Some(dl_step) = steps.iter_mut().find(|s| s.phase == TaskPhase::Downloading) {
                dl_step.completed_units = completed_items;
                dl_step.total_units = self.total_items;
            }
            steps.clone()
        };

        let is_transferring = phase == TaskPhase::Downloading && !state.is_terminal();
        let speed_bps = if !is_transferring {
            0
        } else {
            let now = Instant::now();
            let mut last = self.last_sample.lock();
            let elapsed = now.saturating_duration_since(last.0).as_secs_f64();
            let delta = downloaded.saturating_sub(last.1);
            if elapsed >= 0.05 {
                last.0 = now;
                last.1 = downloaded;
                self.speed.lock().record(delta, elapsed)
            } else {
                self.speed.lock().current_bps()
            }
        };

        let eta_secs = if !is_transferring {
            None
        } else {
            estimate_eta_secs(downloaded, total, speed_bps)
        };

        let snapshot = TaskProgressSnapshot {
            task_id: self.task_id,
            instance_id: self.instance_id,
            title: self.title.clone(),
            title_i18n: self.title_i18n.clone(),
            task_kind: self.task_kind,
            resource_kind: self.resource_kind,
            phase,
            stage,
            current_step_index: self.current_step_index.load(Ordering::Relaxed) as u32,
            steps: steps_snapshot,
            status_message: self.status_message.lock().clone(),
            status_i18n: self.status_i18n.lock().clone(),
            completed_items,
            total_items: self.total_items,
            failed_items,
            downloaded_bytes: downloaded,
            total_bytes: total,
            speed_bytes_per_sec: speed_bps,
            eta_secs,
            active_file: self.active_file.lock().clone(),
            cancellable: !state.is_terminal(),
            state,
        };

        if let Some(cb) = &self.callback {
            cb(snapshot.clone());
        }
        if self.publish_events {
            self.events
                .publish(OreEvent::TaskProgress(Box::new(snapshot)));
        }
    }
}

impl ProgressTickerGuard {
    /// Stops the background ticker and emits a guaranteed terminal [`TaskProgressSnapshot`].
    pub async fn finish(mut self, final_state: TaskRunState) {
        self.stop_ticker().await;
        self.tracker.emit(final_state);
    }

    /// Stops the background ticker and flushes one final non-terminal snapshot so an
    /// outer [`TaskHandle`] always sees exact final item/byte counts before advancing steps.
    pub async fn stop_silently(mut self) {
        self.stop_ticker().await;
        self.tracker.emit(TaskRunState::Running);
    }

    async fn stop_ticker(&mut self) {
        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(());
        }
        if let Some(join) = self.join.take() {
            let _ = join.await;
        }
    }
}

impl Drop for ProgressTickerGuard {
    fn drop(&mut self) {
        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(());
        }
    }
}
