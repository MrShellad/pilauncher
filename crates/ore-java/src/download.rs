//! Multi-provider managed Java runtime planner and installer routed through [`ore_ports::Downloader`].
//!
//! Supported upstream sources:
//! - **Eclipse Adoptium (Temurin)** API v3 (SHA-256 verified archive + Range acceleration)
//! - **Azul Zulu** Metadata API v1 (SHA-256 verified archive + Range acceleration)
//! - **Mojang Official** Java Runtime Manifest (per-file SHA-1 verified concurrent batch)

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use ore_domain::{
    CpuArch, JavaDownloadProvider, JavaError, NetworkError, OreError, OreResult, ResourceKind,
    StorageError, TaskKind, TaskPhase, TaskProgressSnapshot, TaskRunState, TaskStage,
};
use ore_ports::{
    DownloadJob, DownloadOptions, Downloader, FetchRequest, PostDownloadAction, ProgressCallback,
};
use serde::Deserialize;
use tokio_util::sync::CancellationToken;
use tracing::info;
use uuid::Uuid;

use crate::platform::{LAUNCH_JAVA_BIN, PROBE_JAVA_BIN};

const MOJANG_JAVA_RUNTIMES_URL: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

#[derive(Debug, Clone)]
struct ArchiveAsset {
    url: String,
    sha256: Option<String>,
    size: Option<u64>,
    is_zip: bool,
}

#[derive(Debug, Deserialize)]
struct AdoptiumAsset {
    binary: Option<AdoptiumBinary>,
}

#[derive(Debug, Deserialize)]
struct AdoptiumBinary {
    package: Option<AdoptiumPackage>,
}

