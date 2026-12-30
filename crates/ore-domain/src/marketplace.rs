//! Pure domain models for content marketplace discovery, project details,
//! version resolution, and instance content installation (**L0**, zero IO).

use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{DownloadError, Instance, OreError, OreResult};

/// Semantic content category browsable in the marketplace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MarketContentKind {
    /// Minecraft mod (`.jar`, installed into `mods/`).
    #[default]
    Mod,
    /// Shader pack (`.zip`, installed into `shaderpacks/`).
    Shader,
    /// Resource / texture pack (`.zip`, installed into `resourcepacks/`).
    ResourcePack,
    /// Modpack bundle (`.mrpack`, stored under `modpacks/`).
    Modpack,
}

impl MarketContentKind {
    /// Returns the canonical lowercase identifier used across ports and DTOs.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Mod => "mod",
            Self::Shader => "shader",
            Self::ResourcePack => "resourcepack",
            Self::Modpack => "modpack",
        }
    }

    /// Parses a UI or protocol content kind identifier.
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "mod" | "mods" => Some(Self::Mod),
            "shader" | "shaders" => Some(Self::Shader),
            "resourcepack" | "resourcepacks" | "resource_pack" => Some(Self::ResourcePack),
            "modpack" | "modpacks" => Some(Self::Modpack),
            _ => None,
        }
    }
}

/// Sort index for marketplace search queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MarketSortOrder {
    /// Sort by total download count descending.
    #[default]
    Downloads,
    /// Sort by most recently updated version descending.
    Updated,
    /// Sort by relevance score (best match for text queries).
    Relevance,
    /// Sort by follower / bookmark count descending.
    Follows,
    /// Sort by initial publication date descending.
    Newest,
}

impl MarketSortOrder {
    /// Returns the canonical lowercase sort identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Downloads => "downloads",
            Self::Updated => "updated",
            Self::Relevance => "relevance",
            Self::Follows => "follows",
            Self::Newest => "newest",
        }
    }

    /// Parses a UI sort identifier into a [`MarketSortOrder`].
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "downloads" => Some(Self::Downloads),
            "updated" => Some(Self::Updated),
            "relevance" => Some(Self::Relevance),
            "follows" => Some(Self::Follows),
            "newest" => Some(Self::Newest),
            _ => None,
        }
    }
}

/// Runtime environment classification derived from client/server compatibility flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MarketEnvironment {
    /// Runs on the Minecraft client only.
    Client,
    /// Runs on dedicated servers only.
    Server,
    /// Runs on both client and dedicated server.
    #[default]
    Both,
}

impl MarketEnvironment {
    /// Returns the canonical lowercase identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Client => "client",
            Self::Server => "server",
            Self::Both => "both",
        }
    }

    /// Computes environment classification from upstream `client_side` / `server_side` strings.
    pub fn from_sides(client_side: &str, server_side: &str) -> Self {
        let client_ok = !client_side.eq_ignore_ascii_case("unsupported");
        let server_ok = !server_side.eq_ignore_ascii_case("unsupported");
        match (client_ok, server_ok) {
            (true, false) => Self::Client,
            (false, true) => Self::Server,
            _ => Self::Both,
        }
    }
}

/// Dynamic content category tag fetched from a marketplace provider, decoupled from
/// provider-specific IDs via a platform-agnostic `canonical_key` for i18n localization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketCategory {
    /// Provider-native filter value sent back on search requests
    /// (e.g. Modrinth slug `"optimization"` or CurseForge numeric ID `"412"`).
    pub provider_id: String,
    /// Platform-agnostic canonical i18n key under `market.categories.<canonical_key>`
    /// shared across Modrinth, CurseForge, and future content platforms.
    pub canonical_key: String,
    /// Content kind this category applies to (`mod`, `shader`, `resourcepack`, `modpack`).
    pub kind: MarketContentKind,
    /// Upstream grouping header (e.g. `"categories"`, `"features"`, `"resolutions"`).
    pub group: String,
    /// Readable fallback label when the active UI locale has no translation entry.
    pub fallback_label: String,
}

