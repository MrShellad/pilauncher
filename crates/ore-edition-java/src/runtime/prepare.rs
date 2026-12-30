//! Multi-stage deployment pipeline for Java Edition instances (Vanilla, Fabric, Quilt,
//! NeoForge, and Forge): metadata -> core/assets download -> installer/processors ->
//! atomic profile commit -> natives & legacy assets -> verification & deployment stamp.

use std::path::Path;

use chrono::Utc;
use ore_domain::{
    DownloadError, EditionInstanceConfig, GameEdition, Instance, JavaError, LaunchError,
    LocalizedText, ModLoaderKind, OreError, OreResult, ResourceKind, StorageError, TaskKind,
    TaskPhase, TaskProgressSnapshot, TaskRunState, TaskStage, TaskStepSnapshot, TaskStepState,
};
use ore_ports::{DownloadPlan, JavaDeploymentPlan, ProgressCallback};
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};
use uuid::Uuid;

use crate::core::deploy::{
    DEPLOYMENT_STAMP_FILE, InstanceDeploymentStamp, cleanup_incomplete_version_dir,
    materialize_legacy_assets, scaffold_instance_dirs, verify_deployment_files, write_file_atomic,
};
use crate::core::natives::extract_natives_blocking;
use crate::core::processors::{
    ProcessorRunContext, extract_installer_entries_blocking, run_loader_processors,
};

use super::{JavaEditionRuntime, format_loader_display};

struct VersionCleanupGuard<'a> {
    versions_dir: &'a Path,
    profile_id: String,
    base_version: String,
    had_profile_json: bool,
    had_vanilla_json: bool,
}

impl VersionCleanupGuard<'_> {
    async fn rollback(&self) {
        if !self.had_profile_json {
            let _ = cleanup_incomplete_version_dir(self.versions_dir, &self.profile_id).await;
        }
        if !self.had_vanilla_json && self.base_version != self.profile_id {
            let _ = cleanup_incomplete_version_dir(self.versions_dir, &self.base_version).await;
        }
    }
}

