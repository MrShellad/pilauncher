//! Read-only Minecraft panorama catalog & asset resolution port (**L1**).

use std::path::Path;

use ore_domain::{OreResult, PanoramaPackInfo, ResolvedPanoramaSource};

/// Read-only local scanner for 6-face Minecraft panorama textures (`panorama_0..5.png`).
///
/// Implementations must strictly inspect existing local files/archives without triggering
/// downloads, extracting temporary copies, or mutating game directories.
pub trait PanoramaCatalogSource: Send + Sync {
    /// Lists all locally installed Minecraft version JARs that contain a complete 6-face panorama.
    fn list_installed_versions(&self) -> OreResult<Vec<PanoramaPackInfo>>;

    /// Resolves a specific installed Minecraft version ID's client JAR panorama, if present and complete.
    fn resolve_version_jar(&self, version_id: &str) -> OreResult<Option<ResolvedPanoramaSource>>;

    /// Resolves an enabled resource pack inside `instances/<slug>/resourcepacks/` that overrides
    /// `assets/minecraft/textures/gui/title/background/panorama_0..5.png`, if any.
    fn resolve_instance_resource_pack(
        &self,
        instance_slug: &str,
    ) -> OreResult<Option<ResolvedPanoramaSource>>;

    /// Resolves a user-selected custom folder or `.zip` archive containing `panorama_0..5.png`.
    fn resolve_custom_path(&self, path: &Path) -> OreResult<Option<ResolvedPanoramaSource>>;
}
