//! Pure-function Vanilla + Mod Loader `<version>.json` profile merger.
//!
//! # Attribution & License
//! Merging semantics (`group:artifact` library override deduplication, `arguments.{jvm,game}`
//! concatenation, legacy `minecraftArguments` fallback, and `mainClass` override) are
//! informed by Modrinth `daedalus` (`packages/daedalus/src/modded.rs`,
//! https://github.com/modrinth/code), licensed under the MIT License
//! (Copyright © 2024 Rinth, Inc.).

use std::collections::HashSet;

use crate::version_info::{MojangVersionInfo, maven_artifact_identity};

/// Pure function merging a mod loader's partial version profile onto a base Vanilla
/// [`MojangVersionInfo`] (preserving Vanilla client/assets/logging while overriding main class,
/// deduplicating upgraded libraries by `group:artifact[:classifier]`, and concatenating JVM/game args).
pub fn merge_loader_profile(
    vanilla: &MojangVersionInfo,
    partial: &MojangVersionInfo,
    profile_id: &str,
) -> MojangVersionInfo {
    let mut overridden_keys: HashSet<String> = HashSet::new();
    for lib in &partial.libraries {
        if lib.include_in_classpath
            && lib.clientreq != Some(false)
            && let Some(key) = maven_artifact_identity(&lib.name)
        {
            overridden_keys.insert(key);
        }
    }

    let mut merged_libraries =
        Vec::with_capacity(vanilla.libraries.len() + partial.libraries.len());
    for lib in &vanilla.libraries {
        let is_overridden =
            maven_artifact_identity(&lib.name).is_some_and(|key| overridden_keys.contains(&key));
        if !is_overridden {
            merged_libraries.push(lib.clone());
        }
    }
    for lib in &partial.libraries {
        if lib.clientreq == Some(false) {
            continue;
        }
        merged_libraries.push(lib.clone());
    }

    let merged_arguments =
        merge_arguments_json(vanilla.arguments.as_ref(), partial.arguments.as_ref());
    let merged_legacy_args = partial
        .minecraft_arguments
        .clone()
        .or_else(|| vanilla.minecraft_arguments.clone());

    MojangVersionInfo {
        id: profile_id.to_owned(),
        inherits_from: Some(vanilla.id.clone()),
        release_type: partial
            .release_type
            .clone()
            .or_else(|| vanilla.release_type.clone()),
        assets: vanilla.assets.clone(),
        asset_index: vanilla.asset_index.clone(),
        downloads: vanilla.downloads.clone(),
        libraries: merged_libraries,
        logging: vanilla.logging.clone(),
        java_version: partial
            .java_version
            .clone()
            .or_else(|| vanilla.java_version.clone()),
        main_class: partial
            .main_class
            .clone()
            .or_else(|| vanilla.main_class.clone()),
        minecraft_arguments: merged_legacy_args,
        arguments: merged_arguments,
    }
}

fn merge_arguments_json(
    vanilla: Option<&serde_json::Value>,
    partial: Option<&serde_json::Value>,
) -> Option<serde_json::Value> {
    match (vanilla, partial) {
        (None, None) => None,
        (Some(v), None) => Some(v.clone()),
        (None, Some(p)) => Some(p.clone()),
        (Some(v), Some(p)) => {
            let mut merged = serde_json::Map::new();
            for key in ["jvm", "game"] {
                let mut combined = Vec::new();
                if let Some(arr) = v.get(key).and_then(|x| x.as_array()) {
                    combined.extend(arr.iter().cloned());
                }
                if let Some(arr) = p.get(key).and_then(|x| x.as_array()) {
                    combined.extend(arr.iter().cloned());
                }
                if !combined.is_empty() {
                    merged.insert(key.to_owned(), serde_json::Value::Array(combined));
                }
            }
            Some(serde_json::Value::Object(merged))
        }
    }
}
