//! Safe ZIP archive inspection and extraction implementing [`ore_ports::PackArchiveReader`].

use std::io::{self, Read};
use std::path::{Path, PathBuf};

use ore_domain::{
    GameEdition, ImportWarning, ImportWarningKind, LocalPackFormat, MAX_PIPACK_THEME_TOTAL_BYTES,
    OreError, OreResult, PackExtractOutcome, PackExtractSpec, PackTransferError, ParsedLocalPack,
};
use ore_ports::TransferProgressCallback;
use tokio_util::sync::CancellationToken;

use crate::core::archive_detect::detect_format_from_entries;
use crate::core::cfpack_codec::parse_cfpack_manifest_json;
use crate::core::copy_filter::is_blacklisted_relative_path;
use crate::core::mcbbs_codec::parse_mcbbs_packmeta_json;
use crate::core::mmc_codec::parse_mmc_metadata;
use crate::core::mrpack_codec::parse_mrpack_index_json;
use crate::core::path_guard::{
    MAX_ARCHIVE_ENTRIES, MAX_ARCHIVE_SINGLE_FILE_BYTES, MAX_ARCHIVE_TOTAL_BYTES,
    MAX_MANIFEST_TEXT_BYTES, guard_relative_path, is_zip_symlink, validate_pipack_image_limits,
};
use crate::core::pipack_codec::{
    parse_and_validate_pipack_theme, parse_pipack_index_json, summarize_pipack_theme,
};

fn read_zip_text_entry(
    archive: &mut zip::ZipArchive<std::fs::File>,
    archive_path: &Path,
    entry_name: &str,
) -> OreResult<String> {
    let entry = archive.by_name(entry_name).map_err(|err| {
        OreError::PackTransfer(PackTransferError::UnsupportedArchiveFormat {
            path: archive_path.to_path_buf(),
            reason: format!("missing `{entry_name}`: {err}"),
        })
    })?;
    if entry.size() > MAX_MANIFEST_TEXT_BYTES {
        return Err(OreError::PackTransfer(
            PackTransferError::ArchiveSafetyLimitExceeded {
                path: archive_path.to_path_buf(),
                reason: format!("manifest `{entry_name}` exceeds {MAX_MANIFEST_TEXT_BYTES} bytes"),
            },
        ));
    }
    let mut buf = String::new();
    entry
        .take(MAX_MANIFEST_TEXT_BYTES)
        .read_to_string(&mut buf)
        .map_err(|err| {
            OreError::PackTransfer(PackTransferError::UnsupportedArchiveFormat {
                path: archive_path.to_path_buf(),
                reason: format!("failed to read `{entry_name}`: {err}"),
            })
        })?;
    Ok(buf)
}

fn find_exact_entry_name(names: &[String], target: &str) -> Option<String> {
    names.iter().find(|n| n.as_str() == target).cloned()
}

