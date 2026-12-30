//! Pure bidirectional codec and validator for OreLauncher native `.pipack` manifests
//! (`pipack.index.json` and `pipack/theme.json`).

use std::collections::{BTreeMap, HashMap};

use ore_domain::{
    EditionInstanceConfig, GameEdition, JavaInstanceConfig, MAX_PIPACK_HOME_LINKS,
    MIN_PIPACK_PARALLAX_LAYERS, ModLoaderKind, OreError, OreResult, PIPACK_THEME_SCHEMA_VERSION,
    PackTransferError, PipackBackdropKind, PipackLocalizedString, PipackThemeManifest,
    PipackThemePreviewSummary, PortableCurseForgeRef, PortablePackSpec, PortableRemoteFile,
};
use serde::{Deserialize, Serialize};

use crate::core::path_guard::{
    guard_pipack_asset_path, guard_relative_path, is_safe_https_url, is_valid_hex_color,
};

/// Parsed `pipack.index.json` metadata ready for conversion into [`ore_domain::ParsedLocalPack`].
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedPipackIndex {
    /// Display name.
    pub name: String,
    /// Pack version identifier.
    pub version: Option<String>,
    /// Optional summary (resolved to default locale).
    pub summary: Option<String>,
    /// Optional author string.
    pub author: Option<String>,
    /// Target edition.
    pub edition: GameEdition,
    /// Target Minecraft version.
    pub game_version: String,
    /// Resolved mod loader kind.
    pub loader_kind: ModLoaderKind,
    /// Resolved mod loader version.
    pub loader_version: Option<String>,
    /// Optional edition-scoped hints.
    pub edition_hints: Option<EditionInstanceConfig>,
    /// Remote downloadable files.
    pub remote_files: Vec<PortableRemoteFile>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPipackIndex {
    #[serde(default = "default_format_version")]
    format_version: u32,
    #[serde(default = "default_pack_format")]
    pack_format: String,
    #[serde(default = "default_edition")]
    edition: GameEdition,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    version_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    summary: Option<PipackLocalizedString>,
    #[serde(default)]
    authors: Vec<String>,
    #[serde(default)]
    dependencies: BTreeMap<String, String>,
    #[serde(default)]
    edition_config: Option<RawPipackEditionConfig>,
    #[serde(default)]
    files: Vec<RawPipackFile>,
}

const fn default_format_version() -> u32 {
    1
}

fn default_pack_format() -> String {
    "pipack".to_owned()
}

const fn default_edition() -> GameEdition {
    GameEdition::Java
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "edition", rename_all = "snake_case")]
enum RawPipackEditionConfig {
    #[serde(rename_all = "camelCase")]
    Java {
        #[serde(default)]
        recommended_memory_mb: Option<u32>,
        #[serde(default)]
        min_memory_mb: Option<u32>,
    },
    Bedrock {},
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPipackFile {
    path: String,
    #[serde(default)]
    hashes: BTreeMap<String, String>,
    #[serde(default)]
    env: Option<RawPipackEnv>,
    #[serde(default)]
    downloads: Vec<String>,
    #[serde(default)]
    curseforge: Option<RawPipackCurseForgeRef>,
    #[serde(default)]
    file_size: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct RawPipackEnv {
    #[serde(default)]
    client: Option<String>,
    #[serde(default)]
    server: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPipackCurseForgeRef {
    project_id: u64,
    file_id: u64,
}

/// Parses `pipack.index.json` JSON text into [`ParsedPipackIndex`].
pub fn parse_pipack_index_json(raw_json: &str) -> OreResult<ParsedPipackIndex> {
    let raw: RawPipackIndex = serde_json::from_str(raw_json.trim_start_matches('\u{feff}'))
        .map_err(|err| OreError::Validation(format!("Failed to parse pipack.index.json: {err}")))?;

    if raw.format_version != 1 {
        return Err(OreError::Validation(format!(
            "Unsupported .pipack formatVersion: {}",
            raw.format_version
        )));
    }
    if !raw.pack_format.is_empty() && !raw.pack_format.eq_ignore_ascii_case("pipack") {
        return Err(OreError::Validation(format!(
            "Unexpected packFormat in pipack.index.json: {}",
            raw.pack_format
        )));
    }

    let game_version = raw
        .dependencies
        .get("minecraft")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            OreError::Validation("pipack.index.json is missing dependencies.minecraft".to_owned())
        })?;

    let dep_map: HashMap<String, String> = raw.dependencies.into_iter().collect();
    let (loader_kind, loader_version) = resolve_loader_from_deps(&dep_map);

    let edition_hints = raw.edition_config.map(|cfg| match cfg {
        RawPipackEditionConfig::Java {
            recommended_memory_mb,
            min_memory_mb,
        } => EditionInstanceConfig::Java(JavaInstanceConfig {
            memory_max_mb: recommended_memory_mb,
            memory_min_mb: min_memory_mb,
            ..JavaInstanceConfig::default()
        }),
        RawPipackEditionConfig::Bedrock {} => {
            EditionInstanceConfig::Bedrock(ore_domain::BedrockInstanceConfig::default())
        }
    });

    let mut remote_files = Vec::new();
    for entry in raw.files {
        let client_unsupported = entry
            .env
            .as_ref()
            .and_then(|e| e.client.as_deref())
            .is_some_and(|m| m.eq_ignore_ascii_case("unsupported"));
        if client_unsupported {
            continue;
        }
        let relative_path = guard_relative_path(&entry.path)?;
        let downloads: Vec<String> = entry
            .downloads
            .into_iter()
            .map(|u| u.trim().to_owned())
            .filter(|u| !u.is_empty())
            .collect();
        let curseforge = entry
            .curseforge
            .filter(|cf| cf.project_id > 0 && cf.file_id > 0)
            .map(|cf| PortableCurseForgeRef {
                project_id: cf.project_id,
                file_id: cf.file_id,
            });
        if downloads.is_empty() && curseforge.is_none() {
            continue;
        }
        remote_files.push(PortableRemoteFile {
            relative_path,
            downloads,
            file_size: entry.file_size,
            sha1: entry
                .hashes
                .get("sha1")
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            sha512: entry
                .hashes
                .get("sha512")
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            curseforge,
            required: true,
        });
    }

    let author = (!raw.authors.is_empty()).then(|| raw.authors.join(", "));
    let summary = raw
        .summary
        .as_ref()
        .and_then(|s| s.resolve("zh-CN"))
        .map(str::to_owned);

    Ok(ParsedPipackIndex {
        name: raw.name.trim().to_owned(),
        version: (!raw.version_id.trim().is_empty()).then(|| raw.version_id.trim().to_owned()),
        summary,
        author,
        edition: raw.edition,
        game_version,
        loader_kind,
        loader_version,
        edition_hints,
        remote_files,
    })
}

/// Serializes a canonical [`PortablePackSpec`] into pretty-printed `pipack.index.json` text.
pub fn serialize_pipack_index_json(spec: &PortablePackSpec) -> OreResult<String> {
    let mut dependencies = BTreeMap::new();
    dependencies.insert("minecraft".to_owned(), spec.game_version.clone());
    if let Some((key, ver)) = loader_to_dep_pair(spec.loader_kind, spec.loader_version.as_deref()) {
        dependencies.insert(key.to_owned(), ver);
    }

    let edition_config = spec.edition_hints.as_ref().map(|cfg| match cfg {
        EditionInstanceConfig::Java(java) => RawPipackEditionConfig::Java {
            recommended_memory_mb: java.memory_max_mb,
            min_memory_mb: java.memory_min_mb,
        },
        EditionInstanceConfig::Bedrock(_) => RawPipackEditionConfig::Bedrock {},
    });

    let files = spec
        .remote_files
        .iter()
        .map(|f| {
            let mut hashes = BTreeMap::new();
            if let Some(ref s1) = f.sha1 {
                hashes.insert("sha1".to_owned(), s1.clone());
            }
            if let Some(ref s512) = f.sha512 {
                hashes.insert("sha512".to_owned(), s512.clone());
            }
            RawPipackFile {
                path: f.relative_path.to_string_lossy().replace('\\', "/"),
                hashes,
                env: Some(RawPipackEnv {
                    client: Some("required".to_owned()),
                    server: None,
                }),
                downloads: f.downloads.clone(),
                curseforge: f.curseforge.map(|cf| RawPipackCurseForgeRef {
                    project_id: cf.project_id,
                    file_id: cf.file_id,
                }),
                file_size: f.file_size,
            }
        })
        .collect();

    let raw = RawPipackIndex {
        format_version: 1,
        pack_format: "pipack".to_owned(),
        edition: spec.edition,
        id: None,
        version_id: spec.version.clone(),
        name: spec.name.clone(),
        summary: spec
            .summary
            .clone()
            .filter(|s| !s.trim().is_empty())
            .map(PipackLocalizedString::Plain),
        authors: spec.authors.clone(),
        dependencies,
        edition_config,
        files,
    };

    serde_json::to_string_pretty(&raw).map_err(|err| {
        OreError::Validation(format!("Failed to serialize pipack.index.json: {err}"))
    })
}

/// Parses, validates, and clamps a `pipack/theme.json` document.
pub fn parse_and_validate_pipack_theme(raw_json: &str) -> OreResult<PipackThemeManifest> {
    let mut theme: PipackThemeManifest =
        serde_json::from_str(raw_json.trim_start_matches('\u{feff}')).map_err(|err| {
            OreError::PackTransfer(PackTransferError::InvalidTheme {
                reason: format!("invalid pipack/theme.json: {err}"),
            })
        })?;

    if theme.schema_version != PIPACK_THEME_SCHEMA_VERSION {
        return Err(OreError::PackTransfer(PackTransferError::InvalidTheme {
            reason: format!(
                "unsupported pipack/theme.json schemaVersion {}",
                theme.schema_version
            ),
        }));
    }

    theme.sanitize_bounds();

    const IMAGE_EXTS: &[&str] = &["png", "webp", "jpg", "jpeg"];
    const AUDIO_EXTS: &[&str] = &["ogg", "flac", "mp3", "wav"];
    const DOC_EXTS: &[&str] = &["md", "txt"];

    if let Some(ref mut backdrop) = theme.backdrop {
        if let Some(ref color) = backdrop.fallback_color
            && !is_valid_hex_color(color)
        {
            backdrop.fallback_color = None;
        }
        match backdrop.kind {
            PipackBackdropKind::LayeredParallax => {
                let parallax = backdrop.parallax.as_ref().ok_or_else(|| {
                    OreError::PackTransfer(PackTransferError::InvalidTheme {
                        reason: "layered_parallax backdrop requires `parallax` block".to_owned(),
                    })
                })?;
                if parallax.layers.len() < MIN_PIPACK_PARALLAX_LAYERS {
                    return Err(OreError::PackTransfer(PackTransferError::InvalidTheme {
                        reason: format!(
                            "layered_parallax requires at least {MIN_PIPACK_PARALLAX_LAYERS} layers"
                        ),
                    }));
                }
                for layer in &parallax.layers {
                    guard_pipack_asset_path(&layer.file, IMAGE_EXTS)?;
                }
            }
            PipackBackdropKind::Panorama => {
                if let Some(ref pano) = backdrop.panorama {
                    guard_relative_path(&pano.panorama_dir)?;
                }
            }
            PipackBackdropKind::StaticImage => {
                let static_img = backdrop.static_image.as_ref().ok_or_else(|| {
                    OreError::PackTransfer(PackTransferError::InvalidTheme {
                        reason: "static_image backdrop requires `staticImage` block".to_owned(),
                    })
                })?;
                guard_pipack_asset_path(&static_img.image_file, IMAGE_EXTS)?;
            }
        }
    }

    if let Some(ref hero) = theme.hero {
        guard_pipack_asset_path(&hero.logo_file, IMAGE_EXTS)?;
        if let Some(ref compact) = hero.compact_logo_file {
            guard_pipack_asset_path(compact, IMAGE_EXTS)?;
        }
    }

    if let Some(ref mut layout) = theme.home_layout {
        layout.links.retain(|item| is_safe_https_url(&item.url));
        layout.links.truncate(MAX_PIPACK_HOME_LINKS);
        if let Some(ref notes) = layout.notes_doc {
            match notes {
                PipackLocalizedString::Plain(p) => {
                    guard_pipack_asset_path(p, DOC_EXTS)?;
                }
                PipackLocalizedString::ByLocale(map) => {
                    for p in map.values() {
                        guard_pipack_asset_path(p, DOC_EXTS)?;
                    }
                }
            }
        }
    }

    if let Some(ref audio) = theme.audio {
        guard_pipack_asset_path(&audio.bgm_file, AUDIO_EXTS)?;
    }

    Ok(theme)
}

/// Builds a compact UI preview summary from a validated [`PipackThemeManifest`].
pub fn summarize_pipack_theme(theme: &PipackThemeManifest) -> PipackThemePreviewSummary {
    let (backdrop_kind, parallax_layer_count) = match theme.backdrop.as_ref() {
        Some(bd) => {
            let count = bd
                .parallax
                .as_ref()
                .map(|p| p.layers.len() as u32)
                .unwrap_or(0);
            (Some(bd.kind), count)
        }
        None => (None, 0),
    };
    PipackThemePreviewSummary {
        theme_id: theme.theme_id.clone(),
        backdrop_kind,
        parallax_layer_count,
        has_hero_logo: theme.hero.is_some(),
        home_layout_preset: theme.home_layout.as_ref().map(|l| l.preset),
        has_notes_doc: theme
            .home_layout
            .as_ref()
            .and_then(|l| l.notes_doc.as_ref())
            .is_some(),
        has_bgm_audio: theme.audio.is_some(),
    }
}

/// Resolves `(ModLoaderKind, Option<String>)` from `.pipack` / `.mrpack` `dependencies` map.
pub fn resolve_loader_from_deps(
    dependencies: &HashMap<String, String>,
) -> (ModLoaderKind, Option<String>) {
    const PRIORITY: &[(&str, ModLoaderKind)] = &[
        ("neoforge", ModLoaderKind::NeoForge),
        ("fabric-loader", ModLoaderKind::Fabric),
        ("forge", ModLoaderKind::Forge),
        ("quilt-loader", ModLoaderKind::Quilt),
    ];
    for (key, kind) in PRIORITY {
        if let Some(ver) = dependencies
            .get(*key)
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
        {
            return (*kind, Some(ver));
        }
    }
    (ModLoaderKind::Vanilla, None)
}

/// Converts `(ModLoaderKind, Option<&str>)` back to a standard `dependencies` key/value pair.
pub fn loader_to_dep_pair(
    kind: ModLoaderKind,
    version: Option<&str>,
) -> Option<(&'static str, String)> {
    let ver = version.map(str::trim).filter(|s| !s.is_empty())?;
    let key = match kind {
        ModLoaderKind::NeoForge => "neoforge",
        ModLoaderKind::Fabric => "fabric-loader",
        ModLoaderKind::Forge => "forge",
        ModLoaderKind::Quilt => "quilt-loader",
        ModLoaderKind::Vanilla => return None,
    };
    Some((key, ver.to_owned()))
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_pipack_index_and_validates_theme_security() {
        let spec = PortablePackSpec {
            name: "Winter Frontier".to_owned(),
            version: "1.2.0".to_owned(),
            summary: Some("Arctic pack".to_owned()),
            authors: vec!["OreTeam".to_owned()],
            edition: GameEdition::Java,
            game_version: "1.21.1".to_owned(),
            loader_kind: ModLoaderKind::NeoForge,
            loader_version: Some("21.1.148".to_owned()),
            edition_hints: Some(EditionInstanceConfig::Java(JavaInstanceConfig {
                memory_max_mb: Some(6144),
                memory_min_mb: Some(4096),
                ..JavaInstanceConfig::default()
            })),
            remote_files: vec![PortableRemoteFile {
                relative_path: "mods/sodium.jar".into(),
                downloads: vec!["https://cdn.modrinth.com/sodium.jar".to_owned()],
                file_size: 4096,
                sha1: Some("aaaa".to_owned()),
                sha512: Some("bbbb".to_owned()),
                curseforge: Some(PortableCurseForgeRef {
                    project_id: 394468,
                    file_id: 6123456,
                }),
                required: true,
            }],
            override_entries: Vec::new(),
            pipack_theme: None,
            pipack_assets: Vec::new(),
        };

        let json = serialize_pipack_index_json(&spec).expect("serialize");
        let parsed = parse_pipack_index_json(&json).expect("parse");
        assert_eq!(parsed.name, "Winter Frontier");
        assert_eq!(parsed.game_version, "1.21.1");
        assert_eq!(parsed.loader_kind, ModLoaderKind::NeoForge);
        assert_eq!(parsed.loader_version.as_deref(), Some("21.1.148"));
        assert_eq!(parsed.remote_files.len(), 1);

        let unsafe_theme = r#"{
            "schemaVersion": 1,
            "hero": { "logoFile": "../escape.png" }
        }"#;
        assert!(parse_and_validate_pipack_theme(unsafe_theme).is_err());

        let valid_theme = r#"{
            "schemaVersion": 1,
            "backdrop": {
                "kind": "layered_parallax",
                "scrimStrength": 0.45,
                "parallax": {
                    "layers": [
                        { "id": "sky", "file": "backdrop/layers/1.webp", "depth": 0.1 },
                        { "id": "fg", "file": "backdrop/layers/2.webp", "depth": 0.9 }
                    ]
                }
            },
            "hero": { "logoFile": "hero/logo.png" },
            "homeLayout": {
                "preset": "editorial_left",
                "links": [
                    { "label": "Wiki", "url": "https://example.org/wiki" },
                    { "label": "Bad", "url": "javascript:alert(1)" }
                ]
            }
        }"#;
        let theme = parse_and_validate_pipack_theme(valid_theme).expect("valid theme");
        let links = &theme.home_layout.as_ref().expect("layout").links;
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].url, "https://example.org/wiki");
    }
}
