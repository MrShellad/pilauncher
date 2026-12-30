//! Implementation of [`ore_ports::JavaMetadataSource`] backed by [`MojangMetaClient`],
//! [`ore_ports::MetaCacheRepository`], and [`ore_ports::Downloader`].

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use ore_domain::{ModLoaderKind, OreError, OreResult, ResourceKind, StorageError, VersionCatalog};
use ore_ports::{
    Downloader, FetchRequest, GameVersionEntry, JavaDeploymentPlan, JavaLaunchMetadata,
    JavaMetadataSource, LoaderVersionsCatalog, MetaCacheRepository, VanillaPoolDownloadPlan,
    VersionCatalogSource, java_profile_id,
};
use sha1::{Digest as _, Sha1};
use tokio_util::sync::CancellationToken;

use crate::grouping::group_mojang_versions;
use crate::loaders::{fetch_loader_versions, merge_loader_profile, resolve_loader_profile};
use crate::manifest::MojangMetaClient;
use crate::planner::{
    LoaderPlanInputs, MinecraftPathLayout, build_java_deployment_plan, build_java_launch_metadata,
    plan_minecraft_assets, plan_minecraft_core, plan_minecraft_full,
};
use crate::rules::TargetPlatform;
use crate::version_info::{MojangAssetIndexFile, MojangVersionInfo};

/// Shared directory layout used by [`MojangMetadataSource`] to locate cached Mojang/Loader
/// metadata and build target paths inside [`JavaDeploymentPlan`].
#[derive(Debug, Clone)]
pub struct MojangPoolPaths {
    /// Shared versions root (`<data_root>/versions`).
    pub versions_dir: PathBuf,
    /// Shared Maven libraries pool (`<data_root>/libraries`).
    pub libraries_dir: PathBuf,
    /// Shared Mojang assets pool (`<data_root>/assets`).
    pub assets_dir: PathBuf,
}

/// Concrete [`JavaMetadataSource`] adapter bridging Mojang Piston Meta + Fabric/Quilt/NeoForge/Forge
/// upstream APIs + SQLite cache + universal [`Downloader`] (inheriting mirror and HTTP/SOCKS5 proxy settings).
pub struct MojangMetadataSource {
    client: Arc<MojangMetaClient>,
    meta_cache: Arc<dyn MetaCacheRepository>,
    downloader: Arc<dyn Downloader>,
    pools: MojangPoolPaths,
    platform: TargetPlatform,
}

impl MojangMetadataSource {
    /// Constructs a new [`MojangMetadataSource`] targeting the current host platform.
    pub fn new(
        client: Arc<MojangMetaClient>,
        meta_cache: Arc<dyn MetaCacheRepository>,
        downloader: Arc<dyn Downloader>,
        pools: MojangPoolPaths,
    ) -> Self {
        Self {
            client,
            meta_cache,
            downloader,
            pools,
            platform: TargetPlatform::current(),
        }
    }

    /// Overrides the target platform (useful for deterministic cross-platform tests).
    pub fn with_platform(mut self, platform: TargetPlatform) -> Self {
        self.platform = platform;
        self
    }

    fn path_layout(&self) -> MinecraftPathLayout {
        MinecraftPathLayout {
            versions_dir: self.pools.versions_dir.clone(),
            libraries_dir: self.pools.libraries_dir.clone(),
            assets_dir: self.pools.assets_dir.clone(),
            natives_dir: None,
        }
    }
}

#[async_trait]
impl JavaMetadataSource for MojangMetadataSource {
    async fn list_versions(&self, force_refresh: bool) -> OreResult<Vec<GameVersionEntry>> {
        let outcome = self.client.fetch_manifest(force_refresh).await?;
        Ok(outcome
            .manifest
            .versions
            .into_iter()
            .map(|entry| GameVersionEntry {
                id: entry.id,
                release_type: entry.release_type,
                release_time: entry.release_time,
            })
            .collect())
    }

    async fn list_loader_versions(
        &self,
        game_version: &str,
        loader_kind: ModLoaderKind,
        force_refresh: bool,
        cancel: CancellationToken,
    ) -> OreResult<LoaderVersionsCatalog> {
        fetch_loader_versions(
            game_version,
            loader_kind,
            force_refresh,
            self.meta_cache.as_ref(),
            self.downloader.as_ref(),
            cancel,
        )
        .await
    }