pub(super) async fn prepare_instance_impl(
    rt: &JavaEditionRuntime,
    instance: &Instance,
    cancel: CancellationToken,
    on_progress: Option<ProgressCallback>,
) -> OreResult<()> {
    if instance.edition != GameEdition::Java {
        return Err(OreError::Validation(format!(
            "JavaEditionRuntime cannot prepare `{}` instance",
            instance.edition.as_str()
        )));
    }
    if cancel.is_cancelled() {
        return Err(OreError::Cancelled);
    }

    let instance_dir = rt.paths.instance_dir(&instance.slug);
    let natives_dir = rt.paths.instance_natives_dir(&instance.slug);
    let loader_label =
        format_loader_display(instance.loader_kind, instance.loader_version.as_deref());

    // Phase 1: Resolve Mojang + optional Mod Loader metadata into a deployment plan.
    emit_stage(
        &on_progress,
        instance,
        TaskPhase::Preparing,
        TaskStage::FetchingMetadata,
        if instance.loader_kind == ModLoaderKind::Vanilla {
            LocalizedText::new(
                "tasks.msg.resolving_vanilla_manifest",
                format!(
                    "Resolving official Minecraft {} manifest...",
                    instance.game_version
                ),
            )
            .with_param("version", instance.game_version.clone())
        } else {
            LocalizedText::new(
                "tasks.msg.resolving_modded_manifest",
                format!(
                    "Resolving Minecraft {} + {} manifest and loader metadata...",
                    instance.game_version, loader_label
                ),
            )
            .with_param("version", instance.game_version.clone())
            .with_param("loader", loader_label.clone())
        },
        None,
    );
    let mut plan = rt
        .metadata
        .resolve_deployment(
            &instance.game_version,
            instance.loader_kind,
            instance.loader_version.as_deref(),
            &instance_dir,
            false,
            cancel.clone(),
        )
        .await?;

    let had_profile_json = tokio::fs::try_exists(&plan.version_json_path)
        .await
        .unwrap_or(false);
    let had_vanilla_json = match &plan.vanilla_version_json_path {
        Some(p) => tokio::fs::try_exists(p).await.unwrap_or(false),
        None => had_profile_json,
    };
    let rollback_guard = VersionCleanupGuard {
        versions_dir: &rt.paths.versions_dir,
        profile_id: plan.profile_id.clone(),
        base_version: plan.version_id.clone(),
        had_profile_json,
        had_vanilla_json,
    };

    // Phase 2 & 3: Download Core (Client + Libraries + Loader tools) and shared Game Assets.
    if let Err(err) =
        download_plan_stage(rt, instance, &mut plan.core_plan, &cancel, &on_progress).await
    {
        rollback_guard.rollback().await;
        return Err(err);
    }
    if let Err(err) =
        download_plan_stage(rt, instance, &mut plan.assets_plan, &cancel, &on_progress).await
    {
        rollback_guard.rollback().await;
        return Err(err);
    }

    // Scaffold isolated instance folders before running processors / extracting natives.
    scaffold_instance_dirs(&instance_dir).await?;

    // Phase 3.5: Mod Loader Installer Extraction + Forge / NeoForge Processors.
    if let Err(err) = run_loader_install_stage(
        rt,
        instance,
        &plan,
        &instance_dir,
        &loader_label,
        &cancel,
        &on_progress,
    )
    .await
    {
        rollback_guard.rollback().await;
        return Err(err);
    }

    // Commit `<profile_id>.json`, base `<game_version>.json`, and asset index atomically.
    commit_metadata_files(&plan, had_vanilla_json).await?;

    // Phase 4: Extract legacy natives & materialize legacy virtual/resources assets.
    let extracted_natives =
        extract_natives_stage(instance, &plan, &natives_dir, &cancel, &on_progress).await?;
    let materialized_legacy = materialize_legacy_assets(&plan.legacy_assets, &cancel).await?;

    // Phase 5: Final integrity verification + atomic `.ore-deployed.json` stamp.
    verify_and_stamp_stage(
        instance,
        &plan,
        &instance_dir,
        &loader_label,
        extracted_natives,
        materialized_legacy,
        &on_progress,
    )
    .await
}

