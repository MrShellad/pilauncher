//! Type-safe `JsObject` DTOs for `market`.

use nsh_core::prelude::*;
use ore_domain::{
    MarketCategory, MarketGalleryImage, MarketInstallOutcome, MarketProjectDetail,
    MarketProjectSummary, MarketProjectVersion, MarketSearchResult, MarketVersionDependency,
    ModpackInstallOutcome,
};

use super::InstanceDto;

/// Input parameters for searching the live marketplace from TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MarketSearchInputDto {
    /// Optional content platform provider ID (e.g. `"modrinth"`, `"curseforge"`).
    pub provider: Option<String>,
    /// Free-text search query (optional).
    pub query: Option<String>,
    /// Content category (`"mod"`, `"shader"`, `"resourcepack"`, `"modpack"`).
    pub kind: String,
    /// Optional loader slug filter (`"fabric"`, `"neoforge"`, `"forge"`, `"quilt"`).
    pub loader: Option<String>,
    /// Optional Minecraft release version filter (e.g. `"1.21.4"`).
    pub game_version: Option<String>,
    /// Optional provider-native category filter value (`MarketCategoryDto.providerId`).
    pub category: Option<String>,
    /// Sort index (`"downloads"`, `"updated"`, `"relevance"`, `"follows"`, `"newest"`).
    pub sort: Option<String>,
    /// Pagination offset (defaults to `0`).
    pub offset: Option<u32>,
    /// Page size limit (defaults to `20`).
    pub limit: Option<u32>,
}

/// Dynamic category entry fetched from the active marketplace platform.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MarketCategoryDto {
    /// Provider-native filter value sent back on search requests.
    pub provider_id: String,
    /// Platform-agnostic canonical i18n key under `market.categories.<canonicalKey>`.
    pub canonical_key: String,
    /// Content kind (`"mod"`, `"shader"`, `"resourcepack"`, `"modpack"`).
    pub kind: String,
    /// Upstream grouping header (e.g. `"categories"`, `"features"`, `"resolutions"`).
    pub group: String,
    /// Readable fallback label when the active locale lacks a translation entry.
    pub fallback_label: String,
}

impl From<&MarketCategory> for MarketCategoryDto {
    fn from(value: &MarketCategory) -> Self {
        Self {
            provider_id: value.provider_id.clone(),
            canonical_key: value.canonical_key.clone(),
            kind: value.kind.as_str().to_owned(),
            group: value.group.clone(),
            fallback_label: value.fallback_label.clone(),
        }
    }
}

/// Compact marketplace project summary exposed to TSX list rows.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MarketProjectSummaryDto {
    /// Upstream project ID.
    pub id: String,
    /// URL slug.
    pub slug: String,
    /// Display title.
    pub title: String,
    /// Concise summary sentence.
    pub description: String,
    /// Author / owner handle.
    pub author: String,
    /// Optional remote icon URL.
    pub icon_url: Option<String>,
    /// Content kind (`"mod"`, `"shader"`, `"resourcepack"`, `"modpack"`).
    pub kind: String,
    /// Non-loader category slugs.
    pub categories: Vec<String>,
    /// Supported mod loader slugs (`"fabric"`, `"neoforge"`, `"forge"`, `"quilt"`).
    pub loaders: Vec<String>,
    /// Supported Minecraft versions (newest first).
    pub game_versions: Vec<String>,
    /// Environment classification (`"client"`, `"server"`, `"both"`).
    pub environment: String,
    /// Total download count.
    pub downloads: u64,
    /// Follower / bookmark count.
    pub follows: u64,
    /// ISO-8601 latest modification timestamp.
    pub date_modified: String,
}

impl From<&MarketProjectSummary> for MarketProjectSummaryDto {
    fn from(value: &MarketProjectSummary) -> Self {
        Self {
            id: value.id.clone(),
            slug: value.slug.clone(),
            title: value.title.clone(),
            description: value.description.clone(),
            author: value.author.clone(),
            icon_url: value.icon_url.clone(),
            kind: value.kind.as_str().to_owned(),
            categories: value.categories.clone(),
            loaders: value.loaders.clone(),
            game_versions: value.game_versions.clone(),
            environment: value.environment.as_str().to_owned(),
            downloads: value.downloads,
            follows: value.follows,
            date_modified: value.date_modified.clone(),
        }
    }
}

/// Paginated marketplace search response exposed to TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MarketSearchResultDto {
    /// Matching project summaries.
    pub hits: Vec<MarketProjectSummaryDto>,
    /// Applied offset.
    pub offset: u32,
    /// Applied limit.
    pub limit: u32,
    /// Total upstream hit count.
    pub total_hits: u32,
}

