//! Pure, deterministic grouping of Mojang `version_manifest_v2.json` entries into
//! major update series supporting both 2026+ `year.drop` (`26.1`–`26.4`) and classic `1.x` versions.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::artwork::{preferred_artwork_uri, resolve_group_meta};
use crate::manifest::{MojangVersionEntry, MojangVersionManifest};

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
    /// Concise sidebar label (e.g. `"26.4"`, `"1.21 系列"`).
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

/// Complete grouped Java Edition version catalog returned to UI and services.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionCatalog {
    /// Latest official release ID reported by Mojang.
    pub latest_release: String,
    /// Latest snapshot ID reported by Mojang.
    pub latest_snapshot: String,
    /// Total number of versions across all groups.
    pub total_versions: u32,
    /// Whether this catalog was served from local cache or embedded fallback.
    pub from_cache: bool,
    /// Major version groups ordered newest-first.
    pub groups: Vec<VersionGroup>,
}

/// Computes the official required Java major version for a Minecraft Java Edition version.
///
/// Matches Mojang's official `javaVersion.majorVersion` requirements:
/// - `26.x+` (2026+ year-drop format): Java 25 (`java-runtime-epsilon`)
/// - `1.20.5` – `1.21.x`: Java 21 (`java-runtime-delta`)
/// - `1.18` – `1.20.4`: Java 17 (`java-runtime-gamma`)
/// - `1.17` – `1.17.1`: Java 16 (`java-runtime-alpha`)
/// - `<= 1.16.5` / `old_beta` / `old_alpha`: Java 8 (`jre-legacy`)
pub fn required_java_major_for_version(
    version_id: &str,
    release_time: Option<DateTime<Utc>>,
) -> u32 {
    if let Some((major, minor, patch)) = parse_numeric_prefix(version_id) {
        if major >= 26 {
            return 25;
        }
        if major == 1 {
            if minor > 20 || (minor == 20 && patch >= 5) {
                return 21;
            }
            if minor >= 18 {
                return 17;
            }
            if minor == 17 {
                return 16;
            }
            return 8;
        }
    }

    // Fallback for weekly snapshots (`25w06a`, `24w14a`, `23w45a`, etc.) using release timestamp.
    if let Some(ts) = release_time {
        let year = ts.format("%Y").to_string().parse::<i32>().unwrap_or(2024);
        let month = ts.format("%m").to_string().parse::<u32>().unwrap_or(1);
        if year >= 2026 {
            return 25;
        }
        if year > 2024 || (year == 2024 && month >= 4) {
            return 21;
        }
        if year > 2021 || (year == 2021 && month >= 7) {
            return 17;
        }
        if year == 2021 && month >= 5 {
            return 16;
        }
        return 8;
    }

    // Fallback when only a snapshot string is available.
    if let Some((yy, _ww)) = parse_weekly_snapshot(version_id) {
        if yy >= 26 {
            return 25;
        }
        if yy >= 24 {
            return 21;
        }
        if yy >= 21 {
            return 17;
        }
        return 8;
    }

    21
}