#[derive(Debug, Deserialize)]
struct AdoptiumPackage {
    link: String,
    checksum: Option<String>,
    name: Option<String>,
    size: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct ZuluPackage {
    download_url: String,
    sha256_hash: Option<String>,
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MojangComponentEntry {
    manifest: MojangFileRef,
    version: MojangVersionMeta,
}

#[derive(Debug, Deserialize)]
struct MojangVersionMeta {
    name: String,
}

#[derive(Debug, Deserialize)]
struct MojangFileRef {
    sha1: String,
    #[serde(default)]
    size: Option<u64>,
    url: String,
}

#[derive(Debug, Deserialize)]
struct MojangRuntimeManifest {
    files: BTreeMap<String, MojangManifestNode>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum MojangManifestNode {
    Directory,
    File {
        downloads: MojangFileDownloads,
        #[serde(default)]
        executable: bool,
    },
    Link {
        target: String,
    },
}

#[derive(Debug, Deserialize)]
struct MojangFileDownloads {
    raw: MojangFileRef,
}

/// Downloads, verifies, and extracts a managed Java runtime into
/// `<managed_root>/<major>/<arch>/<provider>/` via the universal [`Downloader`] backend.
pub(crate) async fn download_managed_java(
    downloader: &dyn Downloader,
    managed_root: &Path,
    major: u32,
    provider: JavaDownloadProvider,
    cancel: CancellationToken,
    on_progress: Option<ProgressCallback>,
) -> OreResult<PathBuf> {
    if cfg!(target_os = "android") {
        return Err(OreError::UnsupportedOnPlatform {
            feature: "desktop managed Java download".to_owned(),
            platform: "android".to_owned(),
        });
    }

    let arch = CpuArch::current();
    let install_dir = managed_root
        .join(major.to_string())
        .join(arch.as_str())
        .join(provider.as_str());

    tokio::fs::create_dir_all(&install_dir)
        .await
        .map_err(|err| io_err(&install_dir, err))?;

    match provider {
        JavaDownloadProvider::Adoptium => {
            let asset = resolve_adoptium_asset(downloader, major, arch, &cancel).await?;
            download_archive_via_backend(
                downloader,
                &asset,
                &install_dir,
                major,
                provider,
                cancel,
                on_progress.clone(),
            )
            .await?;
        }
        JavaDownloadProvider::Zulu => {
            let asset = resolve_zulu_asset(downloader, major, arch, &cancel).await?;
            download_archive_via_backend(
                downloader,
                &asset,
                &install_dir,
                major,
                provider,
                cancel,
                on_progress.clone(),
            )
            .await?;
        }
        JavaDownloadProvider::Mojang => {
            download_mojang_runtime(
                downloader,
                major,
                arch,
                &install_dir,
                cancel,
                on_progress.clone(),
            )
            .await?;
        }
    }

    if let Some(ref cb) = on_progress {
        cb(TaskProgressSnapshot {
            task_id: Uuid::nil(),
            instance_id: None,
            title: format!("Java {major} ({})", provider.as_str()),
            task_kind: TaskKind::InstallJava,
            resource_kind: ResourceKind::JavaRuntime,
            phase: TaskPhase::Installing,
            stage: TaskStage::RegisteringRuntime,
            current_step_index: 3,
            steps: Vec::new(),
            status_message: Some("正在定位并探测 Java 运行时...".to_owned()),
            completed_items: 0,
            total_items: 0,
            failed_items: 0,
            downloaded_bytes: 0,
            total_bytes: 0,
            speed_bytes_per_sec: 0,
            eta_secs: None,
            active_file: Some(PROBE_JAVA_BIN.to_owned()),
            cancellable: false,
            state: TaskRunState::Running,
        });
    }

    let dir_clone = install_dir.clone();
    let executable = tokio::task::spawn_blocking(move || find_java_binary_in_dir(&dir_clone))
        .await
        .map_err(|err| {
            OreError::Java(JavaError::InvalidBinary {
                path: install_dir.clone(),
                reason: format!("archive scan task failed: {err}"),
            })
        })?;

    executable.ok_or_else(|| {
        OreError::Java(JavaError::InvalidBinary {
            path: install_dir,
            reason: format!(
                "downloaded Java {major} archive did not contain a `{PROBE_JAVA_BIN}` executable"
            ),
        })
    })
}

async fn resolve_adoptium_asset(
    downloader: &dyn Downloader,
    major: u32,
    arch: CpuArch,
    cancel: &CancellationToken,
) -> OreResult<ArchiveAsset> {
    let os = adoptium_os()?;
    let arch_param = adoptium_arch(arch)?;

    for image_type in ["jre", "jdk"] {
        let url = format!(
            "https://api.adoptium.net/v3/assets/latest/{major}/hotspot?architecture={arch_param}&image_type={image_type}&os={os}&vendor=eclipse"
        );
        let resp = match downloader
            .fetch_bytes(
                FetchRequest::get(&url, ResourceKind::Metadata),
                cancel.clone(),
            )
            .await
        {
            Ok(r) => r,
            Err(OreError::Network(NetworkError::HttpStatus { status: 404, .. })) => continue,
            Err(err) => return Err(err),
        };

        let assets: Vec<AdoptiumAsset> = serde_json::from_slice(&resp.body).map_err(|err| {
            OreError::Storage(StorageError::Serialization {
                context: "adoptium_assets",
                message: err.to_string(),
            })
        })?;
        for asset in assets {
            if let Some(pkg) = asset.binary.and_then(|b| b.package) {
                let is_zip = pkg
                    .name
                    .as_deref()
                    .unwrap_or(&pkg.link)
                    .to_ascii_lowercase()
                    .ends_with(".zip");
                return Ok(ArchiveAsset {
                    url: pkg.link,
                    sha256: pkg.checksum,
                    size: pkg.size,
                    is_zip,
                });
            }
        }
    }

    Err(OreError::Java(JavaError::NoCompatibleRuntime {
        required_major: major,
        arch: arch.as_str().to_owned(),
    }))
}

async fn resolve_zulu_asset(
    downloader: &dyn Downloader,
    major: u32,
    arch: CpuArch,
    cancel: &CancellationToken,
) -> OreResult<ArchiveAsset> {
    let (os, archive_type) = match std::env::consts::OS {
        "windows" => ("windows", "zip"),
        "macos" => ("macos", "tar.gz"),
        "linux" => ("linux", "tar.gz"),
        other => {
            return Err(OreError::UnsupportedOnPlatform {
                feature: "Azul Zulu download".to_owned(),
                platform: other.to_owned(),
            });
        }
    };
    let (zulu_arch, bitness) = match arch {
        CpuArch::X86_64 => ("x86", "64"),
        CpuArch::Aarch64 => ("arm", "64"),
        CpuArch::X86 => ("x86", "32"),
        CpuArch::Arm => ("arm", "32"),
    };

    for pkg_type in ["jre", "jdk"] {
        let url = format!(
            "https://api.azul.com/metadata/v1/zulu/packages/?java_version={major}&os={os}&arch={zulu_arch}&hw_bitness={bitness}&archive_type={archive_type}&java_package_type={pkg_type}&latest=true&release_status=ga"
        );
        let resp = match downloader
            .fetch_bytes(
                FetchRequest::get(&url, ResourceKind::Metadata),
                cancel.clone(),
            )
            .await
        {
            Ok(r) => r,
            Err(OreError::Network(NetworkError::HttpStatus { status: 404, .. })) => continue,
            Err(err) => return Err(err),
        };

        let pkgs: Vec<ZuluPackage> = serde_json::from_slice(&resp.body).map_err(|err| {
            OreError::Storage(StorageError::Serialization {
                context: "zulu_packages",
                message: err.to_string(),
            })
        })?;
        if let Some(pkg) = pkgs.into_iter().next() {
            let is_zip = pkg
                .name
                .as_deref()
                .unwrap_or(&pkg.download_url)
                .to_ascii_lowercase()
                .ends_with(".zip");
            return Ok(ArchiveAsset {
                url: pkg.download_url,
                sha256: pkg.sha256_hash,
                size: None,
                is_zip,
            });
        }
    }

    Err(OreError::Java(JavaError::NoCompatibleRuntime {
        required_major: major,
        arch: arch.as_str().to_owned(),
    }))
}

async fn download_archive_via_backend(
    downloader: &dyn Downloader,
    asset: &ArchiveAsset,
    install_dir: &Path,
    major: u32,
    provider: JavaDownloadProvider,
    cancel: CancellationToken,
    on_progress: Option<ProgressCallback>,
) -> OreResult<()> {
    let ext = if asset.is_zip { "zip" } else { "tar.gz" };
    let archive_dest = install_dir.join(format!("java-{major}-{}.{ext}", provider.as_str()));

    let post_action = if asset.is_zip {
        PostDownloadAction::ExtractZip {
            dest_dir: install_dir.to_path_buf(),
            clean_dest: true,
            remove_archive: true,
        }
    } else {
        PostDownloadAction::ExtractTarGz {
            dest_dir: install_dir.to_path_buf(),
            clean_dest: true,
            remove_archive: true,
        }
    };

    let mut job = DownloadJob::new(
        format!("java:{major}:{}", provider.as_str()),
        ResourceKind::JavaRuntime,
        asset.url.clone(),
        archive_dest,
    )
    .with_resume(true)
    .with_post_action(post_action);

    if let Some(ref sha256) = asset.sha256 {
        job = job.with_sha256(sha256.clone());
    }
    if let Some(size) = asset.size {
        job = job.with_size(size);
    }

    let managed_by_outer_task = on_progress.is_some();
    let options = DownloadOptions {
        task_id: Uuid::new_v4(),
        instance_id: None,
        title: format!("Java {major} ({})", provider.as_str()),
        resource_kind: ResourceKind::JavaRuntime,
        stage: TaskStage::DownloadingJava,
        fail_fast: true,
        publish_events: !managed_by_outer_task,
        emit_terminal_state: !managed_by_outer_task,
        ..DownloadOptions::default()
    };

    info!(
        major,
        provider = provider.as_str(),
        url = %asset.url,
        "Downloading managed Java archive via universal backend"
    );
    let report = downloader
        .download_batch(vec![job], options, cancel, on_progress)
        .await?;

    if let Some(first_fail) = report.failed_jobs.first() {
        return Err(OreError::Java(JavaError::InvalidBinary {
            path: install_dir.to_path_buf(),
            reason: first_fail.error.clone(),
        }));
    }
    Ok(())
}

async fn download_mojang_runtime(
    downloader: &dyn Downloader,
    major: u32,
    arch: CpuArch,
    install_dir: &Path,
    cancel: CancellationToken,
    on_progress: Option<ProgressCallback>,
) -> OreResult<()> {
    let platform_key = mojang_platform_key(arch)?;
    let resp = downloader
        .fetch_bytes(
            FetchRequest::get(MOJANG_JAVA_RUNTIMES_URL, ResourceKind::Metadata),
            cancel.clone(),
        )
        .await?;

    let index: BTreeMap<String, BTreeMap<String, Vec<MojangComponentEntry>>> =
        serde_json::from_slice(&resp.body).map_err(|err| {
            OreError::Storage(StorageError::Serialization {
                context: "mojang_java_runtimes",
                message: err.to_string(),
            })
        })?;

    let components = index.get(platform_key).ok_or_else(|| {
        OreError::Java(JavaError::NoCompatibleRuntime {
            required_major: major,
            arch: arch.as_str().to_owned(),
        })
    })?;

    let selected = pick_mojang_component(components, major).ok_or_else(|| {
        OreError::Java(JavaError::NoCompatibleRuntime {
            required_major: major,
            arch: arch.as_str().to_owned(),
        })
    })?;

    info!(
        major,
        version = %selected.version.name,
        platform_key,
        "Resolved Mojang Java runtime component"
    );

    let manifest_resp = downloader
        .fetch_bytes(
            FetchRequest::get(&selected.manifest.url, ResourceKind::Metadata),
            cancel.clone(),
        )
        .await?;
    let manifest: MojangRuntimeManifest =
        serde_json::from_slice(&manifest_resp.body).map_err(|err| {
            OreError::Storage(StorageError::Serialization {
                context: "mojang_runtime_manifest",
                message: err.to_string(),
            })
        })?;

    let mut jobs = Vec::new();
    for (rel, node) in manifest.files {
        let dest = safe_join(install_dir, Path::new(&rel))?;
        match node {
            MojangManifestNode::Directory => {
                tokio::fs::create_dir_all(&dest)
                    .await
                    .map_err(|err| io_err(&dest, err))?;
            }
            MojangManifestNode::File {
                downloads,
                executable,
            } => {
                let mut job = DownloadJob::new(
                    format!("mojang-jre:{rel}"),
                    ResourceKind::JavaRuntime,
                    downloads.raw.url,
                    dest,
                )
                .with_sha1(downloads.raw.sha1)
                .with_executable(executable);
                if let Some(size) = downloads.raw.size {
                    job = job.with_size(size);
                }
                jobs.push(job);
            }
            MojangManifestNode::Link { target } => {
                #[cfg(unix)]
                {
                    if let Some(parent) = dest.parent() {
                        let _ = tokio::fs::create_dir_all(parent).await;
                    }
                    let _ = tokio::fs::remove_file(&dest).await;
                    let _ = tokio::fs::symlink(target, &dest).await;
                }
                #[cfg(not(unix))]
                {
                    let _ = target;
                }
            }
        }
    }

    let managed_by_outer_task = on_progress.is_some();
    let options = DownloadOptions {
        task_id: Uuid::new_v4(),
        instance_id: None,
        title: format!("Java {major} (Mojang {})", selected.version.name),
        resource_kind: ResourceKind::JavaRuntime,
        stage: TaskStage::DownloadingJava,
        fail_fast: false,
        publish_events: !managed_by_outer_task,
        emit_terminal_state: !managed_by_outer_task,
        ..DownloadOptions::default()
    };

    let report = downloader
        .download_batch(jobs, options, cancel, on_progress)
        .await?;

    if !report.failed_jobs.is_empty() {
        return Err(OreError::Java(JavaError::InvalidBinary {
            path: install_dir.to_path_buf(),
            reason: format!(
                "{} runtime file(s) failed to download",
                report.failed_jobs.len()
            ),
        }));
    }

    Ok(())
}

fn find_java_binary_in_dir(root: &Path) -> Option<PathBuf> {
    fn walk(dir: &Path, depth: usize) -> Option<PathBuf> {
        if depth > 6 {
            return None;
        }
        let entries = std::fs::read_dir(dir).ok()?;
        let mut subdirs = Vec::new();
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                if p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.eq_ignore_ascii_case("bin"))
                {
                    let launch = p.join(LAUNCH_JAVA_BIN);
                    if launch.is_file() {
                        return Some(launch);
                    }
                    let probe = p.join(PROBE_JAVA_BIN);
                    if probe.is_file() {
                        return Some(probe);
                    }
                }
                subdirs.push(p);
            }
        }
        for sub in subdirs {
            if let Some(found) = walk(&sub, depth + 1) {
                return Some(found);
            }
        }
        None
    }
    walk(root, 0)
}

