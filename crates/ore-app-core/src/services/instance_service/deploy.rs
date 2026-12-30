//! Instance deployment, integrity verification, cancellation rollback, and crash recovery.

use std::collections::HashMap;
use std::sync::Arc;

use ore_domain::{
    EditionInstanceConfig, Instance, InstanceStatus, LocalizedText, ModLoaderKind, OreError,
    OreResult, ResourceKind, TaskKind, TaskPhase, TaskStage,
};
use ore_event::{EventBus, OreEvent};
use ore_ports::{
    EditionRuntime, InstanceFilesystemGuard, InstanceReadinessReport, InstanceRepository,
    java_profile_id,
};
use parking_lot::RwLock;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};
use uuid::Uuid;

use crate::paths::AppPaths;
use crate::services::{JavaService, TaskHandle, TaskSpec, TaskStepSpec};

use super::InstanceService;

impl InstanceService {
    /// Recovers any orphaned `Installing` or `Running` rows left over from a previous abrupt exit.
    pub async fn recover_interrupted_installs(&self) -> OreResult<u32> {
        let instances = self.repo.list().await?;
        let mut recovered = 0_u32;
        for inst in instances {
            if inst.status == InstanceStatus::Installing {
                let instance_dir = self.paths.instance_dir(&inst.slug);
                if self
                    .fs_guard
                    .instance_has_preserved_user_data(&instance_dir)
                    .await
                {
                    self.repo
                        .update_status(inst.id, InstanceStatus::Broken)
                        .await?;
                } else {
                    let _ = self
                        .fs_guard
                        .remove_instance_dir_safely(&self.paths.instances_dir, &instance_dir)
                        .await;
                    let profile_id = java_profile_id(
                        &inst.game_version,
                        inst.loader_kind,
                        inst.loader_version.as_deref(),
                    );
                    let _ = self
                        .fs_guard
                        .cleanup_incomplete_version_dir(&self.paths.versions_dir, &profile_id)
                        .await;
                    if profile_id != inst.game_version {
                        let _ = self
                            .fs_guard
                            .cleanup_incomplete_version_dir(
                                &self.paths.versions_dir,
                                &inst.game_version,
                            )
                            .await;
                    }
                    let _ = self.repo.delete(inst.id).await;
                }
                recovered = recovered.saturating_add(1);
            } else if inst.status == InstanceStatus::Running {
                self.repo
                    .update_status(inst.id, InstanceStatus::Ready)
                    .await?;
                recovered = recovered.saturating_add(1);
            }
        }
        if recovered > 0 {
            self.events.publish(OreEvent::InstancesChanged);
        }
        Ok(recovered)
    }

    /// Starts an asynchronous background deployment (or repair) for `id` managed through
    /// [`crate::services::TaskService`], returning its `task_id` immediately.
    pub async fn deploy(&self, id: Uuid, auto_install_java: bool) -> OreResult<Uuid> {
        let (instance, runtime, previous_status) = self.begin_deploy_precheck(id).await?;
        let handle = self.begin_deploy_task(&instance);
        let task_id = handle.task_id();
        self.active_deploys.write().insert(instance.id, task_id);

        let repo = self.repo.clone();
        let java = self.java.clone();
        let fs_guard = self.fs_guard.clone();
        let paths = self.paths.clone();
        let events = self.events.clone();
        let active_deploys = self.active_deploys.clone();

        tokio::spawn(async move {
            let cancel = handle.cancel_token();
            let _ = execute_deploy_pipeline(
                &instance,
                previous_status,
                runtime.as_ref(),
                &repo,
                &java,
                fs_guard.as_ref(),
                &paths,
                &events,
                &active_deploys,
                handle,
                auto_install_java,
                cancel,
            )
            .await;
        });

        Ok(task_id)
    }

    /// Requests cancellation of an active deployment task for `instance_id`.
    pub fn cancel_deploy(&self, instance_id: Uuid) -> bool {
        let task_id = self.active_deploys.read().get(&instance_id).copied();
        if let Some(tid) = task_id {
            return self.tasks.cancel_task(tid);
        }
        false
    }

