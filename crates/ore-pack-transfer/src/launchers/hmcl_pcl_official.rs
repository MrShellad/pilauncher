//! Read-only HMCL, PCL2, and Official `.minecraft` launcher adapter with isolation detection.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use ore_domain::{
    DetectedLauncherInstall, EditionInstanceConfig, ExternalCopyOptions, ExternalCopyPlan,
    ExternalInstanceSummary, ExternalLauncherKind, GameEdition, JavaInstanceConfig, ModLoaderKind,
    OreError, OreResult, PackTransferError,
};
use ore_ports::ExternalLauncherAdapter;

use crate::core::external_parsers::{
    is_probable_version_json, parse_dotminecraft_version_json, parse_hmcl_isolation_flag,
    parse_official_launcher_profiles, parse_pcl2_global_isolation, parse_pcl2_isolation_flag,
    parse_pcl2_launch_folders, version_json_has_parent_or_patches,
};
use crate::launchers::copy_planner::{inspect_game_dir_contents, plan_instance_copy};
use crate::platform::candidate_launcher_roots;

/// Read-only adapter for `.minecraft/versions/<id>/` layouts (HMCL, PCL2, and Official Launcher).
#[derive(Debug, Clone, Copy)]
pub struct DotMinecraftAdapter {
    kind: ExternalLauncherKind,
}

impl DotMinecraftAdapter {
    /// Creates an HMCL adapter.
    pub const fn hmcl() -> Self {
        Self {
            kind: ExternalLauncherKind::Hmcl,
        }
    }

    /// Creates a PCL2 adapter.
    pub const fn pcl2() -> Self {
        Self {
            kind: ExternalLauncherKind::Pcl2,
        }
    }

    /// Creates an Official Minecraft Launcher adapter.
    pub const fn official() -> Self {
        Self {
            kind: ExternalLauncherKind::OfficialMinecraft,
        }
    }
}

#[async_trait]
impl ExternalLauncherAdapter for DotMinecraftAdapter {
    fn kind(&self) -> ExternalLauncherKind {
        self.kind
    }

    async fn detect_default_installs(&self) -> Vec<DetectedLauncherInstall> {
        let kind = self.kind;
        tokio::task::spawn_blocking(move || {
            let mut found = Vec::new();
            for cand in candidate_launcher_roots(kind) {
                if !cand.root_path.is_dir() {
                    continue;
                }
                if let Ok(list) = scan_dotminecraft_blocking(kind, &cand.root_path, false)
                    && !list.is_empty()
                {
                    found.push(DetectedLauncherInstall {
                        kind,
                        display_label: cand.label,
                        root_path: cand.root_path,
                        instance_count: list.len() as u32,
                        is_flatpak: cand.is_flatpak,
                    });
                }
            }
            found
        })
        .await
        .unwrap_or_default()
    }

    async fn scan_instances(&self, root_dir: &Path) -> OreResult<Vec<ExternalInstanceSummary>> {
        let kind = self.kind;
        let root = root_dir.to_path_buf();
        let err_root = root.clone();
        tokio::task::spawn_blocking(move || scan_dotminecraft_blocking(kind, &root, true))
            .await
            .map_err(|err| {
                OreError::PackTransfer(PackTransferError::InvalidLauncherDirectory {
                    path: err_root,
                    reason: format!("scan worker failed: {err}"),
                })
            })?
    }

    async fn plan_copy(
        &self,
        instance: &ExternalInstanceSummary,
        options: &ExternalCopyOptions,
    ) -> OreResult<ExternalCopyPlan> {
        let inst = instance.clone();
        let opts = options.clone();
        let err_path = inst.game_dir.clone();
        tokio::task::spawn_blocking(move || plan_instance_copy(&inst, &opts))
            .await
            .map_err(|err| {
                OreError::PackTransfer(PackTransferError::InvalidLauncherDirectory {
                    path: err_path,
                    reason: format!("copy planner failed: {err}"),
                })
            })?
    }
}

#[derive(Debug, Clone)]
struct DiscoveredVersionTarget {
    mc_root: PathBuf,
    ver_dir: PathBuf,
    global_pcl_ini: Option<PathBuf>,
}

