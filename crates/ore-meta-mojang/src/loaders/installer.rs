//! Forge / NeoForge `-installer.jar` URL construction, download caching, and ZIP
//! archive inspection (supporting both modern 1.13+ and legacy 1.7.10–1.12.2 formats).

use std::collections::{BTreeMap, HashSet};
use std::io::Read as _;
use std::path::{Path, PathBuf};

use ore_domain::{ModLoaderKind, OreError, OreResult, ResourceKind, StorageError};
use ore_ports::{Downloader, FetchRequest, InstallerExtractionSpec, LoaderProcessorSpec};
use serde::Deserialize;
use tokio_util::sync::CancellationToken;

use crate::version_info::{MojangLibrary, MojangVersionInfo, maven_coord_to_relative_path};

use super::{
    FORGE_MAVEN_BASE_URL, NEOFORGE_MAVEN_BASE_URL, RawInstallProcessor, ResolvedLoaderProfile,
    SidedDataEntry,
};

#[derive(Debug, Deserialize)]
struct ModernInstallProfile {
    #[serde(default)]
    libraries: Vec<MojangLibrary>,
    #[serde(default)]
    data: BTreeMap<String, SidedDataEntry>,
    #[serde(default)]
    processors: Vec<RawInstallProcessor>,
    #[serde(rename = "versionInfo", default)]
    version_info: Option<MojangVersionInfo>,
    #[serde(default)]
    install: Option<LegacyForgeInstallBlock>,
}

#[derive(Debug, Deserialize)]
struct LegacyForgeInstallBlock {
    #[serde(rename = "filePath", default)]
    file_path: Option<String>,
    #[serde(default)]
    path: Option<String>,
}

/// Builds the official Maven URL for a Forge or NeoForge `-installer.jar`.
pub fn installer_jar_url(
    game_version: &str,
    loader_kind: ModLoaderKind,
    loader_version: &str,
    maven_version: Option<&str>,
) -> String {
    match loader_kind {
        ModLoaderKind::NeoForge => {
            if game_version == "1.20.1" {
                let mv = maven_version.map(str::to_owned).unwrap_or_else(|| {
                    if loader_version.starts_with("1.20.1-") {
                        loader_version.to_owned()
                    } else {
                        format!("1.20.1-{loader_version}")
                    }
                });
                format!(
                    "{NEOFORGE_MAVEN_BASE_URL}/net/neoforged/forge/{mv}/forge-{mv}-installer.jar"
                )
            } else {
                let mv = maven_version.unwrap_or(loader_version);
                format!(
                    "{NEOFORGE_MAVEN_BASE_URL}/net/neoforged/neoforge/{mv}/neoforge-{mv}-installer.jar"
                )
            }
        }
        ModLoaderKind::Forge => {
            let mv = maven_version.map(str::to_owned).unwrap_or_else(|| {
                if loader_version.starts_with(&format!("{game_version}-")) {
                    loader_version.to_owned()
                } else {
                    format!("{game_version}-{loader_version}")
                }
            });
            format!("{FORGE_MAVEN_BASE_URL}/net/minecraftforge/forge/{mv}/forge-{mv}-installer.jar")
        }
        _ => String::new(),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn resolve_installer_profile(
    game_version: &str,
    loader_kind: ModLoaderKind,
    concrete_version: &str,
    maven_version: Option<&str>,
    profile_id: &str,
    versions_dir: &Path,
    libraries_dir: &Path,
    force_refresh: bool,
    downloader: &dyn Downloader,
    cancel: CancellationToken,
) -> OreResult<ResolvedLoaderProfile> {
    let url = installer_jar_url(game_version, loader_kind, concrete_version, maven_version);
    let installer_path = versions_dir.join(profile_id).join("installer.jar");

    let need_download = force_refresh
        || !tokio::fs::try_exists(&installer_path)
            .await
            .unwrap_or(false);
    if need_download {
        let resp = downloader
            .fetch_bytes(FetchRequest::get(&url, ResourceKind::ModLoader), cancel)
            .await?;
        write_bytes_atomic(&installer_path, &resp.body).await?;
    }

    let installer_clone = installer_path.clone();
    let libs_clone = libraries_dir.to_path_buf();
    let data_extract_root = versions_dir.join(profile_id).join("installer_data");
    let loader_ver_clone = concrete_version.to_owned();

    tokio::task::spawn_blocking(move || {
        parse_installer_jar_blocking(
            &installer_clone,
            &loader_ver_clone,
            &libs_clone,
            &data_extract_root,
        )
    })
    .await
    .map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: installer_path,
            message: format!("installer inspection task failed: {err}"),
        })
    })?
}

