//! Multi-format modpack-to-instance installation orchestrator (**L3**).
//!
//! Supports both:
//! - **Modrinth `.mrpack`** (`modrinth.index.json` + `overrides/` + `client-overrides/`);
//! - **CurseForge `.zip`** (`manifest.json` + `POST /v1/mods/files` batch hydration + `overrides/`).
//!
//! End-to-end flow:
//! 1. Resolves the target modpack project & version from the active [`MarketplaceProvider`];
//! 2. Downloads & verifies the modpack archive into `<cache_dir>/modpacks/`;
//! 3. Auto-detects `.mrpack` vs CurseForge `.zip` manifest to discover exact Minecraft version,
//!    mod loader, and downloadable client files;
//! 4. Creates a brand-new Java instance immediately via [`InstanceService::create`];
//! 5. Runs a tracked multi-stage [`TaskService`] pipeline that extracts overrides safely,
//!    downloads all client files with checksum verification via [`ore_ports::Downloader`],
//!    and hands off cleanly to [`InstanceService::deploy`] so Minecraft core, mod loader,
//!    and Java runtime deploy automatically.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ore_domain::{
    CreateInstanceSpec, DownloadError, GameEdition, InstanceStatus, LocalizedText,
    MarketContentKind, ModLoaderKind, ModpackInstallOutcome, OreError, OreResult, ResourceKind,
    StorageError, TaskKind, TaskPhase, TaskStage, select_best_version, select_primary_file,
    validate_artifact_filename,
};
use ore_event::{EventBus, OreEvent};
use ore_ports::{
    DownloadJob, DownloadPlan, InstanceRepository, MarketplaceProvider, ModpackFormatAdapter,
};
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

use crate::paths::AppPaths;
use crate::services::{DownloadService, InstanceService, TaskService, TaskSpec, TaskStepSpec};

/// Context dependencies needed by [`install_modpack_as_instance`].
pub(super) struct ModpackInstallContext<'a> {
    pub provider: Arc<dyn MarketplaceProvider>,
    pub modpack_adapters: Vec<Arc<dyn ModpackFormatAdapter>>,
    pub instance_repo: Arc<dyn InstanceRepository>,
    pub instance_service: Arc<InstanceService>,
    pub downloads: Arc<DownloadService>,
    pub tasks: Arc<TaskService>,
    pub events: EventBus,
    pub paths: &'a AppPaths,
}

/// Request payload for installing a marketplace modpack as a brand-new instance.
pub(super) struct ModpackInstallRequest<'a> {
    pub project_id: &'a str,
    pub explicit_version_id: Option<&'a str>,
    pub instance_name: Option<&'a str>,
    pub folder_name: Option<&'a str>,
}

#[derive(Debug, Clone)]
struct UnifiedPackFileEntry {
    relative_path: PathBuf,
    downloads: Vec<String>,
    file_size: u64,
    sha1: Option<String>,
    sha512: Option<String>,
}

struct ParsedUnifiedModpack {
    adapter: Arc<dyn ModpackFormatAdapter>,
    overrides_dir: Option<String>,
    pack_name: String,
    game_version: String,
    loader_kind: ModLoaderKind,
    loader_version: Option<String>,
    client_files: Vec<UnifiedPackFileEntry>,
    restricted_links: Vec<String>,
}

