//! Local wardrobe skin persistence, import/delete operations, and cached thumbnail generation.

use std::path::{Path, PathBuf};

use ore_domain::{OreError, OreResult};
use uuid::Uuid;

use super::imaging::{
    render_cape_front_thumb_png, render_skin_head_thumb_png, validate_and_detect_skin_slim,
};
use super::{
    LocalWardrobeManifest, LocalWardrobeSkinRecord, MAX_LOCAL_SKIN_BYTES, WardrobeSnapshot,
    thumb_hash_key,
};
use crate::services::account_service::{AccountService, path_to_file_uri};

impl AccountService {
    /// Imports a local `.png` skin file into `<data_root>/wardrobe/skins/`, validates dimensions,
    /// automatically detects Classic (4px) vs Slim (3px) arm geometry from the skin pixels,
    /// and returns the updated [`WardrobeSnapshot`].
    pub async fn import_local_wardrobe_skin(
        &self,
        source_path: &Path,
        display_name: Option<&str>,
    ) -> OreResult<WardrobeSnapshot> {
        let bytes = tokio::fs::read(source_path).await.map_err(|err| {
            OreError::Validation(format!(
                "Failed to read skin file {}: {err}",
                source_path.display()
            ))
        })?;
        if bytes.len() > MAX_LOCAL_SKIN_BYTES {
            return Err(OreError::Validation(
                "Skin file is too large (max 4 MB).".to_owned(),
            ));
        }
        let slim = validate_and_detect_skin_slim(&bytes)?;

        let id = format!("local:{}", Uuid::new_v4().simple());
        let file_name = format!("{}.png", Uuid::new_v4().simple());
        let name = display_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .or_else(|| {
                source_path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
            })
            .unwrap_or_else(|| "Custom Skin".to_owned());

        let record = LocalWardrobeSkinRecord {
            id,
            name,
            slim,
            file_name: file_name.clone(),
        };

        if !self.is_ephemeral {
            let skins_dir = self.wardrobe_skins_dir();
            tokio::fs::create_dir_all(&skins_dir).await.map_err(|err| {
                OreError::Validation(format!("Failed to create local wardrobe directory: {err}"))
            })?;
            let dest = skins_dir.join(&file_name);
            tokio::fs::write(&dest, &bytes).await.map_err(|err| {
                OreError::Validation(format!("Failed to write local wardrobe skin: {err}"))
            })?;
        }

        let mut manifest = self.read_local_wardrobe_manifest().await;
        manifest.skins.insert(0, record);
        self.write_local_wardrobe_manifest(&manifest).await?;

        self.cached_wardrobe().await
    }

    /// Removes a user-imported local skin entry from the wardrobe.
    pub async fn delete_local_wardrobe_skin(&self, skin_id: &str) -> OreResult<WardrobeSnapshot> {
        let mut manifest = self.read_local_wardrobe_manifest().await;
        let removed = manifest
            .skins
            .iter()
            .position(|s| s.id == skin_id)
            .map(|idx| manifest.skins.remove(idx));

        if let Some(rec) = removed {
            if !self.is_ephemeral {
                let path = self.wardrobe_skins_dir().join(&rec.file_name);
                let _ = tokio::fs::remove_file(path).await;
            }
            if manifest.local_equipped_skin_id.as_deref() == Some(skin_id) {
                manifest.local_equipped_skin_id = None;
            }
            self.write_local_wardrobe_manifest(&manifest).await?;
        }

        self.cached_wardrobe().await
    }

    pub(super) fn wardrobe_root_dir(&self) -> PathBuf {
        self.cache_dir
            .parent()
            .unwrap_or(self.cache_dir.as_path())
            .join("wardrobe")
    }

    pub(super) fn wardrobe_skins_dir(&self) -> PathBuf {
        self.wardrobe_root_dir().join("skins")
    }

    pub(super) fn wardrobe_manifest_path(&self) -> PathBuf {
        self.wardrobe_root_dir().join("wardrobe.json")
    }

    pub(super) async fn read_local_wardrobe_manifest(&self) -> LocalWardrobeManifest {
        if self.is_ephemeral {
            return self.ephemeral_wardrobe_manifest.read().clone();
        }
        let path = self.wardrobe_manifest_path();
        let Ok(raw) = tokio::fs::read_to_string(&path).await else {
            return LocalWardrobeManifest::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub(super) async fn write_local_wardrobe_manifest(
        &self,
        manifest: &LocalWardrobeManifest,
    ) -> OreResult<()> {
        if self.is_ephemeral {
            *self.ephemeral_wardrobe_manifest.write() = manifest.clone();
            return Ok(());
        }
        let root = self.wardrobe_root_dir();
        tokio::fs::create_dir_all(&root).await.map_err(|err| {
            OreError::Validation(format!("Failed to create wardrobe directory: {err}"))
        })?;
        let json = serde_json::to_string_pretty(manifest).map_err(|err| {
            OreError::Validation(format!("Failed to serialize wardrobe manifest: {err}"))
        })?;
        let path = self.wardrobe_manifest_path();
        let tmp = root.join("wardrobe.json.part");
        tokio::fs::write(&tmp, json).await.map_err(|err| {
            OreError::Validation(format!("Failed to write wardrobe manifest: {err}"))
        })?;
        tokio::fs::rename(&tmp, &path).await.map_err(|err| {
            OreError::Validation(format!("Failed to save wardrobe manifest: {err}"))
        })?;
        Ok(())
    }

    pub(super) async fn ensure_skin_head_thumb(&self, skin_path: &Path) -> Option<String> {
        if self.is_ephemeral {
            return None;
        }
        let key = thumb_hash_key("head", skin_path);
        let dir = self.cache_dir.join("wardrobe_thumbs");
        let dest = dir.join(format!("{key}.png"));
        if tokio::fs::try_exists(&dest).await.unwrap_or(false) {
            return path_to_file_uri(&dest);
        }
        let raw = tokio::fs::read(skin_path).await.ok()?;
        let thumb = render_skin_head_thumb_png(&raw)?;
        tokio::fs::create_dir_all(&dir).await.ok()?;
        let tmp = dir.join(format!("{key}.png.part"));
        if tokio::fs::write(&tmp, &thumb).await.is_ok()
            && tokio::fs::rename(&tmp, &dest).await.is_ok()
        {
            return path_to_file_uri(&dest);
        }
        let _ = tokio::fs::remove_file(&tmp).await;
        None
    }

    pub(super) async fn ensure_cape_front_thumb(&self, cape_path: &Path) -> Option<String> {
        if self.is_ephemeral {
            return None;
        }
        let key = thumb_hash_key("cape", cape_path);
        let dir = self.cache_dir.join("wardrobe_thumbs");
        let dest = dir.join(format!("{key}.png"));
        if tokio::fs::try_exists(&dest).await.unwrap_or(false) {
            return path_to_file_uri(&dest);
        }
        let raw = tokio::fs::read(cape_path).await.ok()?;
        let thumb = render_cape_front_thumb_png(&raw)?;
        tokio::fs::create_dir_all(&dir).await.ok()?;
        let tmp = dir.join(format!("{key}.png.part"));
        if tokio::fs::write(&tmp, &thumb).await.is_ok()
            && tokio::fs::rename(&tmp, &dest).await.is_ok()
        {
            return path_to_file_uri(&dest);
        }
        let _ = tokio::fs::remove_file(&tmp).await;
        None
    }
}
