//! Instance deployment, integrity verification, cancellation rollback, and crash recovery.

use std::collections::HashMap;
use std::sync::Arc;

use ore_domain::{
    EditionInstanceConfig, Instance, InstanceStatus, ModLoaderKind, OreError, OreResult,
    ResourceKind, TaskKind, TaskPhase, TaskStage,
};
use ore_edition_java::{
    cleanup_incomplete_version_dir, instance_has_preserved_user_data, remove_instance_dir_safely,
};
use ore_event::{EventBus, OreEvent};
use ore_ports::{EditionRuntime, InstanceReadinessReport, InstanceRepository, java_profile_id};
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
                if instance_has_preserved_user_data(&instance_dir).await {
                    self.repo
                        .update_status(inst.id, InstanceStatus::Broken)
                        .await?;
                } else {
                    let _ =
                        remove_instance_dir_safely(&self.paths.instances_dir, &instance_dir).await;
                    let profile_id = java_profile_id(
                        &inst.game_version,
                        inst.loader_kind,
                        inst.loader_version.as_deref(),
                    );
                    let _ =
                        cleanup_incomplete_version_dir(&self.paths.versions_dir, &profile_id).await;
                    if profile_id != inst.game_version {
                        let _ = cleanup_incomplete_version_dir(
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
                "实例「{}」正在部署中，请等待当前任务完成",
                instance.name
            )));
        }
        if instance.status == InstanceStatus::Running {
            return Err(OreError::Validation(format!(
                "实例「{}」正在运行，无法同时修复或重部署",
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
        let title = if instance.status == InstanceStatus::Ready
            || instance.status == InstanceStatus::Broken
        {
            format!("修复并校验 {display_name}")
        } else {
            format!("部署 {display_name}")
        };
        let steps = if is_modded {
            vec![
                TaskStepSpec::new("metadata", "拉取清单", TaskPhase::Preparing),
                TaskStepSpec::new("core", "核心与依赖", TaskPhase::Downloading),
                TaskStepSpec::new("assets", "游戏资源", TaskPhase::Downloading),
                TaskStepSpec::new("loader", "引导器安装", TaskPhase::Installing),
                TaskStepSpec::new("deploy", "部署环境", TaskPhase::Extracting),
                TaskStepSpec::new("verify", "校验就绪", TaskPhase::Installing),
            ]
        } else {
            vec![
                TaskStepSpec::new("metadata", "拉取清单", TaskPhase::Preparing),
                TaskStepSpec::new("core", "核心与依赖", TaskPhase::Downloading),
                TaskStepSpec::new("assets", "游戏资源", TaskPhase::Downloading),
                TaskStepSpec::new("deploy", "部署环境", TaskPhase::Extracting),
                TaskStepSpec::new("verify", "校验就绪", TaskPhase::Installing),
            ]
        };
        let spec = TaskSpec::new(
            title,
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
    let _ = cleanup_incomplete_version_dir(&paths.versions_dir, &profile_id).await;
    if profile_id != instance.game_version {
        let _ = cleanup_incomplete_version_dir(&paths.versions_dir, &instance.game_version).await;
    }

    let should_remove_instance = previous_status == InstanceStatus::Draft
        || (previous_status == InstanceStatus::Broken
            && !instance_has_preserved_user_data(&instance_dir).await);

    if should_remove_instance {
        if let Err(err) = remove_instance_dir_safely(&paths.instances_dir, &instance_dir).await {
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
        handle.cancel_with_message("已取消部署，已安全移除未完成实例与临时文件");
    } else {
        let restore = if previous_status == InstanceStatus::Ready {
            InstanceStatus::Ready
        } else {
            InstanceStatus::Broken
        };
        let _ = repo.update_status(instance.id, restore).await;
        events.publish(OreEvent::InstancesChanged);
        handle.cancel_with_message("已取消修复并清理临时文件（原有实例与存档已保留）");
    }
}

#[allow(clippy::too_many_arguments)]
async fn execute_deploy_pipeline(
    instance: &Instance,
    previous_status: InstanceStatus,
    runtime: &dyn EditionRuntime,
    repo: &Arc<dyn InstanceRepository>,
    java: &Arc<JavaService>,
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
                handle.start_step(
                    deploy_step_idx,
                    TaskStage::ResolvingJava,
                    Some(format!("正在检查匹配的 Java {required_major} 运行时...")),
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
                        handle.complete(Some(format!(
                            "{display_summary} 已部署就绪（Java {required_major} 需手动配置）"
                        )));
                        return Ok(());
                    }
                }
            }

            handle.start_step(
                verify_step_idx,
                TaskStage::RegisteringRuntime,
                Some(format!("{display_summary} 部署完成")),
            );
            let _ = repo.update_status(instance.id, InstanceStatus::Ready).await;
            events.publish(OreEvent::InstancesChanged);
            handle.complete(Some(format!("{display_summary} 已部署就绪")));
            Ok(())
        }
        Err(OreError::Cancelled) => {
            handle_cancelled_deploy(instance, previous_status, repo, paths, events, handle).await;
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