/// Normalizes an upstream category slug (from Modrinth, CurseForge, or custom mirrors)
/// into a shared lowercase `snake_case` canonical i18n key.
pub fn canonicalize_category_key(raw: &str) -> String {
    let normalized: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| match c {
            'a'..='z' | '0'..='9' => c,
            _ => '_',
        })
        .collect();
    let collapsed = normalized
        .split('_')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("_");

    // Cross-platform alias convergence (exact synonyms only, keeping distinct subcategories separate).
    match collapsed.as_str() {
        "world_gen" => "worldgen".to_owned(),
        "biomes" => "world_biomes".to_owned(),
        "structures" => "world_structures".to_owned(),
        "dimensions" => "world_dimensions".to_owned(),
        "world_mobs" => "mobs".to_owned(),
        "mc_food" => "food".to_owned(),
        "mc_miscellaneous" => "miscellaneous".to_owned(),
        "map_and_information" => "map_information".to_owned(),
        "api_and_library" | "library_api" => "library".to_owned(),
        "cosmetic" | "aesthetic" => "decoration".to_owned(),
        "armor_weapons_tools" | "armor_tools_and_weapons" => "equipment".to_owned(),
        "adventure_rpg" | "adventure_and_rpg" => "adventure".to_owned(),
        "tech" => "technology".to_owned(),
        "energy" => "technology_energy".to_owned(),
        "automation" => "technology_automation".to_owned(),
        "performance" => "optimization".to_owned(),
        "mini_game" => "minigame".to_owned(),
        "combat_pvp" => "combat".to_owned(),
        "small_light" => "lightweight".to_owned(),
        "vanilla" => "vanilla_like".to_owned(),
        "photo_realistic" => "realistic".to_owned(),
        "mod_support" => "modded".to_owned(),
        "font_packs" => "fonts".to_owned(),
        "sixteen_x" => "16x".to_owned(),
        "thirty_two_x" => "32x".to_owned(),
        "sixty_four_x" => "64x".to_owned(),
        "one_twenty_eight_x" => "128x".to_owned(),
        "two_fifty_six_x" => "256x".to_owned(),
        "five_twelve_x_and_beyond" => "512x".to_owned(),
        _ => collapsed,
    }
}

