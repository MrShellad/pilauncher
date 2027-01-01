//! Instance export preview, remote hash/fingerprint resolution, `.pipack` theme packaging,
//! and atomic archive export orchestration (**L3**).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use ore_domain::{
    ExportFileNode, ExportPackFormat, ExportPreview, ImportWarning, ImportWarningKind,
    LocalizedText, OreError, OreResult, PackExportSummary, PipackThemeManifest,
    PortableCurseForgeRef, PortableOverrideEntry, PortableOverrideSource, PortablePackSpec,
    PortableRemoteFile, PortableThemeAsset, ResourceKind, StorageError, TaskKind, TaskPhase,
    TaskStage, sanitize_relative_path,
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::{ExportExtraDirInput, ExportInstanceRequest, PackTransferService};
use crate::services::{TaskSpec, TaskStepSpec};

/// Top-level directories always excluded from export preview & packaging.
const EXCLUDED_EXPORT_DIRS: &[&str] = &[
    "libraries",
    "assets",
    "versions",
    "natives",
    "runtime",
    "logs",
    "crash-reports",
    "webcache",
    "cache",
    ".fabric",
    ".mixin.out",
    ".connector",
    "pipack",
];

/// Top-level directories checked by default in the Export UI (privacy-first).
const DEFAULT_SELECTED_DIRS: &[&str] = &[
    "mods",
    "config",
    "defaultconfigs",
    "kubejs",
    "scripts",
    "resourcepacks",
    "shaderpacks",
    "datapacks",
    "patchouli_books",
    "openloader",
    "global_packs",
];

/// Top-level files checked by default in the Export UI.
const DEFAULT_SELECTED_FILES: &[&str] = &["options.txt", "optionsof.txt", "optionsshaders.txt"];

