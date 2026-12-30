//! Java Edition metadata resolution, Vanilla & Mod Loader deployment plans,
//! processor specifications, and readiness verification contracts (**L1**)
//! decoupling `ore-meta-mojang`, `ore-edition-java`, and `ore-app-core`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use ore_domain::{JavaRuntime, ModLoaderKind, OreResult, VersionCatalog};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::{DownloadPlan, GameVersionEntry, ProgressCallback};

/// Computes the canonical shared profile directory identifier under `versions/<profile_id>/`.
///
/// - Vanilla uses `<game_version>` directly (e.g. `"1.21.4"`).
/// - Mod loaders use `<game_version>-<loader>-<loader_version>` (e.g. `"1.21.4-fabric-0.16.10"`).
pub fn java_profile_id(
    game_version: &str,
    loader_kind: ModLoaderKind,
    loader_version: Option<&str>,
) -> String {
    let base = sanitize_profile_segment(game_version);
    if loader_kind == ModLoaderKind::Vanilla {
        return base;
    }
    let lv = loader_version
        .map(sanitize_profile_segment)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "latest".to_owned());
    format!("{base}-{}-{lv}", loader_kind.as_str())
}

fn sanitize_profile_segment(raw: &str) -> String {
    raw.trim()
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            other => other,
        })
        .collect()
}

/// Single selectable version entry for a Minecraft mod loader (Fabric / Quilt / NeoForge / Forge).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoaderVersionEntry {
    /// Display & profile loader version string (e.g. `"0.16.10"`, `"21.4.123-beta"`, `"47.3.12"`).
    pub version: String,
    /// Whether upstream marks this loader release as stable (non-beta/alpha).
    pub stable: bool,
    /// Whether this entry is the recommended/primary choice for the Minecraft version.
    pub recommended: bool,
    /// Optional ISO release date string (`YYYY-MM-DD`) when provided by upstream.
    pub release_date: Option<String>,
    /// Optional raw upstream Maven artifact version when distinct from `version`
    /// (e.g. Forge `"1.20.1-47.3.12"` or `"1.7.10-10.13.4.1614-1.7.10"`).
    pub maven_version: Option<String>,
}

/// Catalog of available loader versions for one `(game_version, loader_kind)` pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoaderVersionsCatalog {
    /// Target Minecraft Java Edition version (e.g. `"1.21.4"`).
    pub game_version: String,
    /// Mod loader family.
    pub loader_kind: ModLoaderKind,
    /// `true` when at least one compatible version exists for `game_version`.
    pub supported: bool,
    /// Ordered list of selectable versions (newest / recommended first).
    pub versions: Vec<LoaderVersionEntry>,
    /// `true` when served from local SQLite cache.
    pub from_cache: bool,
}

/// Logical category of a deployed Minecraft file used during integrity verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeploymentFileCategory {
    /// `<versions_dir>/<profile_id>/<profile_id>.json` version profile descriptor.
    VersionJson,
    /// `<versions_dir>/<game_version>/<game_version>.jar` Minecraft client JAR.
    ClientJar,
    /// `<assets_dir>/log_configs/<id>` Log4j2 XML configuration.
    LogConfig,
    /// Maven library JAR under `<libraries_dir>/` (Vanilla or Mod Loader).
    Library,
    /// Legacy OS native classifier JAR under `<libraries_dir>/`.
    NativeArchive,
    /// `<assets_dir>/indexes/<id>.json` asset index file.
    AssetIndex,
    /// Shared content-addressed asset under `<assets_dir>/objects/<hh>/<hash>`.
    AssetObject,
    /// Artifact synthesized by a Forge / NeoForge installer processor.
    LoaderOutput,
}

/// Single file expected to exist on disk after a successful deployment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedFileSpec {
    /// Human-readable artifact label (e.g. `"client:1.21.4"`, `"lib:net.fabricmc:fabric-loader:0.16.10"`).
    pub label: String,
    /// Expected absolute path on disk.
    pub path: PathBuf,
    /// Optional lowercase SHA-1 digest.
    pub expected_sha1: Option<String>,
    /// Optional expected file length in bytes.
    pub expected_size: Option<u64>,
    /// Semantic file category for structured readiness breakdown.
    pub category: DeploymentFileCategory,
}

/// Specification for extracting a downloaded legacy native JAR into an instance's `natives/` dir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeExtractionSpec {
    /// Human-readable library identifier.
    pub label: String,
    /// Local path of the verified native classifier JAR in `<libraries_dir>/`.
    pub archive_path: PathBuf,
    /// Path prefixes excluded from extraction (e.g. `"META-INF/"`).
    pub exclude_prefixes: Vec<String>,
}

