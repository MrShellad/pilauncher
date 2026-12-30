//! Shared read-only directory walker, content tree inspector, and copy planner for external
//! launcher migrations.
//!
//! Strictly enforces `core::copy_filter`, rejects symlinks pointing outside the source directory,
//! parses `saves/<world>/level.dat` for per-world version tagging, bundles ALL non-blacklisted
//! mod folders & configs together for isolated modded instances (preventing partial config loss),
//! and always surfaces `resourcepacks/` for Vanilla and modded instances alike.

use std::path::{Path, PathBuf};

use ore_domain::{
    ExternalContentItem, ExternalContentKind, ExternalCopyFileSpec, ExternalCopyOptions,
    ExternalCopyPlan, ExternalInstanceSummary, OreError, OreResult, PackTransferError,
};

use crate::core::copy_filter::{is_blacklisted_relative_path, should_copy_external_path};
use crate::core::external_parsers::is_probable_version_json;
use crate::core::level_dat::parse_level_dat_bytes;
use crate::core::path_guard::guard_relative_path;

/// Dedicated independently toggleable media/world directories (separated from the mod+config bundle).
const STANDALONE_MEDIA_DIRS: &[(&str, ExternalContentKind)] = &[
    ("resourcepacks", ExternalContentKind::ResourcePacks),
    ("shaderpacks", ExternalContentKind::ShaderPacks),
    ("screenshots", ExternalContentKind::Screenshots),
];

/// Top-level whitelisted config files surfaced for shared/vanilla `.minecraft` directories.
const VANILLA_CONFIG_FILES: &[&str] = &[
    "options.txt",
    "optionsof.txt",
    "optionsshaders.txt",
    "servers.dat",
    "hotbar.nbt",
];

/// Top-level whitelisted config directories surfaced for shared/vanilla `.minecraft` directories.
const VANILLA_CONFIG_DIRS: &[&str] = &["config", "defaultconfigs", "datapacks"];

/// Checks whether a top-level file inside a version-isolated folder is the version descriptor or
/// Mojang client JAR (rebuilt cleanly by OreLauncher's shared asset pool).
fn is_version_core_artifact(game_dir: &Path, file_path: &Path, file_name: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    if lower.ends_with(".jar") {
        return true;
    }
    if lower.ends_with(".json") {
        if let Some(dir_name) = game_dir.file_name().and_then(|s| s.to_str())
            && lower == format!("{}.json", dir_name.to_ascii_lowercase())
        {
            return true;
        }
        if let Ok(raw) = std::fs::read_to_string(file_path)
            && is_probable_version_json(&raw)
        {
            return true;
        }
    }
    false
}