/// Inspects a local modpack archive on a blocking thread and returns [`ParsedLocalPack`].
pub(crate) fn inspect_archive_blocking(archive_path: &Path) -> OreResult<ParsedLocalPack> {
    let file = std::fs::File::open(archive_path).map_err(|err| {
        OreError::PackTransfer(PackTransferError::UnsupportedArchiveFormat {
            path: archive_path.to_path_buf(),
            reason: format!("cannot open archive: {err}"),
        })
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|err| {
        OreError::PackTransfer(PackTransferError::UnsupportedArchiveFormat {
            path: archive_path.to_path_buf(),
            reason: format!("not a valid ZIP archive: {err}"),
        })
    })?;

    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(OreError::PackTransfer(
            PackTransferError::ArchiveSafetyLimitExceeded {
                path: archive_path.to_path_buf(),
                reason: format!(
                    "archive contains {} entries (limit {MAX_ARCHIVE_ENTRIES})",
                    archive.len()
                ),
            },
        ));
    }

    let mut normalized_names = Vec::with_capacity(archive.len());
    let mut total_uncompressed: u64 = 0;
    for idx in 0..archive.len() {
        let entry = archive.by_index(idx).map_err(|err| {
            OreError::PackTransfer(PackTransferError::UnsupportedArchiveFormat {
                path: archive_path.to_path_buf(),
                reason: format!("corrupt zip entry: {err}"),
            })
        })?;
        let sz = entry.size();
        if sz > MAX_ARCHIVE_SINGLE_FILE_BYTES {
            return Err(OreError::PackTransfer(
                PackTransferError::ArchiveSafetyLimitExceeded {
                    path: archive_path.to_path_buf(),
                    reason: format!("single entry exceeds {MAX_ARCHIVE_SINGLE_FILE_BYTES} bytes"),
                },
            ));
        }
        total_uncompressed = total_uncompressed.saturating_add(sz);
        if total_uncompressed > MAX_ARCHIVE_TOTAL_BYTES {
            return Err(OreError::PackTransfer(
                PackTransferError::ArchiveSafetyLimitExceeded {
                    path: archive_path.to_path_buf(),
                    reason: format!(
                        "total uncompressed size exceeds {MAX_ARCHIVE_TOTAL_BYTES} bytes"
                    ),
                },
            ));
        }
        if let Ok(name) = entry.name() {
            normalized_names.push(name.replace('\\', "/").trim_start_matches("./").to_owned());
        }
    }

    let detected = detect_format_from_entries(&normalized_names).ok_or_else(|| {
        OreError::PackTransfer(PackTransferError::UnsupportedArchiveFormat {
            path: archive_path.to_path_buf(),
            reason: "archive does not contain pipack.index.json, modrinth.index.json, manifest.json, mmc-pack.json, or mcbbs.packmeta".to_owned(),
        })
    })?;

    let prefix = detected.root_prefix.clone();
    let fallback_name = archive_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Imported Modpack")
        .to_owned();

    let count_with_prefixes = |prefixes: &[String]| -> u32 {
        normalized_names
            .iter()
            .filter(|name| {
                !name.ends_with('/')
                    && prefixes
                        .iter()
                        .any(|p| name.strip_prefix(p).is_some_and(|rest| !rest.is_empty()))
            })
            .count() as u32
    };

    let mut warnings = Vec::new();
    match detected.format {
        LocalPackFormat::Pipack => {
            let idx_name = format!("{prefix}pipack.index.json");
            let json = read_zip_text_entry(&mut archive, archive_path, &idx_name)?;
            let parsed = parse_pipack_index_json(&json)?;

            let theme_name = format!("{prefix}pipack/theme.json");
            let pipack_theme_summary =
                if find_exact_entry_name(&normalized_names, &theme_name).is_some() {
                    match read_zip_text_entry(&mut archive, archive_path, &theme_name)
                        .and_then(|raw| parse_and_validate_pipack_theme(&raw))
                    {
                        Ok(theme) => Some(summarize_pipack_theme(&theme)),
                        Err(err) => {
                            warnings.push(ImportWarning {
                                kind: ImportWarningKind::PartialThemeFallback,
                                message: format!(
                                    "Theme manifest ignored due to validation error: {err}"
                                ),
                            });
                            None
                        }
                    }
                } else {
                    None
                };

            let ov_count = count_with_prefixes(&[
                format!("{prefix}overrides/"),
                format!("{prefix}client-overrides/"),
            ]);

            Ok(ParsedLocalPack {
                format: LocalPackFormat::Pipack,
                archive_path: archive_path.to_path_buf(),
                name: if parsed.name.is_empty() {
                    fallback_name
                } else {
                    parsed.name
                },
                version: parsed.version,
                summary: parsed.summary,
                author: parsed.author,
                edition: parsed.edition,
                game_version: parsed.game_version,
                loader_kind: parsed.loader_kind,
                loader_version: parsed.loader_version,
                edition_hints: parsed.edition_hints,
                archive_root_prefix: prefix,
                overrides_dir: Some("overrides".to_owned()),
                remote_files: parsed.remote_files,
                override_file_count: ov_count,
                pipack_theme_summary,
                warnings,
            })
        }
        LocalPackFormat::ModrinthMrpack => {
            let idx_name = format!("{prefix}modrinth.index.json");
            let json = read_zip_text_entry(&mut archive, archive_path, &idx_name)?;
            let parsed = parse_mrpack_index_json(&json)?;
            let ov_count = count_with_prefixes(&[
                format!("{prefix}overrides/"),
                format!("{prefix}client-overrides/"),
            ]);
            Ok(ParsedLocalPack {
                format: LocalPackFormat::ModrinthMrpack,
                archive_path: archive_path.to_path_buf(),
                name: if parsed.name.is_empty() {
                    fallback_name
                } else {
                    parsed.name
                },
                version: parsed.version,
                summary: parsed.summary,
                author: None,
                edition: GameEdition::Java,
                game_version: parsed.game_version,
                loader_kind: parsed.loader_kind,
                loader_version: parsed.loader_version,
                edition_hints: None,
                archive_root_prefix: prefix,
                overrides_dir: Some("overrides".to_owned()),
                remote_files: parsed.remote_files,
                override_file_count: ov_count,
                pipack_theme_summary: None,
                warnings,
            })
        }
        LocalPackFormat::CurseForgeZip => {
            let manifest_name = format!("{prefix}manifest.json");
            let json = read_zip_text_entry(&mut archive, archive_path, &manifest_name)?;
            let parsed = parse_cfpack_manifest_json(&json)?;
            let ov_prefix = format!("{prefix}{}/", parsed.overrides_dir);
            let ov_count = count_with_prefixes(&[ov_prefix]);
            Ok(ParsedLocalPack {
                format: LocalPackFormat::CurseForgeZip,
                archive_path: archive_path.to_path_buf(),
                name: if parsed.name.is_empty() {
                    fallback_name
                } else {
                    parsed.name
                },
                version: parsed.version,
                summary: None,
                author: parsed.author,
                edition: GameEdition::Java,
                game_version: parsed.game_version,
                loader_kind: parsed.loader_kind,
                loader_version: parsed.loader_version,
                edition_hints: None,
                archive_root_prefix: prefix,
                overrides_dir: Some(parsed.overrides_dir),
                remote_files: parsed.remote_files,
                override_file_count: ov_count,
                pipack_theme_summary: None,
                warnings,
            })
        }
        LocalPackFormat::MultiMcZip => {
            let pack_name = format!("{prefix}mmc-pack.json");
            let cfg_name = format!("{prefix}instance.cfg");
            let pack_json = read_zip_text_entry(&mut archive, archive_path, &pack_name)?;
            let cfg_ini = read_zip_text_entry(&mut archive, archive_path, &cfg_name)?;
            let parsed = parse_mmc_metadata(&pack_json, &cfg_ini)?;
            let dot_mc = format!("{prefix}.minecraft/");
            let overrides_dir = if normalized_names.iter().any(|n| n.starts_with(&dot_mc)) {
                ".minecraft".to_owned()
            } else {
                "minecraft".to_owned()
            };
            let ov_count = count_with_prefixes(&[format!("{prefix}{overrides_dir}/")]);
            Ok(ParsedLocalPack {
                format: LocalPackFormat::MultiMcZip,
                archive_path: archive_path.to_path_buf(),
                name: parsed.name.unwrap_or(fallback_name),
                version: None,
                summary: None,
                author: None,
                edition: GameEdition::Java,
                game_version: parsed.game_version,
                loader_kind: parsed.loader_kind,
                loader_version: parsed.loader_version,
                edition_hints: Some(parsed.edition_config),
                archive_root_prefix: prefix,
                overrides_dir: Some(overrides_dir),
                remote_files: Vec::new(),
                override_file_count: ov_count,
                pipack_theme_summary: None,
                warnings,
            })
        }
        LocalPackFormat::McbbsZip => {
            let meta_name = format!("{prefix}mcbbs.packmeta");
            let json = read_zip_text_entry(&mut archive, archive_path, &meta_name)?;
            let parsed = parse_mcbbs_packmeta_json(&json)?;
            let ov_count = count_with_prefixes(&[format!("{prefix}overrides/")]);
            Ok(ParsedLocalPack {
                format: LocalPackFormat::McbbsZip,
                archive_path: archive_path.to_path_buf(),
                name: if parsed.name.is_empty() {
                    fallback_name
                } else {
                    parsed.name
                },
                version: parsed.version,
                summary: parsed.summary,
                author: parsed.author,
                edition: GameEdition::Java,
                game_version: parsed.game_version,
                loader_kind: parsed.loader_kind,
                loader_version: parsed.loader_version,
                edition_hints: parsed.edition_hints,
                archive_root_prefix: prefix,
                overrides_dir: Some("overrides".to_owned()),
                remote_files: parsed.remote_files,
                override_file_count: ov_count,
                pipack_theme_summary: None,
                warnings,
            })
        }
    }
}