/// Specification for extracting a single embedded entry from a Forge / NeoForge installer JAR
/// (such as `maven/...`, legacy universal JAR, or `/data/client.lzma`) onto disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallerExtractionSpec {
    /// Local path of the downloaded installer JAR archive.
    pub archive_path: PathBuf,
    /// Entry path inside the ZIP archive (no leading slash, forward slashes).
    pub entry_name: String,
    /// Target absolute file path on disk.
    pub target_path: PathBuf,
}

/// Specification for one post-download Forge / NeoForge installer processor execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoaderProcessorSpec {
    /// Maven coordinate of the processor executable JAR.
    pub jar: String,
    /// Maven coordinates of additional classpath libraries required by the processor.
    pub classpath: Vec<String>,
    /// Raw argument templates supporting `[maven:coord]` and `{KEY}` placeholders.
    pub args: Vec<String>,
    /// Expected output verification map (`path_or_placeholder` -> `sha1_or_placeholder`).
    pub outputs: BTreeMap<String, String>,
    /// Optional side filter (`"client"`, `"server"`). Empty means all sides.
    pub sides: Vec<String>,
}

/// Mapping from a shared content-addressed asset object to a legacy/virtual path
/// (required for pre-1.7.2 versions with `virtual: true` or `map_to_resources: true`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacyAssetSpec {
    /// Logical asset name (e.g. `"sound3/mob/cow/say1.ogg"`).
    pub logical_path: String,
    /// Source file in shared pool (`<assets_dir>/objects/<hh>/<hash>`).
    pub object_path: PathBuf,
    /// Destination path (`<assets_dir>/virtual/legacy/...` or `<instance_dir>/resources/...`).
    pub target_path: PathBuf,
    /// Lowercase SHA-1 hash of the asset object.
    pub expected_sha1: String,
}

/// Complete Java Edition deployment plan supporting Vanilla, Fabric, Quilt, NeoForge, and Forge.
#[derive(Debug, Clone)]
pub struct JavaDeploymentPlan {
    /// Canonical profile directory ID (`"1.21.4"` for Vanilla, `"1.21.4-fabric-0.16.10"` for modded).
    pub profile_id: String,
    /// Base Minecraft version ID (e.g. `"1.21.4"`, `"1.12.2"`, `"26.4.1"`).
    pub version_id: String,
    /// Target mod loader family.
    pub loader_kind: ModLoaderKind,
    /// Resolved concrete mod loader version (`None` for Vanilla).
    pub loader_version: Option<String>,
    /// Required Java major version declared by Mojang / loader metadata.
    pub required_java_major: u32,
    /// Asset index identifier (e.g. `"19"` or `"legacy"`).
    pub asset_index_id: String,
    /// Shared canonical disk path for `<versions_dir>/<version_id>/<version_id>.jar`.
    pub client_jar_path: PathBuf,
    /// Canonical disk path for `<versions_dir>/<profile_id>/<profile_id>.json`.
    pub version_json_path: PathBuf,
    /// Raw JSON bytes of the merged `<profile_id>.json` to persist atomically.
    pub version_json_bytes: Vec<u8>,
    /// Optional base vanilla `<versions_dir>/<version_id>/<version_id>.json` path (for modded profiles).
    pub vanilla_version_json_path: Option<PathBuf>,
    /// Optional base vanilla `<version_id>.json` raw bytes.
    pub vanilla_version_json_bytes: Option<Vec<u8>>,
    /// Canonical disk path for `<assets_dir>/indexes/<idx>.json` (if declared).
    pub asset_index_path: Option<PathBuf>,
    /// Raw JSON bytes of `<idx>.json` to persist atomically.
    pub asset_index_bytes: Option<Vec<u8>>,
    /// Multi-stage download plan for Client JAR, Log4j2 config, Vanilla/Loader libraries, and Native JARs.
    pub core_plan: DownloadPlan,
    /// Download plan for deduplicated shared Mojang game asset objects.
    pub assets_plan: DownloadPlan,
    /// Optional local path to the downloaded Forge / NeoForge installer JAR (for `{INSTALLER}`).
    pub installer_jar_path: Option<PathBuf>,
    /// Embedded entries extracted from the Forge / NeoForge installer JAR prior to running processors.
    pub installer_extractions: Vec<InstallerExtractionSpec>,
    /// Ordered Forge / NeoForge client-side processors to execute after core downloads complete.
    pub loader_processors: Vec<LoaderProcessorSpec>,
    /// Client-side variable map (`KEY -> value`) supplied to Forge / NeoForge processors.
    pub processor_data: BTreeMap<String, String>,
    /// Legacy native classifier JARs requiring extraction into `<instance_dir>/natives/`.
    pub native_extractions: Vec<NativeExtractionSpec>,
    /// Legacy virtual / `map_to_resources` asset copies to materialize after objects download.
    pub legacy_assets: Vec<LegacyAssetSpec>,
    /// Complete inventory of files to check during readiness verification.
    pub verification_files: Vec<VerifiedFileSpec>,
}