    /// Executes full instance deployment (or repair) and awaits completion, returning the final
    /// [`InstanceReadinessReport`] (ideal for `ore-cli` and integration tests).
    pub async fn deploy_and_wait(
        &self,
        id: Uuid,
        auto_install_java: bool,
        cancel: CancellationToken,
    ) -> OreResult<InstanceReadinessReport> {
        let (instance, runtime, previous_status) = self.begin_deploy_precheck(id).await?;
        let handle = self.begin_deploy_task(&instance);
        self.active_deploys
            .write()
            .insert(instance.id, handle.task_id());

        execute_deploy_pipeline(
            &instance,
            previous_status,
            runtime.as_ref(),
            &self.repo,
            &self.java,
            self.fs_guard.as_ref(),
            &self.paths,
            &self.events,
            &self.active_deploys,
            handle,
            auto_install_java,
            cancel,
        )
        .await?;

        self.verify(id).await
    }

    /// Verifies deployed game files, natives, and local Java runtime readiness for `id`
    /// without performing any network IO.
    pub async fn verify(&self, id: Uuid) -> OreResult<InstanceReadinessReport> {
        let instance = self.repo.get(id).await?.ok_or_else(|| OreError::NotFound {
            entity: "instance",
            id: id.to_string(),
        })?;
        let runtime = self.runtime_for(instance.edition)?;
        let mut report = runtime.verify_instance(&instance).await?;

        if let EditionInstanceConfig::Java(ref java_cfg) = instance.edition_config
            && let Some(rt) = self
                .java
                .resolve_local_for_major(
                    report.required_java_major,
                    java_cfg.java_override_path.as_deref(),
                )
                .await?
        {
            report.java_ready = true;
            report.resolved_java_path = Some(rt.path);
            report.resolved_java_version = Some(rt.full_version);
        }

        if !matches!(
            instance.status,
            InstanceStatus::Installing | InstanceStatus::Running
        ) {
            let next_status = if report.is_ready {
                Some(InstanceStatus::Ready)
            } else if instance.status == InstanceStatus::Ready {
                Some(InstanceStatus::Broken)
            } else {
                None
            };
            if let Some(status) = next_status
                && status != instance.status
            {
                self.repo.update_status(instance.id, status).await?;
                self.events.publish(OreEvent::InstancesChanged);
            }
        }

        Ok(report)
    }

    async fn begin_deploy_precheck(
        &self,
        id: Uuid,
    ) -> OreResult<(Instance, Arc<dyn EditionRuntime>, InstanceStatus)> {
        let instance = self.repo.get(id).await?.ok_or_else(|| OreError::NotFound {
            entity: "instance",
            id: id.to_string(),
        })?;
        if instance.status == InstanceStatus::Installing {
            return Err(OreError::Validation(format!(
                "Instance \"{}\" is currently deploying; please wait for the active task to finish.",
                instance.name
            )));
        }
        if instance.status == InstanceStatus::Running {
            return Err(OreError::Validation(format!(
                "Instance \"{}\" is currently running and cannot be repaired or redeployed.",
                instance.name
            )));
        }

        let runtime = self.runtime_for(instance.edition)?;
        let previous_status = instance.status;
        self.repo
            .update_status(instance.id, InstanceStatus::Installing)
            .await?;
        self.events.publish(OreEvent::InstancesChanged);
        Ok((instance, runtime, previous_status))
    }

