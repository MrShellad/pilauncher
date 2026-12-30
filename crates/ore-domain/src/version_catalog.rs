//! Pure grouped Minecraft version catalog value objects (**L0**).
//!
//! Kept in `ore-domain` so L2 metadata clients, L3 application services, and L4 UI bridges
//! share a single strongly-typed catalog representation without cross-layer L2 dependencies.

use serde::{Deserialize, Serialize};

/// Normalized version entry inside a major-version group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionCatalogItem {
    /// Official Mojang version ID (e.g. `"26.4.1"`, `"1.21.4"`, `"25w06a"`).
    pub id: String,
    /// Release channel (`"release"`, `"snapshot"`, `"old_beta"`, `"old_alpha"`).
    pub channel: String,
    /// ISO date string (`YYYY-MM-DD`).
    pub release_date: String,
    /// Required Java major version for this Minecraft version (`8`, `16`, `17`, `21`, `25`).
    pub java_major: u32,
    /// Official Mojang version metadata JSON URL.
    pub manifest_url: String,
    /// SHA-1 digest of the version metadata JSON.
    pub sha1: String,
}

/// Major update group displayed in the Bedrock-style left sidebar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionGroup {
    /// Stable group identifier (e.g. `"26.4"`, `"1.21"`, `"1.20"`, `"legacy"`, `"old"`).
    pub id: String,
    /// Concise sidebar label (e.g. `"26.4"`, `"1.21"`).
    pub short_title: String,
    /// Full section heading (e.g. `"26.4 · Deep Freeze"`).
    pub title: String,
    /// Official Minecraft Wiki Key Artwork 640px thumbnail URL.
    pub artwork_url: String,
    /// Number of official release entries in this group.
    pub release_count: u32,
    /// Number of snapshot / pre-release / legacy entries in this group.
    pub snapshot_count: u32,
    /// Versions in this group, ordered newest-first.
    pub versions: Vec<VersionCatalogItem>,
}

/// Complete grouped version catalog returned to UI and services.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionCatalog {
    /// Latest official release ID reported by the upstream manifest.
    pub latest_release: String,
    /// Latest snapshot ID reported by the upstream manifest.
    pub latest_snapshot: String,
    /// Total number of versions across all groups.
    pub total_versions: u32,
    /// Whether this catalog was served from local cache or embedded fallback.
    pub from_cache: bool,
    /// Major version groups ordered newest-first.
    pub groups: Vec<VersionGroup>,
}
