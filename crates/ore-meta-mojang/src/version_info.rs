//! Mojang single-version metadata (`<version>.json`), asset index models, and
//! Maven coordinate path resolution (compatible with Vanilla, Fabric, Quilt, Forge, and NeoForge).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::rules::MojangRule;

/// Downloadable artifact reference inside Mojang version metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MojangArtifact {
    /// Relative Maven path (present on libraries, absent on client JAR).
    #[serde(default)]
    pub path: Option<String>,
    /// Lowercase SHA-1 hex digest (optional in some Forge/NeoForge generated entries).
    #[serde(default)]
    pub sha1: String,
    /// Expected byte length.
    #[serde(default)]
    pub size: u64,
    /// Direct upstream URL (may be empty `""` for Forge/NeoForge processor-synthesized artifacts).
    #[serde(default)]
    pub url: String,
}

/// Asset index descriptor referenced by `<version>.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MojangAssetIndexRef {
    /// Asset index ID (e.g. `"19"` or `"1.21"`).
    pub id: String,
    /// SHA-1 digest of the asset index JSON file.
    pub sha1: String,
    /// Byte size of the asset index JSON file.
    pub size: u64,
    /// Combined size of all asset objects listed in the index.
    #[serde(rename = "totalSize", default)]
    pub total_size: u64,
    /// Upstream URL to download `<id>.json`.
    pub url: String,
}

/// Top-level `downloads` section in `<version>.json`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MojangVersionDownloads {
    /// Minecraft client JAR download descriptor.
    #[serde(default)]
    pub client: Option<MojangArtifact>,
    /// Optional server JAR descriptor.
    #[serde(default)]
    pub server: Option<MojangArtifact>,
}

/// Per-library `downloads` block containing primary artifact and optional OS native classifiers.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MojangLibraryDownloads {
    /// Primary library JAR artifact.
    #[serde(default)]
    pub artifact: Option<MojangArtifact>,
    /// Classifier map for legacy OS native JARs (e.g. `"natives-windows"`).
    #[serde(default)]
    pub classifiers: BTreeMap<String, MojangArtifact>,
}

/// Optional extraction filter rules for legacy native classifier JARs.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MojangExtractRules {
    /// Archive entry prefixes to exclude when extracting natives (e.g. `"META-INF/"`).
    #[serde(default)]
    pub exclude: Vec<String>,
}

const fn default_true() -> bool {
    true
}

/// Single library entry in `<version>.json` (or mod loader profile JSON).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MojangLibrary {
    /// Maven coordinate (`group:artifact:version[:classifier][@ext]`).
    pub name: String,
    /// Explicit Mojang download block (when present).
    #[serde(default)]
    pub downloads: Option<MojangLibraryDownloads>,
    /// Optional base Maven repository URL (used by Fabric / Quilt / Forge / NeoForge profiles).
    #[serde(default)]
    pub url: Option<String>,
    /// Optional explicit SHA-1 (used by Fabric / Quilt profiles outside `downloads`).
    #[serde(default)]
    pub sha1: Option<String>,
    /// Optional explicit size.
    #[serde(default)]
    pub size: Option<u64>,
    /// Optional OS/arch inclusion rules.
    #[serde(default)]
    pub rules: Vec<MojangRule>,
    /// Legacy OS -> classifier map (e.g., `"windows": "natives-windows-${arch}"`).
    #[serde(default)]
    pub natives: Option<BTreeMap<String, String>>,
    /// Optional extraction exclusions for legacy native JARs.
    #[serde(default)]
    pub extract: Option<MojangExtractRules>,
    /// Legacy Forge flag indicating whether the client requires this library (`None` = required).
    #[serde(default)]
    pub clientreq: Option<bool>,
    /// Whether this library should be placed on the JVM `-cp` classpath (defaults to `true`).
    #[serde(default = "default_true")]
    pub include_in_classpath: bool,
    /// Whether this library should be downloaded from remote repositories (defaults to `true`).
    #[serde(default = "default_true")]
    pub downloadable: bool,
}

