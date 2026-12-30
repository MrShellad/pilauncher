//! Pure metadata parsers for external desktop launchers: CurseForge App, HMCL, PCL2,
//! Official `.minecraft`, ATLauncher, GDLauncher, and Modrinth App (**L2 pure core**, zero IO).
//!
//! # Attribution & License
//! Schema handling for CurseForge App (`minecraftinstance.json`), ATLauncher (`instance.json`),
//! and GDLauncher (`config.json`) references Modrinth App
//! (`packages/app-lib/src/api/pack/import/{curseforge,atlauncher,gdlauncher}.rs`,
//! https://github.com/modrinth/code), licensed under GNU GPL v3.0-only
//! (Copyright © Rinth, Inc. and contributors).
//!
//! # Modifications for OreLauncher
//! - Extracted into pure, side-effect-free functions with zero global state.
//! - Added HMCL (`hmclversion.cfg` + `<ver>.json`), PCL2 (`PCL/Setup.ini`), Official `.minecraft`
//!   version JSON / isolation detection, and Modrinth App read-only profile parsing.

use ore_domain::{ModLoaderKind, OreError, OreResult};
use serde::Deserialize;

/// Normalized metadata extracted from an external launcher instance descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedExternalMeta {
    /// Display name.
    pub name: Option<String>,
    /// Minecraft version ID.
    pub game_version: String,
    /// Detected mod loader kind.
    pub loader_kind: ModLoaderKind,
    /// Detected mod loader version.
    pub loader_version: Option<String>,
    /// Optional local icon relative/absolute path string.
    pub icon_hint: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCurseForgeAppInstance {
    #[serde(default)]
    name: Option<String>,
    game_version: String,
    #[serde(default)]
    base_mod_loader: Option<RawCurseForgeBaseLoader>,
    #[serde(default)]
    profile_image_path: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCurseForgeBaseLoader {
    name: String,
}

/// Parses CurseForge App `minecraftinstance.json`.
pub fn parse_curseforge_app_json(raw_json: &str) -> OreResult<ParsedExternalMeta> {
    let raw: RawCurseForgeAppInstance =
        serde_json::from_str(raw_json.trim_start_matches('\u{feff}')).map_err(|err| {
            OreError::Validation(format!("Failed to parse minecraftinstance.json: {err}"))
        })?;
    let game_version = raw.game_version.trim().to_owned();
    if game_version.is_empty() {
        return Err(OreError::Validation(
            "minecraftinstance.json missing gameVersion".to_owned(),
        ));
    }

    let (loader_kind, loader_version) = raw
        .base_mod_loader
        .as_ref()
        .map(|b| parse_curseforge_app_loader_name(&b.name))
        .unwrap_or((ModLoaderKind::Vanilla, None));

    Ok(ParsedExternalMeta {
        name: raw
            .name
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty()),
        game_version,
        loader_kind,
        loader_version,
        icon_hint: raw.profile_image_path,
    })
}

