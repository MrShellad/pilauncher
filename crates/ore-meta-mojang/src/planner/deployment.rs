//! Pure deployment download planner for Vanilla & Mod Loader client JARs, Log4j2 configs,
//! Maven libraries, processor tool libraries, and legacy native archives.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use ore_domain::{ModLoaderKind, ResourceKind, TaskStage};
use ore_ports::{
    DeploymentFileCategory, DownloadJob, DownloadPlan, JavaDeploymentPlan, NativeExtractionSpec,
    PostDownloadAction, VerifiedFileSpec, java_profile_id,
};

use crate::grouping::required_java_major_for_version;
use crate::loaders::{FORGE_MAVEN_BASE_URL, NEOFORGE_MAVEN_BASE_URL};
use crate::rules::{TargetPlatform, evaluate_rules};
use crate::version_info::{
    MojangAssetIndexFile, MojangLibrary, MojangVersionInfo, maven_coord_to_relative_path,
};

use super::assets::{build_assets_artifacts, build_legacy_asset_mappings, plan_minecraft_assets};
use super::{
    LoaderPlanInputs, MAVEN_CENTRAL_BASE_URL, MOJANG_LIBRARIES_BASE_URL, MinecraftPathLayout,
    join_relative_unix,
};

/// Pure planner producing a multi-stage [`DownloadPlan`] for Minecraft Client JAR,
/// Log4j2 config, Asset Index JSON, platform-filtered Maven Libraries, and optional Native JARs.
pub fn plan_minecraft_core(
    version: &MojangVersionInfo,
    platform: &TargetPlatform,
    layout: &MinecraftPathLayout,
) -> DownloadPlan {
    let base_ver = version.inherits_from.as_deref().unwrap_or(&version.id);
    let empty_set = HashSet::new();
    let built = build_core_artifacts(
        version,
        base_ver,
        ModLoaderKind::Vanilla,
        &[],
        &empty_set,
        platform,
        layout,
        true,
    );
    built.core_plan
}

/// Combines core (Client + Libraries) and Assets plans into one unified multi-stage [`DownloadPlan`].
pub fn plan_minecraft_full(
    version: &MojangVersionInfo,
    asset_index: &MojangAssetIndexFile,
    platform: &TargetPlatform,
    layout: &MinecraftPathLayout,
) -> DownloadPlan {
    let mut full = plan_minecraft_core(version, platform, layout);
    let assets_plan = plan_minecraft_assets(&version.id, asset_index, &layout.assets_dir);
    full.stages.extend(assets_plan.stages);
    full
}

