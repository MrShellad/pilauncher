//! Instance directory scaffolding, atomic metadata writes, legacy asset materialization,
//! deployment stamps, and offline readiness verification for Java Edition instances
//! (Vanilla, Fabric, Quilt, NeoForge, and Forge).

use std::path::Path;

use chrono::{DateTime, Utc};
use ore_domain::{Instance, ModLoaderKind, OreError, OreResult, StorageError};
use ore_ports::{
    DeploymentFileCategory, InstanceReadinessReport, JavaDeploymentPlan, LegacyAssetSpec,
};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

/// Hidden marker file written atomically inside `instances/<slug>/` upon clean deployment.
pub const DEPLOYMENT_STAMP_FILE: &str = ".ore-deployed.json";

/// Maximum sample missing file labels included in [`InstanceReadinessReport::missing_files`].
const MAX_MISSING_SAMPLES: usize = 12;

/// Isolated subdirectories created inside every Java Edition instance directory.
const INSTANCE_SUBDIRS: &[&str] = &[
    "mods",
    "config",
    "saves",
    "resourcepacks",
    "shaderpacks",
    "logs",
    "screenshots",
    "natives",
];

/// Metadata stamp written atomically to `instances/<slug>/.ore-deployed.json` after deployment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstanceDeploymentStamp {
    /// Canonical deployed profile ID (`"1.21.4"` or `"1.21.4-fabric-0.16.10"`).
    #[serde(default)]
    pub profile_id: String,
    /// Deployed base Minecraft version ID.
    pub version_id: String,
    /// Deployed mod loader kind.
    #[serde(default)]
    pub loader_kind: ModLoaderKind,
    /// Concrete mod loader version (`None` for Vanilla).
    #[serde(default)]
    pub loader_version: Option<String>,
    /// Asset index ID used during deployment.
    pub asset_index_id: String,
    /// Required Java major version resolved from `<profile_id>.json`.
    pub required_java_major: u32,
    /// Count of extracted legacy native files (0 for modern MC >= 1.19).
    pub extracted_natives_count: u64,
    /// Count of materialized legacy/virtual asset files.
    pub materialized_legacy_assets: u64,
    /// UTC timestamp when deployment succeeded.
    pub deployed_at: DateTime<Utc>,
}

/// Ensures the isolated instance root and standard Minecraft subdirectories exist on disk.
pub async fn scaffold_instance_dirs(instance_dir: &Path) -> OreResult<()> {
    tokio::fs::create_dir_all(instance_dir)
        .await
        .map_err(|err| io_err(instance_dir, err))?;
    for sub in INSTANCE_SUBDIRS {
        let dir = instance_dir.join(sub);
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(|err| io_err(&dir, err))?;
    }
    Ok(())
}

/// Atomically writes `bytes` to `target` using a same-directory `.part.<uuid>` temp file + rename.
pub async fn write_file_atomic(target: &Path, bytes: &[u8]) -> OreResult<()> {
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|err| io_err(parent, err))?;
    }
    let tmp_name = format!(
        "{}.part.{}",
        target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file"),
        Uuid::new_v4().simple()
    );
    let tmp_path = target.with_file_name(tmp_name);
    tokio::fs::write(&tmp_path, bytes)
        .await
        .map_err(|err| io_err(&tmp_path, err))?;
    if let Err(err) = tokio::fs::rename(&tmp_path, target).await {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(io_err(target, err));
    }
    Ok(())
}

/// Copies shared content-addressed asset objects into legacy `virtual/legacy/` or
/// `instances/<slug>/resources/` locations when required by pre-1.7.2 versions.
pub async fn materialize_legacy_assets(
    specs: &[LegacyAssetSpec],
    cancel: &CancellationToken,
) -> OreResult<u64> {
    if specs.is_empty() {
        return Ok(0);
    }

    let mut copied = 0_u64;
    for spec in specs {
        if cancel.is_cancelled() {
            return Err(OreError::Cancelled);
        }
        if !tokio::fs::try_exists(&spec.object_path)
            .await
            .unwrap_or(false)
        {
            continue;
        }
        let src_len = tokio::fs::metadata(&spec.object_path)
            .await
            .map(|m| m.len())
            .unwrap_or(0);
        if let Ok(dst_meta) = tokio::fs::metadata(&spec.target_path).await
            && dst_meta.len() == src_len
            && src_len > 0
        {
            continue;
        }
        if let Some(parent) = spec.target_path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|err| io_err(parent, err))?;
        }
        tokio::fs::copy(&spec.object_path, &spec.target_path)
            .await
            .map_err(|err| io_err(&spec.target_path, err))?;
        copied = copied.saturating_add(1);
    }
    Ok(copied)
}

