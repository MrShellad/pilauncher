//! End-to-end integration tests for [`ore_edition_java::JavaEditionRuntime`]
//! covering Vanilla & Mod Loader deployment, installer archive extraction,
//! legacy native extraction, legacy asset materialization, offline integrity
//! verification, broken-file detection, and incremental repair.

use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use async_trait::async_trait;
use chrono::Utc;
use ore_domain::{
    DownloadSettings, EditionInstanceConfig, GameEdition, Instance, InstanceStatus,
    JavaInstanceConfig, ModLoaderKind, OreError, OreResult, ResourceKind, TaskStage,
};
use ore_edition_java::{DEPLOYMENT_STAMP_FILE, JavaEditionPaths, JavaEditionRuntime};
use ore_ports::{
    ConnectivityProbeReport, ConnectivityProbeRequest, DeploymentFileCategory, DownloadJob,
    DownloadOptions, DownloadPlan, DownloadReport, Downloader, EditionRuntime, FetchRequest,
    FetchResponse, GameVersionEntry, InstallerExtractionSpec, JavaDeploymentPlan,
    JavaLaunchMetadata, JavaMetadataSource, LegacyAssetSpec, LoaderVersionsCatalog,
    NativeExtractionSpec, ProgressCallback, VerifiedFileSpec,
};
use sha1::{Digest as _, Sha1};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

fn sha1_hex(bytes: &[u8]) -> String {
    let mut h = Sha1::new();
    h.update(bytes);
    hex::encode(h.finalize())
}

fn make_native_jar_bytes() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default();
        writer.start_file("META-INF/MANIFEST.MF", opts)?;
        writer.write_all(b"Manifest-Version: 1.0\n")?;
        writer.start_file("lwjgl64.dll", opts)?;
        writer.write_all(b"fake-native-binary")?;
        writer.finish()?;
    }
    Ok(buf.into_inner())
}

struct MockDownloader {
    payloads: HashMap<String, Vec<u8>>,
    downloaded_count: AtomicU64,
}

#[async_trait]
impl Downloader for MockDownloader {
    async fn download_batch(
        &self,
        jobs: Vec<DownloadJob>,
        options: DownloadOptions,
        cancel: CancellationToken,
        on_progress: Option<ProgressCallback>,
    ) -> OreResult<DownloadReport> {
        let stage = options.stage;
        let plan = DownloadPlan {
            options,
            stages: vec![ore_ports::DownloadStagePlan { stage, jobs }],
        };
        self.download_plan(plan, cancel, on_progress).await
    }

    async fn download_plan(
        &self,
        plan: DownloadPlan,
        cancel: CancellationToken,
        _on_progress: Option<ProgressCallback>,
    ) -> OreResult<DownloadReport> {
        let mut report = DownloadReport::default();
        for stage in plan.stages {
            for job in stage.jobs {
                if cancel.is_cancelled() {
                    return Err(OreError::Cancelled);
                }
                if let Ok(meta) = tokio::fs::metadata(&job.dest_path).await
                    && job.expected_size.is_none_or(|sz| meta.len() == sz)
                {
                    report.skipped_files += 1;
                    continue;
                }
                let data = self
                    .payloads
                    .get(&job.url)
                    .ok_or_else(|| OreError::NotFound {
                        entity: "mock_url",
                        id: job.url.clone(),
                    })?;
                if let Some(parent) = job.dest_path.parent() {
                    tokio::fs::create_dir_all(parent).await.map_err(|err| {
                        OreError::Storage(ore_domain::StorageError::Io {
                            path: parent.to_path_buf(),
                            message: err.to_string(),
                        })
                    })?;
                }
                tokio::fs::write(&job.dest_path, data)
                    .await
                    .map_err(|err| {
                        OreError::Storage(ore_domain::StorageError::Io {
                            path: job.dest_path.clone(),
                            message: err.to_string(),
                        })
                    })?;
                report.downloaded_files += 1;
                report.bytes_transferred += data.len() as u64;
                self.downloaded_count.fetch_add(1, Ordering::Relaxed);
            }
        }
        Ok(report)
    }