/// Pure planner assembling a complete [`JavaDeploymentPlan`] for Vanilla or any supported
/// Mod Loader (`Fabric`, `Quilt`, `NeoForge`, `Forge`).
#[allow(clippy::too_many_arguments)]
pub fn build_java_deployment_plan(
    merged_version: &MojangVersionInfo,
    merged_version_json_bytes: Vec<u8>,
    asset_index: &MojangAssetIndexFile,
    asset_index_bytes: Option<Vec<u8>>,
    loader: LoaderPlanInputs,
    platform: &TargetPlatform,
    layout: &MinecraftPathLayout,
    instance_dir: &Path,
) -> JavaDeploymentPlan {
    let base_game_version = if !loader.base_game_version.trim().is_empty() {
        loader.base_game_version.clone()
    } else {
        merged_version
            .inherits_from
            .clone()
            .unwrap_or_else(|| merged_version.id.clone())
    };
    let profile_id = if merged_version.id.trim().is_empty() {
        java_profile_id(
            &base_game_version,
            loader.loader_kind,
            loader.loader_version.as_deref(),
        )
    } else {
        merged_version.id.clone()
    };

    let core = build_core_artifacts(
        merged_version,
        &base_game_version,
        loader.loader_kind,
        &loader.processor_libraries,
        &loader.embedded_library_paths,
        platform,
        layout,
        false,
    );
    let (assets_plan, asset_verify_files) =
        build_assets_artifacts(&base_game_version, asset_index, &layout.assets_dir);

    let client_jar_path = layout
        .versions_dir
        .join(&base_game_version)
        .join(format!("{base_game_version}.jar"));
    let version_json_path = layout
        .versions_dir
        .join(&profile_id)
        .join(format!("{profile_id}.json"));
    let (vanilla_version_json_path, vanilla_version_json_bytes) =
        if loader.loader_kind != ModLoaderKind::Vanilla {
            (
                Some(
                    layout
                        .versions_dir
                        .join(&base_game_version)
                        .join(format!("{base_game_version}.json")),
                ),
                loader.vanilla_version_json_bytes,
            )
        } else {
            (None, None)
        };

    let asset_index_id = merged_version
        .asset_index
        .as_ref()
        .map(|r| r.id.clone())
        .or_else(|| merged_version.assets.clone())
        .unwrap_or_else(|| "legacy".to_owned());
    let asset_index_path = merged_version.asset_index.as_ref().map(|r| {
        layout
            .assets_dir
            .join("indexes")
            .join(format!("{}.json", r.id))
    });

    let required_java_major = merged_version
        .java_version
        .as_ref()
        .map(|jv| jv.major_version)
        .unwrap_or_else(|| required_java_major_for_version(&base_game_version, None));

    let mut verification_files =
        Vec::with_capacity(1 + core.verification_files.len() + asset_verify_files.len());
    verification_files.push(VerifiedFileSpec {
        label: format!("version-json:{profile_id}"),
        path: version_json_path.clone(),
        expected_sha1: None,
        expected_size: (!merged_version_json_bytes.is_empty())
            .then_some(merged_version_json_bytes.len() as u64),
        category: DeploymentFileCategory::VersionJson,
    });
    verification_files.extend(core.verification_files);
    verification_files.extend(asset_verify_files);

    let legacy_assets = build_legacy_asset_mappings(
        merged_version,
        asset_index,
        &layout.assets_dir,
        instance_dir,
    );

    JavaDeploymentPlan {
        profile_id,
        version_id: base_game_version,
        loader_kind: loader.loader_kind,
        loader_version: loader.loader_version,
        required_java_major,
        asset_index_id,
        client_jar_path,
        version_json_path,
        version_json_bytes: merged_version_json_bytes,
        vanilla_version_json_path,
        vanilla_version_json_bytes,
        asset_index_path,
        asset_index_bytes,
        core_plan: core.core_plan,
        assets_plan,
        installer_jar_path: loader.installer_jar_path,
        installer_extractions: loader.installer_extractions,
        loader_processors: loader.processors,
        processor_data: loader.processor_data,
        native_extractions: core.native_extractions,
        legacy_assets,
        verification_files,
    }
}

struct CorePlanBuild {
    core_plan: DownloadPlan,
    native_extractions: Vec<NativeExtractionSpec>,
    verification_files: Vec<VerifiedFileSpec>,
}

#[allow(clippy::too_many_arguments)]
fn build_core_artifacts(
    version: &MojangVersionInfo,
    base_game_version: &str,
    loader_kind: ModLoaderKind,
    processor_libraries: &[MojangLibrary],
    embedded_library_paths: &HashSet<PathBuf>,
    platform: &TargetPlatform,
    layout: &MinecraftPathLayout,
    attach_inline_native_extract: bool,
) -> CorePlanBuild {
    let mut plan = DownloadPlan::new(
        format!("Minecraft {}", version.id),
        ResourceKind::MinecraftClient,
    );
    let mut native_extractions = Vec::new();
    let mut verification_files = Vec::new();

    // Stage 1: Shared Vanilla Client JAR + Asset Index JSON + Log4j2 client config XML.
    let client_jobs =
        collect_client_stage_jobs(version, base_game_version, layout, &mut verification_files);
    plan = plan.add_stage(TaskStage::DownloadingClient, client_jobs);

    // Stage 2: Rule-evaluated Vanilla + Mod Loader Maven Libraries & Natives.
    let empty_features = BTreeMap::new();
    let mut lib_jobs = Vec::new();
    let mut seen_paths = HashSet::new();

    for lib in &version.libraries {
        collect_library_into_plan(
            lib,
            loader_kind,
            embedded_library_paths,
            platform,
            layout,
            &empty_features,
            attach_inline_native_extract,
            true,
            &mut seen_paths,
            &mut lib_jobs,
            &mut native_extractions,
            &mut verification_files,
        );
    }
    plan = plan.add_stage(TaskStage::DownloadingLibraries, lib_jobs);

    // Stage 3 (Forge / NeoForge only): Installer processor tool libraries.
    if !processor_libraries.is_empty() {
        let mut proc_jobs = Vec::new();
        for lib in processor_libraries {
            collect_library_into_plan(
                lib,
                loader_kind,
                embedded_library_paths,
                platform,
                layout,
                &empty_features,
                false,
                false,
                &mut seen_paths,
                &mut proc_jobs,
                &mut native_extractions,
                &mut verification_files,
            );
        }
        if !proc_jobs.is_empty() {
            plan = plan.add_stage(TaskStage::DownloadingModLoader, proc_jobs);
        }
    }

    CorePlanBuild {
        core_plan: plan,
        native_extractions,
        verification_files,
    }
}

