//! Pure step-state transitions, standalone snapshot upsertion, and download-plan step builders.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use ore_domain::{
    LocalizedText, ResourceKind, TaskKind, TaskPhase, TaskProgressSnapshot, TaskStage,
    TaskStepSnapshot, TaskStepState,
};
use ore_ports::DownloadPlan;
use parking_lot::RwLock;
use uuid::Uuid;

use super::ManagedTaskEntry;

pub(super) fn activate_step(
    snapshot: &mut TaskProgressSnapshot,
    step_idx: usize,
    stage: TaskStage,
    status_message: Option<String>,
    status_i18n: Option<LocalizedText>,
) {
    let stage_changed = snapshot.stage != stage || snapshot.current_step_index as usize != step_idx;
    snapshot.stage = stage;
    snapshot.phase = stage.phase();
    if status_message.is_some() || stage_changed {
        snapshot.status_message = status_message;
        snapshot.status_i18n = status_i18n;
    }
    if snapshot.phase != TaskPhase::Downloading {
        snapshot.speed_bytes_per_sec = 0;
        snapshot.eta_secs = None;
    }
    if step_idx < snapshot.steps.len() {
        snapshot.current_step_index = step_idx as u32;
        for (idx, step) in snapshot.steps.iter_mut().enumerate() {
            if idx < step_idx {
                if step.state != TaskStepState::Skipped && step.state != TaskStepState::Failed {
                    step.state = TaskStepState::Completed;
                    if step.total_units > 0 {
                        step.completed_units = step.total_units;
                    }
                }
            } else if idx == step_idx {
                step.state = TaskStepState::Running;
            }
        }
    }
}

pub(super) fn mark_all_steps_completed(steps: &mut [TaskStepSnapshot]) {
    for step in steps {
        if step.state != TaskStepState::Skipped {
            step.state = TaskStepState::Completed;
            if step.total_units > 0 {
                step.completed_units = step.total_units;
            }
        }
    }
}

pub(super) fn mark_current_step_failed(
    steps: &mut [TaskStepSnapshot],
    idx: usize,
    msg: String,
    detail_i18n: Option<LocalizedText>,
) {
    if let Some(step) = steps.get_mut(idx) {
        step.state = TaskStepState::Failed;
        step.detail = Some(msg);
        step.detail_i18n = detail_i18n;
    }
}

pub(super) fn upsert_external_snapshot(
    tasks: &RwLock<HashMap<Uuid, ManagedTaskEntry>>,
    seq_counter: &AtomicU64,
    snapshot: TaskProgressSnapshot,
) {
    let mut map = tasks.write();
    if let Some(entry) = map.get_mut(&snapshot.task_id) {
        if entry.managed_by_handle {
            return;
        }
        if snapshot.state.is_terminal() {
            entry.cancel = None;
        }
        entry.snapshot = snapshot;
    } else {
        let seq = seq_counter.fetch_add(1, Ordering::Relaxed);
        let original_title = snapshot.title.clone();
        let instance_id = snapshot.instance_id;
        let resource_kind = snapshot.resource_kind;
        let retry_stage = snapshot.stage;
        map.insert(
            snapshot.task_id,
            ManagedTaskEntry {
                seq,
                snapshot,
                cancel: None,
                managed_by_handle: false,
                failed_jobs: Vec::new(),
                original_title,
                instance_id,
                resource_kind,
                retry_stage,
            },
        );
    }
}

pub(super) fn infer_task_kind(resource_kind: ResourceKind) -> TaskKind {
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

pub(super) fn build_download_plan_steps(plan: &DownloadPlan) -> Vec<TaskStepSnapshot> {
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
        label_i18n: Some(LocalizedText::new("tasks.steps.download", "Download")),
        phase: TaskPhase::Downloading,
        state: TaskStepState::Pending,
        completed_units: 0,
        total_units: plan.total_jobs(),
        detail: None,
        detail_i18n: None,
    }];
    if has_checksums {
        steps.push(TaskStepSnapshot {
            id: "verify".to_owned(),
            label: "Verify".to_owned(),
            label_i18n: Some(LocalizedText::new("tasks.steps.verify", "Verify")),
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
            label_i18n: Some(LocalizedText::new("tasks.steps.extract", "Extract")),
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