/// Verifies all files declared in `plan` and the instance's natives directory on a blocking thread.
///
/// Checks existence and expected byte size for every artifact (fast even for 3,000+ asset objects).
pub fn verify_deployment_files(
    instance: &Instance,
    plan: &JavaDeploymentPlan,
    instance_dir: &Path,
) -> InstanceReadinessReport {
    let mut version_json_ok = false;
    let mut client_jar_ok = false;
    let mut asset_index_ok = plan.asset_index_path.is_none();
    let mut libraries_ok = 0_u64;
    let mut libraries_total = 0_u64;
    let mut assets_ok = 0_u64;
    let mut assets_total = 0_u64;
    let mut missing_files = Vec::new();
    let mut total_missing_files = 0_u64;

    for spec in &plan.verification_files {
        let intact = match std::fs::metadata(&spec.path) {
            Ok(meta) if meta.is_file() => match spec.expected_size {
                Some(expected) if expected > 0 => meta.len() == expected,
                _ => meta.len() > 0,
            },
            _ => false,
        };

        match spec.category {
            DeploymentFileCategory::VersionJson => {
                version_json_ok = intact;
            }
            DeploymentFileCategory::ClientJar => {
                client_jar_ok = intact;
            }
            DeploymentFileCategory::AssetIndex => {
                asset_index_ok = intact;
            }
            DeploymentFileCategory::LogConfig => {}
            DeploymentFileCategory::Library
            | DeploymentFileCategory::NativeArchive
            | DeploymentFileCategory::LoaderOutput => {
                libraries_total = libraries_total.saturating_add(1);
                if intact {
                    libraries_ok = libraries_ok.saturating_add(1);
                }
            }
            DeploymentFileCategory::AssetObject => {
                assets_total = assets_total.saturating_add(1);
                if intact {
                    assets_ok = assets_ok.saturating_add(1);
                }
            }
        }

        if !intact {
            total_missing_files = total_missing_files.saturating_add(1);
            if missing_files.len() < MAX_MISSING_SAMPLES {
                missing_files.push(spec.label.clone());
            }
        }
    }

    // Check natives directory readiness when legacy natives require extraction.
    let natives_dir = instance_dir.join("natives");
    let natives_ready = if plan.native_extractions.is_empty() {
        true
    } else {
        std::fs::read_dir(&natives_dir)
            .ok()
            .and_then(|mut rd| rd.next())
            .is_some()
    };
    if !natives_ready {
        total_missing_files = total_missing_files.saturating_add(1);
        if missing_files.len() < MAX_MISSING_SAMPLES {
            missing_files.push(format!("natives:{}", instance.slug));
        }
    }

    // Check legacy virtual/resources asset copies when required.
    for legacy in &plan.legacy_assets {
        if !legacy.target_path.is_file() {
            total_missing_files = total_missing_files.saturating_add(1);
            if missing_files.len() < MAX_MISSING_SAMPLES {
                missing_files.push(format!("legacy-asset:{}", legacy.logical_path));
            }
        }
    }

    let instance_dir_exists = instance_dir.is_dir();
    if !instance_dir_exists {
        total_missing_files = total_missing_files.saturating_add(1);
        if missing_files.len() < MAX_MISSING_SAMPLES {
            missing_files.push(format!("instance-dir:{}", instance.slug));
        }
    }

    let is_ready = version_json_ok
        && client_jar_ok
        && asset_index_ok
        && natives_ready
        && instance_dir_exists
        && total_missing_files == 0;

    InstanceReadinessReport {
        instance_id: instance.id,
        version_id: instance.game_version.clone(),
        is_ready,
        required_java_major: plan.required_java_major,
        java_ready: false, // Enriched by L3 InstanceService with JavaService bindings/cache.
        resolved_java_path: None,
        resolved_java_version: None,
        version_json_ok,
        client_jar_ok,
        asset_index_ok,
        libraries_ok,
        libraries_total,
        assets_ok,
        assets_total,
        natives_ready,
        missing_files,
        total_missing_files,
    }
}

/// Safely removes an incomplete instance directory strictly confined beneath `instances_root`.
///
/// Refuses to operate if `instance_dir` is not an immediate child of `instances_root`.
pub async fn remove_instance_dir_safely(
    instances_root: &Path,
    instance_dir: &Path,
) -> OreResult<()> {
    if instance_dir.parent() != Some(instances_root) {
        return Err(OreError::Validation(format!(
            "refusing to delete directory outside instances root: {}",
            instance_dir.display()
        )));
    }
    if tokio::fs::try_exists(instance_dir).await.unwrap_or(false) {
        tokio::fs::remove_dir_all(instance_dir)
            .await
            .map_err(|err| io_err(instance_dir, err))?;
    }
    Ok(())
}

/// Removes an incomplete `versions/<profile_id>/` directory when `<profile_id>.json` was NOT
/// committed yet (e.g., cancelled or failed mid-download), preventing unusable half-downloaded
/// version directories while leaving complete, verified versions untouched.
pub async fn cleanup_incomplete_version_dir(
    versions_root: &Path,
    profile_id: &str,
) -> OreResult<()> {
    let trimmed = profile_id.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
    {
        return Ok(());
    }
    let version_dir = versions_root.join(trimmed);
    let version_json = version_dir.join(format!("{trimmed}.json"));
    if tokio::fs::try_exists(&version_json).await.unwrap_or(false) {
        return Ok(());
    }
    if tokio::fs::try_exists(&version_dir).await.unwrap_or(false) {
        tokio::fs::remove_dir_all(&version_dir)
            .await
            .map_err(|err| io_err(&version_dir, err))?;
    }
    Ok(())
}

/// Returns `true` when `instance_dir` contains either a completed `.ore-deployed.json` stamp
/// or at least one user world inside `saves/`, indicating user data that must be preserved.
pub async fn instance_has_preserved_user_data(instance_dir: &Path) -> bool {
    if tokio::fs::try_exists(instance_dir.join(DEPLOYMENT_STAMP_FILE))
        .await
        .unwrap_or(false)
    {
        return true;
    }
    let saves_dir = instance_dir.join("saves");
    match tokio::fs::read_dir(&saves_dir).await {
        Ok(mut rd) => rd.next_entry().await.ok().flatten().is_some(),
        Err(_) => false,
    }
}

fn io_err(path: &Path, err: std::io::Error) -> OreError {
    OreError::Storage(StorageError::Io {
        path: path.to_path_buf(),
        message: err.to_string(),
    })
}