/// Generates a readable title-cased fallback label from an upstream slug or name.
pub fn humanize_category_label(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    // Preserve resolution/numeric tokens such as `16x`, `32x`, `512x+`, `8x-`.
    if trimmed.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return trimmed.to_owned();
    }
    trimmed
        .split(['-', '_', ' '])
        .filter(|part| !part.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => {
                    let mut s = first.to_uppercase().to_string();
                    s.push_str(&chars.as_str().to_ascii_lowercase());
                    s
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Structured search request passed to a [`ore_ports::MarketplaceProvider`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketSearchQuery {
    /// Optional free-text search string.
    pub query: String,
    /// Target content category (`mod`, `shader`, `resourcepack`, `modpack`).
    pub kind: MarketContentKind,
    /// Optional mod loader slug filter (`fabric`, `neoforge`, `forge`, `quilt`).
    pub loader: Option<String>,
    /// Optional Minecraft release version filter (e.g. `"1.21.4"`).
    pub game_version: Option<String>,
    /// Optional category slug filter (e.g. `"optimization"`, `"utility"`).
    pub category: Option<String>,
    /// Sort order.
    pub sort: MarketSortOrder,
    /// Zero-based pagination offset.
    pub offset: u32,
    /// Maximum number of hits to return (clamped to provider limits, typically `1..=100`).
    pub limit: u32,
}

impl Default for MarketSearchQuery {
    fn default() -> Self {
        Self {
            query: String::new(),
            kind: MarketContentKind::Mod,
            loader: None,
            game_version: None,
            category: None,
            sort: MarketSortOrder::Downloads,
            offset: 0,
            limit: 20,
        }
    }
}

/// Compact marketplace project card returned by search or batch lookups.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketProjectSummary {
    /// Provider project identifier (e.g. Modrinth project ID `"AANobbMI"`).
    pub id: String,
    /// Human-readable URL slug (e.g. `"sodium"`).
    pub slug: String,
    /// Display title.
    pub title: String,
    /// One-line summary description.
    pub description: String,
    /// Primary author / team handle.
    pub author: String,
    /// Optional remote icon URL.
    pub icon_url: Option<String>,
    /// Content kind (`mod`, `shader`, `resourcepack`, `modpack`).
    pub kind: MarketContentKind,
    /// Non-loader category slugs (e.g. `["optimization"]`).
    pub categories: Vec<String>,
    /// Supported mod loader slugs (e.g. `["fabric", "neoforge"]`).
    pub loaders: Vec<String>,
    /// Supported Minecraft game versions.
    pub game_versions: Vec<String>,
    /// Client/server runtime environment classification.
    pub environment: MarketEnvironment,
    /// Cumulative download counter.
    pub downloads: u64,
    /// Follower / bookmark counter.
    pub follows: u64,
    /// ISO-8601 timestamp of the latest update.
    pub date_modified: String,
}

/// Paginated marketplace search response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketSearchResult {
    /// Matching project summaries in requested sort order.
    pub hits: Vec<MarketProjectSummary>,
    /// Applied pagination offset.
    pub offset: u32,
    /// Applied page size limit.
    pub limit: u32,
    /// Total matching project count reported by upstream.
    pub total_hits: u32,
}

/// Optional gallery image attached to a marketplace project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketGalleryImage {
    /// Full-resolution image URL.
    pub url: String,
    /// Optional human-readable caption title.
    pub title: Option<String>,
    /// Optional caption description.
    pub description: Option<String>,
    /// Whether this image is marked as the featured banner.
    pub featured: bool,
}

/// Full marketplace project detail returned when opening a project subpage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketProjectDetail {
    /// Provider project identifier.
    pub id: String,
    /// Human-readable URL slug.
    pub slug: String,
    /// Display title.
    pub title: String,
    /// Concise summary sentence.
    pub description: String,
    /// Full Markdown body text from upstream.
    pub body: String,
    /// Primary author / owner handle.
    pub author: String,
    /// Optional remote icon URL.
    pub icon_url: Option<String>,
    /// Content kind.
    pub kind: MarketContentKind,
    /// Non-loader category slugs.
    pub categories: Vec<String>,
    /// Supported mod loader slugs.
    pub loaders: Vec<String>,
    /// Supported Minecraft game versions (newest first).
    pub game_versions: Vec<String>,
    /// Client/server runtime environment classification.
    pub environment: MarketEnvironment,
    /// Cumulative download counter.
    pub downloads: u64,
    /// Follower / bookmark counter.
    pub follows: u64,
    /// ISO-8601 timestamp of latest update.
    pub updated_at: String,
    /// ISO-8601 timestamp of initial publication.
    pub published_at: String,
    /// Optional SPDX license identifier (e.g. `"LGPL-3.0-only"`).
    pub license_id: Option<String>,
    /// Optional source repository URL.
    pub source_url: Option<String>,
    /// Optional issue tracker URL.
    pub issues_url: Option<String>,
    /// Optional wiki URL.
    pub wiki_url: Option<String>,
    /// Gallery screenshots.
    pub gallery: Vec<MarketGalleryImage>,
}

/// Semantic relationship between a version and one of its dependencies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarketDependencyKind {
    /// Mandatory dependency required at runtime.
    Required,
    /// Optional integration or enhancement.
    Optional,
    /// Known conflicting project.
    Incompatible,
    /// Already bundled inside the artifact JAR.
    Embedded,
}