async fn download_plan_stage(
    rt: &JavaEditionRuntime,
    instance: &Instance,
    plan: &mut DownloadPlan,
    cancel: &CancellationToken,
    on_progress: &Option<ProgressCallback>,
) -> OreResult<()> {
    if cancel.is_cancelled() {
        return Err(OreError::Cancelled);
    }
    plan.options.instance_id = Some(instance.id);
    if plan.total_jobs() == 0 {
        return Ok(());
    }

    let report = rt
        .downloader
        .download_plan(plan.clone(), cancel.clone(), on_progress.clone())
        .await?;
    if !report.is_complete_success() {
        let sample = summarize_failures(&report.failed_jobs);
        return Err(OreError::Download(DownloadError::BatchPartialFailure {
            total: plan.total_jobs(),
            failed: report.failed_jobs.len() as u64,
            summary: sample,
        }));
    }
    if cancel.is_cancelled() {
        return Err(OreError::Cancelled);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn run_loader_install_stage(
    rt: &JavaEditionRuntime,
    instance: &Instance,
    plan: &JavaDeploymentPlan,
    instance_dir: &Path,
    loader_label: &str,
    cancel: &CancellationToken,
    on_progress: &Option<ProgressCallback>,
) -> OreResult<()> {
    if !plan.installer_extractions.is_empty() {
        emit_stage(
            on_progress,
            instance,
            TaskPhase::Installing,
            TaskStage::InstallingModLoader,
            LocalizedText::new(
                "tasks.msg.extracting_loader_installer",
                format!("Extracting embedded {loader_label} installer resources..."),
            )
            .with_param("loader", loader_label),
            None,
        );
        let specs = plan.installer_extractions.clone();
        let cancel_ext = cancel.clone();
        tokio::task::spawn_blocking(move || {
            extract_installer_entries_blocking(&specs, &cancel_ext)
        })
        .await
        .map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: rt.paths.libraries_dir.clone(),
                message: format!("installer extraction task failed: {err}"),
            })
        })??;
    }

    let has_client_processors = plan
        .loader_processors
        .iter()
        .any(|p| p.sides.is_empty() || p.sides.iter().any(|s| s == "client"));
    if !has_client_processors {
        return Ok(());
    }

    let java_override = match &instance.edition_config {
        EditionInstanceConfig::Java(cfg) => cfg.java_override_path.as_deref(),
        EditionInstanceConfig::Bedrock(_) => None,
    };
    let Some(ref resolver) = rt.java_resolver else {
        return Err(OreError::Java(JavaError::NoCompatibleRuntime {
            required_major: plan.required_java_major,
            arch: ore_domain::CpuArch::current().as_str().to_owned(),
        }));
    };

    emit_stage(
        on_progress,
        instance,
        TaskPhase::Preparing,
        TaskStage::ResolvingJava,
        LocalizedText::new(
            "tasks.msg.preparing_loader_java",
            format!(
                "Preparing Java {} runtime for {loader_label} installer processors...",
                plan.required_java_major
            ),
        )
        .with_param("loader", loader_label)
        .with_param("major", plan.required_java_major),
        None,
    );
    let java_rt = resolver
        .ensure_java_binary(
            plan.required_java_major,
            java_override,
            cancel.clone(),
            on_progress.clone(),
        )
        .await?;

    let proc_ctx = ProcessorRunContext {
        instance_id: instance.id,
        java_binary: &java_rt.path,
        libraries_dir: &rt.paths.libraries_dir,
        client_jar_path: &plan.client_jar_path,
        game_version: &plan.version_id,
        instance_dir,
        installer_jar_path: plan.installer_jar_path.as_deref(),
        base_data: &plan.processor_data,
        headless_runner: rt.headless_runner.as_ref(),
    };
    run_loader_processors(
        &proc_ctx,
        &plan.loader_processors,
        cancel,
        |done, total, tool_name| {
            if let Some(cb) = on_progress {
                let title_loc = LocalizedText::new(
                    "tasks.title.deploy_instance",
                    format!("Deploy {}", instance.name),
                )
                .with_param("name", instance.name.clone());
                let status_loc = LocalizedText::new(
                    "tasks.msg.running_loader_processor",
                    format!(
                        "Running {loader_label} installer processor ({done}/{total}) · {tool_name}"
                    ),
                )
                .with_param("loader", loader_label)
                .with_param("done", done)
                .with_param("total", total)
                .with_param("tool", tool_name);
                cb(TaskProgressSnapshot {
                    task_id: Uuid::nil(),
                    instance_id: Some(instance.id),
                    title: title_loc.fallback.clone(),
                    title_i18n: Some(title_loc),
                    task_kind: TaskKind::InstallInstance,
                    resource_kind: ResourceKind::ModLoader,
                    phase: TaskPhase::Installing,
                    stage: TaskStage::InstallingModLoader,
                    current_step_index: 0,
                    steps: vec![TaskStepSnapshot {
                        id: "loader".to_owned(),
                        label: "Mod Loader".to_owned(),
                        label_i18n: Some(LocalizedText::new("tasks.steps.loader", "Mod Loader")),
                        phase: TaskPhase::Installing,
                        state: TaskStepState::Running,
                        completed_units: done,
                        total_units: total,
                        detail: Some(tool_name.to_owned()),
                        detail_i18n: None,
                    }],
                    status_message: Some(status_loc.fallback.clone()),
                    status_i18n: Some(status_loc),
                    completed_items: done,
                    total_items: total,
                    failed_items: 0,
                    downloaded_bytes: 0,
                    total_bytes: 0,
                    speed_bytes_per_sec: 0,
                    eta_secs: None,
                    active_file: Some(tool_name.to_owned()),
                    cancellable: true,
                    state: TaskRunState::Running,
                });
            }
        },
    )
    .await?;

    Ok(())
}

