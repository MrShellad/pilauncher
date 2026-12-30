//! Per-instance local Resource Pack & Shader Pack management use-case service (**L3**).
//!
//! Scans `instances/<slug>/resourcepacks/` and `instances/<slug>/shaderpacks/`
//! (`*.zip`, `*.zip.disabled`, and unpacked pack folders while ignoring shader `.txt` configs),
//! resolves icons platform-first via the shared [`ModIconResolver`] with offline fallback,
//! and performs atomic enable/disable renames, `.part` atomic imports, and safe deletions.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ore_domain::{ContentPackKind, InstalledContentPack, OreError, OreResult, StorageError};
use ore_ports::{
    ContentArchiveInspector, Downloader, InstanceRepository, MarketplaceProvider,
    MetaCacheRepository, ModDependencyRepository,
};
use uuid::Uuid;

use crate::paths::AppPaths;
use crate::services::mod_icons::ModIconResolver;

/// Validates that `file_name` is a single safe content pack entry name with zero path
/// separators or traversal segments.
pub fn validate_pack_entry_name(file_name: &str) -> OreResult<()> {
    let trimmed = file_name.trim();
    if trimmed.is_empty()
        || trimmed != file_name
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.starts_with('.')
    {
        return Err(OreError::Validation(format!(
            "Invalid content pack file name: {file_name}"
        )));
    }
    Ok(())
}

/// Validates an imported `.zip` archive filename.
pub fn validate_pack_zip_name(file_name: &str) -> OreResult<()> {
    validate_pack_entry_name(file_name)?;
    if !(file_name.ends_with(".zip") || file_name.ends_with(".zip.disabled")) {
        return Err(OreError::Validation(format!(
            "Only .zip or .zip.disabled content packs are supported: {file_name}"
        )));
    }
    Ok(())
}

/// Computes the toggled entry name between enabled (`<name>`) and disabled (`<name>.disabled`).
pub fn toggled_pack_entry_name(file_name: &str, enabled: bool) -> OreResult<String> {
    validate_pack_entry_name(file_name)?;
    if enabled {
        Ok(file_name
            .strip_suffix(".disabled")
            .unwrap_or(file_name)
            .to_owned())
    } else if file_name.ends_with(".disabled") {
        Ok(file_name.to_owned())
    } else {
        Ok(format!("{file_name}.disabled"))
    }
}

/// Orchestrates local resource pack and shader pack scanning, toggling, importing, and deletion.
pub struct ContentPackService {
    instances: Arc<dyn InstanceRepository>,
    mod_deps: Arc<dyn ModDependencyRepository>,
    inspector: Arc<dyn ContentArchiveInspector>,
    icons: ModIconResolver,
    paths: AppPaths,
}

