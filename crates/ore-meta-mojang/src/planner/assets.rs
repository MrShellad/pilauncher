//! Pure shared asset object planner and legacy virtual/`map_to_resources` asset mapper.

use std::collections::HashSet;
use std::path::Path;

use ore_domain::{ResourceKind, TaskStage};
use ore_ports::{
    DeploymentFileCategory, DownloadJob, DownloadPlan, LegacyAssetSpec, VerifiedFileSpec,
};

use crate::version_info::{MojangAssetIndexFile, MojangVersionInfo};

use super::{MOJANG_RESOURCES_BASE_URL, join_relative_unix};

/// Pure planner converting a parsed Mojang [`MojangAssetIndexFile`] into deduplicated
/// content-addressed asset object [`DownloadJob`]s beneath `assets_dir/objects/<hh>/<hash>`.
pub fn plan_minecraft_assets(
    version_id: &str,
    asset_index: &MojangAssetIndexFile,
    assets_dir: &Path,
) -> DownloadPlan {
    let (plan, _) = build_assets_artifacts(version_id, asset_index, assets_dir);
    plan
}

pub(super) fn build_assets_artifacts(
    version_id: &str,
    asset_index: &MojangAssetIndexFile,
    assets_dir: &Path,
) -> (DownloadPlan, Vec<VerifiedFileSpec>) {
    let mut seen_hashes = HashSet::with_capacity(asset_index.objects.len());
    let mut jobs = Vec::with_capacity(asset_index.objects.len());
    let mut verify = Vec::with_capacity(asset_index.objects.len());

    for obj in asset_index.objects.values() {
        let hash = obj.hash.trim().to_ascii_lowercase();
        if hash.len() < 2 || !seen_hashes.insert(hash.clone()) {
            continue;
        }
        let prefix = &hash[..2];
        let url = format!("{MOJANG_RESOURCES_BASE_URL}/{prefix}/{hash}");
        let dest = assets_dir.join("objects").join(prefix).join(&hash);
        let label = format!("asset:{hash}");

        jobs.push(
            DownloadJob::new(
                label.clone(),
                ResourceKind::MinecraftAsset,
                url,
                dest.clone(),
            )
            .with_sha1(hash.clone())
            .with_size(obj.size),
        );
        verify.push(VerifiedFileSpec {
            label,
            path: dest,
            expected_sha1: Some(hash),
            expected_size: Some(obj.size),
            category: DeploymentFileCategory::AssetObject,
        });
    }

    let plan = DownloadPlan::new_localized(
        ore_domain::LocalizedText::new(
            "tasks.title.mc_assets",
            format!("Minecraft {version_id} Assets"),
        )
        .with_param("version", version_id),
        ResourceKind::MinecraftAsset,
    )
    .add_stage(TaskStage::DownloadingAssets, jobs);

    (plan, verify)
}

pub(super) fn build_legacy_asset_mappings(
    version: &MojangVersionInfo,
    asset_index: &MojangAssetIndexFile,
    assets_dir: &Path,
    instance_dir: &Path,
) -> Vec<LegacyAssetSpec> {
    let is_legacy_virtual = asset_index.is_virtual || version.assets.as_deref() == Some("legacy");
    let map_to_resources = asset_index.map_to_resources;
    if !is_legacy_virtual && !map_to_resources {
        return Vec::new();
    }

    let target_root = if map_to_resources {
        instance_dir.join("resources")
    } else {
        assets_dir.join("virtual").join("legacy")
    };

    let mut out = Vec::with_capacity(asset_index.objects.len());
    for (logical_path, obj) in &asset_index.objects {
        let hash = obj.hash.trim().to_ascii_lowercase();
        if hash.len() < 2 {
            continue;
        }
        let object_path = assets_dir.join("objects").join(&hash[..2]).join(&hash);
        let target_path = join_relative_unix(&target_root, logical_path);
        out.push(LegacyAssetSpec {
            logical_path: logical_path.clone(),
            object_path,
            target_path,
            expected_sha1: hash,
        });
    }
    out
}