fn pick_mojang_component(
    components: &BTreeMap<String, Vec<MojangComponentEntry>>,
    major: u32,
) -> Option<&MojangComponentEntry> {
    let preferred_keys: &[&str] = match major {
        8 => &["jre-legacy"],
        16 => &["java-runtime-alpha"],
        17 => &[
            "java-runtime-gamma",
            "java-runtime-beta",
            "java-runtime-gamma-snapshot",
        ],
        21 => &["java-runtime-delta"],
        25 => &["java-runtime-epsilon"],
        _ => &[],
    };
    for key in preferred_keys {
        if let Some(entry) = components.get(*key).and_then(|list| list.first()) {
            return Some(entry);
        }
    }
    for entries in components.values() {
        for entry in entries {
            if crate::core::parser::extract_major_version(&entry.version.name) == Some(major) {
                return Some(entry);
            }
        }
    }
    None
}

fn adoptium_os() -> OreResult<&'static str> {
    match std::env::consts::OS {
        "windows" => Ok("windows"),
        "macos" => Ok("mac"),
        "linux" => Ok("linux"),
        other => Err(OreError::UnsupportedOnPlatform {
            feature: "Eclipse Adoptium download".to_owned(),
            platform: other.to_owned(),
        }),
    }
}

fn adoptium_arch(arch: CpuArch) -> OreResult<&'static str> {
    match arch {
        CpuArch::X86_64 => Ok("x64"),
        CpuArch::Aarch64 => Ok("aarch64"),
        CpuArch::X86 => Ok("x32"),
        CpuArch::Arm => Ok("arm"),
    }
}