/// Scans `game_dir` to produce a granular list of associated worlds, complete mod+config bundle
/// (for isolated modded instances so zero custom mod configs are ever dropped), resource packs,
/// shader packs, screenshots, and configs with exact file counts and byte sizes.
///
/// Returns `(items, default_selected_bytes)`.
pub(crate) fn inspect_game_dir_contents(
    game_dir: &Path,
    is_version_isolated: bool,
    instance_game_version: &str,
    is_modded: bool,
) -> (Vec<ExternalContentItem>, u64) {
    if !game_dir.is_dir() {
        return (Vec::new(), 0);
    }

    let mut items = Vec::new();
    let is_shared = !is_version_isolated;

    // 1. Scan individual worlds inside `saves/<world>/` with `level.dat` version detection.
    let saves_dir = game_dir.join("saves");
    if saves_dir.is_dir()
        && let Ok(rd) = std::fs::read_dir(&saves_dir)
    {
        let mut world_items = Vec::new();
        for entry in rd.flatten() {
            let world_path = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&world_path) else {
                continue;
            };
            if meta.file_type().is_symlink() || !meta.is_dir() {
                continue;
            }
            let Some(folder_name) = world_path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if folder_name.starts_with('.') {
                continue;
            }
            let (file_count, size_bytes) = measure_safe_dir(&world_path, game_dir);
            if file_count == 0 {
                continue;
            }
            let parsed_level = std::fs::read(world_path.join("level.dat"))
                .ok()
                .and_then(|bytes| parse_level_dat_bytes(&bytes));
            let label = parsed_level
                .as_ref()
                .and_then(|l| l.level_name.clone())
                .unwrap_or_else(|| folder_name.to_owned());
            let version_hint = parsed_level.and_then(|l| l.version_name);

            let default_selected = if is_version_isolated {
                true
            } else {
                version_hint
                    .as_deref()
                    .is_some_and(|v| versions_match(v, instance_game_version))
            };

            let rel = format!("saves/{folder_name}");
            world_items.push(ExternalContentItem {
                relative_path: rel.clone(),
                copy_paths: vec![rel],
                kind: ExternalContentKind::Saves,
                label,
                detail_hint: None,
                file_count,
                size_bytes,
                version_hint,
                is_shared,
                default_selected,
            });
        }
        world_items.sort_by_key(|w| w.label.to_lowercase());
        items.extend(world_items);
    }

    // 2. Mod & Config discovery:
    //    - Isolated modded instance: capture ALL non-blacklisted folders & top-level config files
    //      (excluding saves/resourcepacks/shaderpacks/screenshots and launcher/version metadata)
    //      into ONE atomic bundle so no custom mod config folder (`tacz/`, `fancymenu_data/`,
    //      `kubejs/`, `litematics/`, `hotbar.nbt`, etc.) is ever left behind!
    //    - Vanilla or shared `.minecraft`: surface standard config dirs/files cleanly, plus
    //      optional shared `mods/` (default unchecked unless modded).
    if is_version_isolated && is_modded {
        if let Some(bundle) = build_complete_modded_bundle(game_dir) {
            items.push(bundle);
        }
    } else {
        // Shared `.minecraft` or Vanilla instance: expose `mods/` (if present), config dirs, and config files.
        let mods_dir = game_dir.join("mods");
        if let Ok(meta) = std::fs::symlink_metadata(&mods_dir)
            && !meta.file_type().is_symlink()
            && meta.is_dir()
        {
            let (file_count, size_bytes) = measure_safe_dir(&mods_dir, game_dir);
            if file_count > 0 {
                items.push(ExternalContentItem {
                    relative_path: "mods".to_owned(),
                    copy_paths: vec!["mods".to_owned()],
                    kind: ExternalContentKind::Mods,
                    label: "mods".to_owned(),
                    detail_hint: None,
                    file_count,
                    size_bytes,
                    version_hint: None,
                    is_shared,
                    // Never auto-copy shared `mods/` into a Vanilla instance; pre-check only if isolated.
                    default_selected: is_version_isolated && is_modded,
                });
            }
        }

        for &dir_name in VANILLA_CONFIG_DIRS {
            let sub = game_dir.join(dir_name);
            let Ok(meta) = std::fs::symlink_metadata(&sub) else {
                continue;
            };
            if meta.file_type().is_symlink() || !meta.is_dir() {
                continue;
            }
            let (file_count, size_bytes) = measure_safe_dir(&sub, game_dir);
            if file_count == 0 {
                continue;
            }
            items.push(ExternalContentItem {
                relative_path: dir_name.to_owned(),
                copy_paths: vec![dir_name.to_owned()],
                kind: ExternalContentKind::Config,
                label: dir_name.to_owned(),
                detail_hint: None,
                file_count,
                size_bytes,
                version_hint: None,
                is_shared,
                default_selected: true,
            });
        }

        for &file_name in VANILLA_CONFIG_FILES {
            let file_path = game_dir.join(file_name);
            let Ok(meta) = std::fs::symlink_metadata(&file_path) else {
                continue;
            };
            if meta.file_type().is_symlink() || !meta.is_file() || meta.len() == 0 {
                continue;
            }
            items.push(ExternalContentItem {
                relative_path: file_name.to_owned(),
                copy_paths: vec![file_name.to_owned()],
                kind: ExternalContentKind::Config,
                label: file_name.to_owned(),
                detail_hint: None,
                file_count: 1,
                size_bytes: meta.len(),
                version_hint: None,
                is_shared,
                default_selected: true,
            });
        }
    }

    // 3. Always scan Resource Packs (`resourcepacks/`), Shader Packs (`shaderpacks/`),
    //    and Screenshots (`screenshots/`) for BOTH Vanilla and Modded instances!
    for &(dir_name, kind) in STANDALONE_MEDIA_DIRS {
        let sub = game_dir.join(dir_name);
        let Ok(meta) = std::fs::symlink_metadata(&sub) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() {
            continue;
        }
        let (file_count, size_bytes) = measure_safe_dir(&sub, game_dir);
        if file_count == 0 {
            continue;
        }
        items.push(ExternalContentItem {
            relative_path: dir_name.to_owned(),
            copy_paths: vec![dir_name.to_owned()],
            kind,
            label: dir_name.to_owned(),
            detail_hint: None,
            file_count,
            size_bytes,
            version_hint: None,
            is_shared,
            default_selected: true,
        });
    }

    let default_bytes = items
        .iter()
        .filter(|it| it.default_selected)
        .map(|it| it.size_bytes)
        .sum();
    (items, default_bytes)
}