impl ContentPackService {
    /// Creates a new [`ContentPackService`] sharing the unified content-addressed icon cache.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        instances: Arc<dyn InstanceRepository>,
        mod_deps: Arc<dyn ModDependencyRepository>,
        meta_cache: Arc<dyn MetaCacheRepository>,
        markets: Vec<Arc<dyn MarketplaceProvider>>,
        downloader: Arc<dyn Downloader>,
        inspector: Arc<dyn ContentArchiveInspector>,
        paths: AppPaths,
        allow_platform_network: bool,
    ) -> Self {
        let icons = ModIconResolver::new(
            mod_deps.clone(),
            meta_cache,
            markets,
            downloader,
            inspector.clone(),
            paths.cache_dir.join("mod-icons"),
            allow_platform_network,
        );
        Self {
            instances,
            mod_deps,
            inspector,
            icons,
            paths,
        }
    }

    async fn resolve_packs_dir(
        &self,
        instance_id: Uuid,
        kind: ContentPackKind,
    ) -> OreResult<PathBuf> {
        let inst = self
            .instances
            .get(instance_id)
            .await?
            .ok_or_else(|| OreError::NotFound {
                entity: "instance",
                id: instance_id.to_string(),
            })?;
        Ok(self.paths.instance_dir(&inst.slug).join(kind.dir_name()))
    }

    /// Ensures `instances/<slug>/<resourcepacks|shaderpacks>/` exists and returns its path.
    pub async fn ensure_packs_dir(
        &self,
        instance_id: Uuid,
        kind: ContentPackKind,
    ) -> OreResult<PathBuf> {
        let dir = self.resolve_packs_dir(instance_id, kind).await?;
        tokio::fs::create_dir_all(&dir).await.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: dir.clone(),
                message: err.to_string(),
            })
        })?;
        Ok(dir)
    }

    /// Scans the pack directory, resolves platform icons first (with offline fallback), and returns
    /// entries sorted with enabled packs first, then alphabetically by display name.
    pub async fn list_packs(
        &self,
        instance_id: Uuid,
        kind: ContentPackKind,
    ) -> OreResult<Vec<InstalledContentPack>> {
        let packs_dir = self.resolve_packs_dir(instance_id, kind).await?;
        let scan_dir = packs_dir.clone();
        let err_dir = packs_dir.clone();

        let inspector = self.inspector.clone();
        let mut packs = tokio::task::spawn_blocking(move || {
            scan_packs_dir_blocking(&scan_dir, kind, inspector.as_ref())
        })
        .await
        .map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: err_dir,
                message: format!("content pack scan worker failed: {err}"),
            })
        })??;

        self.icons
            .resolve_pack_icons(instance_id, &packs_dir, &mut packs)
            .await;

        packs.sort_by(|a, b| {
            b.enabled
                .cmp(&a.enabled)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then_with(|| a.file_name.cmp(&b.file_name))
        });
        Ok(packs)
    }

    /// Toggles a pack between enabled and `.disabled` via atomic rename.
    pub async fn set_pack_enabled(
        &self,
        instance_id: Uuid,
        kind: ContentPackKind,
        file_name: &str,
        enabled: bool,
    ) -> OreResult<InstalledContentPack> {
        let target_name = toggled_pack_entry_name(file_name, enabled)?;
        let packs_dir = self.resolve_packs_dir(instance_id, kind).await?;
        let src = packs_dir.join(file_name);
        let dst = packs_dir.join(&target_name);

        if !tokio::fs::try_exists(&src).await.unwrap_or(false) {
            return Err(OreError::NotFound {
                entity: kind.as_str(),
                id: file_name.to_owned(),
            });
        }

        if src != dst {
            if tokio::fs::try_exists(&dst).await.unwrap_or(false) {
                return Err(OreError::Validation(format!(
                    "Target file already exists; cannot toggle state: {target_name}"
                )));
            }
            tokio::fs::rename(&src, &dst).await.map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: dst.clone(),
                    message: err.to_string(),
                })
            })?;
            let _ = self
                .mod_deps
                .rename_mod_file(instance_id, file_name, &target_name)
                .await;
        }

        let dst_err = dst.clone();
        let inspector = self.inspector.clone();
        let mut entry =
            tokio::task::spawn_blocking(move || inspector.inspect_content_pack(&dst, kind))
                .await
                .map_err(|err| {
                    OreError::Storage(StorageError::Io {
                        path: dst_err,
                        message: format!("content pack inspect worker failed: {err}"),
                    })
                })??;
        self.icons
            .resolve_pack_icons(instance_id, &packs_dir, std::slice::from_mut(&mut entry))
            .await;
        Ok(entry)
    }

    /// Permanently deletes a resource pack or shader pack (file or unpacked directory).
    pub async fn delete_pack(
        &self,
        instance_id: Uuid,
        kind: ContentPackKind,
        file_name: &str,
    ) -> OreResult<bool> {
        validate_pack_entry_name(file_name)?;
        let packs_dir = self.resolve_packs_dir(instance_id, kind).await?;
        let target = packs_dir.join(file_name);
        if !tokio::fs::try_exists(&target).await.unwrap_or(false) {
            return Ok(false);
        }
        let meta = tokio::fs::metadata(&target).await.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: target.clone(),
                message: err.to_string(),
            })
        })?;
        if meta.is_dir() {
            tokio::fs::remove_dir_all(&target).await.map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: target.clone(),
                    message: err.to_string(),
                })
            })?;
        } else {
            tokio::fs::remove_file(&target).await.map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: target.clone(),
                    message: err.to_string(),
                })
            })?;
        }
        let _ = self
            .mod_deps
            .delete_by_file_name(instance_id, file_name)
            .await;
        Ok(true)
    }

    /// Atomically imports one or more local `.zip` packs into the instance directory.
    pub async fn import_packs(
        &self,
        instance_id: Uuid,
        kind: ContentPackKind,
        source_paths: &[PathBuf],
    ) -> OreResult<Vec<InstalledContentPack>> {
        let packs_dir = self.ensure_packs_dir(instance_id, kind).await?;
        let mut imported = Vec::new();

        for source in source_paths {
            let raw_name = source.file_name().and_then(|n| n.to_str()).ok_or_else(|| {
                OreError::Validation(format!("Invalid source file path: {}", source.display()))
            })?;
            validate_pack_zip_name(raw_name)?;

            let target = packs_dir.join(raw_name);
            let tmp = packs_dir.join(format!("{raw_name}.part.{}", Uuid::new_v4()));
            tokio::fs::copy(source, &tmp).await.map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: tmp.clone(),
                    message: err.to_string(),
                })
            })?;
            tokio::fs::rename(&tmp, &target).await.map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: target.clone(),
                    message: err.to_string(),
                })
            })?;

            let target_clone = target.clone();
            let target_err = target.clone();
            let inspector = self.inspector.clone();
            let entry = tokio::task::spawn_blocking(move || {
                inspector.inspect_content_pack(&target_clone, kind)
            })
            .await
            .map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: target_err,
                    message: format!("content pack inspect worker failed: {err}"),
                })
            })??;
            imported.push(entry);
        }

        self.icons
            .resolve_pack_icons(instance_id, &packs_dir, &mut imported)
            .await;
        Ok(imported)
    }
}

