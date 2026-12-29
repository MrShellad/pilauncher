//! Pure rule-evaluated launch metadata builder producing [`ore_ports::JavaLaunchMetadata`]
//! from local Vanilla or merged Mod Loader `<profile_id>.json` and asset index files.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use ore_domain::{ModLoaderKind, OreError, OreResult};
use ore_ports::{JavaLaunchMetadata, java_profile_id};

use crate::grouping::required_java_major_for_version;
use crate::rules::{TargetPlatform, evaluate_rules};
use crate::version_info::{MojangAssetIndexFile, MojangVersionInfo, maven_coord_to_relative_path};

use super::{MinecraftPathLayout, join_relative_unix};

/// Pure function building rule-evaluated [`JavaLaunchMetadata`] from a parsed
/// [`MojangVersionInfo`] (Vanilla or merged Mod Loader profile) and [`MojangAssetIndexFile`],
/// supporting both modern structured `arguments.{jvm,game}` (MC >= 1.13) and legacy
/// `minecraftArguments` (MC <= 1.12.2).
#[allow(clippy::too_many_arguments)]
pub fn build_java_launch_metadata(
    version: &MojangVersionInfo,
    asset_index: &MojangAssetIndexFile,
    base_game_version: &str,
    loader_kind: ModLoaderKind,
    loader_version: Option<String>,
    platform: &TargetPlatform,
    layout: &MinecraftPathLayout,
    instance_dir: &Path,
    has_custom_resolution: bool,
) -> OreResult<JavaLaunchMetadata> {
    let resolved_base = if !base_game_version.trim().is_empty() {
        base_game_version.to_owned()
    } else {
        version
            .inherits_from
            .clone()
            .unwrap_or_else(|| version.id.clone())
    };
    let profile_id = if !version.id.trim().is_empty() {
        version.id.clone()
    } else {
        java_profile_id(&resolved_base, loader_kind, loader_version.as_deref())
    };

    let main_class = version
        .main_class
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("net.minecraft.client.main.Main")
        .to_owned();

    let release_type = version
        .release_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("release")
        .to_owned();

    let required_java_major = version
        .java_version
        .as_ref()
        .map(|jv| jv.major_version)
        .unwrap_or_else(|| required_java_major_for_version(&resolved_base, None));

    let asset_index_id = version
        .asset_index
        .as_ref()
        .map(|r| r.id.clone())
        .or_else(|| version.assets.clone())
        .unwrap_or_else(|| "legacy".to_owned());

    let assets_dir_for_launch = if asset_index.map_to_resources {
        instance_dir.join("resources")
    } else if asset_index.is_virtual || version.assets.as_deref() == Some("legacy") {
        layout.assets_dir.join("virtual").join("legacy")
    } else {
        layout.assets_dir.clone()
    };

    let client_jar_path = layout
        .versions_dir
        .join(&resolved_base)
        .join(format!("{resolved_base}.jar"));

    let empty_features = BTreeMap::new();
    let mut classpath_entries = Vec::with_capacity(version.libraries.len() + 1);
    let mut seen_cp = HashSet::new();

    for lib in &version.libraries {
        if !lib.include_in_classpath || lib.clientreq == Some(false) {
            continue;
        }
        if !evaluate_rules(&lib.rules, platform, &empty_features) {
            continue;
        }
        let has_legacy_natives = lib.natives.as_ref().is_some_and(|m| !m.is_empty());
        let rel_path =
            if let Some(artifact) = lib.downloads.as_ref().and_then(|d| d.artifact.as_ref()) {
                artifact
                    .path
                    .clone()
                    .or_else(|| maven_coord_to_relative_path(&lib.name))
            } else if !has_legacy_natives {
                maven_coord_to_relative_path(&lib.name)
            } else {
                None
            };

        if let Some(rel) = rel_path {
            let full = join_relative_unix(&layout.libraries_dir, &rel);
            if seen_cp.insert(full.clone()) {
                classpath_entries.push(full);
            }
        }
    }

    if seen_cp.insert(client_jar_path.clone()) {
        classpath_entries.push(client_jar_path.clone());
    }

    let log4j_argument = version
        .logging
        .as_ref()
        .and_then(|l| l.client.as_ref())
        .and_then(|client_log| {
            let template = client_log.argument.trim();
            if template.is_empty() || client_log.file.id.trim().is_empty() {
                return None;
            }
            let log_path = layout
                .assets_dir
                .join("log_configs")
                .join(&client_log.file.id);
            Some(template.replace("${path}", &log_path.to_string_lossy()))
        });

    let mut launch_features = BTreeMap::new();
    launch_features.insert("is_demo_user".to_owned(), false);
    launch_features.insert("has_custom_resolution".to_owned(), has_custom_resolution);
    launch_features.insert("has_quick_plays_support".to_owned(), false);
    launch_features.insert("is_quick_play_singleplayer".to_owned(), false);
    launch_features.insert("is_quick_play_multiplayer".to_owned(), false);
    launch_features.insert("is_quick_play_realms".to_owned(), false);

    let mut jvm_arg_templates = Vec::new();
    let mut game_arg_templates = Vec::new();

    if let Some(ref args_val) = version.arguments {
        if let Some(jvm_arr) = args_val.get("jvm").and_then(|v| v.as_array()) {
            collect_mojang_arguments(jvm_arr, platform, &launch_features, &mut jvm_arg_templates)?;
        }
        if let Some(game_arr) = args_val.get("game").and_then(|v| v.as_array()) {
            collect_mojang_arguments(
                game_arr,
                platform,
                &launch_features,
                &mut game_arg_templates,
            )?;
        }
    }
    if game_arg_templates.is_empty()
        && let Some(ref legacy) = version.minecraft_arguments
    {
        game_arg_templates.extend(legacy.split_whitespace().map(str::to_owned));
    }

    Ok(JavaLaunchMetadata {
        profile_id,
        version_id: resolved_base,
        loader_kind,
        loader_version,
        release_type,
        main_class,
        required_java_major,
        asset_index_id,
        assets_dir_for_launch,
        client_jar_path,
        classpath_entries,
        natives_dir: instance_dir.join("natives"),
        libraries_dir: layout.libraries_dir.clone(),
        log4j_argument,
        jvm_arg_templates,
        game_arg_templates,
    })
}

fn collect_mojang_arguments(
    entries: &[serde_json::Value],
    platform: &TargetPlatform,
    features: &BTreeMap<String, bool>,
    out: &mut Vec<String>,
) -> OreResult<()> {
    for entry in entries {
        if let Some(s) = entry.as_str() {
            out.push(s.to_owned());
            continue;
        }
        let Some(obj) = entry.as_object() else {
            continue;
        };
        let rules: Vec<crate::rules::MojangRule> = match obj.get("rules") {
            Some(raw_rules) => serde_json::from_value(raw_rules.clone()).map_err(|err| {
                OreError::Storage(ore_domain::StorageError::Serialization {
                    context: "mojang_argument_rules",
                    message: err.to_string(),
                })
            })?,
            None => Vec::new(),
        };
        if !evaluate_rules(&rules, platform, features) {
            continue;
        }
        match obj.get("value") {
            Some(serde_json::Value::String(s)) => out.push(s.clone()),
            Some(serde_json::Value::Array(arr)) => {
                for item in arr {
                    if let Some(s) = item.as_str() {
                        out.push(s.to_owned());
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}