    async fn resolve_deployment(
        &self,
        game_version: &str,
        loader_kind: ModLoaderKind,
        loader_version: Option<&str>,
        instance_dir: &Path,
        force_refresh_metadata: bool,
        cancel: CancellationToken,
    ) -> OreResult<JavaDeploymentPlan> {
        let vanilla_json_path = self
            .pools
            .versions_dir
            .join(game_version)
            .join(format!("{game_version}.json"));

        // 1. Resolve base Vanilla version entry from Mojang manifest.
        let mut manifest = self
            .client
            .fetch_manifest(force_refresh_metadata)
            .await?
            .manifest;
        let entry = match manifest.versions.iter().find(|v| v.id == game_version) {
            Some(found) => found.clone(),
            None if !force_refresh_metadata => {
                manifest = self.client.fetch_manifest(true).await?.manifest;
                manifest
                    .versions
                    .into_iter()
                    .find(|v| v.id == game_version)
                    .ok_or_else(|| OreError::NotFound {
                        entity: "minecraft_version",
                        id: game_version.to_owned(),
                    })?
            }
            None => {
                return Err(OreError::NotFound {
                    entity: "minecraft_version",
                    id: game_version.to_owned(),
                });
            }
        };

        // 2. Reuse verified local vanilla `<game_version>.json` when intact; otherwise download.
        let vanilla_json_bytes = if !force_refresh_metadata
            && let Some(cached) = read_if_sha1_matches(&vanilla_json_path, &entry.sha1).await
        {
            cached
        } else {
            let resp = self
                .downloader
                .fetch_bytes(
                    FetchRequest::get(&entry.url, ResourceKind::Metadata),
                    cancel.clone(),
                )
                .await?;
            verify_optional_sha1(&vanilla_json_path, &resp.body, &entry.sha1)?;
            resp.body
        };

        let vanilla_info: MojangVersionInfo =
            serde_json::from_slice(&vanilla_json_bytes).map_err(|err| {
                OreError::Storage(StorageError::Serialization {
                    context: "mojang_version_info",
                    message: err.to_string(),
                })
            })?;

        // 3. Reuse verified local `assets/indexes/<id>.json` when intact; otherwise download.
        let (asset_index, asset_index_bytes) = if let Some(ref idx_ref) = vanilla_info.asset_index {
            let idx_path = self
                .pools
                .assets_dir
                .join("indexes")
                .join(format!("{}.json", idx_ref.id));
            let bytes = if !force_refresh_metadata
                && let Some(cached) = read_if_sha1_matches(&idx_path, &idx_ref.sha1).await
            {
                cached
            } else {
                let resp = self
                    .downloader
                    .fetch_bytes(
                        FetchRequest::get(&idx_ref.url, ResourceKind::Metadata),
                        cancel.clone(),
                    )
                    .await?;
                verify_optional_sha1(&idx_path, &resp.body, &idx_ref.sha1)?;
                resp.body
            };
            let parsed: MojangAssetIndexFile = serde_json::from_slice(&bytes).map_err(|err| {
                OreError::Storage(StorageError::Serialization {
                    context: "mojang_asset_index",
                    message: err.to_string(),
                })
            })?;
            (parsed, Some(bytes))
        } else {
            (MojangAssetIndexFile::default(), None)
        };

        // 4. Vanilla fast path vs Mod Loader resolution & profile merge.
        if loader_kind == ModLoaderKind::Vanilla {
            return Ok(build_java_deployment_plan(
                &vanilla_info,
                vanilla_json_bytes,
                &asset_index,
                asset_index_bytes,
                LoaderPlanInputs {
                    loader_kind: ModLoaderKind::Vanilla,
                    loader_version: None,
                    base_game_version: vanilla_info.id.clone(),
                    ..LoaderPlanInputs::default()
                },
                &self.platform,
                &self.path_layout(),
                instance_dir,
            ));
        }

        let preliminary_profile_id = java_profile_id(game_version, loader_kind, loader_version);
        let resolved_loader = resolve_loader_profile(
            game_version,
            loader_kind,
            loader_version,
            &preliminary_profile_id,
            &self.pools.versions_dir,
            &self.pools.libraries_dir,
            force_refresh_metadata,
            self.meta_cache.as_ref(),
            self.downloader.as_ref(),
            cancel,
        )
        .await?;

        let final_profile_id = java_profile_id(
            game_version,
            loader_kind,
            Some(&resolved_loader.loader_version),
        );
        let merged = merge_loader_profile(
            &vanilla_info,
            &resolved_loader.partial_version,
            &final_profile_id,
        );
        let merged_bytes = serde_json::to_vec_pretty(&merged).map_err(|err| {
            OreError::Storage(StorageError::Serialization {
                context: "merged_loader_version_json",
                message: err.to_string(),
            })
        })?;

        Ok(build_java_deployment_plan(
            &merged,
            merged_bytes,
            &asset_index,
            asset_index_bytes,
            LoaderPlanInputs {
                loader_kind,
                loader_version: Some(resolved_loader.loader_version),
                base_game_version: vanilla_info.id.clone(),
                vanilla_version_json_bytes: Some(vanilla_json_bytes),
                processor_libraries: resolved_loader.processor_libraries,
                installer_jar_path: resolved_loader.installer_jar_path,
                installer_extractions: resolved_loader.installer_extractions,
                embedded_library_paths: resolved_loader.embedded_library_paths,
                processors: resolved_loader.processors,
                processor_data: resolved_loader.processor_data,
            },
            &self.platform,
            &self.path_layout(),
            instance_dir,
        ))
    }

