use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ore_domain::{CpuArch, ModLoaderKind, TaskStage};
use ore_ports::DeploymentFileCategory;

use crate::rules::{TargetOs, TargetPlatform};
use crate::version_info::{MojangAssetIndexFile, MojangVersionInfo};

use super::{
    LoaderPlanInputs, MinecraftPathLayout, build_java_deployment_plan, plan_minecraft_full,
};

#[test]
fn plans_minecraft_core_log_config_and_deduplicates_shared_assets()
-> Result<(), Box<dyn std::error::Error>> {
    let version_json = r#"{
        "id": "1.21.4",
        "type": "release",
        "javaVersion": { "component": "java-runtime-delta", "majorVersion": 21 },
        "assetIndex": {
            "id": "19",
            "sha1": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "size": 1200,
            "totalSize": 2048,
            "url": "https://piston-meta.mojang.com/v1/packages/aaa/19.json"
        },
        "logging": {
            "client": {
                "argument": "-Dlog4j.configurationFile=${path}",
                "file": {
                    "id": "client-1.12.xml",
                    "sha1": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
                    "size": 888,
                    "url": "https://piston-data.mojang.com/v1/objects/eee/client-1.12.xml"
                },
                "type": "log4j2-xml"
            }
        },
        "downloads": {
            "client": {
                "sha1": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                "size": 25000000,
                "url": "https://piston-data.mojang.com/v1/objects/bbb/client.jar"
            }
        },
        "libraries": [
            {
                "name": "com.mojang:logging:1.2.7",
                "downloads": {
                    "artifact": {
                        "path": "com/mojang/logging/1.2.7/logging-1.2.7.jar",
                        "sha1": "cccccccccccccccccccccccccccccccccccccccc",
                        "size": 15000,
                        "url": "https://libraries.minecraft.net/com/mojang/logging/1.2.7/logging-1.2.7.jar"
                    }
                }
            },
            {
                "name": "org.lwjgl:lwjgl-macos:3.3.3",
                "rules": [{ "action": "allow", "os": { "name": "osx" } }],
                "downloads": {
                    "artifact": {
                        "path": "org/lwjgl/lwjgl-macos/3.3.3/lwjgl-macos-3.3.3.jar",
                        "sha1": "dddddddddddddddddddddddddddddddddddddddd",
                        "size": 4000,
                        "url": "https://libraries.minecraft.net/org/lwjgl/lwjgl-macos/3.3.3/lwjgl-macos-3.3.3.jar"
                    }
                }
            }
        ]
    }"#;

    let asset_json = r#"{
        "objects": {
            "minecraft/lang/zh_cn.json": { "hash": "1234567890abcdef1234567890abcdef12345678", "size": 512 },
            "minecraft/lang/duplicate.json": { "hash": "1234567890abcdef1234567890abcdef12345678", "size": 512 },
            "minecraft/sounds/click.ogg": { "hash": "abcdef0123456789abcdef0123456789abcdef01", "size": 1024 }
        }
    }"#;

    let version: MojangVersionInfo = serde_json::from_str(version_json)?;
    let assets: MojangAssetIndexFile = serde_json::from_str(asset_json)?;

    let layout = MinecraftPathLayout {
        versions_dir: PathBuf::from("/data/versions"),
        libraries_dir: PathBuf::from("/data/libraries"),
        assets_dir: PathBuf::from("/data/assets"),
        natives_dir: None,
    };
    let win = TargetPlatform {
        os: TargetOs::Windows,
        arch: CpuArch::X86_64,
    };

    let plan = plan_minecraft_full(&version, &assets, &win, &layout);
    assert_eq!(plan.stages.len(), 3);
    assert_eq!(plan.stages[0].stage, TaskStage::DownloadingClient);
    assert_eq!(plan.stages[0].jobs.len(), 3);
    assert_eq!(plan.stages[1].stage, TaskStage::DownloadingLibraries);
    assert_eq!(plan.stages[1].jobs.len(), 1);
    assert_eq!(plan.stages[2].stage, TaskStage::DownloadingAssets);
    assert_eq!(plan.stages[2].jobs.len(), 2);

    let deploy = build_java_deployment_plan(
        &version,
        version_json.as_bytes().to_vec(),
        &assets,
        Some(asset_json.as_bytes().to_vec()),
        LoaderPlanInputs {
            loader_kind: ModLoaderKind::Vanilla,
            loader_version: None,
            base_game_version: "1.21.4".to_owned(),
            ..LoaderPlanInputs::default()
        },
        &win,
        &layout,
        Path::new("/data/instances/vanilla-1214"),
    );
    assert_eq!(deploy.required_java_major, 21);
    assert!(deploy.legacy_assets.is_empty());
    assert!(deploy.native_extractions.is_empty());
    assert_eq!(deploy.verification_files.len(), 7);
    Ok(())
}