/// Parses a Forge or NeoForge `installer.jar` ZIP archive on a blocking thread, supporting
/// both modern (`install_profile.json` + `version.json`) and legacy 1.7.10–1.12.2 formats.
pub fn parse_installer_jar_blocking(
    installer_path: &Path,
    loader_version: &str,
    libraries_dir: &Path,
    data_extract_root: &Path,
) -> OreResult<ResolvedLoaderProfile> {
    let file = std::fs::File::open(installer_path).map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: installer_path.to_path_buf(),
            message: format!("failed to open loader installer JAR: {err}"),
        })
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|err| {
        OreError::Storage(StorageError::Serialization {
            context: "loader_installer_zip",
            message: err.to_string(),
        })
    })?;

    let mut entry_names: HashSet<String> = HashSet::with_capacity(archive.len());
    for idx in 0..archive.len() {
        if let Ok(entry) = archive.by_index(idx)
            && !entry.is_dir()
            && let Ok(name) = entry.name()
        {
            entry_names.insert(name.replace('\\', "/"));
        }
    }

    let install_profile_bytes =
        read_zip_entry(&mut archive, "install_profile.json").ok_or_else(|| {
            OreError::Storage(StorageError::Serialization {
                context: "install_profile.json",
                message: format!(
                    "installer archive {} is missing install_profile.json",
                    installer_path.display()
                ),
            })
        })?;

    let profile: ModernInstallProfile =
        serde_json::from_slice(&install_profile_bytes).map_err(|err| {
            OreError::Storage(StorageError::Serialization {
                context: "install_profile.json",
                message: err.to_string(),
            })
        })?;

    let mut installer_extractions = Vec::new();
    let mut embedded_library_paths = HashSet::new();

    for entry_name in &entry_names {
        if let Some(rel) = entry_name.strip_prefix("maven/")
            && !rel.is_empty()
            && !rel.ends_with('/')
        {
            let target = join_safe_rel(libraries_dir, rel);
            embedded_library_paths.insert(target.clone());
            installer_extractions.push(InstallerExtractionSpec {
                archive_path: installer_path.to_path_buf(),
                entry_name: entry_name.clone(),
                target_path: target,
            });
        }
    }

    let partial_version = if let Some(version_bytes) = read_zip_entry(&mut archive, "version.json")
    {
        serde_json::from_slice::<MojangVersionInfo>(&version_bytes).map_err(|err| {
            OreError::Storage(StorageError::Serialization {
                context: "installer_version_json",
                message: err.to_string(),
            })
        })?
    } else if let Some(legacy_ver) = profile.version_info {
        if let Some(ref install) = profile.install
            && let (Some(file_path), Some(maven_coord)) = (&install.file_path, &install.path)
            && entry_names.contains(file_path)
            && let Some(rel) = maven_coord_to_relative_path(maven_coord)
        {
            let target = join_safe_rel(libraries_dir, &rel);
            embedded_library_paths.insert(target.clone());
            installer_extractions.push(InstallerExtractionSpec {
                archive_path: installer_path.to_path_buf(),
                entry_name: file_path.clone(),
                target_path: target,
            });
        }
        legacy_ver
    } else {
        return Err(OreError::Storage(StorageError::Serialization {
            context: "loader_installer",
            message: "installer archive contains neither version.json nor legacy versionInfo"
                .to_owned(),
        }));
    };

    let mut processor_data = BTreeMap::new();
    for (key, sided) in profile.data {
        let client_val = sided.client.trim();
        if let Some(in_jar) = client_val.strip_prefix('/')
            && entry_names.contains(in_jar)
        {
            let target = join_safe_rel(data_extract_root, in_jar);
            installer_extractions.push(InstallerExtractionSpec {
                archive_path: installer_path.to_path_buf(),
                entry_name: in_jar.to_owned(),
                target_path: target.clone(),
            });
            processor_data.insert(key, target.to_string_lossy().into_owned());
        } else {
            processor_data.insert(key, client_val.to_owned());
        }
    }

    let processors = profile
        .processors
        .into_iter()
        .map(|p| LoaderProcessorSpec {
            jar: p.jar,
            classpath: p.classpath,
            args: p.args,
            outputs: p.outputs,
            sides: p.sides,
        })
        .collect();

    Ok(ResolvedLoaderProfile {
        loader_version: loader_version.to_owned(),
        partial_version,
        processor_libraries: profile.libraries,
        installer_jar_path: Some(installer_path.to_path_buf()),
        installer_extractions,
        embedded_library_paths,
        processors,
        processor_data,
    })
}

fn read_zip_entry(archive: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<Vec<u8>> {
    let mut entry = archive.by_name(name).ok()?;
    let mut buf = Vec::with_capacity(entry.size() as usize);
    entry.read_to_end(&mut buf).ok()?;
    Some(buf)
}

fn join_safe_rel(base: &Path, rel: &str) -> PathBuf {
    let mut out = base.to_path_buf();
    for seg in rel.replace('\\', "/").split('/') {
        if !seg.is_empty() && seg != "." && seg != ".." {
            out.push(seg);
        }
    }
    out
}

async fn write_bytes_atomic(target: &Path, bytes: &[u8]) -> OreResult<()> {
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent).await.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: parent.to_path_buf(),
                message: err.to_string(),
            })
        })?;
    }
    let tmp = target.with_file_name(format!(
        "{}.part.{}",
        target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("installer"),
        uuid::Uuid::new_v4().simple()
    ));
    tokio::fs::write(&tmp, bytes).await.map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: tmp.clone(),
            message: err.to_string(),
        })
    })?;
    if let Err(err) = tokio::fs::rename(&tmp, target).await {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(OreError::Storage(StorageError::Io {
            path: target.to_path_buf(),
            message: err.to_string(),
        }));
    }
    Ok(())
}