/// Structured integrity and runtime readiness summary for a single game instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstanceReadinessReport {
    /// Target instance UUID.
    pub instance_id: Uuid,
    /// Target Minecraft version ID.
    pub version_id: String,
    /// `true` when all required Minecraft files, loader artifacts, natives, and instance directories are intact.
    pub is_ready: bool,
    /// Required Java major version (`8`, `16`, `17`, `21`, `25`).
    pub required_java_major: u32,
    /// Whether a compatible Java runtime is currently resolved/available locally.
    pub java_ready: bool,
    /// Resolved Java binary path if available.
    pub resolved_java_path: Option<PathBuf>,
    /// Resolved Java full version string if available.
    pub resolved_java_version: Option<String>,
    /// Whether `<versions_dir>/<profile_id>/<profile_id>.json` exists and parses cleanly.
    pub version_json_ok: bool,
    /// Whether `<versions_dir>/<version_id>/<version_id>.jar` exists with expected size.
    pub client_jar_ok: bool,
    /// Whether `<assets_dir>/indexes/<idx>.json` exists.
    pub asset_index_ok: bool,
    /// Count of verified library + native archive + loader output files.
    pub libraries_ok: u64,
    /// Total required library + native archive + loader output files.
    pub libraries_total: u64,
    /// Count of verified shared asset objects.
    pub assets_ok: u64,
    /// Total required shared asset objects.
    pub assets_total: u64,
    /// Whether the instance natives directory is populated (or no legacy natives are required).
    pub natives_ready: bool,
    /// Sample of missing or corrupted file labels (bounded for concise UI display).
    pub missing_files: Vec<String>,
    /// Total number of missing or corrupted artifacts detected.
    pub total_missing_files: u64,
}

/// Pre-evaluated Mojang / Mod Loader launch metadata loaded from local `<profile_id>.json`
/// and asset index for building a concrete [`crate::LaunchCommandSpec`] without coupling
/// `ore-edition-java` to Mojang/Loader JSON deserialization internals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaLaunchMetadata {
    /// Canonical profile ID (`"1.21.4"` or `"1.21.4-fabric-0.16.10"`).
    pub profile_id: String,
    /// Base Minecraft version ID (matches `<version_id>.jar` stem for Forge/NeoForge `ignoreList`).
    pub version_id: String,
    /// Mod loader kind.
    pub loader_kind: ModLoaderKind,
    /// Resolved concrete mod loader version (`None` for Vanilla).
    pub loader_version: Option<String>,
    /// Release classification (`"release"`, `"snapshot"`, `"old_beta"`, `"old_alpha"`).
    pub release_type: String,
    /// Java main entry class (e.g. `"net.minecraft.client.main.Main"`, `"net.fabricmc.loader.impl.launch.knot.KnotClient"`).
    pub main_class: String,
    /// Required Java major version declared by Mojang / loader metadata.
    pub required_java_major: u32,
    /// Asset index identifier (e.g. `"19"` or `"legacy"`).
    pub asset_index_id: String,
    /// Effective assets directory passed to `--assetsDir` / `${assets_root}` / `${game_assets}`.
    pub assets_dir_for_launch: PathBuf,
    /// Canonical path to shared `<versions_dir>/<version_id>/<version_id>.jar`.
    pub client_jar_path: PathBuf,
    /// Rule-evaluated, deduplicated classpath entries (libraries + client JAR).
    pub classpath_entries: Vec<PathBuf>,
    /// Extracted natives directory (`<instance_dir>/natives`).
    pub natives_dir: PathBuf,
    /// Shared Maven libraries root (`<libraries_dir>`).
    pub libraries_dir: PathBuf,
    /// Optional Log4j2 JVM argument (already resolved with `${path}` -> `<assets_dir>/log_configs/<id>`).
    pub log4j_argument: Option<String>,
    /// Rule-evaluated JVM argument templates from `arguments.jvm` (empty for legacy MC <= 1.12.2).
    pub jvm_arg_templates: Vec<String>,
    /// Rule-evaluated game argument templates from `arguments.game` or legacy `minecraftArguments`.
    pub game_arg_templates: Vec<String>,
}

/// Decoupled L1 port allowing `ore-edition-java` to obtain a compatible Java executable when
/// executing Forge / NeoForge installer processors without directly depending on `ore-java`.
#[async_trait]
pub trait JavaBinaryResolver: Send + Sync {
    /// Resolves (or automatically installs if permitted) a Java runtime matching `required_major`.
    async fn ensure_java_binary(
        &self,
        required_major: u32,
        override_path: Option<&Path>,
        cancel: CancellationToken,
        on_progress: Option<ProgressCallback>,
    ) -> OreResult<JavaRuntime>;
}