impl MarketDependencyKind {
    /// Returns the canonical lowercase identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Required => "required",
            Self::Optional => "optional",
            Self::Incompatible => "incompatible",
            Self::Embedded => "embedded",
        }
    }

    /// Parses an upstream dependency type string.
    pub fn parse_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "required" => Self::Required,
            "optional" => Self::Optional,
            "incompatible" => Self::Incompatible,
            "embedded" => Self::Embedded,
            _ => Self::Optional,
        }
    }
}

/// Dependency entry declared by a specific marketplace version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketVersionDependency {
    /// Referenced upstream project ID (when available).
    pub project_id: Option<String>,
    /// Referenced exact version ID (when pinned).
    pub version_id: Option<String>,
    /// Relationship type.
    pub dependency_type: MarketDependencyKind,
    /// Optional filename hint.
    pub file_name: Option<String>,
    /// Resolved human-readable project title (hydrated via batch lookup).
    pub project_title: Option<String>,
}

/// Downloadable file artifact inside a marketplace version release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketVersionFile {
    /// Direct CDN download URL (may be empty when upstream disables third-party distribution).
    pub url: String,
    /// Safe target filename (e.g. `"sodium-fabric-0.6.9+mc1.21.4.jar"`).
    pub filename: String,
    /// Whether this file is the primary artifact to install.
    pub primary: bool,
    /// File byte size.
    pub size: u64,
    /// Optional SHA-1 hex digest.
    pub sha1: Option<String>,
    /// Optional SHA-512 hex digest.
    pub sha512: Option<String>,
    /// Optional official webpage download URL shown when third-party distribution is restricted
    /// (e.g. CurseForge `allowModDistribution == false` with `downloadUrl == null`).
    #[serde(default)]
    pub fallback_webpage_url: Option<String>,
}

/// Specific published version of a marketplace project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketProjectVersion {
    /// Provider version identifier.
    pub id: String,
    /// Parent project identifier.
    pub project_id: String,
    /// Human-readable release name.
    pub name: String,
    /// Semantic / upstream version number string.
    pub version_number: String,
    /// Release channel (`"release"`, `"beta"`, `"alpha"`).
    pub version_type: String,
    /// ISO-8601 publication timestamp.
    pub date_published: String,
    /// Download counter for this version.
    pub downloads: u64,
    /// Loaders supported by this version.
    pub loaders: Vec<String>,
    /// Minecraft versions supported by this version.
    pub game_versions: Vec<String>,
    /// Associated downloadable artifacts.
    pub files: Vec<MarketVersionFile>,
    /// Declared dependencies.
    pub dependencies: Vec<MarketVersionDependency>,
}

/// Recorded metadata for a marketplace content artifact installed into an instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledModRecord {
    /// Target instance UUID.
    pub instance_id: Uuid,
    /// Upstream content provider identifier (e.g. `"modrinth"`).
    pub provider: String,
    /// Upstream project ID.
    pub project_id: String,
    /// Upstream project slug.
    pub project_slug: String,
    /// Human-readable project display title.
    pub project_title: String,
    /// Content kind (`mod`, `shader`, `resourcepack`, `modpack`).
    pub content_kind: MarketContentKind,
    /// Installed upstream version ID.
    pub version_id: String,
    /// Installed upstream version number string.
    pub version_number: String,
    /// Filename on disk (e.g. `"sodium-0.6.9.jar"` or `"...jar.disabled"`).
    pub file_name: String,
    /// Optional lowercase hex SHA-1 digest.
    pub file_sha1: Option<String>,
    /// Optional lowercase hex SHA-512 digest.
    pub file_sha512: Option<String>,
    /// `true` when installed automatically as a required dependency of another mod.
    pub installed_as_dep: bool,
    /// ISO-8601 UTC installation timestamp.
    pub installed_at: String,
}

