//! Mojang Java Edition version manifest client, mod loader metadata & installer resolver
//! (Fabric / Quilt / NeoForge / Forge), version grouping engine, and Minecraft Wiki Key Artwork
//! resolver (**L2**).

pub mod artwork;
pub mod grouping;
pub mod loaders;
pub mod manifest;
pub mod planner;
pub mod rules;
pub mod source;
pub mod version_info;

pub use artwork::{
    GroupMetaInfo, bundled_artwork_uri, embedded_artwork_bytes, materialize_embedded_artwork_uri,
    preferred_artwork_uri, resolve_group_meta, wiki_thumb_url,
};
pub use grouping::{
    VersionCatalog, VersionCatalogItem, VersionGroup, group_mojang_versions,
    required_java_major_for_version,
};
pub use loaders::{
    FABRIC_META_BASE_URL, FORGE_MAVEN_BASE_URL, FORGE_PROMOTIONS_URL, LoaderSidecarManifest,
    NEOFORGE_MAVEN_BASE_URL, QUILT_META_BASE_URL, RawInstallProcessor, ResolvedLoaderProfile,
    SidedDataEntry, fetch_loader_versions, filter_forge_versions, installer_jar_url,
    merge_loader_profile, neoforge_prefixes_for_mc, parse_installer_jar_blocking,
    parse_maven_metadata_versions, resolve_loader_profile,
};
pub use manifest::{
    MOJANG_VERSION_MANIFEST_V2_URL, ManifestFetchOutcome, MojangLatest, MojangMetaClient,
    MojangVersionEntry, MojangVersionManifest,
};
pub use planner::{
    LoaderPlanInputs, MAVEN_CENTRAL_BASE_URL, MOJANG_LIBRARIES_BASE_URL, MOJANG_RESOURCES_BASE_URL,
    MinecraftPathLayout, build_java_deployment_plan, build_java_launch_metadata,
    plan_minecraft_assets, plan_minecraft_core, plan_minecraft_full,
};
pub use rules::{MojangOsRule, MojangRule, RuleAction, TargetOs, TargetPlatform, evaluate_rules};
pub use source::{MojangMetadataSource, MojangPoolPaths};
pub use version_info::{
    MojangArtifact, MojangAssetIndexFile, MojangAssetIndexRef, MojangAssetObject,
    MojangExtractRules, MojangJavaVersion, MojangLibrary, MojangLibraryDownloads, MojangLogging,
    MojangLoggingClient, MojangLoggingFile, MojangVersionDownloads, MojangVersionInfo,
    maven_artifact_identity, maven_coord_to_relative_path,
};
