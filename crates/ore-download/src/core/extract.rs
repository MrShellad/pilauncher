//! Safe archive extraction (`.zip` and `.tar.gz`) with Zip-Slip path traversal protection.

use std::io;
use std::path::{Component, Path, PathBuf};

use ore_domain::{DownloadError, OreError, OreResult};
use ore_ports::PostDownloadAction;
use tokio_util::sync::CancellationToken;

/// Joins `relative` beneath `base`, rejecting any parent traversal (`..`), root, or drive prefix.
pub fn safe_join(base: &Path, relative: &Path) -> OreResult<PathBuf> {
    let mut out = base.to_path_buf();
    for comp in relative.components() {
        match comp {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(OreError::Download(DownloadError::ArchiveExtraction {
                    path: relative.to_path_buf(),
                    message: "unsafe archive path traversal rejected".to_owned(),
                }));
            }
        }
    }
    Ok(out)
}

/// Grants Unix executable bits (`0o755`) to `path` (no-op on Windows).
#[cfg(unix)]
pub fn ensure_executable_permission(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = std::fs::metadata(path) {
        let mut perms = meta.permissions();
        perms.set_mode(perms.mode() | 0o755);
        let _ = std::fs::set_permissions(path, perms);
    }
}

/// Grants Unix executable bits (`0o755`) to `path` (no-op on Windows).
#[cfg(not(unix))]
pub fn ensure_executable_permission(_path: &Path) {}

/// Executes a [`PostDownloadAction`] synchronously (intended for `tokio::task::spawn_blocking`),
/// reporting per-entry extraction progress `(completed_entries, total_entries, entry_name)` and
/// checking `cancel` between entries.
pub fn run_post_action_blocking<F>(
    archive_path: &Path,
    action: &PostDownloadAction,
    cancel: &CancellationToken,
    mut on_entry: F,
) -> OreResult<()>
where
    F: FnMut(u64, u64, &str),
{
    match action {
        PostDownloadAction::ExtractZip {
            dest_dir,
            clean_dest,
            remove_archive,
        } => {
            if cancel.is_cancelled() {
                return Err(OreError::Cancelled);
            }
            if *clean_dest {
                clear_directory_except(dest_dir, archive_path)?;
            }
            extract_zip_archive_with_progress(archive_path, dest_dir, cancel, &mut on_entry)?;
            if *remove_archive {
                let _ = std::fs::remove_file(archive_path);
            }
            Ok(())
        }
        PostDownloadAction::ExtractTarGz {
            dest_dir,
            clean_dest,
            remove_archive,
        } => {
            if cancel.is_cancelled() {
                return Err(OreError::Cancelled);
            }
            if *clean_dest {
                clear_directory_except(dest_dir, archive_path)?;
            }
            extract_tar_gz_archive_with_progress(archive_path, dest_dir, cancel, &mut on_entry)?;
            if *remove_archive {
                let _ = std::fs::remove_file(archive_path);
            }
            Ok(())
        }
    }
}

fn clear_directory_except(dir: &Path, keep_file: &Path) -> OreResult<()> {
    if !dir.exists() {
        std::fs::create_dir_all(dir).map_err(|err| extract_err(dir, err.to_string()))?;
        return Ok(());
    }
    let entries = std::fs::read_dir(dir).map_err(|err| extract_err(dir, err.to_string()))?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p == keep_file {
            continue;
        }
        if p.is_dir() {
            let _ = std::fs::remove_dir_all(&p);
        } else {
            let _ = std::fs::remove_file(&p);
        }
    }
    Ok(())
}

/// Extracts a ZIP archive into `dest_root` safely.
pub fn extract_zip_archive(archive_path: &Path, dest_root: &Path) -> OreResult<()> {
    extract_zip_archive_with_progress(
        archive_path,
        dest_root,
        &CancellationToken::new(),
        &mut |_, _, _| {},
    )
}

/// Extracts a ZIP archive into `dest_root` safely while reporting per-entry progress and
/// honouring `cancel`.
pub fn extract_zip_archive_with_progress<F>(
    archive_path: &Path,
    dest_root: &Path,
    cancel: &CancellationToken,
    on_entry: &mut F,
) -> OreResult<()>
where
    F: FnMut(u64, u64, &str),
{
    std::fs::create_dir_all(dest_root).map_err(|err| extract_err(dest_root, err.to_string()))?;
    let file = std::fs::File::open(archive_path)
        .map_err(|err| extract_err(archive_path, err.to_string()))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|err| extract_err(archive_path, format!("invalid zip archive: {err}")))?;

    let total = archive.len() as u64;
    for idx in 0..archive.len() {
        if cancel.is_cancelled() {
            return Err(OreError::Cancelled);
        }
        let mut entry = archive
            .by_index(idx)
            .map_err(|err| extract_err(archive_path, format!("zip entry error: {err}")))?;
        let Some(enclosed) = entry.enclosed_name() else {
            let bad_name = entry
                .name()
                .map(|n| n.into_owned())
                .unwrap_or_else(|_| "<invalid-utf8>".to_owned());
            return Err(extract_err(
                archive_path,
                format!("unsafe zip entry path rejected: {bad_name}"),
            ));
        };
        let entry_label = enclosed.to_string_lossy().into_owned();
        let target = safe_join(dest_root, &enclosed)?;
        if entry.is_dir() {
            std::fs::create_dir_all(&target)
                .map_err(|err| extract_err(&target, err.to_string()))?;
        } else {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|err| extract_err(parent, err.to_string()))?;
            }
            let mut out = std::fs::File::create(&target)
                .map_err(|err| extract_err(&target, err.to_string()))?;
            io::copy(&mut entry, &mut out).map_err(|err| extract_err(&target, err.to_string()))?;

            let unix_exec = entry.unix_mode().is_some_and(|m| m & 0o111 != 0);
            let known_bin = target
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n == "java" || n == "javaw");
            if unix_exec || known_bin {
                ensure_executable_permission(&target);
            }
        }
        on_entry(idx as u64 + 1, total, &entry_label);
    }
    Ok(())
}

