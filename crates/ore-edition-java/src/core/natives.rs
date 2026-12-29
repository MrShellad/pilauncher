//! Safe extraction of legacy Minecraft OS native JARs with Zip-Slip protection
//! and Mojang `extract.exclude` prefix filtering.

use std::io;
use std::path::{Component, Path, PathBuf};

use ore_domain::{DownloadError, OreError, OreResult};
use ore_ports::NativeExtractionSpec;
use tokio_util::sync::CancellationToken;

/// Pure filter deciding whether an archive entry path should be extracted into `natives/`.
///
/// Always skips `META-INF/`, `.git`, `.sha1`, directory markers, and any prefix listed
/// in Mojang's `library.extract.exclude`.
pub fn should_extract_native_entry(rel_path: &str, exclude_prefixes: &[String]) -> bool {
    let normalized = rel_path.replace('\\', "/");
    let trimmed = normalized.trim_start_matches("./");
    if trimmed.is_empty() || trimmed.ends_with('/') {
        return false;
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("meta-inf/")
        || lower == "meta-inf"
        || lower.ends_with(".sha1")
        || lower.ends_with(".git")
    {
        return false;
    }

    for prefix in exclude_prefixes {
        let norm_prefix = prefix.replace('\\', "/");
        let clean = norm_prefix.trim_start_matches("./");
        if clean.is_empty() {
            continue;
        }
        if clean.ends_with('/') {
            if trimmed.starts_with(clean) {
                return false;
            }
        } else if trimmed == clean || trimmed.starts_with(&format!("{clean}/")) {
            return false;
        }
    }

    true
}

/// Extracts all legacy native JAR archives in `specs` into `natives_dir` on a blocking thread,
/// clearing stale files first, enforcing Zip-Slip protection, and reporting `(done, total, label)`.
pub fn extract_natives_blocking<F>(
    specs: &[NativeExtractionSpec],
    natives_dir: &Path,
    cancel: &CancellationToken,
    mut on_entry: F,
) -> OreResult<u64>
where
    F: FnMut(u64, u64, &str),
{
    if cancel.is_cancelled() {
        return Err(OreError::Cancelled);
    }

    // Clear stale extracted natives before unpacking fresh ones for this version.
    if natives_dir.exists() {
        clear_dir_contents(natives_dir)?;
    } else {
        std::fs::create_dir_all(natives_dir).map_err(|err| extract_err(natives_dir, err))?;
    }

    if specs.is_empty() {
        return Ok(0);
    }

    // Count total extractable entries up front for accurate progress telemetry.
    let mut total_entries = 0_u64;
    for spec in specs {
        if cancel.is_cancelled() {
            return Err(OreError::Cancelled);
        }
        let file = std::fs::File::open(&spec.archive_path)
            .map_err(|err| extract_err(&spec.archive_path, err))?;
        let mut archive = zip::ZipArchive::new(file).map_err(|err| {
            OreError::Download(DownloadError::ArchiveExtraction {
                path: spec.archive_path.clone(),
                message: format!("invalid native zip archive: {err}"),
            })
        })?;
        for idx in 0..archive.len() {
            if let Ok(entry) = archive.by_index(idx)
                && !entry.is_dir()
                && let Some(enclosed) = entry.enclosed_name()
                && should_extract_native_entry(&enclosed.to_string_lossy(), &spec.exclude_prefixes)
            {
                total_entries = total_entries.saturating_add(1);
            }
        }
    }

    let mut extracted = 0_u64;
    for spec in specs {
        if cancel.is_cancelled() {
            return Err(OreError::Cancelled);
        }
        let file = std::fs::File::open(&spec.archive_path)
            .map_err(|err| extract_err(&spec.archive_path, err))?;
        let mut archive = zip::ZipArchive::new(file).map_err(|err| {
            OreError::Download(DownloadError::ArchiveExtraction {
                path: spec.archive_path.clone(),
                message: format!("invalid native zip archive: {err}"),
            })
        })?;

        for idx in 0..archive.len() {
            if cancel.is_cancelled() {
                return Err(OreError::Cancelled);
            }
            let mut entry = archive.by_index(idx).map_err(|err| {
                OreError::Download(DownloadError::ArchiveExtraction {
                    path: spec.archive_path.clone(),
                    message: format!("native zip entry error: {err}"),
                })
            })?;
            if entry.is_dir() {
                continue;
            }
            let Some(enclosed) = entry.enclosed_name() else {
                return Err(OreError::Download(DownloadError::ArchiveExtraction {
                    path: spec.archive_path.clone(),
                    message: "unsafe path traversal entry in native archive rejected".to_owned(),
                }));
            };
            let rel_str = enclosed.to_string_lossy().into_owned();
            if !should_extract_native_entry(&rel_str, &spec.exclude_prefixes) {
                continue;
            }

            let target = safe_join(natives_dir, &enclosed)?;
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|err| extract_err(parent, err))?;
            }
            let mut out =
                std::fs::File::create(&target).map_err(|err| extract_err(&target, err))?;
            io::copy(&mut entry, &mut out).map_err(|err| extract_err(&target, err))?;
            set_native_permissions(&target);

            extracted = extracted.saturating_add(1);
            on_entry(extracted, total_entries, &rel_str);
        }
    }

    Ok(extracted)
}