/// Directed dependency edge persisted in SQLite for instance mod management.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledModDependencyEdge {
    /// Target instance UUID.
    pub instance_id: Uuid,
    /// Upstream provider identifier (e.g. `"modrinth"`).
    pub provider: String,
    /// Dependent project ID (the mod that requires the dependency).
    pub project_id: String,
    /// Upstream project ID of the required/optional dependency.
    pub dep_project_id: String,
    /// Optional pinned version ID of the dependency.
    pub dep_version_id: Option<String>,
    /// Human-readable dependency title (for mod manager UI).
    pub dep_project_title: Option<String>,
    /// Downloaded filename of the dependency if resolved and installed.
    pub dep_file_name: Option<String>,
    /// Dependency relationship kind (`required`, `optional`, `incompatible`, `embedded`).
    pub dependency_type: MarketDependencyKind,
}

/// Result returned when enqueuing a marketplace installation into a local instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketInstallOutcome {
    /// Background task UUID registered in `TaskService`.
    pub task_id: Uuid,
    /// Installed project ID.
    pub project_id: String,
    /// Installed project title.
    pub project_title: String,
    /// Selected version ID.
    pub version_id: String,
    /// Selected version number string.
    pub version_number: String,
    /// Target instance UUID.
    pub instance_id: Uuid,
    /// Target instance display name.
    pub instance_name: String,
    /// Target filenames scheduled for download into the instance folder.
    pub installed_files: Vec<String>,
    /// Number of required dependency artifacts additionally resolved and enqueued.
    pub resolved_dependencies: u32,
    /// Human-readable titles of resolved required dependencies (empty when no dependencies).
    pub resolved_dependency_names: Vec<String>,
}

/// Result returned when creating a brand-new Minecraft instance from a marketplace modpack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModpackInstallOutcome {
    /// Background task UUID registered in `TaskService` for override extraction & mod downloads.
    pub task_id: Uuid,
    /// Newly created instance hydrated with exact game version & mod loader from the pack manifest.
    pub instance: Instance,
    /// Upstream modpack project ID.
    pub project_id: String,
    /// Upstream modpack display title.
    pub project_title: String,
    /// Installed upstream version ID.
    pub version_id: String,
    /// Installed upstream version number string.
    pub version_number: String,
    /// Number of client files queued for download from the modpack manifest.
    pub total_files: u32,
}

/// Selects the best compatible version from `versions` for the given `loader` and `game_version`.
///
/// Priority order:
/// 1. Exact `loader` match (when `require_loader` is `true`) + exact `game_version` match;
/// 2. Release channel priority (`release` > `beta` > `alpha`);
/// 3. Most recent `date_published` (lexicographical ISO-8601 descending).
pub fn select_best_version<'a>(
    versions: &'a [MarketProjectVersion],
    loader: Option<&str>,
    game_version: Option<&str>,
    require_loader: bool,
) -> Option<&'a MarketProjectVersion> {
    let want_loader = loader
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let want_mc = game_version.map(str::trim).filter(|s| !s.is_empty());

    let mut candidates: Vec<&MarketProjectVersion> = versions
        .iter()
        .filter(|v| !v.files.is_empty())
        .filter(|v| {
            if !require_loader {
                return true;
            }
            match want_loader.as_deref() {
                Some(wl) => v.loaders.iter().any(|l| l.eq_ignore_ascii_case(wl)),
                None => true,
            }
        })
        .collect();

    if candidates.is_empty() {
        return None;
    }

    candidates.sort_by(|a, b| {
        let a_mc = want_mc
            .map(|mc| a.game_versions.iter().any(|gv| gv == mc))
            .unwrap_or(true);
        let b_mc = want_mc
            .map(|mc| b.game_versions.iter().any(|gv| gv == mc))
            .unwrap_or(true);
        let a_ch = channel_rank(&a.version_type);
        let b_ch = channel_rank(&b.version_type);
        b_mc.cmp(&a_mc)
            .then_with(|| b_ch.cmp(&a_ch))
            .then_with(|| b.date_published.cmp(&a.date_published))
    });

    candidates.first().copied()
}

