//! Local modpack archive import and third-party launcher migration pipelines (**L3**).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ore_domain::{
    CreateInstanceSpec, DetectedLauncherInstall, DownloadError, EditionInstanceConfig,
    ExternalCopyPlan, ExternalInstanceSummary, ExternalLauncherKind, ImportInstanceOutcome,
    ImportWarning, ImportWarningKind, InstanceStatus, LocalizedText, MarketContentKind, OreError,
    OreResult, PackExtractSpec, PackTransferError, ParsedLocalPack, PortableRemoteFile,
    ResourceKind, RestrictedModDownload, StorageError, TaskKind, TaskPhase, TaskStage,
    UpdateInstanceSpec, validate_artifact_filename,
};
use ore_event::OreEvent;
use ore_ports::{DownloadJob, DownloadPlan};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};
use uuid::Uuid;

use super::{ExternalInstanceImportRequest, LocalPackImportRequest, PackTransferService};
use crate::services::{TaskSpec, TaskStepSpec};

impl PackTransferService {
    /// Inspects a local modpack archive (`.pipack`, `.mrpack`, CurseForge, MultiMC, MCBBS)
    /// and annotates preflight warnings (such as missing CurseForge API key).
    pub async fn inspect_local_pack(&self, archive_path: &Path) -> OreResult<ParsedLocalPack> {
        let mut parsed = self.reader.inspect(archive_path).await?;
        let needs_cf_hydration = parsed
            .remote_files
            .iter()
            .any(|f| f.downloads.is_empty() && f.curseforge.is_some());
        if needs_cf_hydration && self.find_market("curseforge").is_none() {
            parsed.warnings.push(ImportWarning {
                kind: ImportWarningKind::CurseForgeApiKeyMissing,
                message: "This archive references CurseForge file IDs, but no CurseForge API key is configured. Remote CurseForge mods cannot be auto-downloaded.".to_owned(),
            });
        }
        Ok(parsed)
    }