#[test]
fn skips_empty_url_processor_outputs_and_embedded_installer_libs_from_http_downloads()
-> Result<(), Box<dyn std::error::Error>> {
    let merged_json = r#"{
        "id": "1.21.4-neoforge-21.4.123-beta",
        "inheritsFrom": "1.21.4",
        "type": "release",
        "mainClass": "cpw.mods.bootstraplauncher.BootstrapLauncher",
        "downloads": {
            "client": {
                "sha1": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                "size": 25000000,
                "url": "https://piston-data.mojang.com/v1/objects/bbb/client.jar"
            }
        },
        "libraries": [
            {
                "name": "net.neoforged:neoforge:21.4.123-beta:client",
                "downloads": {
                    "artifact": {
                        "path": "net/neoforged/neoforge/21.4.123-beta/neoforge-21.4.123-beta-client.jar",
                        "sha1": "",
                        "size": 0,
                        "url": ""
                    }
                }
            },
            {
                "name": "net.neoforged:neoforge:21.4.123-beta:universal",
                "url": "https://maven.neoforged.net/releases/"
            },
            {
                "name": "cpw.mods:bootstraplauncher:2.0.2",
                "url": "https://maven.neoforged.net/releases/"
            }
        ]
    }"#;

    let version: MojangVersionInfo = serde_json::from_str(merged_json)?;
    let layout = MinecraftPathLayout {
        versions_dir: PathBuf::from("/data/versions"),
        libraries_dir: PathBuf::from("/data/libraries"),
        assets_dir: PathBuf::from("/data/assets"),
        natives_dir: None,
    };
    let win = TargetPlatform {
        os: TargetOs::Windows,
        arch: CpuArch::X86_64,
    };
    let mut embedded = HashSet::new();
    embedded.insert(
        layout
            .libraries_dir
            .join("net/neoforged/neoforge/21.4.123-beta/neoforge-21.4.123-beta-universal.jar"),
    );

    let deploy = build_java_deployment_plan(
        &version,
        merged_json.as_bytes().to_vec(),
        &MojangAssetIndexFile::default(),
        None,
        LoaderPlanInputs {
            loader_kind: ModLoaderKind::NeoForge,
            loader_version: Some("21.4.123-beta".to_owned()),
            base_game_version: "1.21.4".to_owned(),
            embedded_library_paths: embedded,
            ..LoaderPlanInputs::default()
        },
        &win,
        &layout,
        Path::new("/data/instances/nf-1214"),
    );

    assert_eq!(
        deploy.client_jar_path,
        PathBuf::from("/data/versions/1.21.4/1.21.4.jar")
    );
    let lib_stage = deploy
        .core_plan
        .stages
        .iter()
        .find(|s| s.stage == TaskStage::DownloadingLibraries)
        .ok_or("missing libraries stage")?;
    assert_eq!(lib_stage.jobs.len(), 1);
    assert_eq!(lib_stage.jobs[0].id, "lib:cpw.mods:bootstraplauncher:2.0.2");

    let loader_outputs = deploy
        .verification_files
        .iter()
        .filter(|v| v.category == DeploymentFileCategory::LoaderOutput)
        .count();
    assert_eq!(loader_outputs, 2);
    Ok(())
}