fn collect_client_stage_jobs(
    version: &MojangVersionInfo,
    base_game_version: &str,
    layout: &MinecraftPathLayout,
    verification_files: &mut Vec<VerifiedFileSpec>,
) -> Vec<DownloadJob> {
    let mut client_jobs = Vec::new();
    if let Some(ref client) = version.downloads.client {
        let dest = layout
            .versions_dir
            .join(base_game_version)
            .join(format!("{base_game_version}.jar"));
        let label = format!("client:{base_game_version}");
        client_jobs.push(
            DownloadJob::new(
                label.clone(),
                ResourceKind::MinecraftClient,
                client.url.clone(),
                dest.clone(),
            )
            .with_sha1(client.sha1.clone())
            .with_size(client.size)
            .with_resume(true),
        );
        verification_files.push(VerifiedFileSpec {
            label,
            path: dest,
            expected_sha1: (!client.sha1.trim().is_empty()).then(|| client.sha1.clone()),
            expected_size: (client.size > 0).then_some(client.size),
            category: DeploymentFileCategory::ClientJar,
        });
    }

    if let Some(ref asset_idx) = version.asset_index {
        let dest = layout
            .assets_dir
            .join("indexes")
            .join(format!("{}.json", asset_idx.id));
        let label = format!("asset-index:{}", asset_idx.id);
        client_jobs.push(
            DownloadJob::new(
                label.clone(),
                ResourceKind::Metadata,
                asset_idx.url.clone(),
                dest.clone(),
            )
            .with_sha1(asset_idx.sha1.clone())
            .with_size(asset_idx.size),
        );
        verification_files.push(VerifiedFileSpec {
            label,
            path: dest,
            expected_sha1: (!asset_idx.sha1.trim().is_empty()).then(|| asset_idx.sha1.clone()),
            expected_size: (asset_idx.size > 0).then_some(asset_idx.size),
            category: DeploymentFileCategory::AssetIndex,
        });
    }

    if let Some(log_file) = version
        .logging
        .as_ref()
        .and_then(|l| l.client.as_ref())
        .map(|c| &c.file)
    {
        let dest = layout.assets_dir.join("log_configs").join(&log_file.id);
        let label = format!("log-config:{}", log_file.id);
        client_jobs.push(
            DownloadJob::new(
                label.clone(),
                ResourceKind::Metadata,
                log_file.url.clone(),
                dest.clone(),
            )
            .with_sha1(log_file.sha1.clone())
            .with_size(log_file.size),
        );
        verification_files.push(VerifiedFileSpec {
            label,
            path: dest,
            expected_sha1: (!log_file.sha1.trim().is_empty()).then(|| log_file.sha1.clone()),
            expected_size: (log_file.size > 0).then_some(log_file.size),
            category: DeploymentFileCategory::LogConfig,
        });
    }
    client_jobs
}

