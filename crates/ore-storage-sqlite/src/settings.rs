//! SQLite implementation of [`SettingsRepository`].

use async_trait::async_trait;
use chrono::Utc;
use ore_domain::{AppSettings, OreResult};
use ore_ports::SettingsRepository;
use sqlx::Row;

use crate::SqliteDatabase;
use crate::convert::{db_err, ser_err};

#[async_trait]
impl SettingsRepository for SqliteDatabase {
    async fn load(&self) -> OreResult<AppSettings> {
        let rows = sqlx::query("SELECT section, payload_json FROM app_settings")
            .fetch_all(self.pool())
            .await
            .map_err(|err| db_err("app_settings.load", err))?;

        let mut settings = AppSettings::default();
        for row in rows {
            let section: &str = row.get("section");
            let payload: &str = row.get("payload_json");
            match section {
                "appearance" => {
                    settings.appearance = serde_json::from_str(payload)
                        .map_err(|err| ser_err("settings.appearance", err))?;
                }
                "download" => {
                    settings.download = serde_json::from_str(payload)
                        .map_err(|err| ser_err("settings.download", err))?;
                }
                "java" => {
                    settings.java = serde_json::from_str(payload)
                        .map_err(|err| ser_err("settings.java", err))?;
                }
                "input" => {
                    settings.input = serde_json::from_str(payload)
                        .map_err(|err| ser_err("settings.input", err))?;
                }
                _ => {}
            }
        }
        Ok(settings)
    }

    async fn save(&self, settings: &AppSettings) -> OreResult<()> {
        let now = Utc::now().to_rfc3339();
        let sections = [
            (
                "appearance",
                serde_json::to_string(&settings.appearance)
                    .map_err(|err| ser_err("settings.appearance", err))?,
            ),
            (
                "download",
                serde_json::to_string(&settings.download)
                    .map_err(|err| ser_err("settings.download", err))?,
            ),
            (
                "java",
                serde_json::to_string(&settings.java)
                    .map_err(|err| ser_err("settings.java", err))?,
            ),
            (
                "input",
                serde_json::to_string(&settings.input)
                    .map_err(|err| ser_err("settings.input", err))?,
            ),
        ];

        let mut tx = self
            .pool()
            .begin()
            .await
            .map_err(|err| db_err("app_settings.save.begin", err))?;

        for (section, payload) in sections {
            sqlx::query(
                "INSERT INTO app_settings (section, payload_json, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(section) DO UPDATE SET
                   payload_json = excluded.payload_json,
                   updated_at = excluded.updated_at",
            )
            .bind(section)
            .bind(payload)
            .bind(&now)
            .execute(&mut *tx)
            .await
            .map_err(|err| db_err("app_settings.save", err))?;
        }

        tx.commit()
            .await
            .map_err(|err| db_err("app_settings.save.commit", err))?;
        Ok(())
    }
}
