//! Type-safe `JsObject` DTOs for `versions`.

use nsh_core::prelude::*;
use ore_app_core::{LoaderVersionEntry, LoaderVersionsCatalog};
use ore_domain::{VersionCatalog, VersionCatalogItem, VersionGroup};

/// Individual Mojang Minecraft version entry exposed to TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct VersionItemDto {
    /// Official version identifier (e.g. `"26.4.1"`, `"1.21.4"`, `"25w06a"`).
    pub id: String,
    /// Release channel (`"release"`, `"snapshot"`, `"old_beta"`, `"old_alpha"`).
    pub channel: String,
    /// Release date string (`YYYY-MM-DD`).
    pub release_date: String,
    /// Required Java major version (`8`, `16`, `17`, `21`, `25`).
    pub java_major: u32,
}

impl From<&VersionCatalogItem> for VersionItemDto {
    fn from(value: &VersionCatalogItem) -> Self {
        Self {
            id: value.id.clone(),
            channel: value.channel.clone(),
            release_date: value.release_date.clone(),
            java_major: value.java_major,
        }
    }
}

/// Major update group with official Minecraft Wiki Key Artwork URL.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct VersionGroupDto {
    /// Group key (e.g. `"26.4"`, `"1.21"`, `"1.20"`, `"legacy"`, `"old"`).
    pub id: String,
    /// Concise sidebar label (e.g. `"26.4"`, `"1.21 系列"`).
    pub short_title: String,
    /// Full section title (e.g. `"26.4 · Deep Freeze"`).
    pub title: String,
    /// Verified 640px Minecraft Wiki Key Artwork thumbnail URL.
    pub artwork_url: String,
    /// Number of release versions in this group.
    pub release_count: u32,
    /// Number of snapshot / non-release versions in this group.
    pub snapshot_count: u32,
    /// Grouped versions ordered newest-first.
    pub versions: Vec<VersionItemDto>,
}

impl From<&VersionGroup> for VersionGroupDto {
    fn from(value: &VersionGroup) -> Self {
        Self {
            id: value.id.clone(),
            short_title: value.short_title.clone(),
            title: value.title.clone(),
            artwork_url: value.artwork_url.clone(),
            release_count: value.release_count,
            snapshot_count: value.snapshot_count,
            versions: value.versions.iter().map(VersionItemDto::from).collect(),
        }
    }
}

/// Complete grouped Java Edition version catalog snapshot returned to TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct VersionCatalogDto {
    /// Latest official release ID reported by Mojang.
    pub latest_release: String,
    /// Latest snapshot ID reported by Mojang.
    pub latest_snapshot: String,
    /// Total number of versions across all groups.
    pub total_versions: u32,
    /// Whether this catalog came from local cache / offline fallback.
    pub from_cache: bool,
    /// Grouped major version series ordered newest-first.
    pub groups: Vec<VersionGroupDto>,
}

impl From<&VersionCatalog> for VersionCatalogDto {
    fn from(value: &VersionCatalog) -> Self {
        Self {
            latest_release: value.latest_release.clone(),
            latest_snapshot: value.latest_snapshot.clone(),
            total_versions: value.total_versions,
            from_cache: value.from_cache,
            groups: value.groups.iter().map(VersionGroupDto::from).collect(),
        }
    }
}

/// Single selectable mod loader version entry exposed to TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct LoaderVersionItemDto {
    /// Display & profile loader version string (e.g. `"0.16.10"`, `"21.4.123-beta"`).
    pub version: String,
    /// `true` when upstream considers this release stable (non-beta/alpha).
    pub stable: bool,
    /// `true` when this version is the recommended choice for the Minecraft version.
    pub recommended: bool,
    /// Optional release date string (`YYYY-MM-DD`).
    pub release_date: Option<String>,
}

impl From<&LoaderVersionEntry> for LoaderVersionItemDto {
    fn from(value: &LoaderVersionEntry) -> Self {
        Self {
            version: value.version.clone(),
            stable: value.stable,
            recommended: value.recommended,
            release_date: value.release_date.clone(),
        }
    }
}

/// Mod loader version list for one `(game_version, loader_kind)` pair exposed to TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct LoaderVersionsDto {
    /// Target Minecraft Java Edition version (e.g. `"1.21.4"`).
    pub game_version: String,
    /// Mod loader identifier (`"fabric"` | `"quilt"` | `"neoforge"` | `"forge"` | `"vanilla"`).
    pub loader_kind: String,
    /// `true` when at least one compatible loader version exists for `game_version`.
    pub supported: bool,
    /// `true` when returned from SQLite cache.
    pub from_cache: bool,
    /// Ordered selectable loader versions (newest / recommended first).
    pub versions: Vec<LoaderVersionItemDto>,
}

impl From<&LoaderVersionsCatalog> for LoaderVersionsDto {
    fn from(value: &LoaderVersionsCatalog) -> Self {
        Self {
            game_version: value.game_version.clone(),
            loader_kind: value.loader_kind.as_str().to_owned(),
            supported: value.supported,
            from_cache: value.from_cache,
            versions: value
                .versions
                .iter()
                .map(LoaderVersionItemDto::from)
                .collect(),
        }
    }
}