fn canonical_key(path: &Path) -> String {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    resolved.to_string_lossy().to_ascii_lowercase()
}

fn find_version_json(ver_dir: &Path, folder_name: &str) -> Option<PathBuf> {
    let primary = ver_dir.join(format!("{folder_name}.json"));
    if primary.is_file() {
        return Some(primary);
    }
    let read_dir = std::fs::read_dir(ver_dir).ok()?;
    let mut json_candidates: Vec<PathBuf> = read_dir
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        })
        .collect();
    json_candidates.sort();
    for path in json_candidates {
        if let Ok(raw) = std::fs::read_to_string(&path)
            && is_probable_version_json(&raw)
        {
            return Some(path);
        }
    }
    None
}

fn find_global_pcl_ini(root: &Path, mc_root: &Path) -> Option<PathBuf> {
    let candidates = [
        root.join("PCL").join("Setup.ini"),
        root.join("Setup.ini"),
        mc_root.join("PCL").join("Setup.ini"),
        mc_root
            .parent()
            .map(|p| p.join("PCL").join("Setup.ini"))
            .unwrap_or_default(),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

fn collect_versions_under(
    versions_dir: &Path,
    mc_root: &Path,
    global_pcl_ini: Option<&Path>,
    seen_ver_dirs: &mut HashSet<String>,
    out: &mut Vec<DiscoveredVersionTarget>,
) {
    let Ok(read_dir) = std::fs::read_dir(versions_dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let ver_dir = entry.path();
        if !ver_dir.is_dir() {
            continue;
        }
        let key = canonical_key(&ver_dir);
        if !seen_ver_dirs.insert(key) {
            continue;
        }
        out.push(DiscoveredVersionTarget {
            mc_root: mc_root.to_path_buf(),
            ver_dir,
            global_pcl_ini: global_pcl_ini.map(Path::to_path_buf),
        });
    }
}

#[derive(Default)]
struct DiscoveryState {
    targets: Vec<DiscoveredVersionTarget>,
    mc_roots: Vec<PathBuf>,
    seen_ver_dirs: HashSet<String>,
    seen_mc_roots: HashSet<String>,
}

impl DiscoveryState {
    fn add_mc_root(&mut self, root: &Path, mc_root: PathBuf) {
        let versions_dir = mc_root.join("versions");
        if !versions_dir.is_dir() {
            return;
        }
        if !self.seen_mc_roots.insert(canonical_key(&mc_root)) {
            return;
        }
        let pcl_ini = find_global_pcl_ini(root, &mc_root);
        collect_versions_under(
            &versions_dir,
            &mc_root,
            pcl_ini.as_deref(),
            &mut self.seen_ver_dirs,
            &mut self.targets,
        );
        self.mc_roots.push(mc_root);
    }

    fn record_mc_root(&mut self, mc_root: PathBuf) {
        if self.seen_mc_roots.insert(canonical_key(&mc_root)) {
            self.mc_roots.push(mc_root);
        }
    }
}

/// Discovers `.minecraft` version directories flexibly from ANY folder a user selects:
/// - A PCL2 / HMCL portable launcher directory (including `PCL/Setup.ini` `LaunchFolders` & `.minecraft/`)
/// - A `PCL/` config subfolder (resolves sibling `.minecraft/` & `Setup.ini`)
/// - A `.minecraft/` or `minecraft/` directory containing `versions/`
/// - A `versions/` directory directly
/// - A single version directory directly (e.g. `versions/1.20.1-Fabric/`)
/// - A parent folder containing one or more `.minecraft` / `versions` subdirectories (1 level deep)
fn discover_version_targets(root: &Path) -> (Vec<DiscoveredVersionTarget>, Vec<PathBuf>) {
    let mut state = DiscoveryState::default();

    // 1. Direct `.minecraft` root (`<root>/versions/`).
    if root.join("versions").is_dir() {
        state.add_mc_root(root, root.to_path_buf());
    }

    // 2. Portable launcher root (`<root>/.minecraft/versions/` or `<root>/minecraft/versions/`).
    for sub in [".minecraft", "minecraft"] {
        let candidate = root.join(sub);
        if candidate.join("versions").is_dir() {
            state.add_mc_root(root, candidate);
        }
    }

    // 3. PCL2 `PCL/Setup.ini` (either user picked launcher root or picked `PCL/` directly).
    let pcl_ini_candidates = [root.join("PCL").join("Setup.ini"), root.join("Setup.ini")];
    for ini_path in pcl_ini_candidates {
        if ini_path.is_file()
            && let Ok(raw_ini) = std::fs::read_to_string(&ini_path)
        {
            for folder in parse_pcl2_launch_folders(&raw_ini) {
                let resolved = if folder.is_absolute() {
                    folder
                } else {
                    root.join(folder)
                };
                if resolved.join("versions").is_dir() {
                    state.add_mc_root(root, resolved);
                }
            }
        }
    }
    if root
        .file_name()
        .and_then(|s| s.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("PCL"))
        && let Some(parent) = root.parent()
    {
        for sub in [".minecraft", "minecraft"] {
            let candidate = parent.join(sub);
            if candidate.join("versions").is_dir() {
                state.add_mc_root(root, candidate);
            }
        }
    }

    // 4. Direct `versions/` directory selected by the user.
    if state.targets.is_empty() {
        let is_named_versions = root
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("versions"));
        if is_named_versions {
            let mc_root = root.parent().unwrap_or(root).to_path_buf();
            let pcl_ini = find_global_pcl_ini(root, &mc_root);
            collect_versions_under(
                root,
                &mc_root,
                pcl_ini.as_deref(),
                &mut state.seen_ver_dirs,
                &mut state.targets,
            );
            if !state.targets.is_empty() {
                state.record_mc_root(mc_root);
            }
        }
    }

    // 5. Direct single version folder selected by the user (e.g. `versions/1.20.1-Fabric/`).
    if state.targets.is_empty() {
        let folder_name = root
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Version");
        if find_version_json(root, folder_name).is_some() {
            let mc_root = root
                .parent()
                .filter(|p| {
                    p.file_name()
                        .and_then(|s| s.to_str())
                        .is_some_and(|n| n.eq_ignore_ascii_case("versions"))
                })
                .and_then(Path::parent)
                .unwrap_or(root)
                .to_path_buf();
            let pcl_ini = find_global_pcl_ini(root, &mc_root);
            if state.seen_ver_dirs.insert(canonical_key(root)) {
                state.targets.push(DiscoveredVersionTarget {
                    mc_root: mc_root.clone(),
                    ver_dir: root.to_path_buf(),
                    global_pcl_ini: pcl_ini,
                });
            }
            state.record_mc_root(mc_root);
        }
    }

    // 6. One-level-deep scan for folders containing `<child>/versions/` or `<child>/.minecraft/versions/`
    //    or direct version subfolders (covers custom portable folders without `.minecraft` naming).
    if state.targets.is_empty()
        && let Ok(read_dir) = std::fs::read_dir(root)
    {
        for entry in read_dir.flatten() {
            let child = entry.path();
            if !child.is_dir() {
                continue;
            }
            if child.join("versions").is_dir() {
                state.add_mc_root(root, child);
            } else if child.join(".minecraft").join("versions").is_dir() {
                state.add_mc_root(root, child.join(".minecraft"));
            } else {
                let cname = child
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Version");
                if find_version_json(&child, cname).is_some() {
                    let mc_root = root.parent().unwrap_or(root).to_path_buf();
                    let pcl_ini = find_global_pcl_ini(root, &mc_root);
                    if state.seen_ver_dirs.insert(canonical_key(&child)) {
                        state.targets.push(DiscoveredVersionTarget {
                            mc_root: mc_root.clone(),
                            ver_dir: child,
                            global_pcl_ini: pcl_ini,
                        });
                    }
                    state.record_mc_root(mc_root);
                }
            }
        }
    }

    (state.targets, state.mc_roots)
}

fn has_exe_prefix(dir: &Path, prefix: &str) -> bool {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return false;
    };
    let lower_prefix = prefix.to_ascii_lowercase();
    rd.flatten().any(|e| {
        e.path().is_file()
            && e.file_name()
                .to_str()
                .is_some_and(|n| n.to_ascii_lowercase().starts_with(&lower_prefix))
    })
}

