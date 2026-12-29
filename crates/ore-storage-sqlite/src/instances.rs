//! SQLite implementation of [`InstanceRepository`].

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use ore_domain::{EditionInstanceConfig, Instance, InstanceStatus, OreResult};
use ore_ports::InstanceRepository;
use sqlx::Row;
use uuid::Uuid;

use crate::SqliteDatabase;
use crate::convert::{
    db_err, parse_dt, parse_edition, parse_loader, parse_status, parse_uuid, ser_err,
};

fn row_to_instance(row: &sqlx::sqlite::SqliteRow) -> OreResult<Instance> {
    let config_raw: &str = row.get("edition_config");
    let edition_config: EditionInstanceConfig =
        serde_json::from_str(config_raw).map_err(|err| ser_err("instances.edition_config", err))?;

    let last_played_at = row
        .get::<Option<String>, _>("last_played_at")
        .as_deref()
        .map(|s| parse_dt("instances.last_played_at", s))
        .transpose()?;

    Ok(Instance {
        id: parse_uuid("instances.id", row.get::<&str, _>("id"))?,
        slug: row.get::<String, _>("slug"),
        name: row.get::<String, _>("name"),
        edition: parse_edition(row.get::<&str, _>("edition"))?,
        game_version: row.get::<String, _>("game_version"),
        loader_kind: parse_loader(row.get::<&str, _>("loader_kind"))?,
        loader_version: row.get::<Option<String>, _>("loader_version"),
        icon_ref: row.get::<Option<String>, _>("icon_ref"),
        status: parse_status(row.get::<&str, _>("status"))?,
        edition_config,
        total_play_secs: row.get::<i64, _>("total_play_secs").max(0) as u64,
        last_played_at,
        created_at: parse_dt("instances.created_at", row.get::<&str, _>("created_at"))?,
        updated_at: parse_dt("instances.updated_at", row.get::<&str, _>("updated_at"))?,
    })
}

#[async_trait]
impl InstanceRepository for SqliteDatabase {
    async fn list(&self) -> OreResult<Vec<Instance>> {
        let rows = sqlx::query(
            "SELECT id, slug, name, edition, game_version, loader_kind, loader_version, icon_ref,
                    status, edition_config, total_play_secs, last_played_at, created_at, updated_at
             FROM instances
             ORDER BY last_played_at DESC, created_at DESC",
        )
        .fetch_all(self.pool())
        .await
        .map_err(|err| db_err("instances.list", err))?;

        rows.iter().map(row_to_instance).collect()
    }

    async fn get(&self, id: Uuid) -> OreResult<Option<Instance>> {
        let row = sqlx::query(
            "SELECT id, slug, name, edition, game_version, loader_kind, loader_version, icon_ref,
                    status, edition_config, total_play_secs, last_played_at, created_at, updated_at
             FROM instances WHERE id = ?1",
        )
        .bind(id.to_string())
        .fetch_optional(self.pool())
        .await
        .map_err(|err| db_err("instances.get", err))?;

        row.as_ref().map(row_to_instance).transpose()
    }

    async fn upsert(&self, instance: &Instance) -> OreResult<()> {
        let edition_config_json = serde_json::to_string(&instance.edition_config)
            .map_err(|err| ser_err("instances.edition_config", err))?;

        sqlx::query(
            "INSERT INTO instances (
                id, slug, name, edition, game_version, loader_kind, loader_version, icon_ref,
                status, edition_config, total_play_secs, last_played_at, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                game_version = excluded.game_version,
                loader_kind = excluded.loader_kind,
                loader_version = excluded.loader_version,
                icon_ref = excluded.icon_ref,
                status = excluded.status,
                edition_config = excluded.edition_config,
                total_play_secs = excluded.total_play_secs,
                last_played_at = excluded.last_played_at,
                created_at = excluded.created_at,
                updated_at = excluded.updated_at",
        )
        .bind(instance.id.to_string())
        .bind(&instance.slug)
        .bind(&instance.name)
        .bind(instance.edition.as_str())
        .bind(&instance.game_version)
        .bind(instance.loader_kind.as_str())
        .bind(&instance.loader_version)
        .bind(&instance.icon_ref)
        .bind(instance.status.as_str())
        .bind(edition_config_json)
        .bind(instance.total_play_secs as i64)
        .bind(instance.last_played_at.map(|dt| dt.to_rfc3339()))
        .bind(instance.created_at.to_rfc3339())
        .bind(instance.updated_at.to_rfc3339())
        .execute(self.pool())
        .await
        .map_err(|err| db_err("instances.upsert", err))?;

        Ok(())
    }

    async fn update_status(&self, id: Uuid, status: InstanceStatus) -> OreResult<()> {
        sqlx::query("UPDATE instances SET status = ?1, updated_at = ?2 WHERE id = ?3")
            .bind(status.as_str())
            .bind(Utc::now().to_rfc3339())
            .bind(id.to_string())
            .execute(self.pool())
            .await
            .map_err(|err| db_err("instances.update_status", err))?;
        Ok(())
    }

    async fn add_play_time(
        &self,
        id: Uuid,
        delta_secs: u64,
        played_at: DateTime<Utc>,
    ) -> OreResult<()> {
        sqlx::query(
            "UPDATE instances
             SET total_play_secs = total_play_secs + ?1,
                 last_played_at = ?2,
                 updated_at = ?2
             WHERE id = ?3",
        )
        .bind(delta_secs as i64)
        .bind(played_at.to_rfc3339())
        .bind(id.to_string())
        .execute(self.pool())
        .await
        .map_err(|err| db_err("instances.add_play_time", err))?;
        Ok(())
    }

    async fn delete(&self, id: Uuid) -> OreResult<bool> {
        let result = sqlx::query("DELETE FROM instances WHERE id = ?1")
            .bind(id.to_string())
            .execute(self.pool())
            .await
            .map_err(|err| db_err("instances.delete", err))?;
        Ok(result.rows_affected() > 0)
    }
}
