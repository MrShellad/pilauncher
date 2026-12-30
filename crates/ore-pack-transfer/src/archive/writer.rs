//! Atomic ZIP archive writer implementing [`ore_ports::PackArchiveWriter`] for `.pipack`,
//! `.mrpack`, CurseForge `.zip`, MultiMC `.zip`, and MCBBS `.zip`.

use std::io::Write;
use std::path::Path;

use ore_domain::{
    ExportPackFormat, MAX_PIPACK_THEME_TOTAL_BYTES, OreError, OreResult, PackExportSummary,
    PackTransferError, PortableOverrideSource, PortablePackSpec,
};
use ore_ports::TransferProgressCallback;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::core::cfpack_codec::serialize_cfpack_manifest_json;
use crate::core::copy_filter::is_blacklisted_relative_path;
use crate::core::mcbbs_codec::serialize_mcbbs_packmeta_json;
use crate::core::mmc_codec::{serialize_mmc_instance_cfg, serialize_mmc_pack_json};
use crate::core::mrpack_codec::serialize_mrpack_index_json;
use crate::core::path_guard::{guard_relative_path, validate_pipack_image_limits};
use crate::core::pipack_codec::serialize_pipack_index_json;

/// Streams `spec` into a temporary `.part` archive on a blocking thread and atomically renames to `dest_path`.
pub(crate) fn write_archive_blocking(
    format: ExportPackFormat,
    spec: &PortablePackSpec,
    dest_path: &Path,
    cancel: &CancellationToken,
    on_progress: Option<&TransferProgressCallback>,
) -> OreResult<PackExportSummary> {
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| {
            OreError::PackTransfer(PackTransferError::ExportFailed {
                path: parent.to_path_buf(),
                reason: err.to_string(),
            })
        })?;
    }

    let file_name = dest_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("export.pipack")
        .to_owned();
    let tmp_path = dest_path.with_file_name(format!("{file_name}.part.{}", Uuid::new_v4()));

    let result = write_archive_inner(
        format,
        spec,
        &tmp_path,
        dest_path,
        &file_name,
        cancel,
        on_progress,
    );
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp_path);
        return result;
    }

    std::fs::rename(&tmp_path, dest_path).map_err(|err| {
        let _ = std::fs::remove_file(&tmp_path);
        OreError::PackTransfer(PackTransferError::ExportFailed {
            path: dest_path.to_path_buf(),
            reason: format!("failed to finalize archive rename: {err}"),
        })
    })?;

    result
}