fn infer_dotminecraft_kind(
    root: &Path,
    mc_roots: &[PathBuf],
    targets: &[DiscoveredVersionTarget],
) -> ExternalLauncherKind {
    // Check PCL2 markers first (portable `PCL/`, `Plain Craft Launcher*.exe`, or `<ver>/PCL/`).
    let is_pcl2 = root.join("PCL").is_dir()
        || root
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("PCL"))
        || has_exe_prefix(root, "plain craft launcher")
        || has_exe_prefix(root, "pcl")
        || mc_roots
            .iter()
            .any(|r| r.join("PCL").is_dir() || r.parent().is_some_and(|p| p.join("PCL").is_dir()))
        || targets.iter().any(|t| t.ver_dir.join("PCL").is_dir());
    if is_pcl2 {
        return ExternalLauncherKind::Pcl2;
    }

    // Check HMCL markers (`hmclversion.cfg`, `hmcl.json`, `HMCL*`).
    let is_hmcl = root.join("hmcl.json").is_file()
        || root.join("hmclversion.cfg").is_file()
        || has_exe_prefix(root, "hmcl")
        || mc_roots
            .iter()
            .any(|r| r.join("hmclversion.cfg").is_file() || r.join("hmcl.json").is_file())
        || targets
            .iter()
            .any(|t| t.ver_dir.join("hmclversion.cfg").is_file());
    if is_hmcl {
        return ExternalLauncherKind::Hmcl;
    }

    ExternalLauncherKind::OfficialMinecraft
}

