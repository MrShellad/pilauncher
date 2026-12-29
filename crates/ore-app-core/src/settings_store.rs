//! JSON-backed and in-memory implementations of [`ore_ports::SettingsRepository`].
//!
//! Global launcher preferences live in `<data_root>/settings.json` and are loaded
//! into an in-memory `RwLock<AppSettings>` once at startup so hot reads incur zero
//! disk or SQLite IO, while writes use atomic `.part` -> `rename` replacement.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use chrono::Utc;
use ore_domain::{AppSettings, OreError, OreResult, StorageError};
use ore_ports::SettingsRepository;
use parking_lot::RwLock;
use tracing::{info, warn};
use uuid::Uuid;

/// Loads `settings.json` once at startup into memory and persists updates atomically.
pub struct JsonFileSettingsRepository {
    path: PathBuf,
    cache: RwLock<AppSettings>,
}

impl JsonFileSettingsRepository {
    /// Opens or initializes `<path>` and loads settings into the in-memory cache.
    pub async fn open(path: impl AsRef<Path>) -> OreResult<Self> {
        let path = path.as_ref().to_path_buf();
        let loaded = load_or_default(&path).await?;
        Ok(Self {
            path,
            cache: RwLock::new(loaded),
        })
    }
}

#[async_trait]
impl SettingsRepository for JsonFileSettingsRepository {
    async fn load(&self) -> OreResult<AppSettings> {
        Ok(self.cache.read().clone())
    }

    async fn save(&self, settings: &AppSettings) -> OreResult<()> {
        let serialized = serde_json::to_string_pretty(settings).map_err(|err| {
            OreError::Storage(StorageError::Serialization {
                context: "settings.json",
                message: err.to_string(),
            })
        })?;

        if let Some(parent) = self.path.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: parent.to_path_buf(),
                    message: err.to_string(),
                })
            })?;
        }

        let part_path = self
            .path
            .with_file_name(format!("settings.json.part.{}", Uuid::new_v4()));
        tokio::fs::write(&part_path, serialized.as_bytes())
            .await
            .map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: part_path.clone(),
                    message: err.to_string(),
                })
            })?;

        if let Err(err) = tokio::fs::rename(&part_path, &self.path).await {
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(OreError::Storage(StorageError::Io {
                path: self.path.clone(),
                message: err.to_string(),
            }));
        }

        *self.cache.write() = settings.clone();
        Ok(())
    }
}

/// Pure in-memory [`SettingsRepository`] for isolated unit and headless UI tests.
#[derive(Default)]
pub struct InMemorySettingsRepository {
    cache: RwLock<AppSettings>,
}

#[async_trait]
impl SettingsRepository for InMemorySettingsRepository {
    async fn load(&self) -> OreResult<AppSettings> {
        Ok(self.cache.read().clone())
    }

    async fn save(&self, settings: &AppSettings) -> OreResult<()> {
        *self.cache.write() = settings.clone();
        Ok(())
    }
}

async fn load_or_default(path: &Path) -> OreResult<AppSettings> {
    if !tokio::fs::try_exists(path).await.unwrap_or(false) {
        info!(path = %path.display(), "No settings.json found; initializing defaults in memory");
        return Ok(AppSettings::default());
    }

    let raw = tokio::fs::read_to_string(path).await.map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: path.to_path_buf(),
            message: err.to_string(),
        })
    })?;

    match serde_json::from_str::<AppSettings>(&raw) {
        Ok(parsed) => {
            info!(path = %path.display(), "Loaded settings.json into memory cache");
            Ok(parsed)
        }
        Err(err) => {
            let backup_name = format!(
                "settings.json.corrupt.{}",
                Utc::now().format("%Y%m%d%H%M%S")
            );
            let backup_path = path.with_file_name(backup_name);
            warn!(
                path = %path.display(),
                backup = %backup_path.display(),
                err = %err,
                "Corrupt settings.json detected; backing up and resetting to defaults"
            );
            let _ = tokio::fs::rename(path, &backup_path).await;
            Ok(AppSettings::default())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[tokio::test]
    async fn json_settings_round_trips_atomically() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("ore-settings-test-{}", Uuid::new_v4()));
        let file = dir.join("settings.json");

        let repo = JsonFileSettingsRepository::open(&file).await?;
        let mut s = repo.load().await?;
        s.java
            .java_paths_by_major
            .insert(21, PathBuf::from("/opt/jdk-21/bin/java"));
        s.appearance.ui_scale = 1.25;
        repo.save(&s).await?;

        let reopened = JsonFileSettingsRepository::open(&file).await?;
        let loaded = reopened.load().await?;
        assert_eq!(loaded.appearance.ui_scale, 1.25);
        assert_eq!(
            loaded.java.java_paths_by_major.get(&21),
            Some(&PathBuf::from("/opt/jdk-21/bin/java"))
        );

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}