async fn commit_metadata_files(plan: &JavaDeploymentPlan, had_vanilla_json: bool) -> OreResult<()> {
    if let (Some(v_path), Some(v_bytes)) = (
        &plan.vanilla_version_json_path,
        &plan.vanilla_version_json_bytes,
    ) && !had_vanilla_json
    {
        write_file_atomic(v_path, v_bytes).await?;
    }
    write_file_atomic(&plan.version_json_path, &plan.version_json_bytes).await?;
    if let (Some(idx_path), Some(idx_bytes)) = (&plan.asset_index_path, &plan.asset_index_bytes) {
        write_file_atomic(idx_path, idx_bytes).await?;
    }
    Ok(())
}

async fn extract_natives_stage(
    instance: &Instance,
    plan: &JavaDeploymentPlan,
    natives_dir: &Path,
    cancel: &CancellationToken,
    on_progress: &Option<ProgressCallback>,
) -> OreResult<u64> {
    emit_stage(
        on_progress,
        instance,
        TaskPhase::Extracting,
        TaskStage::ExtractingNatives,
        LocalizedText::new(
            "tasks.msg.scaffolding_instance",
            format!(
                "Initializing instance directory and runtime environment (instances/{})...",
                instance.slug
            ),
        )
        .with_param("slug", instance.slug.clone()),
        None,
    );

    if plan.native_extractions.is_empty() {
        return Ok(0);
    }

    let specs = plan.native_extractions.clone();
    let natives_target = natives_dir.to_path_buf();
    let cancel_extract = cancel.clone();
    let cb_extract = on_progress.clone();
    let inst_clone = instance.clone();
    tokio::task::spawn_blocking(move || {
        extract_natives_blocking(
            &specs,
            &natives_target,
            &cancel_extract,
            |done, total, entry| {
                if let Some(ref cb) = cb_extract {
                    let title_loc = LocalizedText::new(
                        "tasks.title.deploy_instance",
                        format!("Deploy {}", inst_clone.name),
                    )
                    .with_param("name", inst_clone.name.clone());
                    let status_loc = LocalizedText::new(
                        "tasks.msg.extracting_natives",
                        format!("Extracting native libraries ({done} / {total})"),
                    )
                    .with_param("done", done)
                    .with_param("total", total);
                    cb(TaskProgressSnapshot {
                        task_id: Uuid::nil(),
                        instance_id: Some(inst_clone.id),
                        title: title_loc.fallback.clone(),
                        title_i18n: Some(title_loc),
                        task_kind: TaskKind::InstallInstance,
                        resource_kind: ResourceKind::NativeLibrary,
                        phase: TaskPhase::Extracting,
                        stage: TaskStage::ExtractingNatives,
                        current_step_index: 0,
                        steps: vec![TaskStepSnapshot {
                            id: "extract_natives".to_owned(),
                            label: "Extract Natives".to_owned(),
                            label_i18n: Some(LocalizedText::new(
                                "tasks.steps.extract_natives",
                                "Extract Natives",
                            )),
                            phase: TaskPhase::Extracting,
                            state: TaskStepState::Running,
                            completed_units: done,
                            total_units: total,
                            detail: Some(entry.to_owned()),
                            detail_i18n: None,
                        }],
                        status_message: Some(status_loc.fallback.clone()),
                        status_i18n: Some(status_loc),
                        completed_items: done,
                        total_items: total,
                        failed_items: 0,
                        downloaded_bytes: 0,
                        total_bytes: 0,
                        speed_bytes_per_sec: 0,
                        eta_secs: None,
                        active_file: Some(entry.to_owned()),
                        cancellable: true,
                        state: TaskRunState::Running,
                    });
                }
            },
        )
    })
    .await
    .map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: natives_dir.to_path_buf(),
            message: format!("native extraction task failed: {err}"),
        })
    })?
}