fn scan_dotminecraft_blocking(
    requested_kind: ExternalLauncherKind,
    root: &Path,
    use_inferred_kind: bool,
) -> OreResult<Vec<ExternalInstanceSummary>> {
    if !root.is_dir() {
        return Err(OreError::PackTransfer(
            PackTransferError::InvalidLauncherDirectory {
                path: root.to_path_buf(),
                reason: "directory does not exist".to_owned(),
            },
        ));
    }

    let (targets, mc_roots) = discover_version_targets(root);
    if targets.is_empty() {
        return Err(OreError::PackTransfer(
            PackTransferError::InvalidLauncherDirectory {
                path: root.to_path_buf(),
                reason: "no Minecraft game versions found in this directory".to_owned(),
            },
        ));
    }

    let inferred_kind = infer_dotminecraft_kind(root, &mc_roots, &targets);
    // When scanning explicitly as Official Minecraft Launcher and `launcher_profiles.json` is
    // present (e.g. `%APPDATA%\.minecraft` that also has a leftover `PCL/` folder), keep
    // `OfficialMinecraft` so the UI header accurately reflects `Minecraft Launcher`.
    let has_official_profiles = mc_roots
        .iter()
        .any(|r| r.join("launcher_profiles.json").is_file());
    let effective_kind = if !use_inferred_kind
        || (requested_kind == ExternalLauncherKind::OfficialMinecraft && has_official_profiles)
    {
        requested_kind
    } else {
        inferred_kind
    };
    let multiple_mc_roots = mc_roots.len() > 1;

    let mut out = Vec::new();
    let mut used_ids = HashSet::new();
    for target in targets {
        let folder_name = target
            .ver_dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Version")
            .to_owned();
        let Some(json_path) = find_version_json(&target.ver_dir, &folder_name) else {
            continue;
        };
        let Ok(raw_json) = std::fs::read_to_string(&json_path) else {
            continue;
        };
        let Ok(parsed) = parse_dotminecraft_version_json(&raw_json, &folder_name) else {
            continue;
        };

        let is_modded = parsed.loader_kind != ModLoaderKind::Vanilla;
        let has_parent_or_patches = version_json_has_parent_or_patches(&raw_json);
        if !has_valid_version_payload(&target.ver_dir, is_modded || has_parent_or_patches) {
            continue;
        }

        let is_isolated =
            detect_version_isolation(&target.ver_dir, target.global_pcl_ini.as_deref(), is_modded);
        let game_dir = if is_isolated {
            target.ver_dir.clone()
        } else {
            target.mc_root.clone()
        };
        let icon_path = ["icon.png", "PCL/Logo.png"]
            .into_iter()
            .map(|rel| target.ver_dir.join(rel))
            .find(|p| p.is_file());

        let mut source_id = if multiple_mc_roots {
            let root_tag = target
                .mc_root
                .parent()
                .and_then(|p| p.file_name())
                .or_else(|| target.mc_root.file_name())
                .and_then(|s| s.to_str())
                .unwrap_or("mc");
            format!("{root_tag}/{folder_name}")
        } else {
            folder_name.clone()
        };
        if !used_ids.insert(source_id.clone()) {
            let mut suffix = 2u32;
            while !used_ids.insert(format!("{source_id}#{suffix}")) {
                suffix += 1;
            }
            source_id = format!("{source_id}#{suffix}");
        }

        let (content_items, estimated_bytes) =
            inspect_game_dir_contents(&game_dir, is_isolated, &parsed.game_version, is_modded);
        out.push(ExternalInstanceSummary {
            source_id,
            launcher_kind: effective_kind,
            name: parsed.name.unwrap_or(folder_name),
            edition: GameEdition::Java,
            game_version: parsed.game_version,
            loader_kind: parsed.loader_kind,
            loader_version: parsed.loader_version,
            source_dir: target.ver_dir,
            game_dir,
            is_version_isolated: is_isolated,
            estimated_bytes,
            content_items,
            icon_path,
            edition_config: EditionInstanceConfig::Java(JavaInstanceConfig::default()),
        });
    }

    // For Official Minecraft Launcher, prefer configured installations in `launcher_profiles.json`
    // (preserving custom `gameDir` isolation and avoiding clutter from historical snapshot caches).
    if effective_kind == ExternalLauncherKind::OfficialMinecraft
        && mc_roots.len() == 1
        && !out.is_empty()
    {
        let mc_root = &mc_roots[0];
        let profiles_path = mc_root.join("launcher_profiles.json");
        if let Ok(raw_profiles) = std::fs::read_to_string(&profiles_path) {
            let resolved = resolve_official_profiles(mc_root, &raw_profiles, &out);
            if !resolved.is_empty() {
                return Ok(resolved);
            }
        }
    }

    if out.is_empty() {
        return Err(OreError::PackTransfer(
            PackTransferError::InvalidLauncherDirectory {
                path: root.to_path_buf(),
                reason: "no valid Minecraft version descriptors found in this directory".to_owned(),
            },
        ));
    }

    out.sort_by_key(|a| a.name.to_lowercase());
    Ok(out)
}