#[allow(clippy::too_many_arguments)]
fn collect_library_into_plan(
    lib: &MojangLibrary,
    loader_kind: ModLoaderKind,
    embedded_library_paths: &HashSet<PathBuf>,
    platform: &TargetPlatform,
    layout: &MinecraftPathLayout,
    empty_features: &BTreeMap<String, bool>,
    attach_inline_native_extract: bool,
    verify_artifact: bool,
    seen_paths: &mut HashSet<PathBuf>,
    jobs_out: &mut Vec<DownloadJob>,
    native_extractions: &mut Vec<NativeExtractionSpec>,
    verification_files: &mut Vec<VerifiedFileSpec>,
) {
    if lib.clientreq == Some(false) || !evaluate_rules(&lib.rules, platform, empty_features) {
        return;
    }

    let has_legacy_natives = lib.natives.as_ref().is_some_and(|m| !m.is_empty());

    if let Some(artifact) = lib.downloads.as_ref().and_then(|d| d.artifact.as_ref()) {
        let rel = artifact
            .path
            .clone()
            .or_else(|| maven_coord_to_relative_path(&lib.name));
        if let Some(rel) = rel {
            let dest = join_relative_unix(&layout.libraries_dir, &rel);
            let url_trimmed = artifact.url.trim();
            let is_embedded = embedded_library_paths.contains(&dest);

            if seen_paths.insert(dest.clone()) {
                let label = format!("lib:{}", lib.name);
                if lib.downloadable && !is_embedded && !url_trimmed.is_empty() {
                    let mut job = DownloadJob::new(
                        label.clone(),
                        ResourceKind::MinecraftLibrary,
                        url_trimmed.to_owned(),
                        dest.clone(),
                    );
                    if !artifact.sha1.trim().is_empty() {
                        job = job.with_sha1(artifact.sha1.clone());
                    }
                    if artifact.size > 0 {
                        job = job.with_size(artifact.size);
                    }
                    jobs_out.push(job);
                }

                if verify_artifact {
                    verification_files.push(VerifiedFileSpec {
                        label,
                        path: dest,
                        expected_sha1: (!artifact.sha1.trim().is_empty())
                            .then(|| artifact.sha1.clone()),
                        expected_size: (artifact.size > 0).then_some(artifact.size),
                        category: if url_trimmed.is_empty() || is_embedded {
                            DeploymentFileCategory::LoaderOutput
                        } else {
                            DeploymentFileCategory::Library
                        },
                    });
                }
            }
        }
    } else if !has_legacy_natives && let Some(rel) = maven_coord_to_relative_path(&lib.name) {
        let dest = join_relative_unix(&layout.libraries_dir, &rel);
        let is_embedded = embedded_library_paths.contains(&dest);
        if seen_paths.insert(dest.clone()) {
            let label = format!("lib:{}", lib.name);
            if lib.downloadable && !is_embedded {
                let primary_base = lib
                    .url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| default_repo_for_library(&lib.name, loader_kind))
                    .trim_end_matches('/');
                let primary_url = format!("{primary_base}/{rel}");
                let fallbacks = fallback_repo_urls_for_library(primary_base, &rel, loader_kind);

                let mut job = DownloadJob::new(
                    label.clone(),
                    ResourceKind::MinecraftLibrary,
                    primary_url,
                    dest.clone(),
                )
                .with_fallbacks(fallbacks);
                if let Some(ref sha1) = lib.sha1
                    && !sha1.trim().is_empty()
                {
                    job = job.with_sha1(sha1.clone());
                }
                if let Some(size) = lib.size
                    && size > 0
                {
                    job = job.with_size(size);
                }
                jobs_out.push(job);
            }

            if verify_artifact {
                verification_files.push(VerifiedFileSpec {
                    label,
                    path: dest,
                    expected_sha1: lib.sha1.clone().filter(|s| !s.trim().is_empty()),
                    expected_size: lib.size.filter(|&sz| sz > 0),
                    category: if is_embedded {
                        DeploymentFileCategory::LoaderOutput
                    } else {
                        DeploymentFileCategory::Library
                    },
                });
            }
        }
    }

    collect_legacy_native_artifact(
        lib,
        platform,
        layout,
        attach_inline_native_extract,
        verify_artifact,
        seen_paths,
        jobs_out,
        native_extractions,
        verification_files,
    );
}