impl From<&MarketSearchResult> for MarketSearchResultDto {
    fn from(value: &MarketSearchResult) -> Self {
        Self {
            hits: value
                .hits
                .iter()
                .map(MarketProjectSummaryDto::from)
                .collect(),
            offset: value.offset,
            limit: value.limit,
            total_hits: value.total_hits,
        }
    }
}

/// Gallery screenshot entry inside a marketplace project detail response.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MarketGalleryImageDto {
    /// Image URL.
    pub url: String,
    /// Optional title.
    pub title: Option<String>,
    /// Optional caption.
    pub description: Option<String>,
    /// Whether marked as featured.
    pub featured: bool,
}

impl From<&MarketGalleryImage> for MarketGalleryImageDto {
    fn from(value: &MarketGalleryImage) -> Self {
        Self {
            url: value.url.clone(),
            title: value.title.clone(),
            description: value.description.clone(),
            featured: value.featured,
        }
    }
}

/// Dependency entry attached to a marketplace version.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MarketVersionDependencyDto {
    /// Upstream dependency project ID.
    pub project_id: Option<String>,
    /// Optional pinned version ID.
    pub version_id: Option<String>,
    /// Relationship (`"required"`, `"optional"`, `"incompatible"`, `"embedded"`).
    pub dependency_type: String,
    /// Optional resolved human-readable project title.
    pub project_title: Option<String>,
}

impl From<&MarketVersionDependency> for MarketVersionDependencyDto {
    fn from(value: &MarketVersionDependency) -> Self {
        Self {
            project_id: value.project_id.clone(),
            version_id: value.version_id.clone(),
            dependency_type: value.dependency_type.as_str().to_owned(),
            project_title: value.project_title.clone(),
        }
    }
}

/// Published version entry exposed on the marketplace detail subpage.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MarketProjectVersionDto {
    /// Upstream version ID.
    pub id: String,
    /// Parent project ID.
    pub project_id: String,
    /// Display release name.
    pub name: String,
    /// Version number string.
    pub version_number: String,
    /// Channel (`"release"`, `"beta"`, `"alpha"`).
    pub version_type: String,
    /// ISO-8601 publication date.
    pub date_published: String,
    /// Version download count.
    pub downloads: u64,
    /// Supported loaders.
    pub loaders: Vec<String>,
    /// Supported Minecraft game versions.
    pub game_versions: Vec<String>,
    /// Primary artifact filename (empty if no file attached).
    pub primary_file_name: String,
    /// Primary artifact size in bytes.
    pub primary_file_size: u64,
    /// `true` when the author restricted third-party direct downloads (e.g. CurseForge `downloadUrl == null`).
    pub primary_file_restricted: bool,
    /// Optional official webpage download URL when `primary_file_restricted` is `true`.
    pub fallback_webpage_url: Option<String>,
    /// Declared dependencies.
    pub dependencies: Vec<MarketVersionDependencyDto>,
}

impl From<&MarketProjectVersion> for MarketProjectVersionDto {
    fn from(value: &MarketProjectVersion) -> Self {
        let primary = value
            .files
            .iter()
            .find(|f| f.primary)
            .or_else(|| value.files.first());
        Self {
            id: value.id.clone(),
            project_id: value.project_id.clone(),
            name: value.name.clone(),
            version_number: value.version_number.clone(),
            version_type: value.version_type.clone(),
            date_published: value.date_published.clone(),
            downloads: value.downloads,
            loaders: value.loaders.clone(),
            game_versions: value.game_versions.clone(),
            primary_file_name: primary.map(|f| f.filename.clone()).unwrap_or_default(),
            primary_file_size: primary.map(|f| f.size).unwrap_or(0),
            primary_file_restricted: primary.is_some_and(|f| f.url.trim().is_empty()),
            fallback_webpage_url: primary.and_then(|f| f.fallback_webpage_url.clone()),
            dependencies: value
                .dependencies
                .iter()
                .map(MarketVersionDependencyDto::from)
                .collect(),
        }
    }
}

