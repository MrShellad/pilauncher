//! Side-effecting installer archive extraction and Java processor subprocess runner.

use std::collections::BTreeMap;
use std::io::Read as _;
use std::path::Path;
use std::process::Stdio;

use ore_domain::{LaunchError, OreError, OreResult, StorageError};
use ore_ports::{InstallerExtractionSpec, LoaderProcessorSpec};
use tokio_util::sync::CancellationToken;
use tracing::{debug, info};
use uuid::Uuid;

use crate::core::args::LaunchTargetOs;

use super::resolve::{
    clean_path, processor_short_label, read_jar_main_class, resolve_maven_coord_path,
    resolve_processor_args, verify_processor_outputs_blocking,
};

/// Extracts embedded entries (`maven/...`, legacy Forge universal JAR, `/data/*.lzma`) from
/// Forge / NeoForge `installer.jar` archives onto disk on a blocking thread.
pub fn extract_installer_entries_blocking(
    specs: &[InstallerExtractionSpec],
    cancel: &CancellationToken,
) -> OreResult<u64> {
    if specs.is_empty() {
        return Ok(0);
    }

    let mut by_archive: BTreeMap<&Path, Vec<&InstallerExtractionSpec>> = BTreeMap::new();
    for spec in specs {
        by_archive
            .entry(spec.archive_path.as_path())
            .or_default()
            .push(spec);
    }

    let mut extracted = 0_u64;
    for (archive_path, group) in by_archive {
        if cancel.is_cancelled() {
            return Err(OreError::Cancelled);
        }
        let file = std::fs::File::open(archive_path).map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: archive_path.to_path_buf(),
                message: format!("failed to open installer archive: {err}"),
            })
        })?;
        let mut zip = zip::ZipArchive::new(file).map_err(|err| {
            OreError::Storage(StorageError::Serialization {
                context: "loader_installer_extract",
                message: err.to_string(),
            })
        })?;

        for spec in group {
            if cancel.is_cancelled() {
                return Err(OreError::Cancelled);
            }
            let mut entry = zip.by_name(&spec.entry_name).map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: spec.target_path.clone(),
                    message: format!(
                        "missing embedded entry `{}` in installer {}: {err}",
                        spec.entry_name,
                        archive_path.display()
                    ),
                })
            })?;
            if let Some(parent) = spec.target_path.parent() {
                std::fs::create_dir_all(parent).map_err(|err| {
                    OreError::Storage(StorageError::Io {
                        path: parent.to_path_buf(),
                        message: err.to_string(),
                    })
                })?;
            }
            let mut buf = Vec::with_capacity(entry.size() as usize);
            entry.read_to_end(&mut buf).map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: spec.target_path.clone(),
                    message: format!("failed reading embedded entry `{}`: {err}", spec.entry_name),
                })
            })?;
            let tmp = spec.target_path.with_file_name(format!(
                "{}.part.{}",
                spec.target_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("extract"),
                Uuid::new_v4().simple()
            ));
            std::fs::write(&tmp, &buf).map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: tmp.clone(),
                    message: err.to_string(),
                })
            })?;
            if let Err(err) = std::fs::rename(&tmp, &spec.target_path) {
                let _ = std::fs::remove_file(&tmp);
                return Err(OreError::Storage(StorageError::Io {
                    path: spec.target_path.clone(),
                    message: err.to_string(),
                }));
            }
            extracted = extracted.saturating_add(1);
        }
    }

    Ok(extracted)
}

/// Runtime context passed into [`run_loader_processors`].
pub struct ProcessorRunContext<'a> {
    /// Target instance UUID (for structured error attribution).
    pub instance_id: Uuid,
    /// Resolved compatible Java executable path (`java` / `java.exe`).
    pub java_binary: &'a Path,
    /// Shared Maven libraries directory (`<data_root>/libraries`).
    pub libraries_dir: &'a Path,
    /// Shared Vanilla client JAR (`<versions_dir>/<game_version>/<game_version>.jar`).
    pub client_jar_path: &'a Path,
    /// Base Minecraft version string (e.g. `"1.21.4"`).
    pub game_version: &'a str,
    /// Isolated instance working directory (`instances/<slug>`).
    pub instance_dir: &'a Path,
    /// Optional local `installer.jar` path (populates `{INSTALLER}`).
    pub installer_jar_path: Option<&'a Path>,
    /// Pre-parsed client-side `data` variables from `install_profile.json`.
    pub base_data: &'a BTreeMap<String, String>,
}