/// Groups a raw Mojang `version_manifest_v2.json` payload into major update series.
pub fn group_mojang_versions(manifest: &MojangVersionManifest, from_cache: bool) -> VersionCatalog {
    // 1. Collect release group windows (oldest release timestamp per group) so weekly snapshots
    //    like `25w06a` or `24w14a` automatically attach to the exact update cycle they developed for.
    let mut release_windows: Vec<(String, DateTime<Utc>)> = Vec::new();
    let mut group_order: Vec<String> = Vec::new();
    let mut group_buckets: HashMap<String, Vec<VersionCatalogItem>> = HashMap::new();

    for entry in &manifest.versions {
        if entry.release_type == "release"
            && let Some(group_id) = classify_explicit_group(entry)
        {
            if !group_buckets.contains_key(&group_id) {
                group_order.push(group_id.clone());
                group_buckets.insert(group_id.clone(), Vec::new());
            }
            release_windows.push((group_id, entry.release_time));
        }
    }

    // Sort release windows chronologically (oldest -> newest) so the first release after a snapshot
    // identifies the target major update that snapshot led up to.
    release_windows.sort_by_key(|(_, ts)| *ts);

    // 2. Assign every version in manifest order (newest-first) to its major group.
    for entry in &manifest.versions {
        let group_id = classify_explicit_group(entry)
            .unwrap_or_else(|| classify_snapshot_by_time(entry.release_time, &release_windows));

        if !group_buckets.contains_key(&group_id) {
            group_order.push(group_id.clone());
            group_buckets.insert(group_id.clone(), Vec::new());
        }

        let item = VersionCatalogItem {
            id: entry.id.clone(),
            channel: entry.release_type.clone(),
            release_date: entry.release_time.format("%Y-%m-%d").to_string(),
            java_major: required_java_major_for_version(&entry.id, Some(entry.release_time)),
            manifest_url: entry.url.clone(),
            sha1: entry.sha1.clone(),
        };

        if let Some(bucket) = group_buckets.get_mut(&group_id) {
            bucket.push(item);
        }
    }

    // Ensure `"legacy"` and `"old"` sit at the very bottom of the sidebar in canonical order.
    let mut ordered_ids: Vec<String> = group_order
        .into_iter()
        .filter(|id| id != "legacy" && id != "old")
        .collect();
    if group_buckets.contains_key("legacy") {
        ordered_ids.push("legacy".to_owned());
    }
    if group_buckets.contains_key("old") {
        ordered_ids.push("old".to_owned());
    }

    let mut groups = Vec::with_capacity(ordered_ids.len());
    let mut total_versions = 0_u32;

    for id in ordered_ids {
        let Some(versions) = group_buckets.remove(&id) else {
            continue;
        };
        if versions.is_empty() {
            continue;
        }
        let release_count = versions.iter().filter(|v| v.channel == "release").count() as u32;
        let snapshot_count = (versions.len() as u32).saturating_sub(release_count);
        total_versions = total_versions.saturating_add(versions.len() as u32);
        let meta = resolve_group_meta(&id);
        let artwork_url = preferred_artwork_uri(&id);

        groups.push(VersionGroup {
            id,
            short_title: meta.short_title,
            title: meta.title,
            artwork_url,
            release_count,
            snapshot_count,
            versions,
        });
    }

    VersionCatalog {
        latest_release: manifest.latest.release.clone(),
        latest_snapshot: manifest.latest.snapshot.clone(),
        total_versions,
        from_cache,
        groups,
    }
}

/// Extracts an explicit major-version group ID from a release or version-prefixed snapshot
/// (e.g. `"26.4.1"` / `"26.4-rc-2"` -> `"26.4"`, `"1.21.4"` / `"1.21.4-pre1"` -> `"1.21"`).
fn classify_explicit_group(entry: &MojangVersionEntry) -> Option<String> {
    if entry.release_type == "old_beta" || entry.release_type == "old_alpha" {
        return Some("old".to_owned());
    }

    let (major, minor, _patch) = parse_numeric_prefix(&entry.id)?;
    if major >= 26 {
        return Some(format!("{major}.{minor}"));
    }
    if major == 1 {
        if minor >= 8 {
            return Some(format!("1.{minor}"));
        }
        return Some("legacy".to_owned());
    }
    None
}

/// Maps a weekly snapshot (`25w06a`, `24w14a`, etc.) to the next release's major group,
/// or the newest release group if released after all current releases.
fn classify_snapshot_by_time(
    snapshot_time: DateTime<Utc>,
    release_windows: &[(String, DateTime<Utc>)],
) -> String {
    for (group_id, release_time) in release_windows {
        if *release_time >= snapshot_time {
            return group_id.clone();
        }
    }
    release_windows
        .last()
        .map(|(id, _)| id.clone())
        .unwrap_or_else(|| "legacy".to_owned())
}