fn mojang_platform_key(arch: CpuArch) -> OreResult<&'static str> {
    match (std::env::consts::OS, arch) {
        ("windows", CpuArch::X86_64) => Ok("windows-x64"),
        ("windows", CpuArch::Aarch64) => Ok("windows-arm64"),
        ("windows", CpuArch::X86) => Ok("windows-x86"),
        ("macos", CpuArch::Aarch64) => Ok("mac-os-arm64"),
        ("macos", CpuArch::X86_64) => Ok("mac-os"),
        ("linux", CpuArch::X86_64) => Ok("linux"),
        ("linux", CpuArch::X86) => Ok("linux-i386"),
        (os, a) => Err(OreError::Java(JavaError::NoCompatibleRuntime {
            required_major: 0,
            arch: format!("{os}-{}", a.as_str()),
        })),
    }
}

fn safe_join(base: &Path, relative: &Path) -> OreResult<PathBuf> {
    let mut out = base.to_path_buf();
    for comp in relative.components() {
        match comp {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(OreError::Storage(StorageError::Io {
                    path: relative.to_path_buf(),
                    message: "unsafe archive path traversal rejected".to_owned(),
                }));
            }
        }
    }
    Ok(out)
}

fn io_err(path: &Path, err: std::io::Error) -> OreError {
    OreError::Storage(StorageError::Io {
        path: path.to_path_buf(),
        message: err.to_string(),
    })
}