/// Runs all client-side Forge / NeoForge installer processors sequentially, skipping any
/// processor whose declared `outputs` already exist on disk with matching SHA-1 hashes.
pub async fn run_loader_processors<F>(
    ctx: &ProcessorRunContext<'_>,
    processors: &[LoaderProcessorSpec],
    cancel: &CancellationToken,
    mut on_step: F,
) -> OreResult<u64>
where
    F: FnMut(u64, u64, &str),
{
    let client_processors: Vec<&LoaderProcessorSpec> = processors
        .iter()
        .filter(|p| p.sides.is_empty() || p.sides.iter().any(|s| s == "client"))
        .collect();
    if client_processors.is_empty() {
        return Ok(0);
    }

    let mut data = ctx.base_data.clone();
    data.insert("SIDE".to_owned(), "client".to_owned());
    data.insert("MINECRAFT_JAR".to_owned(), clean_path(ctx.client_jar_path));
    data.insert("MINECRAFT_VERSION".to_owned(), ctx.game_version.to_owned());
    data.insert("ROOT".to_owned(), clean_path(ctx.instance_dir));
    data.insert("LIBRARY_DIR".to_owned(), clean_path(ctx.libraries_dir));
    if let Some(installer) = ctx.installer_jar_path {
        data.insert("INSTALLER".to_owned(), clean_path(installer));
    }

    let total = client_processors.len() as u64;
    let cp_sep = LaunchTargetOs::current().classpath_separator();
    let mut executed = 0_u64;

    for (idx, proc_spec) in client_processors.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(OreError::Cancelled);
        }

        let step_num = (idx as u64) + 1;
        let short_label = processor_short_label(&proc_spec.jar);
        on_step(idx as u64, total, &short_label);

        if is_processor_cached(proc_spec, ctx.libraries_dir, &data).await {
            debug!(
                processor = %proc_spec.jar,
                step = step_num,
                total,
                "Skipping loader processor (verified outputs already present)"
            );
            on_step(step_num, total, &short_label);
            continue;
        }

        execute_single_processor(
            ctx,
            proc_spec,
            &short_label,
            &data,
            cp_sep,
            step_num,
            total,
            cancel,
        )
        .await?;

        executed = executed.saturating_add(1);
        on_step(step_num, total, &short_label);
    }

    Ok(executed)
}

async fn is_processor_cached(
    proc_spec: &LoaderProcessorSpec,
    libraries_dir: &Path,
    data: &BTreeMap<String, String>,
) -> bool {
    if proc_spec.outputs.is_empty() {
        return false;
    }
    let outputs_clone = proc_spec.outputs.clone();
    let libs_clone = libraries_dir.to_path_buf();
    let data_clone = data.clone();
    tokio::task::spawn_blocking(move || {
        verify_processor_outputs_blocking(&outputs_clone, &libs_clone, &data_clone)
    })
    .await
    .unwrap_or(false)
}