    fn begin_deploy_task(&self, instance: &Instance) -> TaskHandle {
        let is_modded = instance.loader_kind != ModLoaderKind::Vanilla;
        let display_name = if instance.name.contains(&instance.game_version) {
            instance.name.clone()
        } else {
            format!("{} ({})", instance.name, instance.game_version)
        };
        let title_i18n = if instance.status == InstanceStatus::Ready
            || instance.status == InstanceStatus::Broken
        {
            LocalizedText::new(
                "tasks.title.repair_instance",
                format!("Repair & Verify {display_name}"),
            )
            .with_param("name", display_name)
        } else {
            LocalizedText::new(
                "tasks.title.deploy_instance",
                format!("Deploy {display_name}"),
            )
            .with_param("name", display_name)
        };
        let steps = if is_modded {
            vec![
                TaskStepSpec::localized(
                    "metadata",
                    "tasks.steps.metadata",
                    "Fetch Manifest",
                    TaskPhase::Preparing,
                ),
                TaskStepSpec::localized(
                    "core",
                    "tasks.steps.core",
                    "Core & Libraries",
                    TaskPhase::Downloading,
                ),
                TaskStepSpec::localized(
                    "assets",
                    "tasks.steps.assets",
                    "Game Assets",
                    TaskPhase::Downloading,
                ),
                TaskStepSpec::localized(
                    "loader",
                    "tasks.steps.loader",
                    "Mod Loader",
                    TaskPhase::Installing,
                ),
                TaskStepSpec::localized(
                    "deploy",
                    "tasks.steps.deploy",
                    "Deploy Env",
                    TaskPhase::Extracting,
                ),
                TaskStepSpec::localized(
                    "verify",
                    "tasks.steps.verify_ready",
                    "Verify Ready",
                    TaskPhase::Installing,
                ),
            ]
        } else {
            vec![
                TaskStepSpec::localized(
                    "metadata",
                    "tasks.steps.metadata",
                    "Fetch Manifest",
                    TaskPhase::Preparing,
                ),
                TaskStepSpec::localized(
                    "core",
                    "tasks.steps.core",
                    "Core & Libraries",
                    TaskPhase::Downloading,
                ),
                TaskStepSpec::localized(
                    "assets",
                    "tasks.steps.assets",
                    "Game Assets",
                    TaskPhase::Downloading,
                ),
                TaskStepSpec::localized(
                    "deploy",
                    "tasks.steps.deploy",
                    "Deploy Env",
                    TaskPhase::Extracting,
                ),
                TaskStepSpec::localized(
                    "verify",
                    "tasks.steps.verify_ready",
                    "Verify Ready",
                    TaskPhase::Installing,
                ),
            ]
        };
        let spec = TaskSpec::new_localized(
            title_i18n,
            TaskKind::InstallInstance,
            if is_modded {
                ResourceKind::ModLoader
            } else {
                ResourceKind::MinecraftClient
            },
            TaskStage::FetchingMetadata,
            steps,
        )
        .with_instance_id(instance.id);
        self.tasks.begin_task(spec)
    }
}

struct ActiveDeployGuard {
    active_deploys: Arc<RwLock<HashMap<Uuid, Uuid>>>,
    instance_id: Uuid,
}

impl Drop for ActiveDeployGuard {
    fn drop(&mut self) {
        self.active_deploys.write().remove(&self.instance_id);
    }
}

