//! Mod loader metadata resolution, Forge/NeoForge installer archive inspection,
//! and Vanilla + Mod Loader version profile merging (**L2**).
//!
//! Supported loaders (all routed through `ore-ports::Downloader` for automatic BMCLAPI /
//! custom mirror rewriting and HTTP/SOCKS5 proxy inheritance):
//! - **Fabric**: `https://meta.fabricmc.net/v2/versions/loader/{mc}`
//! - **Quilt**: `https://meta.quiltmc.org/v3/versions/loader/{mc}`
//! - **NeoForge**: `https://maven.neoforged.net/releases/net/neoforged/{neoforge|forge}/maven-metadata.xml`
//! - **Forge**: `https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml`
//!   (+ optional `promotions_slim.json` for recommended badges)
//!
//! # Attribution & License
//! Partial version profile merging semantics (`merge_loader_profile`: overriding Vanilla
//! libraries by `group:artifact`, merging `arguments.{jvm,game}`, preserving legacy
//! `minecraftArguments`, and modeling Forge/NeoForge `processors` + `data`) are informed by
//! Modrinth `daedalus` (`packages/daedalus/src/modded.rs`, https://github.com/modrinth/code),
//! licensed under the MIT License (Copyright © 2024 Rinth, Inc.).

mod catalog;
mod installer;
mod merge;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use ore_domain::{ModLoaderKind, OreError, OreResult, ResourceKind, StorageError};
use ore_ports::{
    Downloader, FetchRequest, InstallerExtractionSpec, LoaderProcessorSpec, MetaCacheRepository,
};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::version_info::{MojangLibrary, MojangVersionInfo};

pub use catalog::{
    fetch_loader_versions, filter_forge_versions, neoforge_prefixes_for_mc,
    parse_maven_metadata_versions,
};
pub use installer::{installer_jar_url, parse_installer_jar_blocking};
pub use merge::merge_loader_profile;

/// Official Fabric Meta API base URL (BMCLAPI rewrites to `/fabric-meta/`).
pub const FABRIC_META_BASE_URL: &str = "https://meta.fabricmc.net";
/// Official Quilt Meta API base URL (BMCLAPI rewrites to `/quilt-meta/`).
pub const QUILT_META_BASE_URL: &str = "https://meta.quiltmc.org";
/// Official NeoForge Maven releases repository base URL (BMCLAPI rewrites to `/maven/`).
pub const NEOFORGE_MAVEN_BASE_URL: &str = "https://maven.neoforged.net/releases";
/// Official Forge Maven repository base URL (BMCLAPI rewrites to `/maven/`).
pub const FORGE_MAVEN_BASE_URL: &str = "https://maven.minecraftforge.net";
/// Official Forge promotions JSON endpoint (used best-effort for recommended badges).
pub const FORGE_PROMOTIONS_URL: &str =
    "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";

/// Side-separated variable entry inside Forge / NeoForge `install_profile.json`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SidedDataEntry {
    /// Client-side value (may be a literal, `[maven:coord]`, `'/data/...'`, or `'sha1'`).
    #[serde(default)]
    pub client: String,
    /// Server-side value.
    #[serde(default)]
    pub server: String,
}

/// Raw processor entry deserialized from Forge / NeoForge `install_profile.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawInstallProcessor {
    /// Maven coordinate of the processor executable JAR.
    pub jar: String,
    /// Maven coordinates for the processor classpath.
    #[serde(default)]
    pub classpath: Vec<String>,
    /// Argument templates for the processor.
    #[serde(default)]
    pub args: Vec<String>,
    /// Optional output path -> expected SHA-1 verification map.
    #[serde(default)]
    pub outputs: BTreeMap<String, String>,
    /// Optional side filter (`"client"`, `"server"`).
    #[serde(default)]
    pub sides: Vec<String>,
}