#[allow(clippy::too_many_arguments)]
async fn execute_single_processor(
    ctx: &ProcessorRunContext<'_>,
    proc_spec: &LoaderProcessorSpec,
    short_label: &str,
    data: &BTreeMap<String, String>,
    cp_sep: &str,
    step_num: u64,
    total: u64,
    cancel: &CancellationToken,
) -> OreResult<()> {
    let jar_path =
        resolve_maven_coord_path(ctx.libraries_dir, &proc_spec.jar).ok_or_else(|| {
            OreError::Launch(LaunchError::LoaderProcessorFailed {
                processor: short_label.to_owned(),
                detail: format!("invalid processor Maven coordinate: {}", proc_spec.jar),
            })
        })?;
    if !tokio::fs::try_exists(&jar_path).await.unwrap_or(false) {
        return Err(OreError::Launch(LaunchError::MissingRequiredFiles {
            instance_id: ctx.instance_id,
            detail: format!(
                "loader processor JAR missing: {} ({})",
                proc_spec.jar,
                jar_path.display()
            ),
        }));
    }

    let jar_for_manifest = jar_path.clone();
    let main_class = tokio::task::spawn_blocking(move || read_jar_main_class(&jar_for_manifest))
        .await
        .map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: jar_path.clone(),
                message: format!("processor manifest inspection failed: {err}"),
            })
        })??
        .ok_or_else(|| {
            OreError::Launch(LaunchError::LoaderProcessorFailed {
                processor: short_label.to_owned(),
                detail: format!(
                    "processor JAR {} does not declare Main-Class in META-INF/MANIFEST.MF",
                    proc_spec.jar
                ),
            })
        })?;

    let mut cp_entries = Vec::with_capacity(proc_spec.classpath.len() + 1);
    for coord in &proc_spec.classpath {
        let p = resolve_maven_coord_path(ctx.libraries_dir, coord).ok_or_else(|| {
            OreError::Validation(format!("invalid processor classpath coordinate: {coord}"))
        })?;
        cp_entries.push(clean_path(&p));
    }
    cp_entries.push(clean_path(&jar_path));
    let classpath = cp_entries.join(cp_sep);
    let resolved_args = resolve_processor_args(&proc_spec.args, ctx.libraries_dir, data)?;

    info!(
        processor = %proc_spec.jar,
        main_class = %main_class,
        step = step_num,
        total,
        "Running mod loader installer processor"
    );

    let mut cmd = tokio::process::Command::new(ctx.java_binary);
    cmd.arg("-cp")
        .arg(&classpath)
        .arg(&main_class)
        .args(&resolved_args)
        .current_dir(ctx.instance_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env_remove("_JAVA_OPTIONS");

    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().map_err(|err| {
        OreError::Launch(LaunchError::LoaderProcessorFailed {
            processor: short_label.to_owned(),
            detail: format!("failed to spawn via {}: {err}", ctx.java_binary.display()),
        })
    })?;

    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();
    let stdout_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        if let Some(ref mut out) = stdout_pipe {
            let _ = tokio::io::AsyncReadExt::read_to_end(out, &mut buf).await;
        }
        buf
    });
    let stderr_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        if let Some(ref mut err) = stderr_pipe {
            let _ = tokio::io::AsyncReadExt::read_to_end(err, &mut buf).await;
        }
        buf
    });

    let status = tokio::select! {
        wait_res = child.wait() => {
            wait_res.map_err(|err| {
                OreError::Launch(LaunchError::LoaderProcessorFailed {
                    processor: short_label.to_owned(),
                    detail: format!("process wait error: {err}"),
                })
            })?
        }
        _ = cancel.cancelled() => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Err(OreError::Cancelled);
        }
    };

    let stdout_bytes = stdout_task.await.unwrap_or_default();
    let stderr_bytes = stderr_task.await.unwrap_or_default();

    if !status.success() {
        let stderr_text = String::from_utf8_lossy(&stderr_bytes);
        let stdout_text = String::from_utf8_lossy(&stdout_bytes);
        let detail = stderr_text
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .or_else(|| stdout_text.lines().rev().find(|l| !l.trim().is_empty()))
            .unwrap_or("unknown processor error");
        return Err(OreError::Launch(LaunchError::LoaderProcessorFailed {
            processor: short_label.to_owned(),
            detail: format!("exit {:?}: {}", status.code(), detail.trim()),
        }));
    }

    if !proc_spec.outputs.is_empty()
        && !is_processor_cached(proc_spec, ctx.libraries_dir, data).await
    {
        return Err(OreError::Launch(LaunchError::MissingRequiredFiles {
            instance_id: ctx.instance_id,
            detail: format!(
                "loader processor `{short_label}` completed but output SHA-1 verification failed"
            ),
        }));
    }

    Ok(())
}