fn channel_rank(version_type: &str) -> u8 {
    match version_type.trim().to_ascii_lowercase().as_str() {
        "release" => 3,
        "beta" => 2,
        "alpha" => 1,
        _ => 0,
    }
}

/// Selects the primary downloadable artifact from a version's file list.
pub fn select_primary_file(version: &MarketProjectVersion) -> Option<&MarketVersionFile> {
    version
        .files
        .iter()
        .find(|f| f.primary)
        .or_else(|| version.files.first())
}

/// Validates that an upstream artifact filename is a single safe path segment with zero
/// directory traversal characters (`/` / `\` / `..`).
pub fn validate_artifact_filename(filename: &str) -> OreResult<String> {
    let trimmed = filename.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.starts_with('.')
    {
        return Err(OreError::Validation(format!(
            "Upstream returned an unsafe artifact filename: {filename}"
        )));
    }
    Ok(trimmed.to_owned())
}

/// Validates and normalizes a relative path inside a modpack archive or manifest,
/// rejecting absolute paths, drive prefixes, and `..` parent directory traversals.
pub fn sanitize_relative_path(raw: &str) -> OreResult<PathBuf> {
    let normalized = raw.trim().replace('\\', "/");
    if normalized.is_empty() {
        return Err(OreError::Validation(
            "Modpack contains an empty file path.".to_owned(),
        ));
    }
    let mut out = PathBuf::new();
    for comp in Path::new(&normalized).components() {
        match comp {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(OreError::Download(DownloadError::ArchiveExtraction {
                    path: PathBuf::from(raw),
                    message: "Modpack contains unsafe path traversal components; write rejected."
                        .to_owned(),
                }));
            }
        }
    }
    if out.as_os_str().is_empty() {
        return Err(OreError::Validation(format!(
            "Modpack contains an invalid path: {raw}"
        )));
    }
    Ok(out)
}

const CF_MURMUR2_M: u32 = 0x5bd1_e995;
const CF_MURMUR2_R: u32 = 24;
const CF_MURMUR2_SEED: u32 = 1;

/// Returns `true` for ASCII whitespace bytes ignored by CurseForge's Murmur2 fingerprint algorithm
/// (`\t` = 9, `\n` = 10, `\r` = 13, `' '` = 32).
#[inline]
pub const fn is_curseforge_whitespace(byte: u8) -> bool {
    matches!(byte, 9 | 10 | 13 | 32)
}

/// Counts non-whitespace bytes in `chunk` for CurseForge Murmur2 pre-pass length computation.
pub fn count_curseforge_normalized_bytes(chunk: &[u8]) -> u32 {
    let mut count = 0_u32;
    for &b in chunk {
        if !is_curseforge_whitespace(b) {
            count = count.wrapping_add(1);
        }
    }
    count
}

/// Streaming CurseForge Murmur2 (32-bit, seed `1`, whitespace-stripped) fingerprint hasher.
///
/// Requires knowing the total whitespace-stripped byte length upfront (standard Murmur2
/// initializes its state with `seed ^ normalized_len`).
#[derive(Debug, Clone)]
pub struct CurseForgeMurmur2Hasher {
    hash: u32,
    pending: [u8; 4],
    pending_len: usize,
}

impl CurseForgeMurmur2Hasher {
    /// Initializes a streaming hasher for a file with `normalized_len` non-whitespace bytes.
    pub const fn new(normalized_len: u32) -> Self {
        Self {
            hash: CF_MURMUR2_SEED ^ normalized_len,
            pending: [0; 4],
            pending_len: 0,
        }
    }