fn safe_join(base: &Path, relative: &Path) -> OreResult<PathBuf> {
    let mut out = base.to_path_buf();
    for comp in relative.components() {
        match comp {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(OreError::Download(DownloadError::ArchiveExtraction {
                    path: relative.to_path_buf(),
                    message: "unsafe native archive path traversal rejected".to_owned(),
                }));
            }
        }
    }
    Ok(out)
}

fn clear_dir_contents(dir: &Path) -> OreResult<()> {
    let entries = std::fs::read_dir(dir).map_err(|err| extract_err(dir, err))?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            let _ = std::fs::remove_dir_all(&p);
        } else {
            let _ = std::fs::remove_file(&p);
        }
    }
    Ok(())
}

#[cfg(unix)]
fn set_native_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = std::fs::metadata(path) {
        let mut perms = meta.permissions();
        perms.set_mode(perms.mode() | 0o755);
        let _ = std::fs::set_permissions(path, perms);
    }
}

#[cfg(not(unix))]
fn set_native_permissions(_path: &Path) {}

fn extract_err(path: &Path, err: io::Error) -> OreError {
    OreError::Download(DownloadError::ArchiveExtraction {
        path: path.to_path_buf(),
        message: err.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn filters_meta_inf_and_mojang_exclude_prefixes() {
        let excludes = vec!["META-INF/".to_owned(), "license/".to_owned()];
        assert!(!should_extract_native_entry(
            "META-INF/MANIFEST.MF",
            &excludes
        ));
        assert!(!should_extract_native_entry("license/LWJGL.txt", &excludes));
        assert!(!should_extract_native_entry("lwjgl.dll.sha1", &excludes));
        assert!(should_extract_native_entry("lwjgl64.dll", &excludes));
        assert!(should_extract_native_entry("liblwjgl.so", &excludes));
    }

    #[test]
    fn extracts_natives_while_excluding_meta_inf_and_cleaning_stale_files()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("ore-natives-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir)?;

        let jar_path = dir.join("lwjgl-natives.jar");
        {
            let f = std::fs::File::create(&jar_path)?;
            let mut writer = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            writer.start_file("META-INF/MANIFEST.MF", opts)?;
            writer.write_all(b"Manifest-Version: 1.0")?;
            writer.start_file("lwjgl64.dll", opts)?;
            writer.write_all(b"MZ-fake-dll")?;
            writer.start_file("OpenAL64.dll", opts)?;
            writer.write_all(b"MZ-fake-openal")?;
            writer.finish()?;
        }

        let natives_dir = dir.join("natives");
        std::fs::create_dir_all(&natives_dir)?;
        std::fs::write(natives_dir.join("stale.dll"), b"old")?;

        let specs = vec![NativeExtractionSpec {
            label: "lwjgl-natives".to_owned(),
            archive_path: jar_path,
            exclude_prefixes: vec!["META-INF/".to_owned()],
        }];

        let mut progress_log = Vec::new();
        let count = extract_natives_blocking(
            &specs,
            &natives_dir,
            &CancellationToken::new(),
            |done, total, name| progress_log.push((done, total, name.to_owned())),
        )?;

        assert_eq!(count, 2);
        assert_eq!(progress_log.len(), 2);
        assert!(natives_dir.join("lwjgl64.dll").is_file());
        assert!(natives_dir.join("OpenAL64.dll").is_file());
        assert!(!natives_dir.join("META-INF").exists());
        assert!(!natives_dir.join("stale.dll").exists());

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}