    async fn fetch_bytes(
        &self,
        _request: FetchRequest,
        _cancel: CancellationToken,
    ) -> OreResult<FetchResponse> {
        Err(OreError::Validation("unused".to_owned()))
    }

    fn reconfigure(&self, _settings: &DownloadSettings) -> OreResult<()> {
        Ok(())
    }

    async fn probe_connectivity(
        &self,
        _settings: &DownloadSettings,
        _request: ConnectivityProbeRequest,
        _cancel: CancellationToken,
    ) -> OreResult<ConnectivityProbeReport> {
        Err(OreError::Validation("unused".to_owned()))
    }
}

struct MockMetadata {
    plan_template: JavaDeploymentPlan,
}

#[async_trait]
impl JavaMetadataSource for MockMetadata {
    async fn list_versions(&self, _force_refresh: bool) -> OreResult<Vec<GameVersionEntry>> {
        Ok(vec![GameVersionEntry {
            id: self.plan_template.version_id.clone(),
            release_type: "release".to_owned(),
            release_time: Utc::now(),
        }])
    }

    async fn list_loader_versions(
        &self,
        game_version: &str,
        loader_kind: ModLoaderKind,
        _force_refresh: bool,
        _cancel: CancellationToken,
    ) -> OreResult<LoaderVersionsCatalog> {
        Ok(LoaderVersionsCatalog {
            game_version: game_version.to_owned(),
            loader_kind,
            supported: true,
            versions: Vec::new(),
            from_cache: true,
        })
    }

    async fn resolve_deployment(
        &self,
        _game_version: &str,
        _loader_kind: ModLoaderKind,
        _loader_version: Option<&str>,
        _instance_dir: &Path,
        _force_refresh_metadata: bool,
        _cancel: CancellationToken,
    ) -> OreResult<JavaDeploymentPlan> {
        Ok(self.plan_template.clone())
    }

    async fn load_cached_deployment(
        &self,
        _game_version: &str,
        _loader_kind: ModLoaderKind,
        _loader_version: Option<&str>,
        _instance_dir: &Path,
    ) -> OreResult<Option<JavaDeploymentPlan>> {
        if self.plan_template.version_json_path.is_file() {
            Ok(Some(self.plan_template.clone()))
        } else {
            Ok(None)
        }
    }

    async fn load_launch_metadata(
        &self,
        game_version: &str,
        loader_kind: ModLoaderKind,
        loader_version: Option<&str>,
        instance_dir: &Path,
        _has_custom_resolution: bool,
    ) -> OreResult<JavaLaunchMetadata> {
        let client_jar_path = self.plan_template.client_jar_path.clone();
        Ok(JavaLaunchMetadata {
            profile_id: self.plan_template.profile_id.clone(),
            version_id: game_version.to_owned(),
            loader_kind,
            loader_version: loader_version.map(str::to_owned),
            release_type: "release".to_owned(),
            main_class: if loader_kind == ModLoaderKind::Fabric {
                "net.fabricmc.loader.impl.launch.knot.KnotClient".to_owned()
            } else {
                "net.minecraft.client.main.Main".to_owned()
            },
            required_java_major: self.plan_template.required_java_major,
            asset_index_id: self.plan_template.asset_index_id.clone(),
            assets_dir_for_launch: instance_dir.to_path_buf(),
            client_jar_path: client_jar_path.clone(),
            classpath_entries: vec![client_jar_path],
            natives_dir: instance_dir.join("natives"),
            libraries_dir: instance_dir.to_path_buf(),
            log4j_argument: None,
            jvm_arg_templates: Vec::new(),
            game_arg_templates: vec![
                "--username".to_owned(),
                "${auth_player_name}".to_owned(),
                "--accessToken".to_owned(),
                "${auth_access_token}".to_owned(),
            ],
        })
    }
}