/// Captures every non-blacklisted mod folder, custom mod data directory, and top-level config file
/// inside an isolated modded instance as one cohesive migration unit so nothing is missed.
fn build_complete_modded_bundle(game_dir: &Path) -> Option<ExternalContentItem> {
    let rd = std::fs::read_dir(game_dir).ok()?;
    let mut copy_paths = Vec::new();
    let mut preview_labels = Vec::new();
    let mut total_files: u32 = 0;
    let mut total_bytes: u64 = 0;

    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();

    for path in entries {
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        // Exclude standalone toggleable sections handled separately.
        if matches!(
            lower.as_str(),
            "saves" | "resourcepacks" | "shaderpacks" | "screenshots"
        ) {
            continue;
        }
        let rel = Path::new(name);
        if is_blacklisted_relative_path(rel) {
            continue;
        }
        if meta.is_dir() {
            let (cnt, sz) = measure_safe_dir(&path, game_dir);
            if cnt == 0 {
                continue;
            }
            total_files = total_files.saturating_add(cnt);
            total_bytes = total_bytes.saturating_add(sz);
            copy_paths.push(name.to_owned());
            preview_labels.push(format!("{name}/"));
        } else if meta.is_file() {
            if meta.len() == 0 || is_version_core_artifact(game_dir, &path, name) {
                continue;
            }
            total_files = total_files.saturating_add(1);
            total_bytes = total_bytes.saturating_add(meta.len());
            copy_paths.push(name.to_owned());
            preview_labels.push(name.to_owned());
        }
    }

    if total_files == 0 || copy_paths.is_empty() {
        return None;
    }

    // Prioritize `mods/` and `config/` at the front of the preview hint.
    preview_labels.sort_by_key(|lbl| match lbl.as_str() {
        "mods/" => (0, lbl.clone()),
        "config/" => (1, lbl.clone()),
        "defaultconfigs/" => (2, lbl.clone()),
        "kubejs/" => (3, lbl.clone()),
        _ => (4, lbl.to_ascii_lowercase()),
    });
    let detail_hint = if preview_labels.len() <= 5 {
        preview_labels.join(" · ")
    } else {
        format!(
            "{} · +{}",
            preview_labels[..4].join(" · "),
            preview_labels.len() - 4
        )
    };

    Some(ExternalContentItem {
        relative_path: "__modded_bundle__".to_owned(),
        copy_paths,
        kind: ExternalContentKind::Mods,
        label: "__modded_bundle__".to_owned(),
        detail_hint: Some(detail_hint),
        file_count: total_files,
        size_bytes: total_bytes,
        version_hint: None,
        is_shared: false,
        default_selected: true,
    })
}

fn versions_match(world_ver: &str, instance_ver: &str) -> bool {
    let w = world_ver.trim();
    let i = instance_ver.trim();
    !w.is_empty() && !i.is_empty() && w.eq_ignore_ascii_case(i)
}