#[allow(clippy::too_many_arguments)]
fn collect_legacy_native_artifact(
    lib: &MojangLibrary,
    platform: &TargetPlatform,
    layout: &MinecraftPathLayout,
    attach_inline_native_extract: bool,
    verify_artifact: bool,
    seen_paths: &mut HashSet<PathBuf>,
    jobs_out: &mut Vec<DownloadJob>,
    native_extractions: &mut Vec<NativeExtractionSpec>,
    verification_files: &mut Vec<VerifiedFileSpec>,
) {
    let Some(ref natives_map) = lib.natives else {
        return;
    };
    let Some(raw_classifier) = natives_map.get(platform.os.mojang_name()) else {
        return;
    };
    let Some(classifiers) = lib.downloads.as_ref().map(|d| &d.classifiers) else {
        return;
    };

    let classifier = raw_classifier.replace("${arch}", platform.arch_bits());
    let Some(native_art) = classifiers.get(&classifier) else {
        return;
    };
    if native_art.url.trim().is_empty() {
        return;
    }

    let rel = native_art
        .path
        .clone()
        .unwrap_or_else(|| format!("natives/{}-{classifier}.jar", lib.name.replace(':', "_")));
    let dest = join_relative_unix(&layout.libraries_dir, &rel);
    let label = format!("native:{}:{classifier}", lib.name);
    if seen_paths.insert(dest.clone()) {
        let mut job = DownloadJob::new(
            label.clone(),
            ResourceKind::NativeLibrary,
            native_art.url.clone(),
            dest.clone(),
        )
        .with_sha1(native_art.sha1.clone())
        .with_size(native_art.size);

        if attach_inline_native_extract && let Some(ref natives_dir) = layout.natives_dir {
            job = job.with_post_action(PostDownloadAction::ExtractZip {
                dest_dir: natives_dir.clone(),
                clean_dest: false,
                remove_archive: false,
            });
        }
        jobs_out.push(job);
        if verify_artifact {
            verification_files.push(VerifiedFileSpec {
                label: label.clone(),
                path: dest.clone(),
                expected_sha1: (!native_art.sha1.trim().is_empty())
                    .then(|| native_art.sha1.clone()),
                expected_size: (native_art.size > 0).then_some(native_art.size),
                category: DeploymentFileCategory::NativeArchive,
            });
        }
    }

    let mut exclude_prefixes = vec!["META-INF/".to_owned()];
    if let Some(ref extract_rules) = lib.extract {
        for prefix in &extract_rules.exclude {
            if !exclude_prefixes.iter().any(|p| p == prefix) {
                exclude_prefixes.push(prefix.clone());
            }
        }
    }
    native_extractions.push(NativeExtractionSpec {
        label,
        archive_path: dest,
        exclude_prefixes,
    });
}

fn default_repo_for_library(coord: &str, loader_kind: ModLoaderKind) -> &'static str {
    if coord.starts_with("net.neoforged") {
        NEOFORGE_MAVEN_BASE_URL
    } else if coord.starts_with("net.minecraftforge") {
        FORGE_MAVEN_BASE_URL
    } else if coord.starts_with("net.fabricmc") {
        "https://maven.fabricmc.net"
    } else if coord.starts_with("org.quiltmc") {
        "https://maven.quiltmc.org/repository/release"
    } else {
        match loader_kind {
            ModLoaderKind::Forge => FORGE_MAVEN_BASE_URL,
            ModLoaderKind::NeoForge => NEOFORGE_MAVEN_BASE_URL,
            _ => MOJANG_LIBRARIES_BASE_URL,
        }
    }
}

fn fallback_repo_urls_for_library(
    primary_base: &str,
    rel: &str,
    loader_kind: ModLoaderKind,
) -> Vec<String> {
    let mut bases: Vec<&str> = Vec::new();
    match loader_kind {
        ModLoaderKind::NeoForge => {
            bases.push(NEOFORGE_MAVEN_BASE_URL);
            bases.push(FORGE_MAVEN_BASE_URL);
        }
        ModLoaderKind::Forge => {
            bases.push(FORGE_MAVEN_BASE_URL);
            bases.push(NEOFORGE_MAVEN_BASE_URL);
        }
        ModLoaderKind::Fabric => {
            bases.push("https://maven.fabricmc.net");
        }
        ModLoaderKind::Quilt => {
            bases.push("https://maven.quiltmc.org/repository/release");
            bases.push("https://maven.fabricmc.net");
        }
        ModLoaderKind::Vanilla => {}
    }
    bases.push(MOJANG_LIBRARIES_BASE_URL);
    bases.push(MAVEN_CENTRAL_BASE_URL);

    let mut out = Vec::new();
    for base in bases {
        let trimmed = base.trim_end_matches('/');
        if trimmed != primary_base {
            out.push(format!("{trimmed}/{rel}"));
        }
    }
    out
}