impl PackTransferService {
    /// Scans an existing instance to produce a selectable export preview tree, existing `.pipack`
    /// theme manifest (if any), and indexed mod counts.
    pub async fn preview_export(&self, instance_id: Uuid) -> OreResult<ExportPreview> {
        let inst =
            self.instance_repo
                .get(instance_id)
                .await?
                .ok_or_else(|| OreError::NotFound {
                    entity: "instance",
                    id: instance_id.to_string(),
                })?;

        let instance_dir = self.paths.instance_dir(&inst.slug);
        let scan_dir = instance_dir.clone();
        let err_dir = instance_dir.clone();

        let (entries, existing_pipack_theme) = tokio::task::spawn_blocking(move || {
            let entries = scan_export_tree_blocking(&scan_dir)?;
            let theme_path = scan_dir.join("pipack").join("theme.json");
            let theme = std::fs::read_to_string(&theme_path)
                .ok()
                .and_then(|raw| serde_json::from_str::<PipackThemeManifest>(&raw).ok())
                .map(|mut t| {
                    t.sanitize_bounds();
                    t
                });
            Ok::<_, OreError>((entries, theme))
        })
        .await
        .map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: err_dir,
                message: format!("export preview worker failed: {err}"),
            })
        })??;

        let installed_mods = self
            .mod_service
            .list_mods(instance_id)
            .await
            .unwrap_or_default();
        let total_mod_count = installed_mods.len() as u32;
        let indexed_mod_count = installed_mods
            .iter()
            .filter(|m| m.project_id.is_some() || !m.sha1.is_empty())
            .count() as u32;

        Ok(ExportPreview {
            instance_id,
            default_name: inst.name,
            default_version: "1.0.0".to_owned(),
            game_version: inst.game_version,
            loader_kind: inst.loader_kind,
            loader_version: inst.loader_version,
            entries,
            existing_pipack_theme,
            indexed_mod_count,
            total_mod_count,
        })
    }

    /// Inspects a user-picked extra directory so the Export UI can show its sanitized folder name,
    /// exact file count, and byte size before bundling it into `overrides/<folder>/`.
    pub async fn inspect_extra_export_dir(&self, source_dir: &Path) -> OreResult<ExportFileNode> {
        let dir = source_dir.to_path_buf();
        let err_dir = dir.clone();
        tokio::task::spawn_blocking(move || {
            if !dir.is_dir() {
                return Err(OreError::Validation(format!(
                    "Selected extra directory does not exist: {}",
                    dir.display()
                )));
            }
            let raw_name = dir
                .file_name()
                .and_then(|s| s.to_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("extra");
            let clean = sanitize_relative_path(raw_name)?;
            let target_rel = clean.to_string_lossy().replace('\\', "/");
            let (file_count, size_bytes) = measure_export_dir_safe(&dir);
            Ok(ExportFileNode {
                relative_path: target_rel.clone(),
                label: target_rel,
                is_dir: true,
                file_count,
                size_bytes,
                default_selected: true,
            })
        })
        .await
        .map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: err_dir,
                message: format!("extra directory inspection failed: {err}"),
            })
        })?
    }

    /// Exports an existing instance into `.pipack`, `.mrpack`, CurseForge `.zip`, MultiMC `.zip`,
    /// or MCBBS `.zip` with optional remote CDN/CurseForge resolution and `.pipack` visual themes.
    pub async fn export_instance(
        &self,
        req: ExportInstanceRequest,
    ) -> OreResult<PackExportSummary> {
        let inst = self
            .instance_repo
            .get(req.instance_id)
            .await?
            .ok_or_else(|| OreError::NotFound {
                entity: "instance",
                id: req.instance_id.to_string(),
            })?;

        let instance_dir = self.paths.instance_dir(&inst.slug);
        let handle = self.tasks.begin_task(
            TaskSpec::new_localized(
                LocalizedText::new(
                    "tasks.title.export_pack",
                    format!("Export Pack: {}", req.pack_name),
                )
                .with_param("name", req.pack_name.clone()),
                TaskKind::ExtractArchive,
                ResourceKind::Modpack,
                TaskStage::FetchingMetadata,
                vec![
                    TaskStepSpec::localized(
                        "resolve",
                        "tasks.steps.export_resolve",
                        "Resolve Remote Mod Links",
                        TaskPhase::Preparing,
                    ),
                    TaskStepSpec::localized(
                        "pack",
                        "tasks.steps.export_pack",
                        "Build Pack Archive",
                        TaskPhase::Extracting,
                    ),
                ],
            )
            .with_instance_id(inst.id),
        );
        let cancel = handle.cancel_token();

        let result = self
            .run_export_pipeline(&inst, &instance_dir, &req, &handle, &cancel)
            .await;

        match result {
            Ok(summary) => {
                handle.complete_i18n(
                    LocalizedText::new(
                        "tasks.msg.export_completed",
                        format!("Exported {} successfully", summary.file_name),
                    )
                    .with_param("file", summary.file_name.clone()),
                );
                Ok(summary)
            }
            Err(OreError::Cancelled) => {
                handle.cancel();
                Err(OreError::Cancelled)
            }
            Err(err) => {
                handle.fail(err.to_string());
                Err(err)
            }
        }
    }

    async fn run_export_pipeline(
        &self,
        inst: &ore_domain::Instance,
        instance_dir: &Path,
        req: &ExportInstanceRequest,
        handle: &crate::services::TaskHandle,
        cancel: &CancellationToken,
    ) -> OreResult<PackExportSummary> {
        // Step 0: Collect selected local files & optionally resolve mods to remote CDN/CF links.
        handle.start_step_i18n(
            0,
            TaskStage::FetchingMetadata,
            LocalizedText::new(
                "tasks.msg.export_resolving",
                "Scanning selected files and resolving platform links...",
            ),
        );

        let selected_set: HashSet<String> = req
            .selected_paths
            .iter()
            .map(|s| s.trim().replace('\\', "/"))
            .filter(|s| !s.is_empty())
            .collect();

        let scan_dir = instance_dir.to_path_buf();
        let scan_selected = selected_set.clone();
        let scan_extra = req.extra_dirs.clone();
        let all_files = tokio::task::spawn_blocking(move || {
            let mut collected = collect_selected_files_blocking(&scan_dir, &scan_selected)?;
            let mut seen: HashSet<String> = collected
                .iter()
                .map(|(rel, _)| rel.to_string_lossy().replace('\\', "/"))
                .collect();
            for extra in &scan_extra {
                for (rel, abs) in collect_extra_dir_files_blocking(extra) {
                    let key = rel.to_string_lossy().replace('\\', "/");
                    if seen.insert(key) {
                        collected.push((rel, abs));
                    }
                }
            }
            collected.sort_by(|a, b| a.0.cmp(&b.0));
            Ok::<_, OreError>(collected)
        })
        .await
        .map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: instance_dir.to_path_buf(),
                message: format!("export file walk failed: {err}"),
            })
        })??;

        let mut remote_files = Vec::new();
        let mut resolved_rel_paths: HashSet<String> = HashSet::new();
        let mut warnings = Vec::new();

        let supports_remote_manifest = matches!(
            req.format,
            ExportPackFormat::Pipack
                | ExportPackFormat::ModrinthMrpack
                | ExportPackFormat::CurseForgeZip
                | ExportPackFormat::McbbsZip
        );

        if req.resolve_remote_links && supports_remote_manifest && selected_set.contains("mods") {
            let (resolved, unindexed_count) = self
                .resolve_mods_for_export(inst.id, req.format, cancel.clone())
                .await;
            for rf in resolved {
                let key = rf.relative_path.to_string_lossy().replace('\\', "/");
                resolved_rel_paths.insert(key);
                remote_files.push(rf);
            }
            if unindexed_count > 0 {
                warnings.push(ImportWarning {
                    kind: ImportWarningKind::UnindexedModsBundledAsOverrides,
                    message: format!(
                        "{unindexed_count} local mod(s) could not be matched online and were bundled into overrides/."
                    ),
                });
            }
        }

        let mut override_entries = Vec::new();
        for (rel_path, abs_path) in all_files {
            let key = rel_path.to_string_lossy().replace('\\', "/");
            if resolved_rel_paths.contains(&key) {
                continue;
            }
            override_entries.push(PortableOverrideEntry {
                relative_path: rel_path,
                source: PortableOverrideSource::LocalFile(abs_path),
            });
        }

        // Collect `.pipack` theme assets strictly from author-specified files or `instances/<slug>/pipack/`.
        // Compliance guarantee: NEVER pulls from Mojang `versions/` or `assets/objects/`.
        let mut pipack_assets: Vec<PortableThemeAsset> = Vec::new();
        let mut seen_asset_rel: HashSet<String> = HashSet::new();
        let mut pipack_theme = if req.format == ExportPackFormat::Pipack {
            req.pipack_theme.clone()
        } else {
            None
        };

        if req.format == ExportPackFormat::Pipack {
            for custom in &req.pipack_assets {
                if let Ok(clean) = sanitize_relative_path(&custom.relative_path) {
                    let key = clean.to_string_lossy().replace('\\', "/");
                    if seen_asset_rel.insert(key) {
                        pipack_assets.push(PortableThemeAsset {
                            relative_path: clean,
                            source_path: custom.source_path.clone(),
                        });
                    }
                }
            }

            if req.include_existing_pipack_dir {
                let existing_dir = instance_dir.join("pipack");
                let existing_clone = existing_dir.clone();
                let (existing_files, existing_theme) = tokio::task::spawn_blocking(move || {
                    let files = collect_all_files_under_blocking(&existing_clone);
                    let theme = std::fs::read_to_string(existing_clone.join("theme.json"))
                        .ok()
                        .and_then(|raw| serde_json::from_str::<PipackThemeManifest>(&raw).ok());
                    (files, theme)
                })
                .await
                .unwrap_or_default();

                if pipack_theme.is_none() {
                    pipack_theme = existing_theme;
                }
                for (rel, abs) in existing_files {
                    let key = rel.to_string_lossy().replace('\\', "/");
                    if key.eq_ignore_ascii_case("theme.json") {
                        continue;
                    }
                    if seen_asset_rel.insert(key) {
                        pipack_assets.push(PortableThemeAsset {
                            relative_path: rel,
                            source_path: abs,
                        });
                    }
                }
            }
        }

        // Step 1: Write archive atomically.
        handle.start_step_i18n(
            1,
            TaskStage::ExtractingArchive,
            LocalizedText::new("tasks.msg.export_writing", "Writing pack archive..."),
        );

        let authors = req
            .author
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|a| vec![a.to_owned()])
            .unwrap_or_default();

        let spec = PortablePackSpec {
            name: if req.pack_name.trim().is_empty() {
                inst.name.clone()
            } else {
                req.pack_name.trim().to_owned()
            },
            version: if req.pack_version.trim().is_empty() {
                "1.0.0".to_owned()
            } else {
                req.pack_version.trim().to_owned()
            },
            summary: req
                .summary
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
            authors,
            edition: inst.edition,
            game_version: inst.game_version.clone(),
            loader_kind: inst.loader_kind,
            loader_version: inst.loader_version.clone(),
            edition_hints: Some(inst.edition_config.clone()),
            remote_files,
            override_entries,
            pipack_theme,
            pipack_assets,
        };

        let progress_cb = handle.bridge_unit_progress(1);

        let mut summary = self
            .writer
            .write_archive(
                req.format,
                &spec,
                &req.dest_path,
                cancel.clone(),
                Some(progress_cb),
            )
            .await?;
        summary.warnings.extend(warnings);
        Ok(summary)
    }

    async fn resolve_mods_for_export(
        &self,
        instance_id: Uuid,
        format: ExportPackFormat,
        cancel: CancellationToken,
    ) -> (Vec<PortableRemoteFile>, u32) {
        let Ok(installed) = self.mod_service.list_mods(instance_id).await else {
            return (Vec::new(), 0);
        };
        let active_mods: Vec<_> = installed.into_iter().filter(|m| m.enabled).collect();
        if active_mods.is_empty() {
            return (Vec::new(), 0);
        }

        let want_modrinth = matches!(
            format,
            ExportPackFormat::Pipack | ExportPackFormat::ModrinthMrpack
        );
        let want_curseforge = matches!(
            format,
            ExportPackFormat::Pipack | ExportPackFormat::CurseForgeZip | ExportPackFormat::McbbsZip
        );

        let mut modrinth_hits: HashMap<String, ore_domain::MarketProjectVersion> = HashMap::new();
        if want_modrinth && let Some(mr) = self.find_market("modrinth") {
            let hashes: Vec<String> = active_mods
                .iter()
                .map(|m| m.sha1.trim().to_ascii_lowercase())
                .filter(|h| h.len() == 40)
                .collect();
            if !hashes.is_empty()
                && let Ok(map) = mr
                    .lookup_versions_by_sha1_batch(&hashes, cancel.clone())
                    .await
            {
                modrinth_hits = map;
            }
        }

        let mut cf_hits: HashMap<u32, ore_domain::MarketProjectVersion> = HashMap::new();
        if want_curseforge && let Some(cf) = self.find_market("curseforge") {
            let fps: Vec<u32> = active_mods
                .iter()
                .filter_map(|m| m.curseforge_fingerprint)
                .collect();
            if !fps.is_empty()
                && let Ok(map) = cf
                    .lookup_versions_by_fingerprints_batch(&fps, cancel.clone())
                    .await
            {
                cf_hits = map;
            }
        }

        // Also check persisted SQLite dependency records as fallback for CurseForge IDs.
        let db_records = self
            .mod_deps
            .list_mods(instance_id)
            .await
            .unwrap_or_default();
        let db_by_file: HashMap<String, _> = db_records
            .into_iter()
            .map(|r| (r.file_name.clone(), r))
            .collect();

        let mut resolved = Vec::new();
        let mut unindexed = 0_u32;

        for m in &active_mods {
            let sha1_lower = m.sha1.trim().to_ascii_lowercase();
            let mut downloads = Vec::new();
            let mut sha512 = None;
            let mut cf_ref = None;

            if let Some(ver) = modrinth_hits.get(&sha1_lower)
                && let Some(file) = ver
                    .files
                    .iter()
                    .find(|f| {
                        f.sha1
                            .as_deref()
                            .is_some_and(|s| s.eq_ignore_ascii_case(&sha1_lower))
                    })
                    .or_else(|| ver.files.first())
                && !file.url.trim().is_empty()
            {
                downloads.push(file.url.clone());
                sha512 = file.sha512.clone();
            }

            if let Some(fp) = m.curseforge_fingerprint
                && let Some(ver) = cf_hits.get(&fp)
                && let (Ok(pid), Ok(fid)) = (ver.project_id.parse::<u64>(), ver.id.parse::<u64>())
            {
                cf_ref = Some(PortableCurseForgeRef {
                    project_id: pid,
                    file_id: fid,
                });
            } else if let Some(rec) = db_by_file.get(&m.file_name)
                && rec.provider.eq_ignore_ascii_case("curseforge")
                && let (Ok(pid), Ok(fid)) =
                    (rec.project_id.parse::<u64>(), rec.version_id.parse::<u64>())
            {
                cf_ref = Some(PortableCurseForgeRef {
                    project_id: pid,
                    file_id: fid,
                });
            }

            let usable = match format {
                ExportPackFormat::ModrinthMrpack => !downloads.is_empty(),
                ExportPackFormat::CurseForgeZip | ExportPackFormat::McbbsZip => cf_ref.is_some(),
                ExportPackFormat::Pipack => !downloads.is_empty() || cf_ref.is_some(),
                ExportPackFormat::MultiMcZip => false,
            };

            if usable {
                resolved.push(PortableRemoteFile {
                    relative_path: PathBuf::from("mods").join(&m.file_name),
                    downloads,
                    file_size: m.size_bytes,
                    sha1: (!sha1_lower.is_empty()).then_some(sha1_lower),
                    sha512,
                    curseforge: cf_ref,
                    required: true,
                });
            } else {
                unindexed = unindexed.saturating_add(1);
            }
        }

        (resolved, unindexed)
    }
}

