//! `ore-ports` trait implementations wrapping Java Edition archive inspection and
//! instance filesystem lifecycle guards (**L2**).

use std::path::Path;

use async_trait::async_trait;
use ore_domain::{ContentPackKind, InstalledContentPack, InstalledMod, OreResult};
use ore_ports::{ContentArchiveInspector, InstanceFilesystemGuard};

use crate::core::deploy::{
    cleanup_incomplete_version_dir, instance_has_preserved_user_data, remove_instance_dir_safely,
};
use crate::core::mods::{
    cache_icon_bytes_to_dir, extract_mod_jar_icon_blocking, inspect_mod_jar_blocking,
};
use crate::core::packs::{extract_pack_icon_blocking, inspect_content_pack_blocking};

/// Default Java Edition [`ContentArchiveInspector`] implementation backed by `.jar` / `.zip` parsers.
#[derive(Debug, Clone, Copy, Default)]
pub struct JavaContentArchiveInspector;

impl ContentArchiveInspector for JavaContentArchiveInspector {
    fn inspect_mod_jar(
        &self,
        path: &Path,
        icon_cache_dir: Option<&Path>,
    ) -> OreResult<InstalledMod> {
        inspect_mod_jar_blocking(path, icon_cache_dir)
    }

    fn inspect_content_pack(
        &self,
        path: &Path,
        kind: ContentPackKind,
    ) -> OreResult<InstalledContentPack> {
        inspect_content_pack_blocking(path, kind)
    }

    fn extract_mod_jar_icon(&self, path: &Path, cache_dir: &Path) -> Option<String> {
        extract_mod_jar_icon_blocking(path, cache_dir)
    }

    fn extract_pack_icon(&self, path: &Path, cache_dir: &Path) -> Option<String> {
        extract_pack_icon_blocking(path, cache_dir)
    }

    fn cache_icon_bytes(&self, cache_dir: &Path, bytes: &[u8]) -> Option<String> {
        cache_icon_bytes_to_dir(cache_dir, bytes)
    }
}

/// Default Java Edition [`InstanceFilesystemGuard`] handling `.ore-deployed.json`,
/// `saves/`, and incomplete `versions/<profile_id>/` cleanup.
#[derive(Debug, Clone, Copy, Default)]
pub struct JavaInstanceFilesystemGuard;

#[async_trait]
impl InstanceFilesystemGuard for JavaInstanceFilesystemGuard {
    async fn remove_instance_dir_safely(
        &self,
        instances_root: &Path,
        instance_dir: &Path,
    ) -> OreResult<()> {
        remove_instance_dir_safely(instances_root, instance_dir).await
    }

    async fn cleanup_incomplete_version_dir(
        &self,
        versions_root: &Path,
        profile_id: &str,
    ) -> OreResult<()> {
        cleanup_incomplete_version_dir(versions_root, profile_id).await
    }

    async fn instance_has_preserved_user_data(&self, instance_dir: &Path) -> bool {
        instance_has_preserved_user_data(instance_dir).await
    }
}