fn write_archive_inner(
    format: ExportPackFormat,
    spec: &PortablePackSpec,
    tmp_path: &Path,
    final_path: &Path,
    file_name: &str,
    cancel: &CancellationToken,
    on_progress: Option<&TransferProgressCallback>,
) -> OreResult<PackExportSummary> {
    let file = std::fs::File::create(tmp_path).map_err(|err| {
        OreError::PackTransfer(PackTransferError::ExportFailed {
            path: tmp_path.to_path_buf(),
            reason: err.to_string(),
        })
    })?;
    let mut writer = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    // 1. Write primary manifest files for the chosen format.
    let mut remote_file_count = 0_u32;
    match format {
        ExportPackFormat::Pipack => {
            let json = serialize_pipack_index_json(spec)?;
            write_bytes_entry(
                &mut writer,
                "pipack.index.json",
                json.as_bytes(),
                opts,
                tmp_path,
            )?;
            remote_file_count = spec.remote_files.len() as u32;
        }
        ExportPackFormat::ModrinthMrpack => {
            let json = serialize_mrpack_index_json(spec)?;
            write_bytes_entry(
                &mut writer,
                "modrinth.index.json",
                json.as_bytes(),
                opts,
                tmp_path,
            )?;
            remote_file_count = spec
                .remote_files
                .iter()
                .filter(|f| !f.downloads.is_empty())
                .count() as u32;
        }
        ExportPackFormat::CurseForgeZip => {
            let json = serialize_cfpack_manifest_json(spec)?;
            write_bytes_entry(
                &mut writer,
                "manifest.json",
                json.as_bytes(),
                opts,
                tmp_path,
            )?;
            remote_file_count = spec
                .remote_files
                .iter()
                .filter(|f| f.curseforge.is_some())
                .count() as u32;
        }
        ExportPackFormat::MultiMcZip => {
            let pack_json = serialize_mmc_pack_json(spec)?;
            let cfg_ini = serialize_mmc_instance_cfg(spec);
            write_bytes_entry(
                &mut writer,
                "mmc-pack.json",
                pack_json.as_bytes(),
                opts,
                tmp_path,
            )?;
            write_bytes_entry(
                &mut writer,
                "instance.cfg",
                cfg_ini.as_bytes(),
                opts,
                tmp_path,
            )?;
        }
        ExportPackFormat::McbbsZip => {
            let json = serialize_mcbbs_packmeta_json(spec)?;
            write_bytes_entry(
                &mut writer,
                "mcbbs.packmeta",
                json.as_bytes(),
                opts,
                tmp_path,
            )?;
            remote_file_count = spec
                .remote_files
                .iter()
                .filter(|f| f.curseforge.is_some())
                .count() as u32;
        }
    }

    let theme_asset_count = if format == ExportPackFormat::Pipack {
        spec.pipack_assets.len() + usize::from(spec.pipack_theme.is_some())
    } else {
        0
    };
    let total_units = (spec.override_entries.len() + theme_asset_count) as u64;
    let mut completed = 0_u64;

    // 2. Write local overrides under format-appropriate prefix, enforcing blacklist & Zip-Slip guard.
    let overrides_prefix = match format {
        ExportPackFormat::MultiMcZip => ".minecraft/",
        _ => "overrides/",
    };
    let mut override_file_count = 0_u32;

    for entry in &spec.override_entries {
        if cancel.is_cancelled() {
            return Err(OreError::Cancelled);
        }
        let rel_str = entry.relative_path.to_string_lossy().replace('\\', "/");
        let clean = guard_relative_path(&rel_str)?;
        if is_blacklisted_relative_path(&clean) {
            continue;
        }
        let zip_name = format!(
            "{overrides_prefix}{}",
            clean.to_string_lossy().replace('\\', "/")
        );
        match &entry.source {
            PortableOverrideSource::LocalFile(src_path) => {
                if !src_path.is_file() {
                    continue;
                }
                write_file_entry(&mut writer, &zip_name, src_path, opts, tmp_path)?;
            }
            PortableOverrideSource::InlineBytes(bytes) => {
                write_bytes_entry(&mut writer, &zip_name, bytes, opts, tmp_path)?;
            }
        }
        override_file_count = override_file_count.saturating_add(1);
        completed = completed.saturating_add(1);
        if let Some(cb) = on_progress {
            cb(completed, total_units, &zip_name);
        }
    }

    // 3. For `.pipack`, write `pipack/theme.json` and validated theme assets inside `pipack/`.
    let mut theme_file_count = 0_u32;
    if format == ExportPackFormat::Pipack {
        if let Some(mut theme) = spec.pipack_theme.clone() {
            if cancel.is_cancelled() {
                return Err(OreError::Cancelled);
            }
            theme.sanitize_bounds();
            let theme_json = serde_json::to_string_pretty(&theme).map_err(|err| {
                OreError::PackTransfer(PackTransferError::InvalidTheme {
                    reason: format!("failed to serialize pipack/theme.json: {err}"),
                })
            })?;
            write_bytes_entry(
                &mut writer,
                "pipack/theme.json",
                theme_json.as_bytes(),
                opts,
                tmp_path,
            )?;
            theme_file_count = theme_file_count.saturating_add(1);
            completed = completed.saturating_add(1);
            if let Some(cb) = on_progress {
                cb(completed, total_units, "pipack/theme.json");
            }
        }

        let mut theme_bytes: u64 = 0;
        for asset in &spec.pipack_assets {
            if cancel.is_cancelled() {
                return Err(OreError::Cancelled);
            }
            let rel_str = asset.relative_path.to_string_lossy().replace('\\', "/");
            let clean = guard_relative_path(&rel_str)?;
            if clean.to_string_lossy().eq_ignore_ascii_case("theme.json") {
                continue;
            }
            if !asset.source_path.is_file() {
                continue;
            }
            let meta = std::fs::metadata(&asset.source_path).map_err(|err| {
                OreError::PackTransfer(PackTransferError::ExportFailed {
                    path: asset.source_path.clone(),
                    reason: err.to_string(),
                })
            })?;
            theme_bytes = theme_bytes.saturating_add(meta.len());
            if theme_bytes > MAX_PIPACK_THEME_TOTAL_BYTES {
                return Err(OreError::PackTransfer(
                    PackTransferError::ArchiveSafetyLimitExceeded {
                        path: final_path.to_path_buf(),
                        reason: format!(
                            "pipack/ theme assets exceed {MAX_PIPACK_THEME_TOTAL_BYTES} bytes"
                        ),
                    },
                ));
            }
            if is_image_ext(&asset.source_path) {
                validate_pipack_image_limits(&asset.source_path, meta.len(), None)?;
            }
            let zip_name = format!("pipack/{}", clean.to_string_lossy().replace('\\', "/"));
            write_file_entry(&mut writer, &zip_name, &asset.source_path, opts, tmp_path)?;
            theme_file_count = theme_file_count.saturating_add(1);
            completed = completed.saturating_add(1);
            if let Some(cb) = on_progress {
                cb(completed, total_units, &zip_name);
            }
        }
    }

    writer.finish().map_err(|err| {
        OreError::PackTransfer(PackTransferError::ExportFailed {
            path: tmp_path.to_path_buf(),
            reason: format!("failed to finish zip archive: {err}"),
        })
    })?;

    let archive_size_bytes = std::fs::metadata(tmp_path).map(|m| m.len()).unwrap_or(0);
    Ok(PackExportSummary {
        format,
        output_path: final_path.to_path_buf(),
        file_name: file_name.to_owned(),
        archive_size_bytes,
        remote_file_count,
        override_file_count,
        theme_file_count,
        warnings: Vec::new(),
    })
}