fn scan_export_tree_blocking(instance_dir: &Path) -> OreResult<Vec<ExportFileNode>> {
    if !instance_dir.is_dir() {
        return Ok(Vec::new());
    }
    let read_dir = std::fs::read_dir(instance_dir).map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: instance_dir.to_path_buf(),
            message: err.to_string(),
        })
    })?;

    let mut nodes = Vec::new();
    for entry in read_dir.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if lower.starts_with('.') || EXCLUDED_EXPORT_DIRS.contains(&lower.as_str()) {
            continue;
        }
        if is_sensitive_filename(&lower) {
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            let (count, bytes) = dir_stats_blocking(&path);
            if count == 0 {
                continue;
            }
            nodes.push(ExportFileNode {
                relative_path: name.to_owned(),
                label: name.to_owned(),
                is_dir: true,
                file_count: count,
                size_bytes: bytes,
                default_selected: DEFAULT_SELECTED_DIRS.contains(&lower.as_str()),
            });
        } else if meta.is_file() {
            nodes.push(ExportFileNode {
                relative_path: name.to_owned(),
                label: name.to_owned(),
                is_dir: false,
                file_count: 1,
                size_bytes: meta.len(),
                default_selected: DEFAULT_SELECTED_FILES.contains(&lower.as_str()),
            });
        }
    }

    nodes.sort_by(|a, b| {
        b.default_selected
            .cmp(&a.default_selected)
            .then_with(|| b.is_dir.cmp(&a.is_dir))
            .then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase()))
    });
    Ok(nodes)
}

