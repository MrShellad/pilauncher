//! Game version catalog, Mojang version metadata download planning, and Key Artwork orchestration.

use std::path::PathBuf;
use std::sync::Arc;

use chrono::Utc;
use ore_domain::{
    DownloadError, LocalizedText, ModLoaderKind, OreError, OreResult, ResourceKind, StorageError,
    TaskKind, TaskPhase, TaskStage, VersionCatalog,
};
use ore_ports::{
    DownloadReport, InstanceFilesystemGuard, JavaMetadataSource, LoaderVersionsCatalog,
    MetaCacheEntry, MetaCacheRepository, VanillaPoolDownloadPlan, VersionCatalogSource,
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::paths::AppPaths;
use crate::services::{DownloadService, TaskService, TaskSpec, TaskStepSpec};

/// Coordinates upstream version catalog fetching, grouping, Key Artwork caching,
/// and full Minecraft Vanilla version download planning via [`DownloadService`].
pub struct VersionService {
    catalog: Arc<dyn VersionCatalogSource>,
    java_metadata: Arc<dyn JavaMetadataSource>,
    downloads: Arc<DownloadService>,
    tasks: Arc<TaskService>,
    fs_guard: Arc<dyn InstanceFilesystemGuard>,
    paths: AppPaths,
}

impl VersionService {
    /// Constructs a new [`VersionService`] backed by a shared [`VersionCatalogSource`],
    /// [`JavaMetadataSource`], [`DownloadService`], [`TaskService`], [`InstanceFilesystemGuard`],
    /// and [`AppPaths`].
    pub fn new(
        catalog: Arc<dyn VersionCatalogSource>,
        java_metadata: Arc<dyn JavaMetadataSource>,
        downloads: Arc<DownloadService>,
        tasks: Arc<TaskService>,
        fs_guard: Arc<dyn InstanceFilesystemGuard>,
        paths: AppPaths,
    ) -> Self {
        Self {
            catalog,
            java_metadata,
            downloads,
            tasks,
            fs_guard,
            paths,
        }
    }

    /// Queries available mod loader versions (Fabric / Quilt / NeoForge / Forge) for
    /// `game_version`, using SQLite cache + universal downloader (mirror & proxy aware).
    pub async fn list_loader_versions(
        &self,
        game_version: &str,
        loader_kind: ModLoaderKind,
        force_refresh: bool,
    ) -> OreResult<LoaderVersionsCatalog> {
        self.java_metadata
            .list_loader_versions(
                game_version,
                loader_kind,
                force_refresh,
                CancellationToken::new(),
            )
            .await
    }

    /// Test-only helper writing a deterministic [`LoaderVersionsCatalog`] into SQLite `meta_cache`.
    #[doc(hidden)]
    pub async fn seed_loader_versions_for_test(
        meta_cache: &dyn MetaCacheRepository,
        catalog: LoaderVersionsCatalog,
    ) -> OreResult<()> {
        let cache_key = format!(
            "loader_versions:{}:{}",
            catalog.loader_kind.as_str(),
            catalog.game_version.trim()
        );
        let payload_json = serde_json::to_string(&catalog).map_err(|err| {
            OreError::Storage(StorageError::Serialization {
                context: "seed_loader_versions",
                message: err.to_string(),
            })
        })?;
        meta_cache
            .put(&MetaCacheEntry {
                cache_key,
                etag: None,
                payload_json,
                fetched_at: Utc::now(),
            })
            .await
    }

    /// Returns the immediately available grouped catalog from SQLite cache or built-in fallback
    /// without blocking on network requests.
    pub async fn cached_catalog(&self) -> OreResult<VersionCatalog> {
        self.catalog.cached_catalog().await
    }

    /// Fetches (or ETag-revalidates) the live version manifest and returns
    /// the grouped version catalog.
    pub async fn refresh_catalog(&self, force_refresh: bool) -> OreResult<VersionCatalog> {
        self.catalog.refresh_catalog(force_refresh).await
    }

    /// Downloads and locally caches the Key Artwork thumbnail for `group_id`,
    /// returning a `file://` URI (or HTTPS fallback URL) suitable for `<Image src={...} />`.
    pub async fn resolve_artwork_uri(&self, group_id: &str) -> Option<String> {
        self.catalog
            .resolve_artwork_uri(group_id, &self.paths.cache_dir)
            .await
    }

    /// Resolves `<version>.json` and asset index, builds a unified multi-stage
    /// `DownloadPlan` (Client JAR + Log4j2 + Libraries + Assets), and executes it through
    /// [`DownloadService`]. Commits `<version>.json` atomically only after full completion
    /// and cleans up uncommitted `versions/<id>/` residue on cancel or failure.
    pub async fn download_vanilla_version(
        &self,
        version_id: &str,
        natives_dir: Option<PathBuf>,
        cancel: CancellationToken,
    ) -> OreResult<DownloadReport> {
        let planned = self
            .catalog
            .resolve_vanilla_pool_plan(version_id, natives_dir, cancel.clone())
            .await?;
        let version_json_path = self
            .paths
            .versions_dir
            .join(&planned.version_id)
            .join(format!("{}.json", planned.version_id));
        let had_existing_version_json = tokio::fs::try_exists(&version_json_path)
            .await
            .unwrap_or(false);

        let report = match self
            .downloads
            .run_plan_and_wait(planned.full_plan.clone(), cancel)
            .await
        {
            Ok(report) => report,
            Err(err) => {
                if !had_existing_version_json {
                    let _ = self
                        .fs_guard
                        .cleanup_incomplete_version_dir(
                            &self.paths.versions_dir,
                            &planned.version_id,
                        )
                        .await;
                }
                return Err(err);
            }
        };

        if report.is_complete_success() {
            persist_vanilla_metadata(&self.paths, &planned).await?;
        } else if !had_existing_version_json {
            let _ = self
                .fs_guard
                .cleanup_incomplete_version_dir(&self.paths.versions_dir, &planned.version_id)
                .await;
        }
        Ok(report)
    }

    /// Immediately enqueues a 4-step background Minecraft Vanilla shared-pool download
    /// (`拉取清单` -> `核心与依赖` -> `游戏资源` -> `校验完成`) into [`TaskService`]
    /// without blocking the caller on metadata network IO.
    ///
    /// Cancelling midway removes uncommitted `versions/<id>/` and `.part` temporary files
    /// so zero unusable residue remains on disk.
    pub fn submit_vanilla_download(
        &self,
        version_id: &str,
        natives_dir: Option<PathBuf>,
    ) -> OreResult<Uuid> {
        let trimmed = version_id.trim();
        if trimmed.is_empty() {
            return Err(OreError::Validation(
                "Minecraft version ID cannot be empty".to_owned(),
            ));
        }

        let handle = self.tasks.begin_task(TaskSpec::new_localized(
            LocalizedText::new(
                "tasks.title.download_minecraft",
                format!("Download Minecraft {trimmed}"),
            )
            .with_param("version", trimmed),
            TaskKind::InstallInstance,
            ResourceKind::MinecraftClient,
            TaskStage::FetchingMetadata,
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
                    "verify",
                    "tasks.steps.verify_done",
                    "Verify Complete",
                    TaskPhase::Installing,
                ),
            ],
        ));
        let task_id = handle.task_id();
        let cancel = handle.cancel_token();

        let catalog = self.catalog.clone();
        let downloader = self.downloads.downloader();
        let fs_guard = self.fs_guard.clone();
        let paths = self.paths.clone();
        let ver_owned = trimmed.to_owned();

        tokio::spawn(async move {
            handle.start_step_i18n(
                0,
                TaskStage::FetchingMetadata,
                LocalizedText::new(
                    "tasks.msg.resolving_official_manifest",
                    format!("Resolving official Minecraft {ver_owned} manifest..."),
                )
                .with_param("version", ver_owned.clone()),
            );

            let planned = match catalog
                .resolve_vanilla_pool_plan(&ver_owned, natives_dir, cancel.clone())
                .await
            {
                Ok(p) => p,
                Err(OreError::Cancelled) => {
                    handle.cancel_with_i18n(LocalizedText::new(
                        "tasks.msg.download_cancelled_cleaned",
                        "Download cancelled and temporary files cleaned",
                    ));
                    return;
                }
                Err(err) => {
                    handle.fail(err.to_string());
                    return;
                }
            };

            let version_json_path = paths
                .versions_dir
                .join(&planned.version_id)
                .join(format!("{}.json", planned.version_id));
            let had_existing_version_json = tokio::fs::try_exists(&version_json_path)
                .await
                .unwrap_or(false);

            let progress_cb = handle.bridge_stage_progress(Arc::new(|stage, phase| match stage {
                TaskStage::FetchingMetadata => 0,
                TaskStage::DownloadingClient | TaskStage::DownloadingLibraries => 1,
                TaskStage::DownloadingAssets => 2,
                TaskStage::VerifyingIntegrity | TaskStage::RegisteringRuntime => 3,
                _ => match phase {
                    TaskPhase::Preparing => 0,
                    TaskPhase::Downloading => 1,
                    _ => 3,
                },
            }));

            // Step 1: Core (Client JAR + Asset Index + Log4j2 + Maven Libraries).
            let core_plan = planned.core_plan.clone();
            if core_plan.total_jobs() > 0 {
                handle.start_step_i18n(
                    1,
                    TaskStage::DownloadingClient,
                    LocalizedText::new(
                        "tasks.msg.downloading_core_libs",
                        format!("Downloading Minecraft {ver_owned} core and libraries..."),
                    )
                    .with_param("version", ver_owned.clone()),
                );
                match downloader
                    .download_plan(core_plan.clone(), cancel.clone(), Some(progress_cb.clone()))
                    .await
                {
                    Ok(report) if report.is_complete_success() => {}
                    Ok(report) => {
                        if !had_existing_version_json {
                            let _ = fs_guard
                                .cleanup_incomplete_version_dir(
                                    &paths.versions_dir,
                                    &planned.version_id,
                                )
                                .await;
                        }
                        let err = DownloadError::BatchPartialFailure {
                            total: core_plan.total_jobs(),
                            failed: report.failed_jobs.len() as u64,
                            summary: format!(
                                "{} core/library file(s) failed to download",
                                report.failed_jobs.len()
                            ),
                        };
                        handle.fail(err.to_string());
                        return;
                    }
                    Err(OreError::Cancelled) => {
                        if !had_existing_version_json {
                            let _ = fs_guard
                                .cleanup_incomplete_version_dir(
                                    &paths.versions_dir,
                                    &planned.version_id,
                                )
                                .await;
                        }
                        handle.cancel_with_i18n(LocalizedText::new(
                            "tasks.msg.download_cancelled_residual_cleaned",
                            "Download cancelled; temporary and residual files safely removed",
                        ));
                        return;
                    }
                    Err(err) => {
                        if !had_existing_version_json {
                            let _ = fs_guard
                                .cleanup_incomplete_version_dir(
                                    &paths.versions_dir,
                                    &planned.version_id,
                                )
                                .await;
                        }
                        handle.fail(err.to_string());
                        return;
                    }
                }
            }

            // Step 2: Deduplicated shared Mojang game asset objects.
            let assets_plan = planned.assets_plan.clone();
            if assets_plan.total_jobs() > 0 {
                handle.start_step_i18n(
                    2,
                    TaskStage::DownloadingAssets,
                    LocalizedText::new(
                        "tasks.msg.syncing_shared_assets",
                        format!("Syncing shared Minecraft {ver_owned} asset pool..."),
                    )
                    .with_param("version", ver_owned.clone()),
                );
                match downloader
                    .download_plan(assets_plan.clone(), cancel.clone(), Some(progress_cb))
                    .await
                {
                    Ok(report) if report.is_complete_success() => {}
                    Ok(report) => {
                        if !had_existing_version_json {
                            let _ = fs_guard
                                .cleanup_incomplete_version_dir(
                                    &paths.versions_dir,
                                    &planned.version_id,
                                )
                                .await;
                        }
                        let err = DownloadError::BatchPartialFailure {
                            total: assets_plan.total_jobs(),
                            failed: report.failed_jobs.len() as u64,
                            summary: format!(
                                "{} game asset file(s) failed to download",
                                report.failed_jobs.len()
                            ),
                        };
                        handle.fail(err.to_string());
                        return;
                    }
                    Err(OreError::Cancelled) => {
                        if !had_existing_version_json {
                            let _ = fs_guard
                                .cleanup_incomplete_version_dir(
                                    &paths.versions_dir,
                                    &planned.version_id,
                                )
                                .await;
                        }
                        handle.cancel_with_i18n(LocalizedText::new(
                            "tasks.msg.download_cancelled_residual_cleaned",
                            "Download cancelled; temporary and residual files safely removed",
                        ));
                        return;
                    }
                    Err(err) => {
                        if !had_existing_version_json {
                            let _ = fs_guard
                                .cleanup_incomplete_version_dir(
                                    &paths.versions_dir,
                                    &planned.version_id,
                                )
                                .await;
                        }
                        handle.fail(err.to_string());
                        return;
                    }
                }
            }

            // Commit `<version>.json` and asset index ONLY after all core/library/asset files succeeded.
            if let Err(err) = persist_vanilla_metadata(&paths, &planned).await {
                if !had_existing_version_json {
                    let _ = fs_guard
                        .cleanup_incomplete_version_dir(&paths.versions_dir, &planned.version_id)
                        .await;
                }
                handle.fail(err.to_string());
                return;
            }

            handle.start_step_i18n(
                3,
                TaskStage::VerifyingIntegrity,
                LocalizedText::new(
                    "tasks.msg.version_pool_verified",
                    format!("Minecraft {ver_owned} core and shared asset pool verified"),
                )
                .with_param("version", ver_owned.clone()),
            );
            handle.complete_i18n(
                LocalizedText::new(
                    "tasks.msg.version_pool_ready",
                    format!("Minecraft {ver_owned} downloaded to shared pool"),
                )
                .with_param("version", ver_owned),
            );
        });

        Ok(task_id)
    }
}

