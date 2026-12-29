//! Game version catalog, Mojang version metadata download planning, and Key Artwork orchestration.

use std::path::PathBuf;
use std::sync::Arc;

use chrono::Utc;
use ore_domain::{
    DownloadError, ModLoaderKind, OreError, OreResult, ResourceKind, StorageError, TaskKind,
    TaskPhase, TaskStage,
};
use ore_edition_java::cleanup_incomplete_version_dir;
use ore_meta_mojang::{
    MinecraftPathLayout, MojangAssetIndexFile, MojangMetaClient, MojangVersionInfo, TargetPlatform,
    VersionCatalog, group_mojang_versions, plan_minecraft_assets, plan_minecraft_core,
    plan_minecraft_full,
};
use ore_ports::{
    DownloadReport, FetchRequest, JavaMetadataSource, LoaderVersionsCatalog, MetaCacheEntry,
    MetaCacheRepository,
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::paths::AppPaths;
use crate::services::{DownloadService, TaskService, TaskSpec, TaskStepSpec};

struct FetchedVanillaMeta {
    version_info: MojangVersionInfo,
    version_json_bytes: Vec<u8>,
    asset_index: MojangAssetIndexFile,
    asset_index_bytes: Option<Vec<u8>>,
}

/// Coordinates Mojang version manifest fetching, grouping, Key Artwork caching,
/// and full Minecraft Vanilla version download planning via [`DownloadService`].
pub struct VersionService {
    mojang: Arc<MojangMetaClient>,
    java_metadata: Arc<dyn JavaMetadataSource>,
    downloads: Arc<DownloadService>,
    tasks: Arc<TaskService>,
    paths: AppPaths,
}

impl VersionService {
    /// Constructs a new [`VersionService`] backed by a shared [`MojangMetaClient`],
    /// [`JavaMetadataSource`], [`DownloadService`], [`TaskService`], and [`AppPaths`].
    pub fn new(
        mojang: Arc<MojangMetaClient>,
        java_metadata: Arc<dyn JavaMetadataSource>,
        downloads: Arc<DownloadService>,
        tasks: Arc<TaskService>,
        paths: AppPaths,
    ) -> Self {
        Self {
            mojang,
            java_metadata,
            downloads,
            tasks,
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
        let outcome = self.mojang.cached_manifest().await?;
        Ok(group_mojang_versions(&outcome.manifest, outcome.from_cache))
    }

    /// Fetches (or ETag-revalidates) Mojang's live `version_manifest_v2.json` and returns
    /// the grouped version catalog.
    pub async fn refresh_catalog(&self, force_refresh: bool) -> OreResult<VersionCatalog> {
        let outcome = self.mojang.fetch_manifest(force_refresh).await?;
        Ok(group_mojang_versions(&outcome.manifest, outcome.from_cache))
    }

    /// Downloads and locally caches the Minecraft Wiki Key Artwork thumbnail for `group_id`,
    /// returning a `file://` URI (or HTTPS fallback URL) suitable for `<Image src={...} />`.
    pub async fn resolve_artwork_uri(&self, group_id: &str) -> Option<String> {
        self.mojang
            .ensure_artwork_uri(group_id, &self.paths.cache_dir)
            .await
    }

    /// Resolves Mojang `<version>.json` and asset index, builds a unified multi-stage
    /// `DownloadPlan` (Client JAR + Log4j2 + Libraries + Assets), and executes it through
    /// [`DownloadService`]. Commits `<version>.json` atomically only after full completion
    /// and cleans up uncommitted `versions/<id>/` residue on cancel or failure.
    pub async fn download_vanilla_version(
        &self,
        version_id: &str,
        natives_dir: Option<PathBuf>,
        cancel: CancellationToken,
    ) -> OreResult<DownloadReport> {
        let downloader = self.downloads.downloader();
        let meta = fetch_vanilla_metadata_in_memory(
            &self.mojang,
            downloader.as_ref(),
            version_id,
            &cancel,
        )
        .await?;
        let version_json_path = self
            .paths
            .versions_dir
            .join(&meta.version_info.id)
            .join(format!("{}.json", meta.version_info.id));
        let had_existing_version_json = tokio::fs::try_exists(&version_json_path)
            .await
            .unwrap_or(false);

        let layout = MinecraftPathLayout {
            versions_dir: self.paths.versions_dir.clone(),
            libraries_dir: self.paths.libraries_dir.clone(),
            assets_dir: self.paths.assets_dir.clone(),
            natives_dir,
        };
        let plan = plan_minecraft_full(
            &meta.version_info,
            &meta.asset_index,
            &TargetPlatform::current(),
            &layout,
        );
        let report = match self.downloads.run_plan_and_wait(plan, cancel).await {
            Ok(report) => report,
            Err(err) => {
                if !had_existing_version_json {
                    let _ = cleanup_incomplete_version_dir(
                        &self.paths.versions_dir,
                        &meta.version_info.id,
                    )
                    .await;
                }
                return Err(err);
            }
        };

        if report.is_complete_success() {
            persist_vanilla_metadata(&self.paths, &meta).await?;
        } else if !had_existing_version_json {
            let _ = cleanup_incomplete_version_dir(&self.paths.versions_dir, &meta.version_info.id)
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

        let handle = self.tasks.begin_task(TaskSpec::new(
            format!("下载 Minecraft {trimmed}"),
            TaskKind::InstallInstance,
            ResourceKind::MinecraftClient,
            TaskStage::FetchingMetadata,
            vec![
                TaskStepSpec::new("metadata", "拉取清单", TaskPhase::Preparing),
                TaskStepSpec::new("core", "核心与依赖", TaskPhase::Downloading),
                TaskStepSpec::new("assets", "游戏资源", TaskPhase::Downloading),
                TaskStepSpec::new("verify", "校验完成", TaskPhase::Installing),
            ],
        ));
        let task_id = handle.task_id();
        let cancel = handle.cancel_token();

        let mojang = self.mojang.clone();
        let downloader = self.downloads.downloader();
        let paths = self.paths.clone();
        let ver_owned = trimmed.to_owned();

        tokio::spawn(async move {
            handle.start_step(
                0,
                TaskStage::FetchingMetadata,
                Some(format!("正在解析 Minecraft {ver_owned} 官方清单...")),
            );

            let meta = match fetch_vanilla_metadata_in_memory(
                &mojang,
                downloader.as_ref(),
                &ver_owned,
                &cancel,
            )
            .await
            {
                Ok(m) => m,
                Err(OreError::Cancelled) => {
                    handle.cancel_with_message("已取消下载并清理临时文件");
                    return;
                }
                Err(err) => {
                    handle.fail(err.to_string());
                    return;
                }
            };

            let version_json_path = paths
                .versions_dir
                .join(&meta.version_info.id)
                .join(format!("{}.json", meta.version_info.id));
            let had_existing_version_json = tokio::fs::try_exists(&version_json_path)
                .await
                .unwrap_or(false);

            let layout = MinecraftPathLayout {
                versions_dir: paths.versions_dir.clone(),
                libraries_dir: paths.libraries_dir.clone(),
                assets_dir: paths.assets_dir.clone(),
                natives_dir,
            };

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
            let core_plan =
                plan_minecraft_core(&meta.version_info, &TargetPlatform::current(), &layout);
            if core_plan.total_jobs() > 0 {
                handle.start_step(
                    1,
                    TaskStage::DownloadingClient,
                    Some(format!("正在下载 Minecraft {ver_owned} 核心与依赖库...")),
                );
                match downloader
                    .download_plan(core_plan.clone(), cancel.clone(), Some(progress_cb.clone()))
                    .await
                {
                    Ok(report) if report.is_complete_success() => {}
                    Ok(report) => {
                        if !had_existing_version_json {
                            let _ = cleanup_incomplete_version_dir(
                                &paths.versions_dir,
                                &meta.version_info.id,
                            )
                            .await;
                        }
                        let err = DownloadError::BatchPartialFailure {
                            total: core_plan.total_jobs(),
                            failed: report.failed_jobs.len() as u64,
                            summary: format!(
                                "{} 项核心/依赖文件下载失败",
                                report.failed_jobs.len()
                            ),
                        };
                        handle.fail(err.to_string());
                        return;
                    }
                    Err(OreError::Cancelled) => {
                        if !had_existing_version_json {
                            let _ = cleanup_incomplete_version_dir(
                                &paths.versions_dir,
                                &meta.version_info.id,
                            )
                            .await;
                        }
                        handle.cancel_with_message("已取消下载并安全清理临时与残留文件");
                        return;
                    }
                    Err(err) => {
                        if !had_existing_version_json {
                            let _ = cleanup_incomplete_version_dir(
                                &paths.versions_dir,
                                &meta.version_info.id,
                            )
                            .await;
                        }
                        handle.fail(err.to_string());
                        return;
                    }
                }
            }

            // Step 2: Deduplicated shared Mojang game asset objects.
            let assets_plan =
                plan_minecraft_assets(&meta.version_info.id, &meta.asset_index, &layout.assets_dir);
            if assets_plan.total_jobs() > 0 {
                handle.start_step(
                    2,
                    TaskStage::DownloadingAssets,
                    Some(format!("正在同步 Minecraft {ver_owned} 共享资源池...")),
                );
                match downloader
                    .download_plan(assets_plan.clone(), cancel.clone(), Some(progress_cb))
                    .await
                {
                    Ok(report) if report.is_complete_success() => {}
                    Ok(report) => {
                        if !had_existing_version_json {
                            let _ = cleanup_incomplete_version_dir(
                                &paths.versions_dir,
                                &meta.version_info.id,
                            )
                            .await;
                        }
                        let err = DownloadError::BatchPartialFailure {
                            total: assets_plan.total_jobs(),
                            failed: report.failed_jobs.len() as u64,
                            summary: format!("{} 项游戏资源下载失败", report.failed_jobs.len()),
                        };
                        handle.fail(err.to_string());
                        return;
                    }
                    Err(OreError::Cancelled) => {
                        if !had_existing_version_json {
                            let _ = cleanup_incomplete_version_dir(
                                &paths.versions_dir,
                                &meta.version_info.id,
                            )
                            .await;
                        }
                        handle.cancel_with_message("已取消下载并安全清理临时与残留文件");
                        return;
                    }
                    Err(err) => {
                        if !had_existing_version_json {
                            let _ = cleanup_incomplete_version_dir(
                                &paths.versions_dir,
                                &meta.version_info.id,
                            )
                            .await;
                        }
                        handle.fail(err.to_string());
                        return;
                    }
                }
            }

            // Commit `<version>.json` and asset index ONLY after all core/library/asset files succeeded.
            if let Err(err) = persist_vanilla_metadata(&paths, &meta).await {
                if !had_existing_version_json {
                    let _ =
                        cleanup_incomplete_version_dir(&paths.versions_dir, &meta.version_info.id)
                            .await;
                }
                handle.fail(err.to_string());
                return;
            }

            handle.start_step(
                3,
                TaskStage::VerifyingIntegrity,
                Some(format!("Minecraft {ver_owned} 本体与共享资源池校验通过")),
            );
            handle.complete(Some(format!("Minecraft {ver_owned} 已下载至共享资源池")));
        });

        Ok(task_id)
    }
}

async fn fetch_vanilla_metadata_in_memory(
    mojang: &MojangMetaClient,
    downloader: &dyn ore_ports::Downloader,
    version_id: &str,
    cancel: &CancellationToken,
) -> OreResult<FetchedVanillaMeta> {
    let manifest = mojang.fetch_manifest(false).await?.manifest;
    let entry = manifest
        .versions
        .iter()
        .find(|v| v.id == version_id)
        .ok_or_else(|| OreError::NotFound {
            entity: "minecraft_version",
            id: version_id.to_owned(),
        })?;

    let version_resp = downloader
        .fetch_bytes(
            FetchRequest::get(&entry.url, ResourceKind::Metadata),
            cancel.clone(),
        )
        .await?;
    let version_info: MojangVersionInfo =
        serde_json::from_slice(&version_resp.body).map_err(|err| {
            OreError::Storage(StorageError::Serialization {
                context: "mojang_version_info",
                message: err.to_string(),
            })
        })?;

    let (asset_index, asset_index_bytes) = if let Some(ref idx_ref) = version_info.asset_index {
        let idx_resp = downloader
            .fetch_bytes(
                FetchRequest::get(&idx_ref.url, ResourceKind::Metadata),
                cancel.clone(),
            )
            .await?;
        let parsed =
            serde_json::from_slice::<MojangAssetIndexFile>(&idx_resp.body).map_err(|err| {
                OreError::Storage(StorageError::Serialization {
                    context: "mojang_asset_index",
                    message: err.to_string(),
                })
            })?;
        (parsed, Some(idx_resp.body))
    } else {
        (MojangAssetIndexFile::default(), None)
    };

    Ok(FetchedVanillaMeta {
        version_info,
        version_json_bytes: version_resp.body,
        asset_index,
        asset_index_bytes,
    })
}

async fn persist_vanilla_metadata(paths: &AppPaths, meta: &FetchedVanillaMeta) -> OreResult<()> {
    let version_json_path = paths
        .versions_dir
        .join(&meta.version_info.id)
        .join(format!("{}.json", meta.version_info.id));
    write_atomic(&version_json_path, &meta.version_json_bytes).await?;

    if let (Some(idx_ref), Some(idx_bytes)) =
        (&meta.version_info.asset_index, &meta.asset_index_bytes)
    {
        let idx_path = paths
            .assets_dir
            .join("indexes")
            .join(format!("{}.json", idx_ref.id));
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