    async fn load_cached_deployment(
        &self,
        game_version: &str,
        loader_kind: ModLoaderKind,
        loader_version: Option<&str>,
        instance_dir: &Path,
    ) -> OreResult<Option<JavaDeploymentPlan>> {
        let profile_id = java_profile_id(game_version, loader_kind, loader_version);
        let version_json_path = self
            .pools
            .versions_dir
            .join(&profile_id)
            .join(format!("{profile_id}.json"));
        let Ok(version_json_bytes) = tokio::fs::read(&version_json_path).await else {
            return Ok(None);
        };
        let Ok(version_info) = serde_json::from_slice::<MojangVersionInfo>(&version_json_bytes)
        else {
            return Ok(None);
        };

        let (asset_index, asset_index_bytes) = if let Some(ref idx_ref) = version_info.asset_index {
            let idx_path = self
                .pools
                .assets_dir
                .join("indexes")
                .join(format!("{}.json", idx_ref.id));
            match tokio::fs::read(&idx_path).await {
                Ok(bytes) => match serde_json::from_slice::<MojangAssetIndexFile>(&bytes) {
                    Ok(parsed) => (parsed, Some(bytes)),
                    Err(_) => (MojangAssetIndexFile::default(), None),
                },
                Err(_) => (MojangAssetIndexFile::default(), None),
            }
        } else {
            (MojangAssetIndexFile::default(), None)
        };

        Ok(Some(build_java_deployment_plan(
            &version_info,
            version_json_bytes,
            &asset_index,
            asset_index_bytes,
            LoaderPlanInputs {
                loader_kind,
                loader_version: loader_version.map(str::to_owned),
                base_game_version: game_version.to_owned(),
                ..LoaderPlanInputs::default()
            },
            &self.platform,
            &self.path_layout(),
            instance_dir,
        )))
    }

    async fn load_launch_metadata(
        &self,
        game_version: &str,
        loader_kind: ModLoaderKind,
        loader_version: Option<&str>,
        instance_dir: &Path,
        has_custom_resolution: bool,
    ) -> OreResult<JavaLaunchMetadata> {
        let profile_id = java_profile_id(game_version, loader_kind, loader_version);
        let version_json_path = self
            .pools
            .versions_dir
            .join(&profile_id)
            .join(format!("{profile_id}.json"));
        let version_json_bytes = tokio::fs::read(&version_json_path).await.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: version_json_path.clone(),
                message: format!("missing deployed version manifest ({profile_id}): {err}"),
            })
        })?;
        let version_info: MojangVersionInfo =
            serde_json::from_slice(&version_json_bytes).map_err(|err| {
                OreError::Storage(StorageError::Serialization {
                    context: "mojang_version_info",
                    message: err.to_string(),
                })
            })?;

        let asset_index = if let Some(ref idx_ref) = version_info.asset_index {
            let idx_path = self
                .pools
                .assets_dir
                .join("indexes")
                .join(format!("{}.json", idx_ref.id));
            match tokio::fs::read(&idx_path).await {
                Ok(bytes) => {
                    serde_json::from_slice::<MojangAssetIndexFile>(&bytes).unwrap_or_default()
                }
                Err(_) => MojangAssetIndexFile::default(),
            }
        } else {
            MojangAssetIndexFile::default()
        };

        build_java_launch_metadata(
            &version_info,
            &asset_index,
            game_version,
            loader_kind,
            loader_version.map(str::to_owned),
            &self.platform,
            &self.path_layout(),
            instance_dir,
            has_custom_resolution,
        )
    }
}