    /// Feeds raw file bytes into the hasher, automatically skipping CurseForge whitespace bytes.
    pub fn update(&mut self, bytes: &[u8]) {
        for &b in bytes {
            if is_curseforge_whitespace(b) {
                continue;
            }
            self.pending[self.pending_len] = b;
            self.pending_len += 1;
            if self.pending_len == 4 {
                let mut k = u32::from_le_bytes(self.pending);
                k = k.wrapping_mul(CF_MURMUR2_M);
                k ^= k >> CF_MURMUR2_R;
                k = k.wrapping_mul(CF_MURMUR2_M);
                self.hash = self.hash.wrapping_mul(CF_MURMUR2_M);
                self.hash ^= k;
                self.pending_len = 0;
            }
        }
    }

    /// Finalizes the streaming state and returns the unsigned 32-bit CurseForge fingerprint.
    pub fn finalize(self) -> u32 {
        let mut h = self.hash;
        match self.pending_len {
            3 => {
                h ^= (self.pending[2] as u32) << 16;
                h ^= (self.pending[1] as u32) << 8;
                h ^= self.pending[0] as u32;
                h = h.wrapping_mul(CF_MURMUR2_M);
            }
            2 => {
                h ^= (self.pending[1] as u32) << 8;
                h ^= self.pending[0] as u32;
                h = h.wrapping_mul(CF_MURMUR2_M);
            }
            1 => {
                h ^= self.pending[0] as u32;
                h = h.wrapping_mul(CF_MURMUR2_M);
            }
            _ => {}
        }
        h ^= h >> 13;
        h = h.wrapping_mul(CF_MURMUR2_M);
        h ^= h >> 15;
        h
    }
}

/// Computes the official CurseForge 32-bit Murmur2 fingerprint for an in-memory byte slice.
pub fn compute_curseforge_fingerprint(bytes: &[u8]) -> u32 {
    let norm_len = count_curseforge_normalized_bytes(bytes);
    let mut hasher = CurseForgeMurmur2Hasher::new(norm_len);
    hasher.update(bytes);
    hasher.finalize()
}

#[cfg(test)]
mod tests {
    use super::{
        CurseForgeMurmur2Hasher, MarketProjectVersion, MarketVersionFile,
        canonicalize_category_key, compute_curseforge_fingerprint,
        count_curseforge_normalized_bytes, humanize_category_label, sanitize_relative_path,
        select_best_version, validate_artifact_filename,
    };

    #[test]
    fn canonicalize_category_key_normalizes_cross_platform_aliases() {
        assert_eq!(canonicalize_category_key("worldgen"), "worldgen");
        assert_eq!(canonicalize_category_key("world-gen"), "worldgen");
        assert_eq!(canonicalize_category_key("World Gen"), "worldgen");
        assert_eq!(canonicalize_category_key("Biomes"), "world_biomes");
        assert_eq!(canonicalize_category_key("world-mobs"), "mobs");
        assert_eq!(canonicalize_category_key("mc-food"), "food");
        assert_eq!(canonicalize_category_key("adventure-rpg"), "adventure");
        assert_eq!(
            canonicalize_category_key("armor-weapons-tools"),
            "equipment"
        );
        assert_eq!(canonicalize_category_key("API and Library"), "library");
        assert_eq!(canonicalize_category_key("tech"), "technology");
        assert_eq!(canonicalize_category_key("small-light"), "lightweight");
        assert_eq!(canonicalize_category_key("combat-pvp"), "combat");
        assert_eq!(canonicalize_category_key("mini-game"), "minigame");
        assert_eq!(canonicalize_category_key("performance"), "optimization");
        assert_eq!(canonicalize_category_key("vanilla-like"), "vanilla_like");
        assert_eq!(canonicalize_category_key("vanilla"), "vanilla_like");
        assert_eq!(canonicalize_category_key("16x"), "16x");
        assert_eq!(canonicalize_category_key("sixteen-x"), "16x");
        assert_eq!(canonicalize_category_key("512x+"), "512x");
        assert_eq!(
            canonicalize_category_key("five-twelve-x-and-beyond"),
            "512x"
        );
    }