/// Safely extracts archive overrides and optional `.pipack` theme assets on a blocking thread.
pub(crate) fn extract_payload_blocking(
    archive_path: &Path,
    spec: &PackExtractSpec,
    instance_dir: &Path,
    cancel: &CancellationToken,
    on_progress: Option<&TransferProgressCallback>,
) -> OreResult<PackExtractOutcome> {
    std::fs::create_dir_all(instance_dir).map_err(|err| {
        OreError::PackTransfer(PackTransferError::ExportFailed {
            path: instance_dir.to_path_buf(),
            reason: err.to_string(),
        })
    })?;

    let file = std::fs::File::open(archive_path).map_err(|err| {
        OreError::PackTransfer(PackTransferError::UnsupportedArchiveFormat {
            path: archive_path.to_path_buf(),
            reason: err.to_string(),
        })
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|err| {
        OreError::PackTransfer(PackTransferError::UnsupportedArchiveFormat {
            path: archive_path.to_path_buf(),
            reason: format!("invalid zip archive: {err}"),
        })
    })?;

    let base_prefix = &spec.archive_root_prefix;
    let ov_dir = spec
        .overrides_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("overrides");
    let primary_ov = format!("{base_prefix}{ov_dir}/");
    let client_ov = format!("{base_prefix}client-overrides/");
    let pipack_prefix = format!("{base_prefix}pipack/");

    let mut common_targets: Vec<(usize, PathBuf, bool)> = Vec::new();
    let mut client_targets: Vec<(usize, PathBuf, bool)> = Vec::new();
    let mut theme_targets: Vec<(usize, PathBuf, u64)> = Vec::new();
    let mut theme_total_bytes: u64 = 0;

    for idx in 0..archive.len() {
        let entry = archive.by_index(idx).map_err(|err| {
            OreError::PackTransfer(PackTransferError::UnsupportedArchiveFormat {
                path: archive_path.to_path_buf(),
                reason: format!("zip entry error: {err}"),
            })
        })?;
        if entry.is_dir() {
            continue;
        }
        if is_zip_symlink(entry.unix_mode()) {
            let sym_name = entry
                .name()
                .map(|c| c.into_owned())
                .unwrap_or_else(|_| "<symlink>".to_owned());
            return Err(OreError::PackTransfer(PackTransferError::UnsafePath {
                path: sym_name,
            }));
        }
        let raw_name = entry
            .name()
            .map_err(|err| {
                OreError::PackTransfer(PackTransferError::UnsafePath {
                    path: format!("<invalid utf8: {err}>"),
                })
            })?
            .replace('\\', "/")
            .trim_start_matches("./")
            .to_owned();

        if let Some(rest) = raw_name.strip_prefix(&primary_ov)
            && !rest.is_empty()
        {
            let clean = guard_relative_path(rest)?;
            if !is_blacklisted_relative_path(&clean) {
                common_targets.push((idx, clean, false));
            }
        } else if matches!(
            spec.format,
            LocalPackFormat::Pipack | LocalPackFormat::ModrinthMrpack
        ) && let Some(rest) = raw_name.strip_prefix(&client_ov)
            && !rest.is_empty()
        {
            let clean = guard_relative_path(rest)?;
            if !is_blacklisted_relative_path(&clean) {
                client_targets.push((idx, clean, false));
            }
        } else if spec.format == LocalPackFormat::Pipack
            && spec.include_pipack_theme
            && let Some(rest) = raw_name.strip_prefix(&pipack_prefix)
            && !rest.is_empty()
        {
            let clean = guard_relative_path(rest)?;
            let sz = entry.size();
            theme_total_bytes = theme_total_bytes.saturating_add(sz);
            if theme_total_bytes > MAX_PIPACK_THEME_TOTAL_BYTES {
                return Err(OreError::PackTransfer(
                    PackTransferError::ArchiveSafetyLimitExceeded {
                        path: archive_path.to_path_buf(),
                        reason: format!(
                            "pipack/ theme assets exceed {MAX_PIPACK_THEME_TOTAL_BYTES} bytes"
                        ),
                    },
                ));
            }
            theme_targets.push((idx, PathBuf::from("pipack").join(clean), sz));
        }
    }

    let total_units = (common_targets.len() + client_targets.len() + theme_targets.len()) as u64;
    let mut completed = 0_u64;
    let mut outcome = PackExtractOutcome::default();

    for (idx, rel, _) in common_targets.into_iter().chain(client_targets) {
        if cancel.is_cancelled() {
            return Err(OreError::Cancelled);
        }
        extract_single_entry(&mut archive, idx, &instance_dir.join(&rel), archive_path)?;
        outcome.override_files_extracted = outcome.override_files_extracted.saturating_add(1);
        completed = completed.saturating_add(1);
        if let Some(cb) = on_progress {
            cb(completed, total_units, &rel.to_string_lossy());
        }
    }

    for (idx, rel, sz) in theme_targets {
        if cancel.is_cancelled() {
            return Err(OreError::Cancelled);
        }
        let dest = instance_dir.join(&rel);
        extract_single_entry(&mut archive, idx, &dest, archive_path)?;
        if is_image_ext(&dest) {
            validate_pipack_image_limits(&dest, sz, None)?;
        }
        outcome.theme_files_extracted = outcome.theme_files_extracted.saturating_add(1);
        completed = completed.saturating_add(1);
        if let Some(cb) = on_progress {
            cb(completed, total_units, &rel.to_string_lossy());
        }
    }

    Ok(outcome)
}

fn is_image_ext(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .is_some_and(|e| matches!(e.as_str(), "png" | "webp" | "jpg" | "jpeg"))
}

fn extract_single_entry(
    archive: &mut zip::ZipArchive<std::fs::File>,
    idx: usize,
    dest: &Path,
    archive_path: &Path,
) -> OreResult<()> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|err| {
            OreError::PackTransfer(PackTransferError::ExportFailed {
                path: parent.to_path_buf(),
                reason: err.to_string(),
            })
        })?;
    }
    let mut entry = archive.by_index(idx).map_err(|err| {
        OreError::PackTransfer(PackTransferError::UnsupportedArchiveFormat {
            path: archive_path.to_path_buf(),
            reason: format!("zip entry error: {err}"),
        })
    })?;
    let mut out = std::fs::File::create(dest).map_err(|err| {
        OreError::PackTransfer(PackTransferError::ExportFailed {
            path: dest.to_path_buf(),
            reason: err.to_string(),
        })
    })?;
    io::copy(&mut entry, &mut out).map_err(|err| {
        OreError::PackTransfer(PackTransferError::ExportFailed {
            path: dest.to_path_buf(),
            reason: err.to_string(),
        })
    })?;
    Ok(())
}