fn is_image_ext(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .is_some_and(|e| matches!(e.as_str(), "png" | "webp" | "jpg" | "jpeg"))
}

fn write_bytes_entry(
    writer: &mut zip::ZipWriter<std::fs::File>,
    zip_name: &str,
    bytes: &[u8],
    opts: zip::write::SimpleFileOptions,
    err_path: &Path,
) -> OreResult<()> {
    writer.start_file(zip_name, opts).map_err(|err| {
        OreError::PackTransfer(PackTransferError::ExportFailed {
            path: err_path.to_path_buf(),
            reason: format!("failed to start zip entry `{zip_name}`: {err}"),
        })
    })?;
    writer.write_all(bytes).map_err(|err| {
        OreError::PackTransfer(PackTransferError::ExportFailed {
            path: err_path.to_path_buf(),
            reason: format!("failed to write zip entry `{zip_name}`: {err}"),
        })
    })?;
    Ok(())
}

fn write_file_entry(
    writer: &mut zip::ZipWriter<std::fs::File>,
    zip_name: &str,
    src_path: &Path,
    opts: zip::write::SimpleFileOptions,
    err_path: &Path,
) -> OreResult<()> {
    writer.start_file(zip_name, opts).map_err(|err| {
        OreError::PackTransfer(PackTransferError::ExportFailed {
            path: err_path.to_path_buf(),
            reason: format!("failed to start zip entry `{zip_name}`: {err}"),
        })
    })?;
    let mut src = std::fs::File::open(src_path).map_err(|err| {
        OreError::PackTransfer(PackTransferError::ExportFailed {
            path: src_path.to_path_buf(),
            reason: err.to_string(),
        })
    })?;
    std::io::copy(&mut src, writer).map_err(|err| {
        OreError::PackTransfer(PackTransferError::ExportFailed {
            path: err_path.to_path_buf(),
            reason: format!("failed to stream `{}`: {err}", src_path.display()),
        })
    })?;
    Ok(())
}
