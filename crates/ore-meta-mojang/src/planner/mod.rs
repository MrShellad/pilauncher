//! Pure resource planners converting Mojang & Mod Loader `<version>.json` and asset index files
//! into universal [`ore_ports::DownloadPlan`]s, [`ore_ports::JavaDeploymentPlan`]s, and
//! [`ore_ports::JavaLaunchMetadata`] for Vanilla, Fabric, Quilt, NeoForge, and Forge.
//!
//! # Attribution & License
//! Mojang client/library/natives/log4j/legacy-asset download planning edge cases are informed
//! by Modrinth App (`packages/app-lib/src/launcher/download.rs`, https://github.com/modrinth/code),
//! licensed under GNU GPL v3.0-only (Copyright © Rinth, Inc. and contributors).

mod assets;
mod deployment;
mod launch;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use ore_domain::ModLoaderKind;
use ore_ports::{InstallerExtractionSpec, LoaderProcessorSpec};

use crate::version_info::MojangLibrary;

pub use assets::plan_minecraft_assets;
pub use deployment::{build_java_deployment_plan, plan_minecraft_core, plan_minecraft_full};
pub use launch::build_java_launch_metadata;

/// Official Mojang shared game asset object base URL.
pub const MOJANG_RESOURCES_BASE_URL: &str = "https://resources.download.minecraft.net";

/// Official Mojang default Maven library repository base URL.
pub const MOJANG_LIBRARIES_BASE_URL: &str = "https://libraries.minecraft.net";

/// Maven Central fallback repository URL for third-party mod loader libraries.
pub const MAVEN_CENTRAL_BASE_URL: &str = "https://repo1.maven.org/maven2";

/// Shared pool and optional instance natives paths used when building Minecraft download plans.
#[derive(Debug, Clone)]
pub struct MinecraftPathLayout {
    /// Shared versions root (`<data_root>/versions`).
    pub versions_dir: PathBuf,
    /// Shared Maven libraries pool (`<data_root>/libraries`).
    pub libraries_dir: PathBuf,
    /// Shared Mojang assets pool (`<data_root>/assets`).
    pub assets_dir: PathBuf,
    /// Optional extraction target for legacy native JARs (e.g. `instances/<slug>/natives`).
    pub natives_dir: Option<PathBuf>,
}

/// Optional mod loader deployment inputs supplied when planning a non-Vanilla instance.
#[derive(Debug, Clone, Default)]
pub struct LoaderPlanInputs {
    /// Mod loader kind (`Vanilla`, `Fabric`, `Quilt`, `NeoForge`, `Forge`).
    pub loader_kind: ModLoaderKind,
    /// Concrete resolved loader version (`None` for Vanilla).
    pub loader_version: Option<String>,
    /// Base Minecraft version ID (e.g. `"1.21.4"`).
    pub base_game_version: String,
    /// Optional base vanilla `<game_version>.json` bytes to persist alongside `<profile_id>.json`.
    pub vanilla_version_json_bytes: Option<Vec<u8>>,
    /// Extra tool libraries from Forge / NeoForge `install_profile.json` needed by processors.
    pub processor_libraries: Vec<MojangLibrary>,
    /// Local path of the cached Forge / NeoForge `installer.jar` (populates `{INSTALLER}`).
    pub installer_jar_path: Option<PathBuf>,
    /// Embedded installer entries (`maven/...`, `/data/...`, legacy universal JAR) to extract.
    pub installer_extractions: Vec<InstallerExtractionSpec>,
    /// Library paths already provided by `installer_extractions` (skip HTTP download).
    pub embedded_library_paths: HashSet<PathBuf>,
    /// Ordered client-side Forge / NeoForge processors to execute after download.
    pub processors: Vec<LoaderProcessorSpec>,
    /// Client-side processor data map (`KEY -> value`).
    pub processor_data: BTreeMap<String, String>,
}

pub(super) fn join_relative_unix(base: &Path, rel: &str) -> PathBuf {
    let mut out = base.to_path_buf();
    for segment in rel.split('/') {
        if !segment.is_empty() && segment != "." && segment != ".." {
            out.push(segment);
        }
    }
    out
}