/// Extracts a `.tar.gz` archive into `dest_root` safely.
pub fn extract_tar_gz_archive(archive_path: &Path, dest_root: &Path) -> OreResult<()> {
    extract_tar_gz_archive_with_progress(
        archive_path,
        dest_root,
        &CancellationToken::new(),
        &mut |_, _, _| {},
    )
}

/// Extracts a `.tar.gz` archive into `dest_root` safely while reporting per-entry progress and
/// honouring `cancel`.
pub fn extract_tar_gz_archive_with_progress<F>(
    archive_path: &Path,
    dest_root: &Path,
    cancel: &CancellationToken,
    on_entry: &mut F,
) -> OreResult<()>
where
    F: FnMut(u64, u64, &str),
{
    std::fs::create_dir_all(dest_root).map_err(|err| extract_err(dest_root, err.to_string()))?;
    let file = std::fs::File::open(archive_path)
        .map_err(|err| extract_err(archive_path, err.to_string()))?;
    let decoder = flate2::read::GzDecoder::new(file);
    let mut archive = tar::Archive::new(decoder);

    let entries = archive
        .entries()
        .map_err(|err| extract_err(archive_path, err.to_string()))?;
    let mut count = 0_u64;
    for entry_res in entries {
        if cancel.is_cancelled() {
            return Err(OreError::Cancelled);
        }
        let mut entry = entry_res.map_err(|err| extract_err(archive_path, err.to_string()))?;
        let rel = entry
            .path()
            .map_err(|err| extract_err(archive_path, err.to_string()))?
            .into_owned();
        let entry_label = rel.to_string_lossy().into_owned();
        let target = safe_join(dest_root, &rel)?;
        if entry.header().entry_type().is_dir() {
            std::fs::create_dir_all(&target)
                .map_err(|err| extract_err(&target, err.to_string()))?;
        } else if entry.header().entry_type().is_file() {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|err| extract_err(parent, err.to_string()))?;
            }
            let mut out = std::fs::File::create(&target)
                .map_err(|err| extract_err(&target, err.to_string()))?;
            io::copy(&mut entry, &mut out).map_err(|err| extract_err(&target, err.to_string()))?;
            if entry.header().mode().ok().is_some_and(|m| m & 0o111 != 0) {
                ensure_executable_permission(&target);
            }
        }
        count = count.saturating_add(1);
        on_entry(count, 0, &entry_label);
    }
    Ok(())
}

fn extract_err(path: &Path, message: String) -> OreError {
    OreError::Download(DownloadError::ArchiveExtraction {
        path: path.to_path_buf(),
        message,
    })
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn safe_join_blocks_zip_slip_paths() {
        let base = Path::new("/tmp/extract");
        assert!(safe_join(base, Path::new("bin/java")).is_ok());
        assert!(safe_join(base, Path::new("../evil")).is_err());
        assert!(safe_join(base, Path::new("a/../../evil")).is_err());
        assert!(safe_join(base, Path::new("/abs/path")).is_err());
    }

    #[test]
    fn zip_extraction_reports_entry_progress_and_respects_cancellation()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("ore-extract-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir)?;
        let archive_path = dir.join("sample.zip");
        {
            let file = std::fs::File::create(&archive_path)?;
            let mut writer = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();
            writer.start_file("bin/java.txt", opts)?;
            writer.write_all(b"hello java")?;
            writer.start_file("lib/jvm.txt", opts)?;
            writer.write_all(b"hello jvm")?;
            writer.finish()?;
        }

        let dest = dir.join("out");
        let mut events = Vec::new();
        extract_zip_archive_with_progress(
            &archive_path,
            &dest,
            &CancellationToken::new(),
            &mut |done, total, name| {
                events.push((done, total, name.to_owned()));
            },
        )?;
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].0, 1);
        assert_eq!(events[0].1, 2);
        assert_eq!(events[1].0, 2);
        assert_eq!(events[1].1, 2);
        assert!(dest.join("bin/java.txt").is_file());
        assert!(dest.join("lib/jvm.txt").is_file());

        let cancelled = CancellationToken::new();
        cancelled.cancel();
        let res = extract_zip_archive_with_progress(
            &archive_path,
            &dir.join("out_cancelled"),
            &cancelled,
            &mut |_, _, _| {},
        );
        assert!(matches!(res, Err(OreError::Cancelled)));

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}