/// Resolved mod loader overlay produced either from Fabric/Quilt profile JSON or from a
/// downloaded Forge/NeoForge `installer.jar` archive.
#[derive(Debug, Clone)]
pub struct ResolvedLoaderProfile {
    /// Concrete resolved loader version (e.g. `"0.16.10"`, `"21.4.123-beta"`, `"47.3.12"`).
    pub loader_version: String,
    /// Partial loader profile to merge onto the base Vanilla `MojangVersionInfo`.
    pub partial_version: MojangVersionInfo,
    /// Additional tool libraries required strictly for running installer processors
    /// (downloaded to shared `libraries/`, NOT added to game launch classpath).
    pub processor_libraries: Vec<MojangLibrary>,
    /// Optional path to the cached `installer.jar` archive (populates `{INSTALLER}`).
    pub installer_jar_path: Option<PathBuf>,
    /// Embedded archive entries (`maven/...`, legacy universal JAR, `/data/...`) to extract.
    pub installer_extractions: Vec<InstallerExtractionSpec>,
    /// Local library paths already satisfied by `installer_extractions` (skip HTTP download).
    pub embedded_library_paths: HashSet<PathBuf>,
    /// Ordered client-side Forge / NeoForge installer processors.
    pub processors: Vec<LoaderProcessorSpec>,
    /// Client-side processor data variables (`KEY -> value`).
    pub processor_data: BTreeMap<String, String>,
}

/// Persistent sidecar written next to `<profile_id>.json` for offline verification of
/// Forge / NeoForge processor output files without needing to re-parse the installer JAR.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoaderSidecarManifest {
    /// Target mod loader kind.
    pub loader_kind: ModLoaderKind,
    /// Resolved concrete loader version.
    pub loader_version: String,
    /// Base Minecraft version ID.
    pub game_version: String,
    /// Absolute or libraries-relative paths of processor-generated artifacts to verify offline.
    #[serde(default)]
    pub generated_library_paths: Vec<String>,
}

/// Resolves a concrete mod loader overlay (profile JSON or Forge/NeoForge installer JAR)
/// ready to merge onto a base Vanilla `MojangVersionInfo`.
#[allow(clippy::too_many_arguments)]
pub async fn resolve_loader_profile(
    game_version: &str,
    loader_kind: ModLoaderKind,
    requested_loader_version: Option<&str>,
    profile_id: &str,
    versions_dir: &Path,
    libraries_dir: &Path,
    force_refresh: bool,
    meta_cache: &dyn MetaCacheRepository,
    downloader: &dyn Downloader,
    cancel: CancellationToken,
) -> OreResult<ResolvedLoaderProfile> {
    let (concrete_version, maven_version) = catalog::resolve_concrete_loader_version(
        game_version,
        loader_kind,
        requested_loader_version,
        force_refresh,
        meta_cache,
        downloader,
        cancel.clone(),
    )
    .await?;

    match loader_kind {
        ModLoaderKind::Vanilla => Err(OreError::Validation(
            "resolve_loader_profile called for Vanilla".to_owned(),
        )),
        ModLoaderKind::Fabric => {
            let url = format!(
                "{FABRIC_META_BASE_URL}/v2/versions/loader/{game_version}/{concrete_version}/profile/json"
            );
            fetch_json_profile(
                &url,
                "fabric_profile_json",
                concrete_version,
                downloader,
                cancel,
            )
            .await
        }
        ModLoaderKind::Quilt => {
            let url = format!(
                "{QUILT_META_BASE_URL}/v3/versions/loader/{game_version}/{concrete_version}/profile/json"
            );
            fetch_json_profile(
                &url,
                "quilt_profile_json",
                concrete_version,
                downloader,
                cancel,
            )
            .await
        }
        ModLoaderKind::NeoForge | ModLoaderKind::Forge => {
            installer::resolve_installer_profile(
                game_version,
                loader_kind,
                &concrete_version,
                maven_version.as_deref(),
                profile_id,
                versions_dir,
                libraries_dir,
                force_refresh,
                downloader,
                cancel,
            )
            .await
        }
    }
}

async fn fetch_json_profile(
    url: &str,
    context: &'static str,
    loader_version: String,
    downloader: &dyn Downloader,
    cancel: CancellationToken,
) -> OreResult<ResolvedLoaderProfile> {
    let resp = downloader
        .fetch_bytes(FetchRequest::get(url, ResourceKind::Metadata), cancel)
        .await?;
    let partial_version: MojangVersionInfo = serde_json::from_slice(&resp.body).map_err(|err| {
        OreError::Storage(StorageError::Serialization {
            context,
            message: err.to_string(),
        })
    })?;
    Ok(ResolvedLoaderProfile {
        loader_version,
        partial_version,
        processor_libraries: Vec::new(),
        installer_jar_path: None,
        installer_extractions: Vec::new(),
        embedded_library_paths: HashSet::new(),
        processors: Vec::new(),
        processor_data: BTreeMap::new(),
    })
}