    /// Creates a new instance from a local modpack archive and starts a tracked multi-stage
    /// background task (Extract overrides & `.pipack` theme -> Download remote files -> Deploy game core).
    pub async fn import_local_pack(
        &self,
        req: LocalPackImportRequest,
    ) -> OreResult<ImportInstanceOutcome> {
        let parsed = self.inspect_local_pack(&req.archive_path).await?;
        let cancel = CancellationToken::new();

        let (resolved_files, restricted_files, mut warnings) = self
            .resolve_remote_pack_files(&parsed.remote_files, cancel)
            .await?;
        warnings.extend(parsed.warnings.clone());

        if !restricted_files.is_empty() {
            warnings.push(ImportWarning {
                kind: ImportWarningKind::RestrictedThirdPartyMods,
                message: format!(
                    "{} mod(s) disabled third-party distribution and must be downloaded manually.",
                    restricted_files.len()
                ),
            });
        }

        let final_name = req
            .instance_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| parsed.name.clone());
        let folder_name = req
            .folder_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);

        let mut instance = self
            .instance_service
            .create(CreateInstanceSpec {
                name: final_name,
                folder_name,
                edition: parsed.edition,
                game_version: parsed.game_version.clone(),
                loader_kind: parsed.loader_kind,
                loader_version: parsed.loader_version.clone(),
                icon_ref: None,
            })
            .await?;

        // Apply edition-scoped recommended Java memory hints if provided by `.pipack` / MultiMC.
        if let Some(EditionInstanceConfig::Java(ref hints)) = parsed.edition_hints
            && (hints.memory_max_mb.is_some() || !hints.extra_jvm_args.is_empty())
        {
            let patch = UpdateInstanceSpec {
                memory_max_mb: hints.memory_max_mb.map(Some),
                extra_jvm_args: (!hints.extra_jvm_args.is_empty())
                    .then(|| hints.extra_jvm_args.clone()),
                ..UpdateInstanceSpec::default()
            };
            if let Ok(updated) = self.instance_service.update(instance.id, patch).await {
                instance = updated;
            }
        }

        let total_files = resolved_files.len() as u32 + parsed.override_file_count;
        let instance_dir = self.paths.instance_dir(&instance.slug);
        let instances_root = self.paths.instances_dir.clone();

        let handle = self.tasks.begin_task(
            TaskSpec::new_localized(
                LocalizedText::new(
                    "tasks.title.import_local_pack",
                    format!("Import Modpack: {}", instance.name),
                )
                .with_param("name", instance.name.clone()),
                TaskKind::InstallInstance,
                ResourceKind::Modpack,
                TaskStage::ExtractingArchive,
                vec![
                    TaskStepSpec::localized(
                        "extract",
                        "tasks.steps.modpack_extract",
                        "Extract Pack Files",
                        TaskPhase::Extracting,
                    ),
                    TaskStepSpec::localized(
                        "download",
                        "tasks.steps.modpack_download",
                        "Download Remote Mods",
                        TaskPhase::Downloading,
                    ),
                    TaskStepSpec::localized(
                        "deploy",
                        "tasks.steps.modpack_deploy",
                        "Deploy Game Core",
                        TaskPhase::Installing,
                    ),
                ],
            )
            .with_instance_id(instance.id),
        );
        let task_id = handle.task_id();

        let reader = self.reader.clone();
        let repo = self.instance_repo.clone();
        let instance_service = self.instance_service.clone();
        let downloader = self.downloads.downloader();
        let events = self.events.clone();
        let archive_path = req.archive_path;
        let extract_spec = PackExtractSpec {
            format: parsed.format,
            archive_root_prefix: parsed.archive_root_prefix,
            overrides_dir: parsed.overrides_dir,
            include_pipack_theme: req.include_pipack_theme,
        };
        let spawned_instance = instance.clone();
        let restricted_count = restricted_files.len();

        let _ = repo
            .update_status(spawned_instance.id, InstanceStatus::Installing)
            .await;
        events.publish(OreEvent::InstancesChanged);

        tokio::spawn(async move {
            let task_cancel = handle.cancel_token();
            let progress_cb = handle.bridge_unit_progress(0);

            handle.start_step_i18n(
                0,
                TaskStage::ExtractingArchive,
                LocalizedText::new(
                    "tasks.msg.modpack_extracting_overrides",
                    "Extracting modpack files and theme assets...",
                ),
            );

            let extract_res = reader
                .extract_payload(
                    &archive_path,
                    &extract_spec,
                    &instance_dir,
                    task_cancel.clone(),
                    Some(progress_cb),
                )
                .await;

            let extract_outcome = match extract_res {
                Ok(out) => out,
                Err(OreError::Cancelled) => {
                    let _ = instance_service
                        .fs_guard()
                        .remove_instance_dir_safely(&instances_root, &instance_dir)
                        .await;
                    let _ = repo.delete(spawned_instance.id).await;
                    events.publish(OreEvent::InstancesChanged);
                    handle.cancel();
                    return;
                }
                Err(err) => {
                    warn!(instance = %spawned_instance.name, error = %err, "Local modpack extraction failed");
                    let _ = repo
                        .update_status(spawned_instance.id, InstanceStatus::Broken)
                        .await;
                    events.publish(OreEvent::InstancesChanged);
                    handle.fail(err.to_string());
                    return;
                }
            };

            if extract_outcome.override_files_extracted == 0
                && extract_outcome.theme_files_extracted == 0
            {
                handle.skip_step_i18n(
                    0,
                    LocalizedText::new(
                        "tasks.msg.modpack_no_overrides",
                        "This modpack contains no override files",
                    ),
                );
            } else {
                let total_ext = extract_outcome.override_files_extracted
                    + extract_outcome.theme_files_extracted;
                handle.update_step_units_i18n(
                    0,
                    total_ext,
                    total_ext,
                    None,
                    LocalizedText::new(
                        "tasks.msg.modpack_extracted_overrides",
                        format!("Extracted {total_ext} file(s)"),
                    )
                    .with_param("count", total_ext),
                );
            }

            // Step 1: Download remote files if any.
            if resolved_files.is_empty() {
                handle.skip_step_i18n(
                    1,
                    LocalizedText::new(
                        "tasks.msg.modpack_no_external_files",
                        "This modpack has no remote files to download",
                    ),
                );
            } else {
                handle.start_step_i18n(
                    1,
                    TaskStage::DownloadingMods,
                    LocalizedText::new(
                        "tasks.msg.modpack_downloading_files",
                        format!("Downloading {} modpack file(s)...", resolved_files.len()),
                    )
                    .with_param("count", resolved_files.len()),
                );

                let jobs =
                    build_download_jobs(&spawned_instance.slug, &instance_dir, resolved_files);
                let total_jobs = jobs.len() as u64;
                let plan = DownloadPlan::new_localized(
                    LocalizedText::new(
                        "tasks.title.download_modpack_assets",
                        format!("Download Modpack Assets: {}", spawned_instance.name),
                    )
                    .with_param("name", spawned_instance.name.clone()),
                    ResourceKind::Modpack,
                )
                .with_instance_id(spawned_instance.id)
                .add_stage(TaskStage::DownloadingMods, jobs);

                let progress = handle.bridge_download_progress(1, None, None);
                let dl_res = downloader
                    .download_plan(plan, task_cancel.clone(), Some(progress))
                    .await;
                match dl_res {
                    Ok(report) if report.is_complete_success() => {}
                    Ok(report) => {
                        let summary = report
                            .failed_jobs
                            .iter()
                            .take(3)
                            .map(|f| format!("{}: {}", f.job.id, f.error))
                            .collect::<Vec<_>>()
                            .join("; ");
                        let err = OreError::Download(DownloadError::BatchPartialFailure {
                            total: total_jobs,
                            failed: report.failed_jobs.len() as u64,
                            summary,
                        });
                        let _ = repo
                            .update_status(spawned_instance.id, InstanceStatus::Broken)
                            .await;
                        events.publish(OreEvent::InstancesChanged);
                        handle.fail(err.to_string());
                        return;
                    }
                    Err(OreError::Cancelled) => {
                        let _ = instance_service
                            .fs_guard()
                            .remove_instance_dir_safely(&instances_root, &instance_dir)
                            .await;
                        let _ = repo.delete(spawned_instance.id).await;
                        events.publish(OreEvent::InstancesChanged);
                        handle.cancel();
                        return;
                    }
                    Err(err) => {
                        let _ = repo
                            .update_status(spawned_instance.id, InstanceStatus::Broken)
                            .await;
                        events.publish(OreEvent::InstancesChanged);
                        handle.fail(err.to_string());
                        return;
                    }
                }
            }

            // Step 2: Hand off to InstanceService::deploy for Minecraft core, loader & Java runtime.
            handle.start_step_i18n(
                2,
                TaskStage::InstallingModLoader,
                LocalizedText::new(
                    "tasks.msg.modpack_triggering_deploy",
                    "Starting game core and mod loader deployment...",
                ),
            );
            let _ = repo
                .update_status(spawned_instance.id, InstanceStatus::Draft)
                .await;
            events.publish(OreEvent::InstancesChanged);

            match instance_service.deploy(spawned_instance.id, true).await {
                Ok(deploy_task_id) => {
                    info!(
                        import_task = %task_id,
                        deploy_task = %deploy_task_id,
                        instance = %spawned_instance.name,
                        restricted_count,
                        "Local modpack imported; handed off to InstanceService::deploy"
                    );
                    handle.complete_i18n(LocalizedText::new(
                        "tasks.msg.modpack_ready",
                        "Modpack files ready; deploying game core",
                    ));
                }
                Err(err) => {
                    let _ = repo
                        .update_status(spawned_instance.id, InstanceStatus::Broken)
                        .await;
                    events.publish(OreEvent::InstancesChanged);
                    handle.fail(format!("Failed to trigger instance deployment: {err}"));
                }
            }
        });

        Ok(ImportInstanceOutcome {
            task_id,
            instance,
            total_files,
            restricted_files,
            warnings,
        })
    }

    /// Detects default installations of supported desktop third-party launchers.
    ///
    /// Deduplicates by normalized path so a single `.minecraft` folder is never reported twice.
    pub async fn detect_external_launchers(&self) -> Vec<DetectedLauncherInstall> {
        let mut results = Vec::new();
        let mut seen_paths = std::collections::HashSet::new();
        for adapter in &self.external_adapters {
            for install in adapter.detect_default_installs().await {
                let key = install
                    .root_path
                    .to_string_lossy()
                    .replace('\\', "/")
                    .trim_end_matches('/')
                    .to_ascii_lowercase();
                if seen_paths.insert(key) {
                    results.push(install);
                }
            }
        }
        results
    }

    /// Scans a specific external launcher directory (auto-detecting the launcher type if `kind` is `None`).
    pub async fn scan_external_launcher(
        &self,
        kind: Option<ExternalLauncherKind>,
        root_dir: &Path,
    ) -> OreResult<Vec<ExternalInstanceSummary>> {
        if let Some(k) = kind {
            let adapter = self.find_external_adapter(k).ok_or_else(|| {
                OreError::Validation(format!("External launcher adapter not registered: {k:?}"))
            })?;
            return adapter.scan_instances(root_dir).await;
        }

        for adapter in &self.external_adapters {
            if let Ok(list) = adapter.scan_instances(root_dir).await
                && !list.is_empty()
            {
                return Ok(list);
            }
        }

        Err(OreError::PackTransfer(
            PackTransferError::InvalidLauncherDirectory {
                path: root_dir.to_path_buf(),
                reason: "Could not detect any supported launcher instances in this folder."
                    .to_owned(),
            },
        ))
    }

    /// Migrates a single instance from an external launcher by read-only atomic copying followed
    /// by `InstanceService::deploy`.
    pub async fn import_external_instance(
        &self,
        req: ExternalInstanceImportRequest,
    ) -> OreResult<ImportInstanceOutcome> {
        let adapter = self
            .find_external_adapter(req.launcher_kind)
            .ok_or_else(|| {
                OreError::Validation(format!(
                    "External launcher adapter not registered: {:?}",
                    req.launcher_kind
                ))
            })?;
        let discovered = adapter.scan_instances(&req.root_path).await?;
        let source = discovered
            .into_iter()
            .find(|item| item.source_id == req.source_id)
            .ok_or_else(|| OreError::NotFound {
                entity: "external_instance",
                id: req.source_id.clone(),
            })?;

        let copy_plan = adapter.plan_copy(&source, &req.copy_options).await?;
        let mut warnings = Vec::new();
        if !source.is_version_isolated {
            warnings.push(ImportWarning {
                kind: ImportWarningKind::NonIsolatedSharedDirectory,
                message: "Source instance uses a shared .minecraft directory; only selected safe files will be copied.".to_owned(),
            });
        }

        let final_name = req
            .instance_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| source.name.clone());

        let mut instance = self
            .instance_service
            .create(CreateInstanceSpec {
                name: final_name,
                folder_name: None,
                edition: source.edition,
                game_version: source.game_version.clone(),
                loader_kind: source.loader_kind,
                loader_version: source.loader_version.clone(),
                icon_ref: None,
            })
            .await?;

        if let EditionInstanceConfig::Java(ref java_cfg) = source.edition_config
            && (java_cfg.memory_max_mb.is_some() || !java_cfg.extra_jvm_args.is_empty())
        {
            let patch = UpdateInstanceSpec {
                memory_max_mb: java_cfg.memory_max_mb.map(Some),
                extra_jvm_args: (!java_cfg.extra_jvm_args.is_empty())
                    .then(|| java_cfg.extra_jvm_args.clone()),
                ..UpdateInstanceSpec::default()
            };
            if let Ok(updated) = self.instance_service.update(instance.id, patch).await {
                instance = updated;
            }
        }

        let total_files = copy_plan.files.len() as u32;
        let instance_dir = self.paths.instance_dir(&instance.slug);
        let instances_root = self.paths.instances_dir.clone();

        let handle = self.tasks.begin_task(
            TaskSpec::new_localized(
                LocalizedText::new(
                    "tasks.title.import_external_instance",
                    format!("Import Instance: {}", instance.name),
                )
                .with_param("name", instance.name.clone()),
                TaskKind::InstallInstance,
                ResourceKind::Modpack,
                TaskStage::ExtractingArchive,
                vec![
                    TaskStepSpec::localized(
                        "copy",
                        "tasks.steps.import_copy_files",
                        "Copy Instance Files",
                        TaskPhase::Extracting,
                    ),
                    TaskStepSpec::localized(
                        "deploy",
                        "tasks.steps.modpack_deploy",
                        "Deploy Game Core",
                        TaskPhase::Installing,
                    ),
                ],
            )
            .with_instance_id(instance.id),
        );
        let task_id = handle.task_id();

        let repo = self.instance_repo.clone();
        let instance_service = self.instance_service.clone();
        let events = self.events.clone();
        let spawned_instance = instance.clone();

        let _ = repo
            .update_status(spawned_instance.id, InstanceStatus::Installing)
            .await;
        events.publish(OreEvent::InstancesChanged);

        tokio::spawn(async move {
            let task_cancel = handle.cancel_token();
            let copy_res =
                execute_copy_plan_atomic(&copy_plan, &instance_dir, &handle, &task_cancel).await;
            match copy_res {
                Ok(()) => {
                    handle.start_step_i18n(
                        1,
                        TaskStage::InstallingModLoader,
                        LocalizedText::new(
                            "tasks.msg.modpack_triggering_deploy",
                            "Starting game core and mod loader deployment...",
                        ),
                    );
                    let _ = repo
                        .update_status(spawned_instance.id, InstanceStatus::Draft)
                        .await;
                    events.publish(OreEvent::InstancesChanged);

                    match instance_service.deploy(spawned_instance.id, true).await {
                        Ok(_) => {
                            handle.complete_i18n(LocalizedText::new(
                                "tasks.msg.import_ready",
                                "Instance files copied; deploying game core",
                            ));
                        }
                        Err(err) => {
                            let _ = repo
                                .update_status(spawned_instance.id, InstanceStatus::Broken)
                                .await;
                            events.publish(OreEvent::InstancesChanged);
                            handle.fail(format!("Failed to trigger deployment: {err}"));
                        }
                    }
                }
                Err(OreError::Cancelled) => {
                    let _ = instance_service
                        .fs_guard()
                        .remove_instance_dir_safely(&instances_root, &instance_dir)
                        .await;
                    let _ = repo.delete(spawned_instance.id).await;
                    events.publish(OreEvent::InstancesChanged);
                    handle.cancel();
                }
                Err(err) => {
                    let _ = repo
                        .update_status(spawned_instance.id, InstanceStatus::Broken)
                        .await;
                    events.publish(OreEvent::InstancesChanged);
                    handle.fail(err.to_string());
                }
            }
        });

        Ok(ImportInstanceOutcome {
            task_id,
            instance,
            total_files,
            restricted_files: Vec::new(),
            warnings,
        })
    }

    async fn resolve_remote_pack_files(
        &self,
        raw_files: &[PortableRemoteFile],
        cancel: CancellationToken,
    ) -> OreResult<(
        Vec<PortableRemoteFile>,
        Vec<RestrictedModDownload>,
        Vec<ImportWarning>,
    )> {
        let mut ready = Vec::new();
        let mut needs_cf = Vec::new();
        let mut restricted = Vec::new();
        let warnings = Vec::new();

        for file in raw_files {
            if !file.required {
                continue;
            }
            if !file.downloads.is_empty() {
                ready.push(file.clone());
            } else if let Some(cf) = file.curseforge {
                needs_cf.push((file.clone(), cf));
            }
        }

        if !needs_cf.is_empty() {
            if let Some(cf_market) = self.find_market("curseforge") {
                let ids: Vec<u64> = needs_cf.iter().map(|(_, cf)| cf.file_id).collect();
                let resolved_map = cf_market.get_files_batch(&ids, cancel).await?;
                for (orig, cf) in needs_cf {
                    let Some(info) = resolved_map.get(&cf.file_id) else {
                        restricted.push(RestrictedModDownload {
                            project_id: cf.project_id.to_string(),
                            file_id: cf.file_id.to_string(),
                            file_name: None,
                            webpage_url: format!(
                                "https://www.curseforge.com/projects/{}/files/{}",
                                cf.project_id, cf.file_id
                            ),
                        });
                        continue;
                    };
                    if info.file.url.trim().is_empty() {
                        restricted.push(RestrictedModDownload {
                            project_id: cf.project_id.to_string(),
                            file_id: cf.file_id.to_string(),
                            file_name: Some(info.file.filename.clone()),
                            webpage_url: info.file.fallback_webpage_url.clone().unwrap_or_else(
                                || {
                                    format!(
                                        "https://www.curseforge.com/projects/{}/files/{}",
                                        cf.project_id, cf.file_id
                                    )
                                },
                            ),
                        });
                        continue;
                    }
                    let Ok(safe_name) = validate_artifact_filename(&info.file.filename) else {
                        continue;
                    };
                    let subdir = match info.content_kind {
                        MarketContentKind::ResourcePack => "resourcepacks",
                        MarketContentKind::Shader => "shaderpacks",
                        _ => "mods",
                    };
                    ready.push(PortableRemoteFile {
                        relative_path: PathBuf::from(subdir).join(safe_name),
                        downloads: vec![info.file.url.clone()],
                        file_size: info.file.size,
                        sha1: info.file.sha1.clone().or(orig.sha1),
                        sha512: info.file.sha512.clone().or(orig.sha512),
                        curseforge: Some(cf),
                        required: true,
                    });
                }
            } else {
                for (_, cf) in needs_cf {
                    restricted.push(RestrictedModDownload {
                        project_id: cf.project_id.to_string(),
                        file_id: cf.file_id.to_string(),
                        file_name: None,
                        webpage_url: format!(
                            "https://www.curseforge.com/projects/{}/files/{}",
                            cf.project_id, cf.file_id
                        ),
                    });
                }
            }
        }

        Ok((ready, restricted, warnings))
    }
}