fn is_snapshot_like_version(ver: &str) -> bool {
    let lower = ver.to_ascii_lowercase();
    lower.contains("snapshot")
        || lower.contains("-pre")
        || lower.contains("-rc")
        || lower.contains("w") && lower.len() <= 7
}

fn dir_mtime_secs(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn resolve_official_profiles(
    mc_root: &Path,
    raw_profiles_json: &str,
    scanned_versions: &[ExternalInstanceSummary],
) -> Vec<ExternalInstanceSummary> {
    let profiles = parse_official_launcher_profiles(raw_profiles_json);
    if profiles.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();
    let mut used_ids = HashSet::new();
    let mc_root_key = canonical_key(mc_root);

    for profile in profiles {
        let matched = match profile.last_version_id.as_str() {
            "latest-release" => scanned_versions
                .iter()
                .filter(|v| !is_snapshot_like_version(&v.game_version))
                .max_by_key(|v| dir_mtime_secs(&v.source_dir))
                .or_else(|| {
                    scanned_versions
                        .iter()
                        .max_by_key(|v| dir_mtime_secs(&v.source_dir))
                }),
            "latest-snapshot" => scanned_versions
                .iter()
                .filter(|v| is_snapshot_like_version(&v.game_version))
                .max_by_key(|v| dir_mtime_secs(&v.source_dir)),
            exact => scanned_versions.iter().find(|v| {
                v.source_id.eq_ignore_ascii_case(exact) || v.name.eq_ignore_ascii_case(exact)
            }),
        };

        let Some(base) = matched else {
            continue;
        };

        let (game_dir, is_isolated) = if let Some(ref custom_dir) = profile.game_dir {
            let candidate = PathBuf::from(custom_dir);
            if candidate.is_dir() && canonical_key(&candidate) != mc_root_key {
                (candidate, true)
            } else {
                (mc_root.to_path_buf(), false)
            }
        } else {
            (mc_root.to_path_buf(), false)
        };

        let is_modded = base.loader_kind != ModLoaderKind::Vanilla;
        let (content_items, estimated_bytes) =
            inspect_game_dir_contents(&game_dir, is_isolated, &base.game_version, is_modded);

        let display_name = match profile.profile_type.as_str() {
            "latest-release" if profile.name == "latest-release" => base.game_version.clone(),
            "latest-snapshot" if profile.name == "latest-snapshot" => base.game_version.clone(),
            _ => profile.name.clone(),
        };

        let mut source_id = format!("profile:{}", profile.id);
        if !used_ids.insert(source_id.clone()) {
            let mut n = 2u32;
            while !used_ids.insert(format!("{source_id}#{n}")) {
                n += 1;
            }
            source_id = format!("{source_id}#{n}");
        }

        out.push(ExternalInstanceSummary {
            source_id,
            launcher_kind: ExternalLauncherKind::OfficialMinecraft,
            name: display_name,
            edition: base.edition,
            game_version: base.game_version.clone(),
            loader_kind: base.loader_kind,
            loader_version: base.loader_version.clone(),
            source_dir: base.source_dir.clone(),
            game_dir,
            is_version_isolated: is_isolated,
            estimated_bytes,
            content_items,
            icon_path: base.icon_path.clone(),
            edition_config: base.edition_config.clone(),
        });
    }

    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

fn dir_has_entries(dir: &Path) -> bool {
    std::fs::read_dir(dir)
        .ok()
        .and_then(|mut rd| rd.next())
        .is_some()
}

fn has_isolated_user_data(ver_dir: &Path) -> bool {
    [
        "mods",
        "saves",
        "config",
        "resourcepacks",
        "shaderpacks",
        "screenshots",
    ]
    .into_iter()
    .any(|sub| dir_has_entries(&ver_dir.join(sub)))
        || ver_dir
            .join("options.txt")
            .metadata()
            .map(|m| m.is_file() && m.len() > 0)
            .unwrap_or(false)
}

/// Ensures a `versions/<id>/` folder is an actual playable installation rather than an empty
/// folder or leftover metadata-only stub (a vanilla version without a non-empty `.jar` or user
/// data cannot be played and should not clutter the import list).
fn has_valid_version_payload(ver_dir: &Path, is_modded_or_inherited: bool) -> bool {
    if is_modded_or_inherited || has_isolated_user_data(ver_dir) {
        return true;
    }
    std::fs::read_dir(ver_dir)
        .ok()
        .map(|rd| {
            rd.flatten().any(|e| {
                let p = e.path();
                p.is_file()
                    && p.extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
                    && e.metadata().map(|m| m.len() > 0).unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

fn detect_version_isolation(
    ver_dir: &Path,
    global_pcl_ini: Option<&Path>,
    is_modded: bool,
) -> bool {
    let hmcl_cfg = ver_dir.join("hmclversion.cfg");
    if let Ok(raw) = std::fs::read_to_string(&hmcl_cfg)
        && let Some(flag) = parse_hmcl_isolation_flag(&raw)
    {
        return flag;
    }
    let pcl_ini = ver_dir.join("PCL").join("Setup.ini");
    if let Ok(raw) = std::fs::read_to_string(&pcl_ini)
        && let Some(flag) = parse_pcl2_isolation_flag(&raw)
    {
        return flag;
    }
    if has_isolated_user_data(ver_dir) {
        return true;
    }
    if let Some(global_ini) = global_pcl_ini
        && let Ok(raw) = std::fs::read_to_string(global_ini)
        && let Some(flag) = parse_pcl2_global_isolation(&raw, is_modded)
    {
        return flag;
    }
    false
}