/// Log4j2 configuration file descriptor under `logging.client.file`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MojangLoggingFile {
    /// Filename stored beneath `assets/log_configs/` (e.g. `"client-1.12.xml"`).
    pub id: String,
    /// Lowercase SHA-1 hex digest.
    pub sha1: String,
    /// Expected byte length.
    pub size: u64,
    /// Upstream download URL.
    pub url: String,
}

/// Client-side logging configuration inside `<version>.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MojangLoggingClient {
    /// JVM argument template (e.g. `"-Dlog4j.configurationFile=${path}"`).
    #[serde(default)]
    pub argument: String,
    /// Log4j2 XML file descriptor.
    pub file: MojangLoggingFile,
    /// Logger configuration format (e.g. `"log4j2-xml"`).
    #[serde(rename = "type", default)]
    pub kind: String,
}

/// Top-level `logging` section in `<version>.json`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MojangLogging {
    /// Client logging configuration.
    #[serde(default)]
    pub client: Option<MojangLoggingClient>,
}

/// Required Java runtime version metadata embedded in `<version>.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MojangJavaVersion {
    /// Mojang Java runtime component key (e.g. `"java-runtime-delta"`).
    pub component: String,
    /// Required major Java version (e.g. `8`, `17`, `21`, `25`).
    #[serde(rename = "majorVersion")]
    pub major_version: u32,
}

/// Deserialized `<version>.json` payload from Mojang Piston Meta or merged mod loader profiles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MojangVersionInfo {
    /// Version ID (e.g. `"1.21.4"` or `"1.21.4-fabric-0.16.10"`).
    pub id: String,
    /// Optional parent version ID (used by mod loader profiles inheriting from vanilla).
    #[serde(rename = "inheritsFrom", default)]
    pub inherits_from: Option<String>,
    /// Version release channel (`"release"`, `"snapshot"`, etc.).
    #[serde(rename = "type", default)]
    pub release_type: Option<String>,
    /// Legacy asset index identifier string (e.g. `"legacy"`, `"19"`).
    #[serde(default)]
    pub assets: Option<String>,
    /// Asset index reference.
    #[serde(rename = "assetIndex", default)]
    pub asset_index: Option<MojangAssetIndexRef>,
    /// Client/server download references.
    #[serde(default)]
    pub downloads: MojangVersionDownloads,
    /// Library & native dependency list.
    #[serde(default)]
    pub libraries: Vec<MojangLibrary>,
    /// Optional Log4j2 client logging configuration.
    #[serde(default)]
    pub logging: Option<MojangLogging>,
    /// Required Java runtime version.
    #[serde(rename = "javaVersion", default)]
    pub java_version: Option<MojangJavaVersion>,
    /// Main entry class (e.g., `"net.minecraft.client.main.Main"`).
    #[serde(rename = "mainClass", default)]
    pub main_class: Option<String>,
    /// Legacy space-separated game arguments string (MC <= 1.12.2).
    #[serde(rename = "minecraftArguments", default)]
    pub minecraft_arguments: Option<String>,
    /// Modern structured JVM/game arguments block (MC >= 1.13).
    #[serde(default)]
    pub arguments: Option<serde_json::Value>,
}

/// Individual asset entry inside `assets/indexes/<id>.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MojangAssetObject {
    /// Lowercase SHA-1 hash of the asset file (also serves as content-addressed key).
    pub hash: String,
    /// Asset file size in bytes.
    pub size: u64,
}

/// Deserialized `assets/indexes/<id>.json` payload.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MojangAssetIndexFile {
    /// Logical asset path -> content hash & size.
    #[serde(default)]
    pub objects: BTreeMap<String, MojangAssetObject>,
    /// `true` for legacy versions expecting files copied under `assets/virtual/legacy/`.
    #[serde(rename = "virtual", default)]
    pub is_virtual: bool,
    /// `true` for pre-1.6 versions expecting files copied into `<instance_dir>/resources/`.
    #[serde(default)]
    pub map_to_resources: bool,
}