/// Parses leading `major.minor[.patch]` from version IDs such as `"26.4.1"`, `"26.4-rc-2"`,
/// `"1.21.4-pre1"`, `"1.20"`, or `"1.8.9"`.
fn parse_numeric_prefix(version_id: &str) -> Option<(u32, u32, u32)> {
    let core = version_id.split(['-', ' ']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next()?.parse::<u32>().ok()?;
    let patch = parts
        .next()
        .and_then(|p| p.parse::<u32>().ok())
        .unwrap_or(0);
    Some((major, minor, patch))
}

/// Parses weekly snapshot format `<YY>w<WW><letter>` (e.g. `"25w06a"` -> `(25, 6)`).
fn parse_weekly_snapshot(version_id: &str) -> Option<(u32, u32)> {
    let (yy_str, rest) = version_id.split_once('w')?;
    let yy = yy_str.parse::<u32>().ok()?;
    let ww_digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    let ww = ww_digits.parse::<u32>().ok()?;
    Some((yy, ww))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::MojangLatest;

    fn entry(id: &str, rtype: &str, iso: &str) -> Result<MojangVersionEntry, chrono::ParseError> {
        let dt = DateTime::parse_from_rfc3339(iso)?.with_timezone(&Utc);
        Ok(MojangVersionEntry {
            id: id.to_owned(),
            release_type: rtype.to_owned(),
            url: format!("https://piston-meta.mojang.com/v1/packages/{id}.json"),
            time: dt,
            release_time: dt,
            sha1: "0000000000000000000000000000000000000000".to_owned(),
            compliance_level: 1,
        })
    }

    #[test]
    fn groups_2026_drops_classic_releases_snapshots_and_old_versions()
    -> Result<(), Box<dyn std::error::Error>> {
        let manifest = MojangVersionManifest {
            latest: MojangLatest {
                release: "26.4.1".to_owned(),
                snapshot: "26.4.1".to_owned(),
            },
            versions: vec![
                entry("26.4.1", "release", "2026-12-17T14:36:40+00:00")?,
                entry("26.4.1-rc-1", "snapshot", "2026-12-10T10:08:56+00:00")?,
                entry("26.4", "release", "2026-12-08T09:55:40+00:00")?,
                entry("26.1", "release", "2026-03-24T12:11:04+00:00")?,
                entry("1.21.4", "release", "2024-12-03T10:12:57+00:00")?,
                entry("24w45a", "snapshot", "2024-11-06T12:00:00+00:00")?,
                entry("1.20.4", "release", "2023-12-07T12:56:20+00:00")?,
                entry("1.7.10", "release", "2014-05-14T17:29:23+00:00")?,
                entry("b1.7.3", "old_beta", "2011-07-08T12:00:00+00:00")?,
            ],
        };

        let catalog = group_mojang_versions(&manifest, false);
        let group_ids: Vec<&str> = catalog.groups.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(
            group_ids,
            vec!["26.4", "26.1", "1.21", "1.20", "legacy", "old"]
        );

        let g264 = &catalog.groups[0];
        assert_eq!(g264.short_title, "26.4");
        assert_eq!(g264.release_count, 2);
        assert_eq!(g264.snapshot_count, 1);
        assert!(
            g264.artwork_url.contains("26.4.png")
                || g264.artwork_url.contains("Deep_Freeze_Key_Art.png")
        );
        assert_eq!(g264.versions[0].java_major, 25);

        let g121 = &catalog.groups[2];
        assert_eq!(g121.short_title, "1.21");
        assert!(!g121.title.contains("系列"));
        assert_eq!(g121.versions.len(), 2);
        assert_eq!(g121.versions[1].id, "24w45a");
        assert_eq!(g121.versions[0].java_major, 21);

        let g120 = &catalog.groups[3];
        assert_eq!(g120.versions[0].java_major, 17);

        let g_legacy = &catalog.groups[4];
        assert_eq!(g_legacy.versions[0].java_major, 8);
        Ok(())
    }
}