fn parse_curseforge_app_loader_name(raw: &str) -> (ModLoaderKind, Option<String>) {
    let parts: Vec<&str> = raw.trim().split('-').collect();
    match parts.as_slice() {
        [kind, ver, ..] if kind.eq_ignore_ascii_case("neoforge") => {
            (ModLoaderKind::NeoForge, Some((*ver).to_owned()))
        }
        [kind, ver, ..] if kind.eq_ignore_ascii_case("fabric") => {
            (ModLoaderKind::Fabric, Some((*ver).to_owned()))
        }
        [kind, ver, ..] if kind.eq_ignore_ascii_case("forge") => {
            (ModLoaderKind::Forge, Some((*ver).to_owned()))
        }
        [kind, ver, ..] if kind.eq_ignore_ascii_case("quilt") => {
            (ModLoaderKind::Quilt, Some((*ver).to_owned()))
        }
        _ => (ModLoaderKind::Vanilla, None),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawVersionJson {
    #[serde(default)]
    id: String,
    #[serde(default)]
    inherits_from: Option<String>,
    #[serde(default)]
    client_version: Option<String>,
    #[serde(default)]
    jar: Option<String>,
    #[serde(default)]
    main_class: Option<String>,
    #[serde(default)]
    patches: Vec<RawHmclPatch>,
    #[serde(default)]
    libraries: Vec<RawVersionLibrary>,
    #[serde(default)]
    arguments: Option<RawVersionArguments>,
    #[serde(default)]
    asset_index: Option<RawAssetIndex>,
}

#[derive(Debug, Deserialize)]
struct RawVersionArguments {
    #[serde(default)]
    game: Vec<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct RawAssetIndex {
    #[serde(default)]
    id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawHmclPatch {
    id: String,
    #[serde(default)]
    version: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawVersionLibrary {
    #[serde(default)]
    name: String,
}

/// Checks whether a version JSON inherits from a base vanilla version or declares HMCL/PCL2 `patches[]`
/// (modded versions legitimately omit a local client `.jar` because they inherit from vanilla).
pub fn version_json_has_parent_or_patches(raw_json: &str) -> bool {
    let Ok(val) =
        serde_json::from_str::<serde_json::Value>(raw_json.trim_start_matches('\u{feff}'))
    else {
        return false;
    };
    let Some(obj) = val.as_object() else {
        return false;
    };
    let has_parent = obj
        .get("inheritsFrom")
        .and_then(|v| v.as_str())
        .is_some_and(|s| !s.trim().is_empty());
    let has_patches = obj
        .get("patches")
        .and_then(|v| v.as_array())
        .is_some_and(|a| !a.is_empty());
    has_parent || has_patches
}

/// Checks whether a JSON document looks like a Minecraft version descriptor
/// (used as fallback when a version folder was renamed and no longer matches `<folder>.json`).
pub fn is_probable_version_json(raw_json: &str) -> bool {
    let Ok(val) =
        serde_json::from_str::<serde_json::Value>(raw_json.trim_start_matches('\u{feff}'))
    else {
        return false;
    };
    let Some(obj) = val.as_object() else {
        return false;
    };
    obj.get("mainClass").and_then(|v| v.as_str()).is_some()
        || obj.get("inheritsFrom").and_then(|v| v.as_str()).is_some()
        || obj.get("patches").and_then(|v| v.as_array()).is_some()
        || (obj.get("id").and_then(|v| v.as_str()).is_some()
            && obj.get("libraries").and_then(|v| v.as_array()).is_some())
}

/// Parses a standard `.minecraft/versions/<id>/<id>.json` (Official, HMCL, or PCL2).
pub fn parse_dotminecraft_version_json(
    raw_json: &str,
    folder_name: &str,
) -> OreResult<ParsedExternalMeta> {
    let raw: RawVersionJson = serde_json::from_str(raw_json.trim_start_matches('\u{feff}'))
        .map_err(|err| OreError::Validation(format!("Failed to parse version json: {err}")))?;

    let mut game_version: Option<String> = None;
    let mut loader_kind = ModLoaderKind::Vanilla;
    let mut loader_version: Option<String> = None;

    // 1. HMCL/PCL2 `patches[]` array is the cleanest authoritative metadata when present.
    for patch in &raw.patches {
        let ver = patch
            .version
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        match patch.id.trim().to_ascii_lowercase().as_str() {
            "game" | "minecraft" => game_version = ver,
            "neoforge" => {
                loader_kind = ModLoaderKind::NeoForge;
                loader_version = ver;
            }
            "fabric" => {
                loader_kind = ModLoaderKind::Fabric;
                loader_version = ver;
            }
            "forge" => {
                loader_kind = ModLoaderKind::Forge;
                loader_version = ver;
            }
            "quilt" => {
                loader_kind = ModLoaderKind::Quilt;
                loader_version = ver;
            }
            _ => {}
        }
    }

    // 2. Extract FML / NeoForge / Forge flags from `arguments.game` (common in PCL2 merged JSONs).
    let mut fml_mc_version: Option<String> = None;
    if let Some(ref args) = raw.arguments {
        let str_args: Vec<&str> = args.game.iter().filter_map(|v| v.as_str()).collect();
        for pair in str_args.windows(2) {
            let val = pair[1].trim();
            if val.is_empty() {
                continue;
            }
            match pair[0] {
                "--fml.mcVersion" => fml_mc_version = Some(val.to_owned()),
                "--fml.neoForgeVersion" if loader_kind == ModLoaderKind::Vanilla => {
                    loader_kind = ModLoaderKind::NeoForge;
                    loader_version = Some(val.to_owned());
                }
                "--fml.forgeVersion" if loader_kind == ModLoaderKind::Vanilla => {
                    loader_kind = ModLoaderKind::Forge;
                    loader_version = Some(val.to_owned());
                }
                _ => {}
            }
        }
    }

    // 3. Resolve Minecraft base version from `inheritsFrom`, `clientVersion`, `jar`, `--fml.mcVersion`, `id`, or `assetIndex.id`.
    if game_version.is_none() {
        game_version = raw
            .inherits_from
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .or_else(|| {
                raw.client_version
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
            })
            .or(fml_mc_version)
            .or_else(|| {
                raw.jar
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
            })
            .or_else(|| {
                let id = raw.id.trim();
                (!id.is_empty()).then(|| id.to_owned())
            })
            .or_else(|| {
                raw.asset_index
                    .as_ref()
                    .and_then(|ai| ai.id.as_deref())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
            });
    }

    // 4. Fallback to Maven library coordinates (Official / PCL2 / Forge / Fabric / NeoForge / Quilt).
    if loader_kind == ModLoaderKind::Vanilla {
        for lib in &raw.libraries {
            let parts: Vec<&str> = lib.name.split(':').collect();
            if parts.len() < 3 {
                continue;
            }
            let (group, artifact, ver) = (parts[0], parts[1], parts[2]);
            if (group == "net.neoforged"
                && (artifact == "neoforge" || artifact == "fancymodloader"))
                || (group == "net.neoforged.fancymodloader" && artifact == "loader")
            {
                loader_kind = ModLoaderKind::NeoForge;
                if artifact == "neoforge" || loader_version.is_none() {
                    loader_version = Some(ver.to_owned());
                }
                if artifact == "neoforge" {
                    break;
                }
            }
            if group == "net.fabricmc" && artifact == "fabric-loader" {
                loader_kind = ModLoaderKind::Fabric;
                loader_version = Some(ver.to_owned());
                break;
            }
            if group == "org.quiltmc" && artifact == "quilt-loader" {
                loader_kind = ModLoaderKind::Quilt;
                loader_version = Some(ver.to_owned());
                break;
            }
            if group == "net.minecraftforge"
                && (artifact == "forge" || artifact == "fmlloader" || artifact == "fmlcore")
            {
                loader_kind = ModLoaderKind::Forge;
                let cleaned = ver
                    .split_once('-')
                    .map(|(_, right)| right)
                    .unwrap_or(ver)
                    .to_owned();
                loader_version = Some(cleaned);
                if artifact == "forge" {
                    break;
                }
            }
        }
    }

    // 5. Last-resort mainClass detection if libraries omitted explicit loader artifact.
    if loader_kind == ModLoaderKind::Vanilla
        && let Some(ref main_cls) = raw.main_class
    {
        if main_cls.contains("net.fabricmc.loader") {
            loader_kind = ModLoaderKind::Fabric;
        } else if main_cls.contains("org.quiltmc.loader") {
            loader_kind = ModLoaderKind::Quilt;
        }
    }

    let game_version = game_version.ok_or_else(|| {
        OreError::Validation(format!(
            "Could not resolve Minecraft version from `{folder_name}`"
        ))
    })?;

    Ok(ParsedExternalMeta {
        name: Some(folder_name.to_owned()),
        game_version,
        loader_kind,
        loader_version,
        icon_hint: None,
    })
}

/// Evaluates whether an HMCL `hmclversion.cfg` enables per-version directory isolation.
pub fn parse_hmcl_isolation_flag(raw_json: &str) -> Option<bool> {
    let val: serde_json::Value =
        serde_json::from_str(raw_json.trim_start_matches('\u{feff}')).ok()?;
    let gdt = val.get("gameDirType")?.as_i64()?;
    // HMCL: 0 = root .minecraft (shared), 1 = version folder (isolated), 2 = custom
    Some(gdt == 1)
}

/// Parses PCL2 `Setup.ini` key-value lines (supports both PCL2's native `Key:Value` and `Key=Value`).
fn parse_pcl2_ini(raw_ini: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    for raw_line in raw_ini.trim_start_matches('\u{feff}').lines() {
        let line = raw_line.trim();
        if line.is_empty()
            || line.starts_with('#')
            || line.starts_with(';')
            || line.starts_with('[')
        {
            continue;
        }
        // PCL2 uses `Key:Value`; prefer splitting on the first `:` unless `=` appears before `:`.
        let split_pos = match (line.find(':'), line.find('=')) {
            (Some(c), Some(e)) => Some(c.min(e)),
            (Some(c), None) => Some(c),
            (None, Some(e)) => Some(e),
            (None, None) => None,
        };
        if let Some(pos) = split_pos {
            let key = line[..pos].trim();
            let val = line[pos + 1..].trim();
            if !key.is_empty() {
                map.insert(key.to_owned(), val.to_owned());
            }
        }
    }
    map
}

/// Evaluates whether a PCL2 per-version `PCL/Setup.ini` enables version isolation.
pub fn parse_pcl2_isolation_flag(raw_ini: &str) -> Option<bool> {
    let map = parse_pcl2_ini(raw_ini);
    if let Some(v) = map.get("VersionArgumentIndieV2") {
        // PCL2 per-version: 1 = isolated, 2 = shared (0 = follow global)
        return match v.trim() {
            "1" | "True" | "true" => Some(true),
            "2" | "False" | "false" => Some(false),
            _ => None,
        };
    }
    if let Some(v) = map.get("VersionArgumentIndie") {
        return match v.trim() {
            "1" | "True" | "true" => Some(true),
            "0" | "False" | "false" => Some(false),
            _ => None,
        };
    }
    None
}

/// Evaluates whether PCL2's global `PCL/Setup.ini` isolates the given version.
pub fn parse_pcl2_global_isolation(raw_ini: &str, is_modded: bool) -> Option<bool> {
    let map = parse_pcl2_ini(raw_ini);
    let mode = map.get("VersionArgumentIndie")?.trim();
    match mode {
        // 0 = disabled / no isolation, 1 = isolate modded + non-release, 2 = isolate modded only,
        // 3 = isolate non-release, 4 = isolate all versions
        "0" => Some(false),
        "1" | "2" => Some(is_modded),
        "4" => Some(true),
        _ => None,
    }
}

/// Parsed entry from Official Minecraft Launcher's `launcher_profiles.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfficialLauncherProfile {
    /// Profile map key inside `profiles`.
    pub id: String,
    /// Display name (falls back to `last_version_id`).
    pub name: String,
    /// Version ID or symbolic channel (`"latest-release"` / `"latest-snapshot"`).
    pub last_version_id: String,
    /// Optional profile type (`"latest-release"`, `"latest-snapshot"`, `"custom"`).
    pub profile_type: String,
    /// Optional custom `gameDir` path string (when present, this profile is isolated).
    pub game_dir: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawLauncherProfiles {
    #[serde(default)]
    profiles: std::collections::HashMap<String, RawLauncherProfileEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawLauncherProfileEntry {
    #[serde(default)]
    name: String,
    #[serde(default)]
    last_version_id: String,
    #[serde(default, rename = "type")]
    profile_type: String,
    #[serde(default)]
    game_dir: Option<String>,
}

/// Parses Official Minecraft Launcher's `launcher_profiles.json` profiles table.
pub fn parse_official_launcher_profiles(raw_json: &str) -> Vec<OfficialLauncherProfile> {
    let Ok(raw) =
        serde_json::from_str::<RawLauncherProfiles>(raw_json.trim_start_matches('\u{feff}'))
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (id, entry) in raw.profiles {
        let last_ver = entry.last_version_id.trim().to_owned();
        if last_ver.is_empty() {
            continue;
        }
        let name = if entry.name.trim().is_empty() {
            last_ver.clone()
        } else {
            entry.name.trim().to_owned()
        };
        let game_dir = entry
            .game_dir
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty());
        out.push(OfficialLauncherProfile {
            id,
            name,
            last_version_id: last_ver,
            profile_type: entry.profile_type.trim().to_ascii_lowercase(),
            game_dir,
        });
    }
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}

/// Extracts custom Minecraft directories declared in PCL2's `PCL/Setup.ini` (`LaunchFolders`).
///
/// Format: `LaunchFolders:名称1>D:\Games\.minecraft\|名称2>E:\MC\.minecraft\`
pub fn parse_pcl2_launch_folders(raw_ini: &str) -> Vec<std::path::PathBuf> {
    let map = parse_pcl2_ini(raw_ini);
    let Some(raw_folders) = map.get("LaunchFolders") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in raw_folders.split('|') {
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            continue;
        }
        let path_part = trimmed
            .split_once('>')
            .map(|(_, right)| right)
            .unwrap_or(trimmed)
            .trim();
        if path_part.is_empty() {
            continue;
        }
        let candidate = std::path::PathBuf::from(path_part);
        if !out.contains(&candidate) {
            out.push(candidate);
        }
    }
    out
}

#[derive(Debug, Deserialize)]
struct RawAtLauncherInstance {
    launcher: RawAtLauncherInner,
    id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawAtLauncherInner {
    name: String,
    #[serde(default)]
    loader_version: Option<RawAtLoader>,
}

#[derive(Debug, Deserialize)]
struct RawAtLoader {
    #[serde(rename = "type")]
    loader_type: String,
    version: String,
}

/// Parses ATLauncher `instance.json`.
pub fn parse_atlauncher_json(raw_json: &str) -> OreResult<ParsedExternalMeta> {
    let raw: RawAtLauncherInstance = serde_json::from_str(raw_json.trim_start_matches('\u{feff}'))
        .map_err(|err| {
            OreError::Validation(format!("Failed to parse ATLauncher instance.json: {err}"))
        })?;
    let (loader_kind, loader_version) = match raw.launcher.loader_version {
        Some(l) => {
            let kind = match l.loader_type.trim().to_ascii_lowercase().as_str() {
                "neoforge" => ModLoaderKind::NeoForge,
                "fabric" => ModLoaderKind::Fabric,
                "forge" => ModLoaderKind::Forge,
                "quilt" => ModLoaderKind::Quilt,
                _ => ModLoaderKind::Vanilla,
            };
            (kind, (!l.version.trim().is_empty()).then_some(l.version))
        }
        None => (ModLoaderKind::Vanilla, None),
    };

    Ok(ParsedExternalMeta {
        name: (!raw.launcher.name.trim().is_empty()).then_some(raw.launcher.name),
        game_version: raw.id,
        loader_kind,
        loader_version,
        icon_hint: None,
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawGdLauncherConfig {
    loader: RawGdLoader,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawGdLoader {
    loader_type: String,
    mc_version: String,
    #[serde(default)]
    loader_version: Option<String>,
}

/// Parses GDLauncher `config.json`.
pub fn parse_gdlauncher_json(raw_json: &str, folder_name: &str) -> OreResult<ParsedExternalMeta> {
    let raw: RawGdLauncherConfig = serde_json::from_str(raw_json.trim_start_matches('\u{feff}'))
        .map_err(|err| {
            OreError::Validation(format!("Failed to parse GDLauncher config.json: {err}"))
        })?;
    let loader_kind = match raw.loader.loader_type.trim().to_ascii_lowercase().as_str() {
        "neoforge" => ModLoaderKind::NeoForge,
        "fabric" => ModLoaderKind::Fabric,
        "forge" => ModLoaderKind::Forge,
        "quilt" => ModLoaderKind::Quilt,
        _ => ModLoaderKind::Vanilla,
    };
    Ok(ParsedExternalMeta {
        name: Some(folder_name.to_owned()),
        game_version: raw.loader.mc_version,
        loader_kind,
        loader_version: raw.loader.loader_version.filter(|s| !s.trim().is_empty()),
        icon_hint: None,
    })
}

#[derive(Debug, Deserialize)]
struct RawModrinthProfileJson {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    game_version: Option<String>,
    #[serde(default)]
    loader: Option<String>,
    #[serde(default)]
    loader_version: Option<serde_json::Value>,
    #[serde(default)]
    icon_path: Option<String>,
}

/// Parses a read-only Modrinth App `profile.json` if present inside `profiles/<slug>/`.
pub fn parse_modrinth_profile_json(
    raw_json: &str,
    folder_name: &str,
) -> OreResult<ParsedExternalMeta> {
    let raw: RawModrinthProfileJson = serde_json::from_str(raw_json.trim_start_matches('\u{feff}'))
        .map_err(|err| {
            OreError::Validation(format!("Failed to parse Modrinth profile.json: {err}"))
        })?;
    let game_version = raw
        .game_version
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| OreError::Validation("profile.json missing game_version".to_owned()))?;
    let loader_kind = match raw
        .loader
        .as_deref()
        .unwrap_or("vanilla")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "neoforge" => ModLoaderKind::NeoForge,
        "fabric" => ModLoaderKind::Fabric,
        "forge" => ModLoaderKind::Forge,
        "quilt" => ModLoaderKind::Quilt,
        _ => ModLoaderKind::Vanilla,
    };
    let loader_version = raw.loader_version.and_then(|v| match v {
        serde_json::Value::String(s) if !s.trim().is_empty() => Some(s),
        serde_json::Value::Object(map) => map
            .get("id")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
        _ => None,
    });
    Ok(ParsedExternalMeta {
        name: raw.name.or_else(|| Some(folder_name.to_owned())),
        game_version,
        loader_kind,
        loader_version,
        icon_hint: raw.icon_path,
    })
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn parses_hmcl_version_patches_and_isolation_flags() {
        let ver_json = r#"{
            "id": "1.21.1-NeoForge",
            "patches": [
                { "id": "game", "version": "1.21.1" },
                { "id": "neoforge", "version": "21.1.148" }
            ]
        }"#;
        let parsed = parse_dotminecraft_version_json(ver_json, "1.21.1-NeoForge").expect("parse");
        assert_eq!(parsed.game_version, "1.21.1");
        assert_eq!(parsed.loader_kind, ModLoaderKind::NeoForge);
        assert_eq!(parsed.loader_version.as_deref(), Some("21.1.148"));

        assert_eq!(
            parse_hmcl_isolation_flag(r#"{"gameDirType": 1}"#),
            Some(true)
        );
        assert_eq!(
            parse_hmcl_isolation_flag(r#"{"gameDirType": 0}"#),
            Some(false)
        );
        assert_eq!(
            parse_pcl2_isolation_flag("VersionArgumentIndieV2:1\nVersionArgumentIndieV2=1"),
            Some(true)
        );
    }

    #[test]
    fn parses_curseforge_app_instance_json() {
        let cf_json = r#"{
            "name": "All the Mods",
            "gameVersion": "1.21.1",
            "baseModLoader": { "name": "neoforge-21.1.77" }
        }"#;
        let parsed = parse_curseforge_app_json(cf_json).expect("parse");
        assert_eq!(parsed.name.as_deref(), Some("All the Mods"));
        assert_eq!(parsed.loader_kind, ModLoaderKind::NeoForge);
        assert_eq!(parsed.loader_version.as_deref(), Some("21.1.77"));
    }
}