fn dir_stats_blocking(dir: &Path) -> (u32, u64) {
    let mut count = 0_u32;
    let mut bytes = 0_u64;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&cur) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                stack.push(p);
            } else if meta.is_file() {
                count = count.saturating_add(1);
                bytes = bytes.saturating_add(meta.len());
            }
        }
    }
    (count, bytes)
}

fn collect_selected_files_blocking(
    instance_dir: &Path,
    selected: &HashSet<String>,
) -> OreResult<Vec<(PathBuf, PathBuf)>> {
    let mut out = Vec::new();
    for rel_top in selected {
        let Ok(clean_top) = sanitize_relative_path(rel_top) else {
            continue;
        };
        let target = instance_dir.join(&clean_top);
        let Ok(meta) = std::fs::symlink_metadata(&target) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_file() {
            out.push((clean_top, target));
        } else if meta.is_dir() {
            for (sub_rel, abs) in collect_all_files_under_blocking(&target) {
                out.push((clean_top.join(sub_rel), abs));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

fn collect_all_files_under_blocking(root: &Path) -> Vec<(PathBuf, PathBuf)> {
    if !root.is_dir() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&cur) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                stack.push(p);
            } else if meta.is_file()
                && let Ok(rel) = p.strip_prefix(root)
            {
                out.push((rel.to_path_buf(), p));
            }
        }
    }
    out
}