fn build_download_jobs(
    slug: &str,
    instance_dir: &Path,
    files: Vec<PortableRemoteFile>,
) -> Vec<DownloadJob> {
    let mut jobs = Vec::with_capacity(files.len());
    for entry in files {
        let Some((primary_url, fallbacks)) = entry.downloads.split_first() else {
            continue;
        };
        let dest = instance_dir.join(&entry.relative_path);
        let rel_label = entry.relative_path.to_string_lossy().into_owned();
        let lower = rel_label.replace('\\', "/").to_ascii_lowercase();
        let kind = if lower.starts_with("mods/") {
            ResourceKind::Mod
        } else if lower.starts_with("shaderpacks/") {
            ResourceKind::ShaderPack
        } else if lower.starts_with("resourcepacks/") {
            ResourceKind::ResourcePack
        } else {
            ResourceKind::Modpack
        };
        let mut job = DownloadJob::new(
            format!("import:{slug}:{rel_label}"),
            kind,
            primary_url.clone(),
            dest,
        );
        if !fallbacks.is_empty() {
            job.fallback_urls = fallbacks.to_vec();
        }
        if entry.file_size > 0 {
            job = job.with_size(entry.file_size);
        }
        if let Some(sha512) = entry.sha512 {
            job = job.with_sha512(sha512);
        }
        if let Some(sha1) = entry.sha1 {
            job = job.with_sha1(sha1);
        }
        jobs.push(job);
    }
    jobs
}