async fn persist_vanilla_metadata(
    paths: &AppPaths,
    planned: &VanillaPoolDownloadPlan,
) -> OreResult<()> {
    let version_json_path = paths
        .versions_dir
        .join(&planned.version_id)
        .join(format!("{}.json", planned.version_id));
    write_atomic(&version_json_path, &planned.version_json_bytes).await?;

    if let (Some(idx_id), Some(idx_bytes)) = (&planned.asset_index_id, &planned.asset_index_bytes) {
        let idx_path = paths
            .assets_dir
            .join("indexes")
            .join(format!("{idx_id}.json"));
        write_atomic(&idx_path, idx_bytes).await?;
    }
    Ok(())
}

async fn write_atomic(target: &std::path::Path, bytes: &[u8]) -> OreResult<()> {
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent).await.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: parent.to_path_buf(),
                message: err.to_string(),
            })
        })?;
    }
    let tmp = target.with_file_name(format!(
        "{}.part.{}",
        target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("meta"),
        Uuid::new_v4().simple()
    ));
    tokio::fs::write(&tmp, bytes).await.map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: tmp.clone(),
            message: err.to_string(),
        })
    })?;
    if let Err(err) = tokio::fs::rename(&tmp, target).await {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(OreError::Storage(StorageError::Io {
            path: target.to_path_buf(),
            message: err.to_string(),
        }));
    }
    Ok(())
}