#[async_trait]
impl VersionCatalogSource for MojangMetadataSource {
    async fn cached_catalog(&self) -> OreResult<VersionCatalog> {
        let outcome = self.client.cached_manifest().await?;
        Ok(group_mojang_versions(&outcome.manifest, outcome.from_cache))
    }

    async fn refresh_catalog(&self, force_refresh: bool) -> OreResult<VersionCatalog> {
        let outcome = self.client.fetch_manifest(force_refresh).await?;
        Ok(group_mojang_versions(&outcome.manifest, outcome.from_cache))
    }

    async fn resolve_artwork_uri(&self, group_id: &str, cache_dir: &Path) -> Option<String> {
        self.client.ensure_artwork_uri(group_id, cache_dir).await
    }

    async fn resolve_vanilla_pool_plan(
        &self,
        version_id: &str,
        natives_dir: Option<PathBuf>,
        cancel: CancellationToken,
    ) -> OreResult<VanillaPoolDownloadPlan> {
        let manifest = self.client.fetch_manifest(false).await?.manifest;
        let entry = manifest
            .versions
            .iter()
            .find(|v| v.id == version_id)
            .ok_or_else(|| OreError::NotFound {
                entity: "minecraft_version",
                id: version_id.to_owned(),
            })?;

        let version_resp = self
            .downloader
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

        let (asset_index, asset_index_id, asset_index_bytes) =
            if let Some(ref idx_ref) = version_info.asset_index {
                let idx_resp = self
                    .downloader
                    .fetch_bytes(
                        FetchRequest::get(&idx_ref.url, ResourceKind::Metadata),
                        cancel,
                    )
                    .await?;
                let parsed = serde_json::from_slice::<MojangAssetIndexFile>(&idx_resp.body)
                    .map_err(|err| {
                        OreError::Storage(StorageError::Serialization {
                            context: "mojang_asset_index",
                            message: err.to_string(),
                        })
                    })?;
                (parsed, Some(idx_ref.id.clone()), Some(idx_resp.body))
            } else {
                (MojangAssetIndexFile::default(), None, None)
            };

        let layout = MinecraftPathLayout {
            versions_dir: self.pools.versions_dir.clone(),
            libraries_dir: self.pools.libraries_dir.clone(),
            assets_dir: self.pools.assets_dir.clone(),
            natives_dir,
        };
        let core_plan = plan_minecraft_core(&version_info, &self.platform, &layout);
        let assets_plan = plan_minecraft_assets(&version_info.id, &asset_index, &layout.assets_dir);
        let full_plan = plan_minecraft_full(&version_info, &asset_index, &self.platform, &layout);

        Ok(VanillaPoolDownloadPlan {
            version_id: version_info.id,
            version_json_bytes: version_resp.body,
            asset_index_id,
            asset_index_bytes,
            core_plan,
            assets_plan,
            full_plan,
        })
    }
}

async fn read_if_sha1_matches(path: &Path, expected_sha1: &str) -> Option<Vec<u8>> {
    let bytes = tokio::fs::read(path).await.ok()?;
    if bytes.is_empty() {
        return None;
    }
    let expected = expected_sha1.trim().to_ascii_lowercase();
    if expected.is_empty() {
        return Some(bytes);
    }
    let actual = sha1_hex(&bytes);
    (actual == expected).then_some(bytes)
}

fn verify_optional_sha1(path: &Path, bytes: &[u8], expected_sha1: &str) -> OreResult<()> {
    let expected = expected_sha1.trim().to_ascii_lowercase();
    if expected.is_empty() {
        return Ok(());
    }
    let actual = sha1_hex(bytes);
    if actual != expected {
        return Err(OreError::Integrity {
            path: path.to_path_buf(),
            algorithm: ore_domain::HashAlgorithm::Sha1,
            expected,
            actual,
        });
    }
    Ok(())
}

fn sha1_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha1::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}