/// Converts a Maven coordinate (`group:artifact:version[:classifier][@ext]`) into a
/// normalized forward-slash relative path beneath `libraries/`.
pub fn maven_coord_to_relative_path(coord: &str) -> Option<String> {
    let (base, ext) = match coord.split_once('@') {
        Some((b, e)) if !e.trim().is_empty() => (b, e.trim()),
        _ => (coord, "jar"),
    };

    let parts: Vec<&str> = base.split(':').collect();
    if parts.len() < 3 || parts.len() > 4 {
        return None;
    }

    let group = parts[0].trim();
    let artifact = parts[1].trim();
    let version = parts[2].trim();
    if group.is_empty() || artifact.is_empty() || version.is_empty() {
        return None;
    }

    let group_path = group.replace('.', "/");
    let filename =
        if let Some(classifier) = parts.get(3).map(|c| c.trim()).filter(|c| !c.is_empty()) {
            format!("{artifact}-{version}-{classifier}.{ext}")
        } else {
            format!("{artifact}-{version}.{ext}")
        };

    Some(format!("{group_path}/{artifact}/{version}/{filename}"))
}

/// Extracts a version-independent artifact identity (`group:artifact[:classifier][@ext]`)
/// used to deduplicate libraries when a mod loader overrides a Vanilla dependency version
/// (e.g., `org.ow2.asm:asm:9.7.1` replacing `org.ow2.asm:asm:9.6`).
pub fn maven_artifact_identity(coord: &str) -> Option<String> {
    let (base, ext) = match coord.split_once('@') {
        Some((b, e)) if !e.trim().is_empty() => (b, e.trim()),
        _ => (coord, "jar"),
    };
    let parts: Vec<&str> = base.split(':').collect();
    if parts.len() < 3 || parts.len() > 4 {
        return None;
    }
    let group = parts[0].trim();
    let artifact = parts[1].trim();
    if group.is_empty() || artifact.is_empty() {
        return None;
    }
    let classifier = parts.get(3).map(|c| c.trim()).filter(|c| !c.is_empty());
    let mut key = format!("{group}:{artifact}");
    if let Some(cls) = classifier {
        key.push(':');
        key.push_str(cls);
    }
    if ext != "jar" {
        key.push('@');
        key.push_str(ext);
    }
    Some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_maven_coordinates_with_classifier_and_extension() {
        assert_eq!(
            maven_coord_to_relative_path("org.lwjgl:lwjgl:3.3.3").as_deref(),
            Some("org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar")
        );
        assert_eq!(
            maven_coord_to_relative_path("org.lwjgl:lwjgl:3.3.3:natives-windows").as_deref(),
            Some("org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.jar")
        );
        assert_eq!(
            maven_coord_to_relative_path("net.neoforged:neoforge:21.4.0:universal@zip").as_deref(),
            Some("net/neoforged/neoforge/21.4.0/neoforge-21.4.0-universal.zip")
        );
        assert!(maven_coord_to_relative_path("invalid-coord").is_none());
    }

    #[test]
    fn extracts_version_independent_maven_identity_for_loader_overrides() {
        assert_eq!(
            maven_artifact_identity("org.ow2.asm:asm:9.7.1").as_deref(),
            Some("org.ow2.asm:asm")
        );
        assert_eq!(
            maven_artifact_identity("org.ow2.asm:asm:9.6").as_deref(),
            Some("org.ow2.asm:asm")
        );
        assert_eq!(
            maven_artifact_identity("org.lwjgl:lwjgl:3.3.3:natives-windows").as_deref(),
            Some("org.lwjgl:lwjgl:natives-windows")
        );
        assert_ne!(
            maven_artifact_identity("org.lwjgl:lwjgl:3.3.3"),
            maven_artifact_identity("org.lwjgl:lwjgl:3.3.3:natives-windows")
        );
    }
}