#[tokio::test]
async fn vanilla_deploy_verifies_extracts_natives_and_repairs_missing_files()
-> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir().join(format!("ore-je-deploy-{}", Uuid::new_v4()));
    let paths = JavaEditionPaths::from_root(&root);
    let instance_dir = paths.instance_dir("vanilla-1214");

    let client_bytes = b"fake-minecraft-client-jar-payload".to_vec();
    let lib_bytes = b"fake-library-jar".to_vec();
    let native_jar_bytes = make_native_jar_bytes()?;
    let asset_bytes = b"fake-ogg-sound".to_vec();
    let asset_hash = sha1_hex(&asset_bytes);

    let version_json_path = paths.versions_dir.join("1.21.4").join("1.21.4.json");
    let client_jar_path = paths.versions_dir.join("1.21.4").join("1.21.4.jar");
    let index_json_path = paths.assets_dir.join("indexes").join("19.json");
    let lib_path = paths
        .libraries_dir
        .join("com/mojang/logging/1.2.7/logging-1.2.7.jar");
    let native_jar_path = paths.libraries_dir.join("org/lwjgl/lwjgl-natives.jar");
    let asset_obj_path = paths
        .assets_dir
        .join("objects")
        .join(&asset_hash[..2])
        .join(&asset_hash);
    let legacy_target_path = paths
        .assets_dir
        .join("virtual")
        .join("legacy")
        .join("sound/click.ogg");

    let version_json_bytes = br#"{"id":"1.21.4"}"#.to_vec();
    let index_json_bytes = br#"{"objects":{}}"#.to_vec();

    let mut payloads = HashMap::new();
    payloads.insert("https://mock/client.jar".to_owned(), client_bytes.clone());
    payloads.insert("https://mock/lib.jar".to_owned(), lib_bytes.clone());
    payloads.insert(
        "https://mock/natives.jar".to_owned(),
        native_jar_bytes.clone(),
    );
    payloads.insert("https://mock/asset".to_owned(), asset_bytes.clone());

    let core_plan = DownloadPlan::new("Minecraft 1.21.4", ResourceKind::MinecraftClient)
        .add_stage(
            TaskStage::DownloadingClient,
            vec![
                DownloadJob::new(
                    "client:1.21.4",
                    ResourceKind::MinecraftClient,
                    "https://mock/client.jar",
                    client_jar_path.clone(),
                )
                .with_size(client_bytes.len() as u64),
            ],
        )
        .add_stage(
            TaskStage::DownloadingLibraries,
            vec![
                DownloadJob::new(
                    "lib:logging",
                    ResourceKind::MinecraftLibrary,
                    "https://mock/lib.jar",
                    lib_path.clone(),
                )
                .with_size(lib_bytes.len() as u64),
                DownloadJob::new(
                    "native:lwjgl",
                    ResourceKind::NativeLibrary,
                    "https://mock/natives.jar",
                    native_jar_path.clone(),
                )
                .with_size(native_jar_bytes.len() as u64),
            ],
        );

    let assets_plan = DownloadPlan::new("Minecraft 1.21.4 assets", ResourceKind::MinecraftAsset)
        .add_stage(
            TaskStage::DownloadingAssets,
            vec![
                DownloadJob::new(
                    format!("asset:{asset_hash}"),
                    ResourceKind::MinecraftAsset,
                    "https://mock/asset",
                    asset_obj_path.clone(),
                )
                .with_size(asset_bytes.len() as u64),
            ],
        );

    let plan_template = JavaDeploymentPlan {
        profile_id: "1.21.4".to_owned(),
        version_id: "1.21.4".to_owned(),
        loader_kind: ModLoaderKind::Vanilla,
        loader_version: None,
        required_java_major: 21,
        asset_index_id: "19".to_owned(),
        client_jar_path: client_jar_path.clone(),
        version_json_path: version_json_path.clone(),
        version_json_bytes: version_json_bytes.clone(),
        vanilla_version_json_path: None,
        vanilla_version_json_bytes: None,
        asset_index_path: Some(index_json_path.clone()),
        asset_index_bytes: Some(index_json_bytes.clone()),
        core_plan,
        assets_plan,
        installer_jar_path: None,
        installer_extractions: Vec::new(),
        loader_processors: Vec::new(),
        processor_data: BTreeMap::new(),
        native_extractions: vec![NativeExtractionSpec {
            label: "native:lwjgl".to_owned(),
            archive_path: native_jar_path.clone(),
            exclude_prefixes: vec!["META-INF/".to_owned()],
        }],
        legacy_assets: vec![LegacyAssetSpec {
            logical_path: "sound/click.ogg".to_owned(),
            object_path: asset_obj_path.clone(),
            target_path: legacy_target_path.clone(),
            expected_sha1: asset_hash.clone(),
        }],
        verification_files: vec![
            VerifiedFileSpec {
                label: "version-json:1.21.4".to_owned(),
                path: version_json_path.clone(),
                expected_sha1: None,
                expected_size: Some(version_json_bytes.len() as u64),
                category: DeploymentFileCategory::VersionJson,
            },
            VerifiedFileSpec {
                label: "client:1.21.4".to_owned(),
                path: client_jar_path.clone(),
                expected_sha1: None,
                expected_size: Some(client_bytes.len() as u64),
                category: DeploymentFileCategory::ClientJar,
            },
            VerifiedFileSpec {
                label: "asset-index:19".to_owned(),
                path: index_json_path.clone(),
                expected_sha1: None,
                expected_size: Some(index_json_bytes.len() as u64),
                category: DeploymentFileCategory::AssetIndex,
            },
            VerifiedFileSpec {
                label: "lib:logging".to_owned(),
                path: lib_path.clone(),
                expected_sha1: None,
                expected_size: Some(lib_bytes.len() as u64),
                category: DeploymentFileCategory::Library,
            },
            VerifiedFileSpec {
                label: "native:lwjgl".to_owned(),
                path: native_jar_path.clone(),
                expected_sha1: None,
                expected_size: Some(native_jar_bytes.len() as u64),
                category: DeploymentFileCategory::NativeArchive,
            },
            VerifiedFileSpec {
                label: format!("asset:{asset_hash}"),
                path: asset_obj_path.clone(),
                expected_sha1: None,
                expected_size: Some(asset_bytes.len() as u64),
                category: DeploymentFileCategory::AssetObject,
            },
        ],
    };

    let downloader = Arc::new(MockDownloader {
        payloads,
        downloaded_count: AtomicU64::new(0),
    });
    let metadata = Arc::new(MockMetadata { plan_template });
    let runtime = JavaEditionRuntime::new(metadata, downloader.clone(), paths);

    let now = Utc::now();
    let instance = Instance {
        id: Uuid::new_v4(),
        slug: "vanilla-1214".to_owned(),
        name: "Vanilla 1.21.4".to_owned(),
        edition: GameEdition::Java,
        game_version: "1.21.4".to_owned(),
        loader_kind: ModLoaderKind::Vanilla,
        loader_version: None,
        icon_ref: None,
        status: InstanceStatus::Draft,
        edition_config: EditionInstanceConfig::Java(JavaInstanceConfig::default()),
        total_play_secs: 0,
        last_played_at: None,
        created_at: now,
        updated_at: now,
    };

    // Before deployment, verify reports not ready.
    let before = runtime.verify_instance(&instance).await?;
    assert!(!before.is_ready);
    assert!(!before.version_json_ok);

    // Run full deployment.
    runtime
        .prepare_instance(&instance, CancellationToken::new(), None)
        .await?;
    assert_eq!(downloader.downloaded_count.load(Ordering::Relaxed), 4);
    assert!(instance_dir.join("mods").is_dir());
    assert!(instance_dir.join("config").is_dir());
    assert!(instance_dir.join("saves").is_dir());
    assert!(instance_dir.join("resourcepacks").is_dir());
    assert!(instance_dir.join("natives/lwjgl64.dll").is_file());
    assert!(!instance_dir.join("natives/META-INF").exists());
    assert!(legacy_target_path.is_file());
    assert!(instance_dir.join(DEPLOYMENT_STAMP_FILE).is_file());

    // Offline verify reports 100% ready.
    let after = runtime.verify_instance(&instance).await?;
    assert!(after.is_ready);
    assert!(after.version_json_ok);
    assert!(after.client_jar_ok);
    assert!(after.asset_index_ok);
    assert_eq!(after.libraries_ok, 2);
    assert_eq!(after.libraries_total, 2);
    assert_eq!(after.assets_ok, 1);
    assert_eq!(after.assets_total, 1);
    assert!(after.natives_ready);
    assert!(after.missing_files.is_empty());

    // Delete client.jar -> verify detects exact missing artifact -> re-deploy downloads ONLY client.jar!
    tokio::fs::remove_file(&client_jar_path).await?;
    let broken = runtime.verify_instance(&instance).await?;
    assert!(!broken.is_ready);
    assert!(!broken.client_jar_ok);
    assert_eq!(broken.total_missing_files, 1);
    assert_eq!(broken.missing_files, vec!["client:1.21.4".to_owned()]);

    runtime
        .prepare_instance(&instance, CancellationToken::new(), None)
        .await?;
    assert_eq!(downloader.downloaded_count.load(Ordering::Relaxed), 5);
    assert!(runtime.verify_instance(&instance).await?.is_ready);

    let _ = std::fs::remove_dir_all(&root);
    Ok(())
}