#[allow(clippy::too_many_arguments)]
async fn handle_cancelled_deploy(
    instance: &Instance,
    previous_status: InstanceStatus,
    repo: &Arc<dyn InstanceRepository>,
    fs_guard: &dyn InstanceFilesystemGuard,
    paths: &AppPaths,
    events: &EventBus,
    handle: TaskHandle,
) {
    let instance_dir = paths.instance_dir(&instance.slug);
    let profile_id = java_profile_id(
        &instance.game_version,
        instance.loader_kind,
        instance.loader_version.as_deref(),
    );
    let _ = fs_guard
        .cleanup_incomplete_version_dir(&paths.versions_dir, &profile_id)
        .await;
    if profile_id != instance.game_version {
        let _ = fs_guard
            .cleanup_incomplete_version_dir(&paths.versions_dir, &instance.game_version)
            .await;
    }

    let should_remove_instance = previous_status == InstanceStatus::Draft
        || (previous_status == InstanceStatus::Broken
            && !fs_guard
                .instance_has_preserved_user_data(&instance_dir)
                .await);

    if should_remove_instance {
        if let Err(err) = fs_guard
            .remove_instance_dir_safely(&paths.instances_dir, &instance_dir)
            .await
        {
            warn!(
                instance_id = %instance.id,
                slug = %instance.slug,
                %err,
                "Failed to remove cancelled instance directory"
            );
        }
        let _ = repo.delete(instance.id).await;
        events.publish(OreEvent::InstancesChanged);
        info!(
            instance_id = %instance.id,
            slug = %instance.slug,
            "Cancelled initial deployment and safely removed incomplete instance"
        );
        handle.cancel_with_i18n(LocalizedText::new(
            "tasks.msg.deploy_cancelled_removed",
            "Deployment cancelled; incomplete instance and temporary files removed",
        ));
    } else {
        let restore = if previous_status == InstanceStatus::Ready {
            InstanceStatus::Ready
        } else {
            InstanceStatus::Broken
        };
        let _ = repo.update_status(instance.id, restore).await;
        events.publish(OreEvent::InstancesChanged);
        handle.cancel_with_i18n(LocalizedText::new(
            "tasks.msg.repair_cancelled_preserved",
            "Repair cancelled and temporary files cleaned (instance and saves preserved)",
        ));
    }
}

#[allow(clippy::too_many_arguments)]
async fn execute_deploy_pipeline(
    instance: &Instance,
    previous_status: InstanceStatus,
    runtime: &dyn EditionRuntime,
    repo: &Arc<dyn InstanceRepository>,
    java: &Arc<JavaService>,
    fs_guard: &dyn InstanceFilesystemGuard,
    paths: &AppPaths,
    events: &EventBus,
    active_deploys: &Arc<RwLock<HashMap<Uuid, Uuid>>>,
    handle: TaskHandle,
    auto_install_java: bool,
    cancel: CancellationToken,
) -> OreResult<()> {
    let _active_guard = ActiveDeployGuard {
        active_deploys: active_deploys.clone(),
        instance_id: instance.id,
    };

    let is_modded = instance.loader_kind != ModLoaderKind::Vanilla;
    let deploy_step_idx = if is_modded { 4 } else { 3 };
    let verify_step_idx = if is_modded { 5 } else { 4 };
    let progress_cb = handle.bridge_stage_progress(Arc::new(move |stage, phase| {
        map_stage_to_step(is_modded, stage, phase)
    }));

    let prepare_res = runtime
        .prepare_instance(instance, cancel.clone(), Some(progress_cb.clone()))
        .await;

    let display_summary = format_instance_summary(instance);

    match prepare_res {
        Ok(()) => {
            if auto_install_java
                && let EditionInstanceConfig::Java(ref java_cfg) = instance.edition_config
            {
                let required_major = runtime
                    .verify_instance(instance)
                    .await
                    .map(|r| r.required_java_major)
                    .unwrap_or(21);
                handle.start_step_i18n(
                    deploy_step_idx,
                    TaskStage::ResolvingJava,
                    LocalizedText::new(
                        "tasks.msg.checking_java",
                        format!("Checking compatible Java {required_major} runtime..."),
                    )
                    .with_param("major", required_major),
                );
                match java
                    .ensure_for_major(
                        required_major,
                        java_cfg.java_override_path.as_deref(),
                        cancel.clone(),
                        Some(progress_cb),
                    )
                    .await
                {
                    Ok(rt) => {
                        info!(
                            instance_id = %instance.id,
                            java_version = %rt.full_version,
                            "Resolved Java runtime for deployed instance"
                        );
                    }
                    Err(OreError::Cancelled) => {
                        handle_cancelled_deploy(
                            instance,
                            previous_status,
                            repo,
                            fs_guard,
                            paths,
                            events,
                            handle,
                        )
                        .await;
                        return Err(OreError::Cancelled);
                    }
                    Err(err) => {
                        warn!(
                            instance_id = %instance.id,
                            err = %err,
                            "Minecraft files deployed, but automatic Java runtime setup failed"
                        );
                        let _ = repo.update_status(instance.id, InstanceStatus::Ready).await;
                        events.publish(OreEvent::InstancesChanged);
                        handle.complete_i18n(
                            LocalizedText::new(
                                "tasks.msg.deploy_ready_manual_java",
                                format!(
                                    "{display_summary} is ready (Java {required_major} requires manual setup)"
                                ),
                            )
                            .with_param("summary", display_summary.clone())
                            .with_param("major", required_major),
                        );
                        return Ok(());
                    }
                }
            }

            handle.start_step_i18n(
                verify_step_idx,
                TaskStage::RegisteringRuntime,
                LocalizedText::new(
                    "tasks.msg.deploy_completed",
                    format!("{display_summary} deployment completed"),
                )
                .with_param("summary", display_summary.clone()),
            );
            let _ = repo.update_status(instance.id, InstanceStatus::Ready).await;
            events.publish(OreEvent::InstancesChanged);
            handle.complete_i18n(
                LocalizedText::new(
                    "tasks.msg.deploy_ready",
                    format!("{display_summary} is ready"),
                )
                .with_param("summary", display_summary),
            );
            Ok(())
        }
        Err(OreError::Cancelled) => {
            handle_cancelled_deploy(
                instance,
                previous_status,
                repo,
                fs_guard,
                paths,
                events,
                handle,
            )
            .await;
            Err(OreError::Cancelled)
        }
        Err(err) => {
            let msg = err.to_string();
            warn!(instance_id = %instance.id, %err, "Instance deployment failed");
            let _ = repo
                .update_status(instance.id, InstanceStatus::Broken)
                .await;
            events.publish(OreEvent::InstancesChanged);
            handle.fail(msg);
            Err(err)
        }
    }
}