/// Pluggable Java Edition metadata provider implemented by `ore-meta-mojang` and injected
/// into `ore-edition-java` at the Composition Root (preserving zero L2-to-L2 coupling).
#[async_trait]
pub trait JavaMetadataSource: Send + Sync {
    /// Lists official Minecraft Java Edition versions (using ETag/SQLite cache unless `force_refresh`).
    async fn list_versions(&self, force_refresh: bool) -> OreResult<Vec<GameVersionEntry>>;

    /// Lists available mod loader versions for `(game_version, loader_kind)` from upstream APIs
    /// with SQLite cache + mirror/proxy routing.
    async fn list_loader_versions(
        &self,
        game_version: &str,
        loader_kind: ModLoaderKind,
        force_refresh: bool,
        cancel: CancellationToken,
    ) -> OreResult<LoaderVersionsCatalog>;

    /// Resolves Mojang `<version>.json`, optional mod loader profile/installer, and asset index
    /// into a complete [`JavaDeploymentPlan`] for `instance_dir`.
    async fn resolve_deployment(
        &self,
        game_version: &str,
        loader_kind: ModLoaderKind,
        loader_version: Option<&str>,
        instance_dir: &Path,
        force_refresh_metadata: bool,
        cancel: CancellationToken,
    ) -> OreResult<JavaDeploymentPlan>;

    /// Loads a [`JavaDeploymentPlan`] purely from local disk (`versions/<profile_id>/<profile_id>.json`
    /// and `assets/indexes/<idx>.json`) without performing any network IO. Returns `Ok(None)` when
    /// metadata has not been downloaded yet.
    async fn load_cached_deployment(
        &self,
        game_version: &str,
        loader_kind: ModLoaderKind,
        loader_version: Option<&str>,
        instance_dir: &Path,
    ) -> OreResult<Option<JavaDeploymentPlan>>;

    /// Loads pre-evaluated [`JavaLaunchMetadata`] purely from local `<profile_id>.json` and
    /// asset index for launching under `instance_dir`.
    async fn load_launch_metadata(
        &self,
        game_version: &str,
        loader_kind: ModLoaderKind,
        loader_version: Option<&str>,
        instance_dir: &Path,
        has_custom_resolution: bool,
    ) -> OreResult<JavaLaunchMetadata>;
}

/// Self-contained Vanilla pool download plan returned by [`VersionCatalogSource`], keeping
/// `ore-app-core`'s `VersionService` decoupled from Mojang JSON schema and planner internals.
#[derive(Debug, Clone)]
pub struct VanillaPoolDownloadPlan {
    /// Canonical Minecraft version ID (e.g. `"1.21.4"`, `"26.4.1"`).
    pub version_id: String,
    /// Raw `<version_id>.json` bytes to commit atomically once downloads succeed.
    pub version_json_bytes: Vec<u8>,
    /// Optional Mojang asset index ID (`assets/indexes/<id>.json`).
    pub asset_index_id: Option<String>,
    /// Optional raw asset index JSON bytes to commit atomically.
    pub asset_index_bytes: Option<Vec<u8>>,
    /// Client JAR + Log4j2 + libraries + native archives plan.
    pub core_plan: DownloadPlan,
    /// Shared deduplicated asset objects plan.
    pub assets_plan: DownloadPlan,
    /// Unified single-pass full plan combining core and assets.
    pub full_plan: DownloadPlan,
}

/// Pluggable version catalog, Key Artwork resolver, and Vanilla shared-pool download planner
/// (**L1**), implemented by `ore-meta-mojang` and injected into `ore-app-core` at bootstrap.
#[async_trait]
pub trait VersionCatalogSource: Send + Sync {
    /// Returns the immediately available grouped version catalog from local cache or built-in fallback.
    async fn cached_catalog(&self) -> OreResult<VersionCatalog>;

    /// Fetches or revalidates the upstream version catalog (`force_refresh` bypasses fresh TTL).
    async fn refresh_catalog(&self, force_refresh: bool) -> OreResult<VersionCatalog>;

    /// Resolves a local `file://` URI (or HTTPS fallback) for a major version group's Key Artwork.
    async fn resolve_artwork_uri(&self, group_id: &str, cache_dir: &Path) -> Option<String>;

    /// Resolves upstream metadata and constructs core/asset/full download plans for `version_id`.
    async fn resolve_vanilla_pool_plan(
        &self,
        version_id: &str,
        natives_dir: Option<PathBuf>,
        cancel: CancellationToken,
    ) -> OreResult<VanillaPoolDownloadPlan>;
}