fn measure_export_dir_safe(dir: &Path) -> (u32, u64) {
    let mut count: u32 = 0;
    let mut bytes: u64 = 0;
    for (_, abs) in collect_safe_files_under_blocking(dir) {
        if let Ok(meta) = std::fs::symlink_metadata(&abs) {
            count = count.saturating_add(1);
            bytes = bytes.saturating_add(meta.len());
        }
    }
    (count, bytes)
}

fn collect_extra_dir_files_blocking(extra: &ExportExtraDirInput) -> Vec<(PathBuf, PathBuf)> {
    let Ok(clean_top) = sanitize_relative_path(extra.target_relative_dir.trim()) else {
        return Vec::new();
    };
    if !extra.source_dir.is_dir() {
        return Vec::new();
    }
    collect_safe_files_under_blocking(&extra.source_dir)
        .into_iter()
        .map(|(sub_rel, abs)| (clean_top.join(sub_rel), abs))
        .collect()
}

fn collect_safe_files_under_blocking(root: &Path) -> Vec<(PathBuf, PathBuf)> {
    if !root.is_dir() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&cur) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            let lower_name = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            if lower_name.starts_with('.') || is_sensitive_filename(&lower_name) {
                continue;
            }
            if meta.is_dir() {
                stack.push(p);
            } else if meta.is_file()
                && let Ok(rel) = p.strip_prefix(root)
            {
                out.push((rel.to_path_buf(), p));
            }
        }
    }
    out
}

fn is_sensitive_filename(lower: &str) -> bool {
    matches!(
        lower,
        "accounts.json"
            | "launcher_accounts.json"
            | "launcher_accounts_microsoft_store.json"
            | "usercache.json"
            | "usernamecache.json"
            | "oauth_tokens.json"
    ) || lower.ends_with(".token")
        || lower.ends_with(".key")
        || lower.ends_with(".lock")
        || lower.contains("credentials")
        || lower.contains("authlib")
}