/// Downloads and parses a `.mrpack` or CurseForge `.zip` modpack, creates a new instance with the
/// pack's exact Minecraft version and mod loader, and spawns a tracked background task to extract
/// overrides, download all client files, and deploy the Minecraft + loader runtime.
pub(super) async fn install_modpack_as_instance(
    ctx: ModpackInstallContext<'_>,
    req: ModpackInstallRequest<'_>,
) -> OreResult<ModpackInstallOutcome> {
    let cancel = CancellationToken::new();
    let detail = ctx
        .provider
        .get_project(req.project_id, cancel.clone())
        .await?;

    if detail.kind != MarketContentKind::Modpack {
        return Err(OreError::Validation(format!(
            "Project \"{}\" is not a modpack and cannot be created through the modpack wizard.",
            detail.title
        )));
    }

    let versions = ctx
        .provider
        .list_versions(&detail.id, &[], &[], cancel.clone())
        .await?;

    let chosen = if let Some(ver_id) = req
        .explicit_version_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        versions
            .iter()
            .find(|v| v.id == ver_id)
            .ok_or_else(|| OreError::NotFound {
                entity: "market_version",
                id: ver_id.to_owned(),
            })?
            .clone()
    } else {
        select_best_version(&versions, None, None, false)
            .ok_or_else(|| {
                OreError::Validation(format!(
                    "No downloadable version found for modpack \"{}\".",
                    detail.title
                ))
            })?
            .clone()
    };

    let primary_file = select_primary_file(&chosen).ok_or_else(|| {
        OreError::Validation(format!(
            "Modpack version {} does not contain a downloadable archive file.",
            chosen.version_number
        ))
    })?;
    if primary_file.url.trim().is_empty() {
        let link_hint = primary_file
            .fallback_webpage_url
            .as_deref()
            .map(|url| format!("Please download it manually from: {url}"))
            .unwrap_or_else(|| {
                "Please download it manually from the official platform website.".to_owned()
            });
        return Err(OreError::Validation(format!(
            "The author of modpack \"{}\" ({}) has disabled third-party downloads. {link_hint}",
            detail.title, chosen.version_number
        )));
    }
    let safe_archive_name = validate_artifact_filename(&primary_file.filename)?;
    let lower_name = safe_archive_name.to_ascii_lowercase();
    if !(lower_name.ends_with(".mrpack") || lower_name.ends_with(".zip")) {
        return Err(OreError::Validation(format!(
            "Unsupported modpack archive format (expected .mrpack or .zip): {safe_archive_name}"
        )));
    }

    let modpack_cache_dir = ctx.paths.cache_dir.join("modpacks");
    tokio::fs::create_dir_all(&modpack_cache_dir)
        .await
        .map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: modpack_cache_dir.clone(),
                message: err.to_string(),
            })
        })?;
    let archive_path = modpack_cache_dir.join(format!(
        "{}-{}-{}-{safe_archive_name}",
        ctx.provider.provider_id(),
        detail.id,
        chosen.id
    ));

    let mut archive_job = DownloadJob::new(
        format!("modpack:{}:{}", detail.slug, chosen.version_number),
        ResourceKind::Modpack,
        primary_file.url.clone(),
        archive_path.clone(),
    );
    if primary_file.size > 0 {
        archive_job = archive_job.with_size(primary_file.size);
    }
    if let Some(ref sha512) = primary_file.sha512
        && !sha512.trim().is_empty()
    {
        archive_job = archive_job.with_sha512(sha512.clone());
    }
    if let Some(ref sha1) = primary_file.sha1
        && !sha1.trim().is_empty()
    {
        archive_job = archive_job.with_sha1(sha1.clone());
    }

    let fetch_plan = DownloadPlan::new_localized(
        LocalizedText::new(
            "tasks.title.fetch_modpack",
            format!(
                "Fetch Modpack Manifest: {} ({})",
                detail.title, chosen.version_number
            ),
        )
        .with_param("title", detail.title.clone())
        .with_param("version", chosen.version_number.clone()),
        ResourceKind::Modpack,
    )
    .add_stage(TaskStage::DownloadingResources, vec![archive_job]);

    let fetch_report = ctx
        .downloads
        .downloader()
        .download_plan(fetch_plan, cancel.clone(), None)
        .await?;
    ensure_complete_download(&fetch_report, 1)?;

    let parsed = parse_modpack_archive(
        &archive_path,
        &ctx.modpack_adapters,
        ctx.provider.as_ref(),
        cancel.clone(),
    )
    .await?;

    if !parsed.restricted_links.is_empty() {
        warn!(
            pack = %detail.title,
            restricted_count = parsed.restricted_links.len(),
            sample_links = ?parsed.restricted_links.iter().take(5).collect::<Vec<_>>(),
            "Some CurseForge modpack entries disabled third-party distribution and must be downloaded manually"
        );
    }

    let final_name = req
        .instance_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            if !detail.title.trim().is_empty() {
                detail.title.clone()
            } else if !parsed.pack_name.is_empty() {
                parsed.pack_name.clone()
            } else {
                format!("Minecraft {}", parsed.game_version)
            }
        });

    let folder_name = req
        .folder_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    let instance = ctx
        .instance_service
        .create(CreateInstanceSpec {
            name: final_name,
            folder_name,
            edition: GameEdition::Java,
            game_version: parsed.game_version.clone(),
            loader_kind: parsed.loader_kind,
            loader_version: parsed.loader_version.clone(),
            icon_ref: detail.icon_url.clone(),
        })
        .await?;

    let total_files = parsed.client_files.len() as u32;
    let instance_dir = ctx.paths.instance_dir(&instance.slug);
    let instances_root = ctx.paths.instances_dir.clone();

    let handle = ctx.tasks.begin_task(
        TaskSpec::new_localized(
            LocalizedText::new(
                "tasks.title.install_modpack",
                format!(
                    "Install Modpack: {} ({})",
                    instance.name, chosen.version_number
                ),
            )
            .with_param("name", instance.name.clone())
            .with_param("version", chosen.version_number.clone()),
            TaskKind::InstallInstance,
            ResourceKind::Modpack,
            TaskStage::ExtractingArchive,
            vec![
                TaskStepSpec::localized(
                    "extract",
                    "tasks.steps.modpack_extract",
                    "Extract Overrides",
                    TaskPhase::Extracting,
                ),
                TaskStepSpec::localized(
                    "download",
                    "tasks.steps.modpack_download",
                    "Download Pack Files",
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

    let repo = ctx.instance_repo;
    let instance_service = ctx.instance_service;
    let downloader = ctx.downloads.downloader();
    let events = ctx.events;
    let client_files = parsed.client_files;
    let adapter = parsed.adapter;
    let overrides_dir = parsed.overrides_dir;
    let restricted_count = parsed.restricted_links.len();
    let spawned_instance = instance.clone();
    let pack_title = detail.title.clone();
    let pack_version = chosen.version_number.clone();

    let _ = repo
        .update_status(spawned_instance.id, InstanceStatus::Installing)
        .await;
    events.publish(OreEvent::InstancesChanged);

    tokio::spawn(async move {
        let task_cancel = handle.cancel_token();
        let pipeline_result = run_modpack_install_pipeline(
            &spawned_instance,
            &archive_path,
            adapter,
            overrides_dir,
            &instance_dir,
            client_files,
            downloader,
            &handle,
            &task_cancel,
        )
        .await;

        match pipeline_result {
            Ok(()) => {
                handle.start_step_i18n(
                    2,
                    TaskStage::InstallingModLoader,
                    LocalizedText::new(
                        "tasks.msg.modpack_triggering_deploy",
                        "Starting game core and mod loader deployment...",
                    ),
                );
                // Transition back to Draft momentarily so `InstanceService::deploy` owns the
                // runtime deployment lifecycle cleanly (`Installing -> Ready`).
                let _ = repo
                    .update_status(spawned_instance.id, InstanceStatus::Draft)
                    .await;
                events.publish(OreEvent::InstancesChanged);

                match instance_service.deploy(spawned_instance.id, true).await {
                    Ok(deploy_task_id) => {
                        info!(
                            modpack_task = %task_id,
                            deploy_task = %deploy_task_id,
                            instance = %spawned_instance.name,
                            pack = %pack_title,
                            version = %pack_version,
                            restricted_count,
                            "Modpack assets installed; handed off to InstanceService::deploy"
                        );
                        let done_loc = if restricted_count > 0 {
                            LocalizedText::new(
                                "tasks.msg.modpack_ready_restricted",
                                format!(
                                    "Modpack ready ({restricted_count} third-party restricted mod(s) must be downloaded manually from CurseForge); deploying game core"
                                ),
                            )
                            .with_param("count", restricted_count)
                        } else {
                            LocalizedText::new(
                                "tasks.msg.modpack_ready",
                                "Modpack files ready; deploying game core",
                            )
                        };
                        handle.complete_i18n(done_loc);
                    }
                    Err(err) => {
                        warn!(
                            instance = %spawned_instance.name,
                            error = %err,
                            "Modpack files extracted, but triggering InstanceService::deploy failed"
                        );
                        let _ = repo
                            .update_status(spawned_instance.id, InstanceStatus::Broken)
                            .await;
                        events.publish(OreEvent::InstancesChanged);
                        handle.fail(format!("Failed to trigger instance deployment: {err}"));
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
                warn!(
                    instance = %spawned_instance.name,
                    pack = %pack_title,
                    error = %err,
                    "Modpack installation pipeline failed"
                );
                let _ = repo
                    .update_status(spawned_instance.id, InstanceStatus::Broken)
                    .await;
                events.publish(OreEvent::InstancesChanged);
                handle.fail(err.to_string());
            }
        }
    });

    Ok(ModpackInstallOutcome {
        task_id,
        instance,
        project_id: detail.id,
        project_title: detail.title,
        version_id: chosen.id,
        version_number: chosen.version_number,
        total_files,
    })
}

async fn parse_modpack_archive(
    archive_path: &Path,
    adapters: &[Arc<dyn ModpackFormatAdapter>],
    provider: &dyn MarketplaceProvider,
    cancel: CancellationToken,
) -> OreResult<ParsedUnifiedModpack> {
    let detect_path = archive_path.to_path_buf();
    let adapters_owned = adapters.to_vec();
    let (adapter, manifest) = tokio::task::spawn_blocking(move || {
        let matched = adapters_owned
            .into_iter()
            .find(|adapter| adapter.matches_archive(&detect_path))
            .ok_or_else(|| {
                OreError::Validation(
                    "Modpack archive does not match any registered modpack format adapter."
                        .to_owned(),
                )
            })?;
        let parsed = matched.parse_archive(&detect_path)?;
        Ok::<_, OreError>((matched, parsed))
    })
    .await
    .map_err(|err| OreError::Validation(format!("Modpack parsing task failed: {err}")))??;

    let mut client_files: Vec<UnifiedPackFileEntry> = manifest
        .direct_files
        .into_iter()
        .map(|entry| UnifiedPackFileEntry {
            relative_path: entry.relative_path,
            downloads: entry.downloads,
            file_size: entry.file_size,
            sha1: entry.sha1,
            sha512: entry.sha512,
        })
        .collect();
    let mut restricted_links = Vec::new();

    if !manifest.deferred_files.is_empty() {
        let file_ids: Vec<u64> = manifest
            .deferred_files
            .iter()
            .filter(|f| f.required)
            .map(|f| f.file_id)
            .collect();
        let resolved_map = provider.get_files_batch(&file_ids, cancel).await?;

        for fref in &manifest.deferred_files {
            if !fref.required {
                continue;
            }
            let Some(info) = resolved_map.get(&fref.file_id) else {
                restricted_links.push(format!(
                    "https://www.curseforge.com/projects/{}/files/{}",
                    fref.project_id, fref.file_id
                ));
                continue;
            };
            if info.file.url.trim().is_empty() {
                let link = info.file.fallback_webpage_url.clone().unwrap_or_else(|| {
                    format!(
                        "https://www.curseforge.com/projects/{}/files/{}",
                        fref.project_id, fref.file_id
                    )
                });
                restricted_links.push(link);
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
            client_files.push(UnifiedPackFileEntry {
                relative_path: PathBuf::from(subdir).join(safe_name),
                downloads: vec![info.file.url.clone()],
                file_size: info.file.size,
                sha1: info.file.sha1.clone(),
                sha512: info.file.sha512.clone(),
            });
        }
    }

    Ok(ParsedUnifiedModpack {
        adapter,
        overrides_dir: manifest.overrides_dir,
        pack_name: manifest.name,
        game_version: manifest.game_version,
        loader_kind: manifest.loader_kind,
        loader_version: manifest.loader_version,
        client_files,
        restricted_links,
    })
}

#[allow(clippy::too_many_arguments)]
async fn run_modpack_install_pipeline(
    instance: &ore_domain::Instance,
    archive_path: &Path,
    adapter: Arc<dyn ModpackFormatAdapter>,
    overrides_dir: Option<String>,
    instance_dir: &Path,
    client_files: Vec<UnifiedPackFileEntry>,
    downloader: Arc<dyn ore_ports::Downloader>,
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

    // Step 0: Extract overrides safely.
    handle.start_step_i18n(
        0,
        TaskStage::ExtractingArchive,
        LocalizedText::new(
            "tasks.msg.modpack_extracting_overrides",
            "Extracting modpack override files...",
        ),
    );

    let extract_archive = archive_path.to_path_buf();
    let extract_dest = instance_dir.to_path_buf();
    let extract_cancel = cancel.clone();
    let extracted = tokio::task::spawn_blocking(move || {
        adapter.extract_overrides(
            &extract_archive,
            overrides_dir.as_deref(),
            &extract_dest,
            &extract_cancel,
        )
    })
    .await
    .map_err(|err| OreError::Validation(format!("Override extraction task failed: {err}")))??;

    if extracted == 0 {
        handle.skip_step_i18n(
            0,
            LocalizedText::new(
                "tasks.msg.modpack_no_overrides",
                "This modpack contains no override files",
            ),
        );
    } else {
        handle.update_step_units_i18n(
            0,
            extracted,
            extracted,
            None,
            LocalizedText::new(
                "tasks.msg.modpack_extracted_overrides",
                format!("Extracted {extracted} override file(s)"),
            )
            .with_param("count", extracted),
        );
    }

    if cancel.is_cancelled() {
        return Err(OreError::Cancelled);
    }

    // Step 1: Download all client files declared in the manifest.
    if client_files.is_empty() {
        handle.skip_step_i18n(
            1,
            LocalizedText::new(
                "tasks.msg.modpack_no_external_files",
                "This modpack has no external files to download",
            ),
        );
        return Ok(());
    }

    handle.start_step_i18n(
        1,
        TaskStage::DownloadingMods,
        LocalizedText::new(
            "tasks.msg.modpack_downloading_files",
            format!("Downloading {} modpack file(s)...", client_files.len()),
        )
        .with_param("count", client_files.len()),
    );

    let mut jobs = Vec::with_capacity(client_files.len());
    for entry in client_files {
        let Some((primary_url, fallbacks)) = entry.downloads.split_first() else {
            continue;
        };
        let dest = instance_dir.join(&entry.relative_path);
        let rel_label = entry.relative_path.to_string_lossy().into_owned();
        let resource_kind = classify_modpack_file_kind(&rel_label);
        let mut job = DownloadJob::new(
            format!("pack:{}:{rel_label}", instance.slug),
            resource_kind,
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

    let total_jobs = jobs.len() as u64;
    let plan = DownloadPlan::new_localized(
        LocalizedText::new(
            "tasks.title.download_modpack_assets",
            format!("Download Modpack Assets: {}", instance.name),
        )
        .with_param("name", instance.name.clone()),
        ResourceKind::Modpack,
    )
    .with_instance_id(instance.id)
    .add_stage(TaskStage::DownloadingMods, jobs);

    let progress_cb = handle.bridge_download_progress(1, None, None);
    let report = downloader
        .download_plan(plan, cancel.clone(), Some(progress_cb))
        .await?;
    ensure_complete_download(&report, total_jobs)?;

    Ok(())
}

fn ensure_complete_download(report: &ore_ports::DownloadReport, total: u64) -> OreResult<()> {
    if report.is_complete_success() {
        return Ok(());
    }
    let summary = report
        .failed_jobs
        .iter()
        .take(3)
        .map(|item| format!("{}: {}", item.job.id, item.error))
        .collect::<Vec<_>>()
        .join("; ");
    Err(OreError::Download(DownloadError::BatchPartialFailure {
        total,
        failed: report.failed_jobs.len() as u64,
        summary,
    }))
}

fn classify_modpack_file_kind(rel_path: &str) -> ResourceKind {
    let lower = rel_path.replace('\\', "/").to_ascii_lowercase();
    if lower.starts_with("mods/") {
        ResourceKind::Mod
    } else if lower.starts_with("shaderpacks/") {
        ResourceKind::ShaderPack
    } else if lower.starts_with("resourcepacks/") {
        ResourceKind::ResourcePack
    } else {
        ResourceKind::Modpack
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use ore_domain::{DownloadError, OreError, ResourceKind};
    use ore_ports::{DownloadJob, DownloadReport, FailedDownloadItem};

    use super::ensure_complete_download;

    #[test]
    fn ensure_complete_download_rejects_partial_failures() {
        let ok_report = DownloadReport {
            downloaded_files: 3,
            ..DownloadReport::default()
        };
        assert!(ensure_complete_download(&ok_report, 3).is_ok());

        let failed_report = DownloadReport {
            downloaded_files: 2,
            failed_jobs: vec![FailedDownloadItem {
                job: DownloadJob::new(
                    "pack:broken.jar",
                    ResourceKind::Mod,
                    "https://example.invalid/broken.jar",
                    PathBuf::from("mods/broken.jar"),
                ),
                error: "HTTP 404".to_owned(),
            }],
            ..DownloadReport::default()
        };
        let err = ensure_complete_download(&failed_report, 3);
        assert!(matches!(
            err,
            Err(OreError::Download(DownloadError::BatchPartialFailure {
                total: 3,
                failed: 1,
                ..
            }))
        ));
    }
}