fn map_stage_to_step(is_modded: bool, stage: TaskStage, phase: TaskPhase) -> usize {
    if is_modded {
        match stage {
            TaskStage::FetchingMetadata => 0,
            TaskStage::DownloadingClient
            | TaskStage::DownloadingLibraries
            | TaskStage::DownloadingModLoader => 1,
            TaskStage::DownloadingAssets => 2,
            TaskStage::InstallingModLoader => 3,
            TaskStage::ExtractingNatives
            | TaskStage::ExtractingArchive
            | TaskStage::ResolvingJava
            | TaskStage::DownloadingJava => 4,
            TaskStage::VerifyingIntegrity | TaskStage::RegisteringRuntime => 5,
            _ => match phase {
                TaskPhase::Preparing => 0,
                TaskPhase::Downloading => 1,
                TaskPhase::Installing => 3,
                TaskPhase::Extracting => 4,
                _ => 5,
            },
        }
    } else {
        match stage {
            TaskStage::FetchingMetadata => 0,
            TaskStage::DownloadingClient | TaskStage::DownloadingLibraries => 1,
            TaskStage::DownloadingAssets => 2,
            TaskStage::ExtractingNatives
            | TaskStage::ExtractingArchive
            | TaskStage::ResolvingJava
            | TaskStage::DownloadingJava => 3,
            TaskStage::VerifyingIntegrity | TaskStage::RegisteringRuntime => 4,
            _ => match phase {
                TaskPhase::Preparing => 0,
                TaskPhase::Downloading => 1,
                TaskPhase::Extracting => 3,
                _ => 4,
            },
        }
    }
}

fn format_instance_summary(instance: &Instance) -> String {
    if instance.loader_kind == ModLoaderKind::Vanilla {
        return format!("Minecraft {}", instance.game_version);
    }
    match instance
        .loader_version
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(lv) => format!(
            "Minecraft {} ({} {})",
            instance.game_version,
            instance.loader_kind.as_str(),
            lv
        ),
        None => format!(
            "Minecraft {} ({})",
            instance.game_version,
            instance.loader_kind.as_str()
        ),
    }
}