#[allow(clippy::too_many_arguments)]
async fn verify_and_stamp_stage(
    instance: &Instance,
    plan: &JavaDeploymentPlan,
    instance_dir: &Path,
    loader_label: &str,
    extracted_natives: u64,
    materialized_legacy: u64,
    on_progress: &Option<ProgressCallback>,
) -> OreResult<()> {
    emit_stage(
        on_progress,
        instance,
        TaskPhase::Verifying,
        TaskStage::VerifyingIntegrity,
        LocalizedText::new(
            "tasks.msg.verifying_deployment",
            format!(
                "Verifying Minecraft {} ({loader_label}) deployment integrity...",
                instance.game_version
            ),
        )
        .with_param("version", instance.game_version.clone())
        .with_param("loader", loader_label),
        None,
    );
    let inst_verify = instance.clone();
    let plan_verify = plan.clone();
    let dir_verify = instance_dir.to_path_buf();
    let readiness = tokio::task::spawn_blocking(move || {
        verify_deployment_files(&inst_verify, &plan_verify, &dir_verify)
    })
    .await
    .map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: instance_dir.to_path_buf(),
            message: format!("deployment verification task failed: {err}"),
        })
    })?;

    if !readiness.is_ready {
        warn!(
            instance_id = %instance.id,
            profile = %plan.profile_id,
            missing = readiness.total_missing_files,
            "Post-deployment integrity check detected missing files"
        );
        return Err(OreError::Launch(LaunchError::MissingRequiredFiles {
            instance_id: instance.id,
            detail: format!(
                "{} file(s) missing after deployment ({})",
                readiness.total_missing_files,
                readiness.missing_files.join(", ")
            ),
        }));
    }

    let stamp = InstanceDeploymentStamp {
        profile_id: plan.profile_id.clone(),
        version_id: plan.version_id.clone(),
        loader_kind: plan.loader_kind,
        loader_version: plan.loader_version.clone(),
        asset_index_id: plan.asset_index_id.clone(),
        required_java_major: plan.required_java_major,
        extracted_natives_count: extracted_natives,
        materialized_legacy_assets: materialized_legacy,
        deployed_at: Utc::now(),
    };
    let stamp_bytes = serde_json::to_vec_pretty(&stamp).map_err(|err| {
        OreError::Storage(StorageError::Serialization {
            context: "instance_deployment_stamp",
            message: err.to_string(),
        })
    })?;
    write_file_atomic(&instance_dir.join(DEPLOYMENT_STAMP_FILE), &stamp_bytes).await?;

    info!(
        instance_id = %instance.id,
        slug = %instance.slug,
        profile = %plan.profile_id,
        version = %instance.game_version,
        loader = instance.loader_kind.as_str(),
        loader_version = ?plan.loader_version,
        libraries = readiness.libraries_total,
        assets = readiness.assets_total,
        natives = extracted_natives,
        "Minecraft Java instance deployed cleanly"
    );
    Ok(())
}

fn emit_stage(
    on_progress: &Option<ProgressCallback>,
    instance: &Instance,
    phase: TaskPhase,
    stage: TaskStage,
    status: LocalizedText,
    active_file: Option<String>,
) {
    if let Some(cb) = on_progress {
        let title_loc = LocalizedText::new(
            "tasks.title.deploy_instance",
            format!("Deploy {}", instance.name),
        )
        .with_param("name", instance.name.clone());
        cb(TaskProgressSnapshot {
            task_id: Uuid::nil(),
            instance_id: Some(instance.id),
            title: title_loc.fallback.clone(),
            title_i18n: Some(title_loc),
            task_kind: TaskKind::InstallInstance,
            resource_kind: if matches!(
                stage,
                TaskStage::DownloadingModLoader | TaskStage::InstallingModLoader
            ) {
                ResourceKind::ModLoader
            } else {
                ResourceKind::MinecraftClient
            },
            phase,
            stage,
            current_step_index: 0,
            steps: Vec::new(),
            status_message: Some(status.fallback.clone()),
            status_i18n: Some(status),
            completed_items: 0,
            total_items: 0,
            failed_items: 0,
            downloaded_bytes: 0,
            total_bytes: 0,
            speed_bytes_per_sec: 0,
            eta_secs: None,
            active_file,
            cancellable: true,
            state: TaskRunState::Running,
        });
    }
}

fn summarize_failures(items: &[ore_ports::FailedDownloadItem]) -> String {
    items
        .iter()
        .take(3)
        .map(|f| format!("{}: {}", f.job.id, f.error))
        .collect::<Vec<_>>()
        .join("; ")
}
