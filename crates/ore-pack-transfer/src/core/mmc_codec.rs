//! Pure bidirectional codec for MultiMC / PrismLauncher `mmc-pack.json` and `instance.cfg`.
//!
//! # Attribution & License
//! Component UID resolution (`net.minecraft`, `net.fabricmc.fabric-loader`, `net.neoforged`,
//! `net.minecraftforge`, `org.quiltmc.quilt-loader`) and `instance.cfg` INI parsing concepts
//! are adapted from Modrinth App (`packages/app-lib/src/api/pack/import/mmc.rs`,
//! https://github.com/modrinth/code), licensed under GNU GPL v3.0-only
//! (Copyright © Rinth, Inc. and contributors).
//!
//! # Modifications for OreLauncher
//! - Refactored into pure, zero-IO parsing and serialization functions (`ore-pack-transfer`).
//! - Added bidirectional export serialization (`serialize_mmc_pack_json` & `serialize_mmc_instance_cfg`).
//! - Removed global `State` coupling and strictly omitted sensitive account/Java paths on export.

use std::collections::BTreeMap;

use ore_domain::{
    EditionInstanceConfig, JavaInstanceConfig, ModLoaderKind, OreError, OreResult, PortablePackSpec,
};
use serde::{Deserialize, Serialize};

/// Parsed MultiMC / PrismLauncher instance metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedMmcInstance {
    /// Display name from `instance.cfg` (may be empty if omitted).
    pub name: Option<String>,
    /// Optional icon key recorded in `instance.cfg`.
    pub icon_key: Option<String>,
    /// Minecraft version ID from `net.minecraft`.
    pub game_version: String,
    /// Resolved mod loader kind.
    pub loader_kind: ModLoaderKind,
    /// Resolved mod loader version.
    pub loader_version: Option<String>,
    /// Edition-scoped Java runtime settings (JVM args, memory limits).
    pub edition_config: EditionInstanceConfig,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMmcPack {
    #[serde(default = "default_format_version")]
    format_version: u32,
    #[serde(default)]
    components: Vec<RawMmcComponent>,
}

const fn default_format_version() -> u32 {
    1
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMmcComponent {
    uid: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    version: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    important: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    disabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cached_version: Option<String>,
}

/// Parses a simple INI-like `instance.cfg` or `prismlauncher.cfg` / `multimc.cfg` into a flat key-value map.
pub fn parse_mmc_ini(raw_text: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in raw_text.trim_start_matches('\u{feff}').lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with(';')
            || trimmed.starts_with('[')
        {
            continue;
        }
        if let Some((key, val)) = trimmed.split_once('=') {
            let k = key.trim();
            let v = val.trim().trim_matches('"');
            if !k.is_empty() {
                map.insert(k.to_owned(), v.to_owned());
            }
        }
    }
    map
}

/// Extracts custom `InstanceDir` subpath from `prismlauncher.cfg` or `multimc.cfg`, if configured.
pub fn parse_mmc_instances_subpath(raw_cfg: &str) -> Option<String> {
    let map = parse_mmc_ini(raw_cfg);
    map.get("InstanceDir")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

/// Parses `mmc-pack.json` and `instance.cfg` text into [`ParsedMmcInstance`].
pub fn parse_mmc_metadata(mmc_pack_json: &str, instance_cfg: &str) -> OreResult<ParsedMmcInstance> {
    let pack: RawMmcPack = serde_json::from_str(mmc_pack_json.trim_start_matches('\u{feff}'))
        .map_err(|err| OreError::Validation(format!("Failed to parse mmc-pack.json: {err}")))?;

    let mut game_version: Option<String> = None;
    let mut loader_kind = ModLoaderKind::Vanilla;
    let mut loader_version: Option<String> = None;

    for comp in &pack.components {
        if comp.disabled {
            continue;
        }
        let ver = comp
            .version
            .as_deref()
            .or(comp.cached_version.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);

        match comp.uid.as_str() {
            "net.minecraft" => {
                game_version = ver;
            }
            "net.neoforged" => {
                loader_kind = ModLoaderKind::NeoForge;
                loader_version = ver;
            }
            "net.fabricmc.fabric-loader" => {
                loader_kind = ModLoaderKind::Fabric;
                loader_version = ver;
            }
            "net.minecraftforge" => {
                loader_kind = ModLoaderKind::Forge;
                loader_version = ver;
            }
            "org.quiltmc.quilt-loader" => {
                loader_kind = ModLoaderKind::Quilt;
                loader_version = ver;
            }
            _ => {}
        }
    }

    let game_version = game_version.ok_or_else(|| {
        OreError::Validation("mmc-pack.json does not declare net.minecraft component".to_owned())
    })?;

    let cfg = parse_mmc_ini(instance_cfg);
    let name = cfg
        .get("name")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    let icon_key = cfg
        .get("iconKey")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());

    let mut java_cfg = JavaInstanceConfig::default();
    if cfg
        .get("OverrideMemory")
        .is_some_and(|v| v.eq_ignore_ascii_case("true"))
    {
        java_cfg.memory_max_mb = cfg.get("MaxMemAlloc").and_then(|v| v.parse::<u32>().ok());
        java_cfg.memory_min_mb = cfg.get("MinMemAlloc").and_then(|v| v.parse::<u32>().ok());
    }
    if cfg
        .get("OverrideJavaArgs")
        .is_some_and(|v| v.eq_ignore_ascii_case("true"))
        && let Some(raw_args) = cfg.get("JvmArgs")
    {
        java_cfg.extra_jvm_args = ore_domain::parse_jvm_args(raw_args);
    }

    Ok(ParsedMmcInstance {
        name,
        icon_key,
        game_version,
        loader_kind,
        loader_version,
        edition_config: EditionInstanceConfig::Java(java_cfg),
    })
}