/// Full marketplace project detail + version list returned by `LauncherMarket.detail()`.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MarketProjectDetailDto {
    /// Upstream project ID.
    pub id: String,
    /// URL slug.
    pub slug: String,
    /// Display title.
    pub title: String,
    /// Summary sentence.
    pub description: String,
    /// Full Markdown body text.
    pub body: String,
    /// Owner / author username.
    pub author: String,
    /// Optional remote icon URL.
    pub icon_url: Option<String>,
    /// Content kind (`"mod"`, `"shader"`, `"resourcepack"`, `"modpack"`).
    pub kind: String,
    /// Non-loader category slugs.
    pub categories: Vec<String>,
    /// Supported mod loaders.
    pub loaders: Vec<String>,
    /// Supported Minecraft versions (newest first).
    pub game_versions: Vec<String>,
    /// Environment (`"client"`, `"server"`, `"both"`).
    pub environment: String,
    /// Total downloads.
    pub downloads: u64,
    /// Follower count.
    pub follows: u64,
    /// ISO-8601 latest update timestamp.
    pub updated_at: String,
    /// ISO-8601 initial publish timestamp.
    pub published_at: String,
    /// Optional SPDX license ID.
    pub license_id: Option<String>,
    /// Optional source URL.
    pub source_url: Option<String>,
    /// Optional issues URL.
    pub issues_url: Option<String>,
    /// Optional wiki URL.
    pub wiki_url: Option<String>,
    /// Project gallery screenshots.
    pub gallery: Vec<MarketGalleryImageDto>,
    /// Published versions (newest first) with hydrated dependency titles.
    pub versions: Vec<MarketProjectVersionDto>,
}

impl MarketProjectDetailDto {
    /// Combines a domain [`MarketProjectDetail`] and its [`MarketProjectVersion`] list into a DTO.
    pub fn from_parts(detail: &MarketProjectDetail, versions: &[MarketProjectVersion]) -> Self {
        Self {
            id: detail.id.clone(),
            slug: detail.slug.clone(),
            title: detail.title.clone(),
            description: detail.description.clone(),
            body: detail.body.clone(),
            author: detail.author.clone(),
            icon_url: detail.icon_url.clone(),
            kind: detail.kind.as_str().to_owned(),
            categories: detail.categories.clone(),
            loaders: detail.loaders.clone(),
            game_versions: detail.game_versions.clone(),
            environment: detail.environment.as_str().to_owned(),
            downloads: detail.downloads,
            follows: detail.follows,
            updated_at: detail.updated_at.clone(),
            published_at: detail.published_at.clone(),
            license_id: detail.license_id.clone(),
            source_url: detail.source_url.clone(),
            issues_url: detail.issues_url.clone(),
            wiki_url: detail.wiki_url.clone(),
            gallery: detail
                .gallery
                .iter()
                .map(MarketGalleryImageDto::from)
                .collect(),
            versions: versions.iter().map(MarketProjectVersionDto::from).collect(),
        }
    }
}

/// Outcome returned after enqueuing a real Modrinth download into an instance.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MarketInstallResultDto {
    /// Background task UUID registered in `LauncherTasks`.
    pub task_id: String,
    /// Installed project ID.
    pub project_id: String,
    /// Installed project title.
    pub project_title: String,
    /// Selected version ID.
    pub version_id: String,
    /// Selected version number string.
    pub version_number: String,
    /// Target instance UUID.
    pub instance_id: String,
    /// Target instance display name.
    pub instance_name: String,
    /// Target filenames scheduled into the instance folder.
    pub installed_files: Vec<String>,
    /// Number of required dependency mods resolved and queued alongside the main artifact.
    pub resolved_dependencies: u32,
    /// Human-readable titles of resolved required dependencies (empty when no dependencies).
    pub resolved_dependency_names: Vec<String>,
}

impl From<&MarketInstallOutcome> for MarketInstallResultDto {
    fn from(value: &MarketInstallOutcome) -> Self {
        Self {
            task_id: value.task_id.to_string(),
            project_id: value.project_id.clone(),
            project_title: value.project_title.clone(),
            version_id: value.version_id.clone(),
            version_number: value.version_number.clone(),
            instance_id: value.instance_id.to_string(),
            instance_name: value.instance_name.clone(),
            installed_files: value.installed_files.clone(),
            resolved_dependencies: value.resolved_dependencies,
            resolved_dependency_names: value.resolved_dependency_names.clone(),
        }
    }
}

/// Outcome returned when creating a brand-new Minecraft instance from a marketplace modpack.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ModpackInstallResultDto {
    /// Background task UUID registered in `LauncherTasks`.
    pub task_id: String,
    /// Newly created instance hydrated with game version & loader from the `.mrpack` manifest.
    pub instance: InstanceDto,
    /// Upstream modpack project ID.
    pub project_id: String,
    /// Upstream modpack display title.
    pub project_title: String,
    /// Selected modpack version ID.
    pub version_id: String,
    /// Selected modpack version number string.
    pub version_number: String,
    /// Number of client files queued for download from `modrinth.index.json`.
    pub total_files: u32,
}

impl From<&ModpackInstallOutcome> for ModpackInstallResultDto {
    fn from(value: &ModpackInstallOutcome) -> Self {
        Self {
            task_id: value.task_id.to_string(),
            instance: InstanceDto::from(&value.instance),
            project_id: value.project_id.clone(),
            project_title: value.project_title.clone(),
            version_id: value.version_id.clone(),
            version_number: value.version_number.clone(),
            total_files: value.total_files,
        }
    }
}
