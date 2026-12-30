//! Content archive inspection port (**L1**) decoupling `ore-app-core` mod/pack services
//! from concrete `.jar` / `.zip` archive parsers in `ore-edition-java`.

use std::path::Path;

use ore_domain::{ContentPackKind, InstalledContentPack, InstalledMod, OreResult};

/// Inspects local mod JARs and resource/shader packs and extracts/caches content-addressed icons.
pub trait ContentArchiveInspector: Send + Sync {
    /// Parses metadata and hashes for a single local mod archive (blocking IO).
    fn inspect_mod_jar(
        &self,
        path: &Path,
        icon_cache_dir: Option<&Path>,
    ) -> OreResult<InstalledMod>;

    /// Parses metadata and hashes for a single resource pack or shader pack (blocking IO).
    fn inspect_content_pack(
        &self,
        path: &Path,
        kind: ContentPackKind,
    ) -> OreResult<InstalledContentPack>;

    /// Extracts an embedded icon from a local mod archive into `cache_dir` (offline fallback).
    fn extract_mod_jar_icon(&self, path: &Path, cache_dir: &Path) -> Option<String>;

    /// Extracts an embedded icon from a local resource/shader pack into `cache_dir` (offline fallback).
    fn extract_pack_icon(&self, path: &Path, cache_dir: &Path) -> Option<String>;

    /// Validates and writes raw image bytes into `cache_dir`, returning its cached file path.
    fn cache_icon_bytes(&self, cache_dir: &Path, bytes: &[u8]) -> Option<String>;
}