async fn execute_copy_plan_atomic(
    plan: &ExternalCopyPlan,
    instance_dir: &Path,
    handle: &crate::services::TaskHandle,
    cancel: &CancellationToken,
) -> OreResult<()> {
    tokio::fs::create_dir_all(instance_dir)
        .await
        .map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: instance_dir.to_path_buf(),
                message: err.to_string(),
            })
        })?;

    if plan.files.is_empty() {
        handle.skip_step_i18n(
            0,
            LocalizedText::new(
                "tasks.msg.import_no_files",
                "No user files selected to copy",
            ),
        );
        return Ok(());
    }

    handle.start_step_i18n(
        0,
        TaskStage::ExtractingArchive,
        LocalizedText::new(
            "tasks.msg.import_copying_files",
            format!("Copying {} file(s)...", plan.files.len()),
        )
        .with_param("count", plan.files.len()),
    );

    let total = plan.files.len() as u64;
    let completed = Arc::new(AtomicU64::new(0));
    let sem = Arc::new(Semaphore::new(6));
    let progress_cb = handle.bridge_unit_progress(0);
    let mut join_set = tokio::task::JoinSet::new();

    for spec in plan.files.clone() {
        if cancel.is_cancelled() {
            return Err(OreError::Cancelled);
        }
        let permit = sem
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| OreError::Cancelled)?;
        let dest = instance_dir.join(&spec.relative_dest);
        let cancel_clone = cancel.clone();
        let completed_clone = completed.clone();
        let cb_clone = progress_cb.clone();
        let rel_label = spec.relative_dest.to_string_lossy().into_owned();

        join_set.spawn(async move {
            let _permit = permit;
            if cancel_clone.is_cancelled() {
                return Err(OreError::Cancelled);
            }
            if let Some(parent) = dest.parent() {
                tokio::fs::create_dir_all(parent).await.map_err(|err| {
                    OreError::Storage(StorageError::Io {
                        path: parent.to_path_buf(),
                        message: err.to_string(),
                    })
                })?;
            }
            let tmp = dest.with_file_name(format!(
                "{}.part.{}",
                dest.file_name().and_then(|s| s.to_str()).unwrap_or("file"),
                Uuid::new_v4()
            ));
            if let Err(err) = tokio::fs::copy(&spec.source_path, &tmp).await {
                let _ = tokio::fs::remove_file(&tmp).await;
                return Err(OreError::Storage(StorageError::Io {
                    path: spec.source_path,
                    message: err.to_string(),
                }));
            }
            if let Err(err) = tokio::fs::rename(&tmp, &dest).await {
                let _ = tokio::fs::remove_file(&tmp).await;
                return Err(OreError::Storage(StorageError::Io {
                    path: dest,
                    message: err.to_string(),
                }));
            }
            let done = completed_clone.fetch_add(1, Ordering::Relaxed) + 1;
            cb_clone(done, total, &rel_label);
            Ok(())
        });
    }

    while let Some(res) = join_set.join_next().await {
        match res {
            Ok(Ok(())) => {}
            Ok(Err(err)) => {
                join_set.abort_all();
                return Err(err);
            }
            Err(join_err) => {
                join_set.abort_all();
                return Err(OreError::Storage(StorageError::Io {
                    path: instance_dir.to_path_buf(),
                    message: format!("copy worker panicked: {join_err}"),
                }));
            }
        }
    }

    Ok(())
}