    #[test]
    fn humanize_category_label_preserves_resolutions_and_title_cases_slugs() {
        assert_eq!(humanize_category_label("vanilla-like"), "Vanilla Like");
        assert_eq!(humanize_category_label("game_mechanics"), "Game Mechanics");
        assert_eq!(humanize_category_label("16x"), "16x");
        assert_eq!(humanize_category_label("512x+"), "512x+");
        assert_eq!(humanize_category_label(""), "");
    }

    #[test]
    fn prefers_exact_mc_version_and_release_channel() {
        let make_ver = |id: &str, vtype: &str, date: &str, loaders: &[&str], gvs: &[&str]| {
            MarketProjectVersion {
                id: id.to_owned(),
                project_id: "p1".to_owned(),
                name: id.to_owned(),
                version_number: id.to_owned(),
                version_type: vtype.to_owned(),
                date_published: date.to_owned(),
                downloads: 100,
                loaders: loaders.iter().map(|s| (*s).to_owned()).collect(),
                game_versions: gvs.iter().map(|s| (*s).to_owned()).collect(),
                files: vec![MarketVersionFile {
                    url: "https://cdn.example.invalid/test.jar".to_owned(),
                    filename: format!("{id}.jar"),
                    primary: true,
                    size: 1024,
                    sha1: None,
                    sha512: None,
                    fallback_webpage_url: None,
                }],
                dependencies: Vec::new(),
            }
        };

        let versions = vec![
            make_ver(
                "v-beta",
                "beta",
                "2026-02-01T00:00:00Z",
                &["fabric"],
                &["1.21.4"],
            ),
            make_ver(
                "v-rel-old",
                "release",
                "2025-12-01T00:00:00Z",
                &["fabric"],
                &["1.21.4"],
            ),
            make_ver(
                "v-rel-new",
                "release",
                "2026-01-15T00:00:00Z",
                &["fabric"],
                &["1.21.4"],
            ),
            make_ver(
                "v-forge",
                "release",
                "2026-03-01T00:00:00Z",
                &["forge"],
                &["1.21.4"],
            ),
        ];

        let chosen = select_best_version(&versions, Some("fabric"), Some("1.21.4"), true);
        assert_eq!(chosen.map(|v| v.id.as_str()), Some("v-rel-new"));
    }

    #[test]
    fn rejects_unsafe_artifact_and_relative_paths() {
        assert!(validate_artifact_filename("../evil.jar").is_err());
        assert!(validate_artifact_filename("sub/mod.jar").is_err());
        assert!(validate_artifact_filename(".hidden.jar").is_err());
        assert_eq!(
            validate_artifact_filename("sodium-0.6.9.jar")
                .ok()
                .as_deref(),
            Some("sodium-0.6.9.jar")
        );
        assert!(sanitize_relative_path("../escape.jar").is_err());
        assert!(sanitize_relative_path("mods/../../evil.jar").is_err());
        assert!(sanitize_relative_path("/etc/passwd").is_err());
        assert!(sanitize_relative_path("config/options.txt").is_ok());
    }

    #[test]
    fn computes_curseforge_murmur2_fingerprint_ignoring_whitespace_consistently() {
        // Murmur2 (seed=1, len=0): (1 * 0x5bd1e995) ^ ((1 * 0x5bd1e995) >> 15) = 1540447798.
        assert_eq!(compute_curseforge_fingerprint(b""), 1_540_447_798);
        let compact = b"hello_curseforge_12345";
        let spaced = b" h e\tl\nl\ro _ curseforge _ 12345 \r\n";
        let fp_compact = compute_curseforge_fingerprint(compact);
        let fp_spaced = compute_curseforge_fingerprint(spaced);
        assert_eq!(fp_compact, fp_spaced);

        // Streaming chunked update must match single-slice computation identically.
        let norm_len = count_curseforge_normalized_bytes(spaced);
        let mut streaming = CurseForgeMurmur2Hasher::new(norm_len);
        for chunk in spaced.chunks(3) {
            streaming.update(chunk);
        }
        assert_eq!(streaming.finalize(), fp_compact);
    }
}