fn scan_packs_dir_blocking(
    packs_dir: &Path,
    kind: ContentPackKind,
    inspector: &dyn ContentArchiveInspector,
) -> OreResult<Vec<InstalledContentPack>> {
    if !packs_dir.is_dir() {
        return Ok(Vec::new());
    }
    let read_dir = std::fs::read_dir(packs_dir).map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: packs_dir.to_path_buf(),
            message: err.to_string(),
        })
    })?;

    let mut items = Vec::new();
    for entry in read_dir.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let is_valid = if path.is_file() {
            name.ends_with(".zip") || name.ends_with(".zip.disabled")
        } else if path.is_dir() {
            match kind {
                ContentPackKind::ResourcePack => path.join("pack.mcmeta").is_file(),
                ContentPackKind::ShaderPack => {
                    path.join("shaders").is_dir() || path.join("pack.mcmeta").is_file()
                }
            }
        } else {
            false
        };
        if !is_valid {
            continue;
        }
        if let Ok(parsed) = inspector.inspect_content_pack(&path, kind) {
            items.push(parsed);
        }
    }

    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_toggles_pack_names_safely() -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(
            toggled_pack_entry_name("Faithful.zip", false)?,
            "Faithful.zip.disabled"
        );
        assert_eq!(
            toggled_pack_entry_name("Faithful.zip.disabled", true)?,
            "Faithful.zip"
        );
        assert_eq!(
            toggled_pack_entry_name("Complementary", false)?,
            "Complementary.disabled"
        );
        assert!(validate_pack_entry_name("../evil.zip").is_err());
        assert!(validate_pack_zip_name("shader.zip.txt").is_err());
        Ok(())
    }
}