fn measure_safe_dir(target_dir: &Path, game_dir: &Path) -> (u32, u64) {
    let mut count: u32 = 0;
    let mut bytes: u64 = 0;
    let mut stack = vec![target_dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let path = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            let Ok(rel) = path.strip_prefix(game_dir) else {
                continue;
            };
            if is_blacklisted_relative_path(rel) {
                continue;
            }
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                count = count.saturating_add(1);
                bytes = bytes.saturating_add(meta.len());
            }
        }
    }
    (count, bytes)
}

/// Plans all safe, whitelisted files to copy from `instance.game_dir`.
pub(crate) fn plan_instance_copy(
    instance: &ExternalInstanceSummary,
    options: &ExternalCopyOptions,
) -> OreResult<ExternalCopyPlan> {
    plan_game_dir_copy(&instance.game_dir, instance.is_version_isolated, options)
}

fn path_matches_selection(rel_posix: &str, selected_prefixes: &[String]) -> bool {
    for prefix in selected_prefixes {
        let p = prefix.trim().trim_matches('/');
        if p.is_empty() {
            continue;
        }
        if rel_posix == p
            || (rel_posix.starts_with(p) && rel_posix.as_bytes().get(p.len()) == Some(&b'/'))
        {
            return true;
        }
    }
    false
}

fn plan_game_dir_copy(
    game_dir: &Path,
    is_version_isolated: bool,
    options: &ExternalCopyOptions,
) -> OreResult<ExternalCopyPlan> {
    if !game_dir.is_dir() {
        return Ok(ExternalCopyPlan::default());
    }

    let explicit_prefixes: Option<Vec<String>> = options.selected_paths.as_ref().map(|list| {
        list.iter()
            .filter_map(|raw| {
                let normalized = raw.replace('\\', "/");
                guard_relative_path(&normalized)
                    .ok()
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
            })
            .collect()
    });

    if let Some(ref prefixes) = explicit_prefixes
        && prefixes.is_empty()
    {
        return Ok(ExternalCopyPlan::default());
    }

    let mut plan = ExternalCopyPlan::default();
    let mut stack: Vec<PathBuf> = vec![game_dir.to_path_buf()];

    while let Some(dir) = stack.pop() {
        let Ok(read_dir) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in read_dir.flatten() {
            let path = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            // Never follow symlinks when scanning external launcher folders.
            if meta.file_type().is_symlink() {
                plan.skipped_blacklisted_count = plan.skipped_blacklisted_count.saturating_add(1);
                continue;
            }
            let Ok(rel) = path.strip_prefix(game_dir) else {
                continue;
            };
            if is_blacklisted_relative_path(rel) {
                plan.skipped_blacklisted_count = plan.skipped_blacklisted_count.saturating_add(1);
                continue;
            }
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            if meta.is_dir() {
                if let Some(ref prefixes) = explicit_prefixes {
                    let relevant = prefixes.iter().any(|p| {
                        let p = p.trim_matches('/');
                        rel_str == p
                            || (p.starts_with(&rel_str)
                                && p.as_bytes().get(rel_str.len()) == Some(&b'/'))
                            || (rel_str.starts_with(p)
                                && rel_str.as_bytes().get(p.len()) == Some(&b'/'))
                    });
                    if !relevant {
                        continue;
                    }
                } else if rel.components().count() == 1 {
                    let probe = rel.join("__probe__");
                    if !should_copy_external_path(&probe, is_version_isolated, options) {
                        continue;
                    }
                }
                stack.push(path);
            } else if meta.is_file() {
                if let Some(ref prefixes) = explicit_prefixes {
                    if !path_matches_selection(&rel_str, prefixes) {
                        continue;
                    }
                } else if !should_copy_external_path(rel, is_version_isolated, options) {
                    continue;
                }
                let clean = guard_relative_path(&rel_str).map_err(|_| {
                    OreError::PackTransfer(PackTransferError::UnsafePath { path: rel_str })
                })?;
                let sz = meta.len();
                plan.total_bytes = plan.total_bytes.saturating_add(sz);
                plan.files.push(ExternalCopyFileSpec {
                    source_path: path,
                    relative_dest: clean,
                    size_bytes: sz,
                });
            }
        }
    }

    plan.files
        .sort_by(|a, b| a.relative_dest.cmp(&b.relative_dest));
    Ok(plan)
}