#[tokio::test]
async fn mod_loader_deploy_extracts_embedded_installer_libs_and_verifies_ready()
-> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir().join(format!("ore-je-loader-{}", Uuid::new_v4()));
    let paths = JavaEditionPaths::from_root(&root);
    let instance_dir = paths.instance_dir("fabric-1214");

    // Prepare a mock installer ZIP containing an embedded universal JAR.
    let installer_path = paths
        .versions_dir
        .join("1.21.4-forge-54.1.0")
        .join("installer.jar");
    std::fs::create_dir_all(installer_path.parent().ok_or("missing parent")?)?;
    {
        let f = std::fs::File::create(&installer_path)?;
        let mut zip = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file(
            "maven/net/minecraftforge/forge/1.21.4-54.1.0/forge-1.21.4-54.1.0-universal.jar",
            opts,
        )?;
        zip.write_all(b"embedded-forge-universal-jar")?;
        zip.finish()?;
    }

    let client_bytes = b"shared-vanilla-1214-client-jar".to_vec();
    let loader_lib_bytes = b"forge-bootstrap-lib".to_vec();
    let client_jar_path = paths.versions_dir.join("1.21.4").join("1.21.4.jar");
    let vanilla_json_path = paths.versions_dir.join("1.21.4").join("1.21.4.json");
    let profile_json_path = paths
        .versions_dir
        .join("1.21.4-forge-54.1.0")
        .join("1.21.4-forge-54.1.0.json");
    let loader_lib_path = paths
        .libraries_dir
        .join("cpw/mods/bootstraplauncher/2.0.2/bootstraplauncher-2.0.2.jar");
    let embedded_universal_path = paths
        .libraries_dir
        .join("net/minecraftforge/forge/1.21.4-54.1.0/forge-1.21.4-54.1.0-universal.jar");

    let profile_json_bytes = br#"{"id":"1.21.4-forge-54.1.0","inheritsFrom":"1.21.4"}"#.to_vec();
    let vanilla_json_bytes = br#"{"id":"1.21.4"}"#.to_vec();

    let mut payloads = HashMap::new();
    payloads.insert("https://mock/client.jar".to_owned(), client_bytes.clone());
    payloads.insert(
        "https://mock/bootstrap.jar".to_owned(),
        loader_lib_bytes.clone(),
    );

    let core_plan = DownloadPlan::new("Minecraft 1.21.4 Forge", ResourceKind::MinecraftClient)
        .add_stage(
            TaskStage::DownloadingClient,
            vec![
                DownloadJob::new(
                    "client:1.21.4",
                    ResourceKind::MinecraftClient,
                    "https://mock/client.jar",
                    client_jar_path.clone(),
                )
                .with_size(client_bytes.len() as u64),
            ],
        )
        .add_stage(
            TaskStage::DownloadingLibraries,
            vec![
                DownloadJob::new(
                    "lib:bootstraplauncher",
                    ResourceKind::MinecraftLibrary,
                    "https://mock/bootstrap.jar",
                    loader_lib_path.clone(),
                )
                .with_size(loader_lib_bytes.len() as u64),
            ],
        );

    let plan_template = JavaDeploymentPlan {
        profile_id: "1.21.4-forge-54.1.0".to_owned(),
        version_id: "1.21.4".to_owned(),
        loader_kind: ModLoaderKind::Forge,
        loader_version: Some("54.1.0".to_owned()),
        required_java_major: 21,
        asset_index_id: "19".to_owned(),
        client_jar_path: client_jar_path.clone(),
        version_json_path: profile_json_path.clone(),
        version_json_bytes: profile_json_bytes.clone(),
        vanilla_version_json_path: Some(vanilla_json_path.clone()),
        vanilla_version_json_bytes: Some(vanilla_json_bytes),
        asset_index_path: None,
        asset_index_bytes: None,
        core_plan,
        assets_plan: DownloadPlan::new("assets", ResourceKind::MinecraftAsset),
        installer_jar_path: Some(installer_path.clone()),
        installer_extractions: vec![InstallerExtractionSpec {
            archive_path: installer_path,
            entry_name:
                "maven/net/minecraftforge/forge/1.21.4-54.1.0/forge-1.21.4-54.1.0-universal.jar"
                    .to_owned(),
            target_path: embedded_universal_path.clone(),
        }],
        loader_processors: Vec::new(),
        processor_data: BTreeMap::new(),
        native_extractions: Vec::new(),
        legacy_assets: Vec::new(),
        verification_files: vec![
            VerifiedFileSpec {
                label: "version-json:1.21.4-forge-54.1.0".to_owned(),
                path: profile_json_path.clone(),
                expected_sha1: None,
                expected_size: Some(profile_json_bytes.len() as u64),
                category: DeploymentFileCategory::VersionJson,
            },
            VerifiedFileSpec {
                label: "client:1.21.4".to_owned(),
                path: client_jar_path.clone(),
                expected_sha1: None,
                expected_size: Some(client_bytes.len() as u64),
                category: DeploymentFileCategory::ClientJar,
            },
            VerifiedFileSpec {
                label: "lib:bootstraplauncher".to_owned(),
                path: loader_lib_path.clone(),
                expected_sha1: None,
                expected_size: Some(loader_lib_bytes.len() as u64),
                category: DeploymentFileCategory::Library,
            },
            VerifiedFileSpec {
                label: "lib:forge-universal".to_owned(),
                path: embedded_universal_path.clone(),
                expected_sha1: None,
                expected_size: None,
                category: DeploymentFileCategory::LoaderOutput,
            },
        ],
    };

    let downloader = Arc::new(MockDownloader {
        payloads,
        downloaded_count: AtomicU64::new(0),
    });
    let metadata = Arc::new(MockMetadata { plan_template });
    let runtime = JavaEditionRuntime::new(metadata, downloader, paths);

    let now = Utc::now();
    let instance = Instance {
        id: Uuid::new_v4(),
        slug: "fabric-1214".to_owned(),
        name: "Minecraft 1.21.4 Forge".to_owned(),
        edition: GameEdition::Java,
        game_version: "1.21.4".to_owned(),
        loader_kind: ModLoaderKind::Forge,
        loader_version: Some("54.1.0".to_owned()),
        icon_ref: None,
        status: InstanceStatus::Draft,
        edition_config: EditionInstanceConfig::Java(JavaInstanceConfig::default()),
        total_play_secs: 0,
        last_played_at: None,
        created_at: now,
        updated_at: now,
    };

    runtime
        .prepare_instance(&instance, CancellationToken::new(), None)
        .await?;

    assert!(profile_json_path.is_file());
    assert!(vanilla_json_path.is_file());
    assert!(embedded_universal_path.is_file());
    assert!(instance_dir.join("mods").is_dir());
    assert!(instance_dir.join("config").is_dir());

    let report = runtime.verify_instance(&instance).await?;
    assert!(report.is_ready);
    assert_eq!(report.libraries_ok, 2);
    assert_eq!(report.libraries_total, 2);

    let _ = std::fs::remove_dir_all(&root);
    Ok(())
}