/// Serializes [`PortablePackSpec`] into MultiMC / PrismLauncher `mmc-pack.json` text.
pub fn serialize_mmc_pack_json(spec: &PortablePackSpec) -> OreResult<String> {
    let mut components = vec![RawMmcComponent {
        uid: "net.minecraft".to_owned(),
        version: Some(spec.game_version.clone()),
        important: true,
        disabled: false,
        cached_version: Some(spec.game_version.clone()),
    }];

    if let Some(ver) = spec
        .loader_version
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let uid = match spec.loader_kind {
            ModLoaderKind::NeoForge => Some("net.neoforged"),
            ModLoaderKind::Fabric => Some("net.fabricmc.fabric-loader"),
            ModLoaderKind::Forge => Some("net.minecraftforge"),
            ModLoaderKind::Quilt => Some("org.quiltmc.quilt-loader"),
            ModLoaderKind::Vanilla => None,
        };
        if let Some(uid) = uid {
            components.push(RawMmcComponent {
                uid: uid.to_owned(),
                version: Some(ver.to_owned()),
                important: false,
                disabled: false,
                cached_version: Some(ver.to_owned()),
            });
        }
    }

    let pack = RawMmcPack {
        format_version: 1,
        components,
    };
    serde_json::to_string_pretty(&pack)
        .map_err(|err| OreError::Validation(format!("Failed to serialize mmc-pack.json: {err}")))
}

/// Serializes sanitized MultiMC / PrismLauncher `instance.cfg` text (never embeds Java paths or accounts).
pub fn serialize_mmc_instance_cfg(spec: &PortablePackSpec) -> String {
    let mut lines = vec![
        "[General]".to_owned(),
        "ConfigVersion=1.2".to_owned(),
        "InstanceType=OneSix".to_owned(),
        format!("name={}", spec.name.replace(['\r', '\n'], " ")),
    ];
    if let Some(EditionInstanceConfig::Java(ref java)) = spec.edition_hints
        && let Some(max_mb) = java.memory_max_mb
    {
        lines.push("OverrideMemory=true".to_owned());
        lines.push(format!("MaxMemAlloc={max_mb}"));
        if let Some(min_mb) = java.memory_min_mb {
            lines.push(format!("MinMemAlloc={min_mb}"));
        }
    }
    lines.push(String::new());
    lines.join("\n")
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_mmc_pack_and_instance_cfg() {
        let spec = PortablePackSpec {
            name: "Prism Fabric".to_owned(),
            version: "1.0.0".to_owned(),
            summary: None,
            authors: Vec::new(),
            edition: ore_domain::GameEdition::Java,
            game_version: "1.21.4".to_owned(),
            loader_kind: ModLoaderKind::Fabric,
            loader_version: Some("0.16.10".to_owned()),
            edition_hints: Some(EditionInstanceConfig::Java(JavaInstanceConfig {
                memory_max_mb: Some(4096),
                ..JavaInstanceConfig::default()
            })),
            remote_files: Vec::new(),
            override_entries: Vec::new(),
            pipack_theme: None,
            pipack_assets: Vec::new(),
        };

        let pack_json = serialize_mmc_pack_json(&spec).expect("pack json");
        let cfg_ini = serialize_mmc_instance_cfg(&spec);
        let parsed = parse_mmc_metadata(&pack_json, &cfg_ini).expect("parse");

        assert_eq!(parsed.name.as_deref(), Some("Prism Fabric"));
        assert_eq!(parsed.game_version, "1.21.4");
        assert_eq!(parsed.loader_kind, ModLoaderKind::Fabric);
        assert_eq!(parsed.loader_version.as_deref(), Some("0.16.10"));
    }
}
