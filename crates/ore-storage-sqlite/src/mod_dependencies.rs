//! SQLite implementation of [`ore_ports::ModDependencyRepository`].

use async_trait::async_trait;
use ore_domain::{
    InstalledModDependencyEdge, InstalledModRecord, MarketContentKind, MarketDependencyKind,
    OreResult,
};
use ore_ports::ModDependencyRepository;
use sqlx::Row;
use uuid::Uuid;

use crate::convert::{db_err, parse_uuid};
use crate::pool::SqliteDatabase;

#[async_trait]
impl ModDependencyRepository for SqliteDatabase {
    async fn upsert_mod_with_dependencies(
        &self,
        record: &InstalledModRecord,
        dependencies: &[InstalledModDependencyEdge],
    ) -> OreResult<()> {
        let mut tx = self
            .pool()
            .begin()
            .await
            .map_err(|err| db_err("mod_deps.begin", err))?;

        let instance_id = record.instance_id.to_string();
        let installed_as_dep = i64::from(record.installed_as_dep);

        sqlx::query(
            "INSERT INTO instance_mod_records (
                instance_id, provider, project_id, project_slug, project_title,
                content_kind, version_id, version_number, file_name,
                file_sha1, file_sha512, installed_as_dep, installed_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
             ON CONFLICT(instance_id, provider, project_id) DO UPDATE SET
                project_slug = excluded.project_slug,
                project_title = excluded.project_title,
                content_kind = excluded.content_kind,
                version_id = excluded.version_id,
                version_number = excluded.version_number,
                file_name = excluded.file_name,
                file_sha1 = excluded.file_sha1,
                file_sha512 = excluded.file_sha512,
                installed_as_dep = CASE
                    WHEN instance_mod_records.installed_as_dep = 0 THEN 0
                    ELSE excluded.installed_as_dep
                END,
                installed_at = excluded.installed_at",
        )
        .bind(&instance_id)
        .bind(&record.provider)
        .bind(&record.project_id)
        .bind(&record.project_slug)
        .bind(&record.project_title)
        .bind(record.content_kind.as_str())
        .bind(&record.version_id)
        .bind(&record.version_number)
        .bind(&record.file_name)
        .bind(&record.file_sha1)
        .bind(&record.file_sha512)
        .bind(installed_as_dep)
        .bind(&record.installed_at)
        .execute(&mut *tx)
        .await
        .map_err(|err| db_err("mod_deps.upsert_record", err))?;

        sqlx::query(
            "DELETE FROM instance_mod_dependencies
             WHERE instance_id = ?1 AND provider = ?2 AND project_id = ?3",
        )
        .bind(&instance_id)
        .bind(&record.provider)
        .bind(&record.project_id)
        .execute(&mut *tx)
        .await
        .map_err(|err| db_err("mod_deps.clear_edges", err))?;

        for edge in dependencies {
            sqlx::query(
                "INSERT INTO instance_mod_dependencies (
                    instance_id, provider, project_id, dep_project_id,
                    dep_version_id, dep_project_title, dep_file_name, dependency_type
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(instance_id, provider, project_id, dep_project_id) DO UPDATE SET
                    dep_version_id = excluded.dep_version_id,
                    dep_project_title = excluded.dep_project_title,
                    dep_file_name = excluded.dep_file_name,
                    dependency_type = excluded.dependency_type",
            )
            .bind(&instance_id)
            .bind(&edge.provider)
            .bind(&edge.project_id)
            .bind(&edge.dep_project_id)
            .bind(&edge.dep_version_id)
            .bind(&edge.dep_project_title)
            .bind(&edge.dep_file_name)
            .bind(edge.dependency_type.as_str())
            .execute(&mut *tx)
            .await
            .map_err(|err| db_err("mod_deps.insert_edge", err))?;
        }

        tx.commit()
            .await
            .map_err(|err| db_err("mod_deps.commit", err))?;
        Ok(())
    }

    async fn list_mods(&self, instance_id: Uuid) -> OreResult<Vec<InstalledModRecord>> {
        let rows = sqlx::query(
            "SELECT instance_id, provider, project_id, project_slug, project_title,
                    content_kind, version_id, version_number, file_name,
                    file_sha1, file_sha512, installed_as_dep, installed_at
             FROM instance_mod_records
             WHERE instance_id = ?1
             ORDER BY installed_as_dep ASC, project_title ASC",
        )
        .bind(instance_id.to_string())
        .fetch_all(self.pool())
        .await
        .map_err(|err| db_err("mod_deps.list_mods", err))?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let inst_raw: String = row.get("instance_id");
            let kind_raw: String = row.get("content_kind");
            let as_dep: i64 = row.get("installed_as_dep");
            out.push(InstalledModRecord {
                instance_id: parse_uuid("instance_mod_records.instance_id", &inst_raw)?,
                provider: row.get("provider"),
                project_id: row.get("project_id"),
                project_slug: row.get("project_slug"),
                project_title: row.get("project_title"),
                content_kind: MarketContentKind::parse_str(&kind_raw)
                    .unwrap_or(MarketContentKind::Mod),
                version_id: row.get("version_id"),
                version_number: row.get("version_number"),
                file_name: row.get("file_name"),
                file_sha1: row.get("file_sha1"),
                file_sha512: row.get("file_sha512"),
                installed_as_dep: as_dep != 0,
                installed_at: row.get("installed_at"),
            });
        }
        Ok(out)
    }

    async fn list_dependencies(
        &self,
        instance_id: Uuid,
    ) -> OreResult<Vec<InstalledModDependencyEdge>> {
        let rows = sqlx::query(
            "SELECT instance_id, provider, project_id, dep_project_id,
                    dep_version_id, dep_project_title, dep_file_name, dependency_type
             FROM instance_mod_dependencies
             WHERE instance_id = ?1",
        )
        .bind(instance_id.to_string())
        .fetch_all(self.pool())
        .await
        .map_err(|err| db_err("mod_deps.list_dependencies", err))?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let inst_raw: String = row.get("instance_id");
            let dep_type_raw: String = row.get("dependency_type");
            out.push(InstalledModDependencyEdge {
                instance_id: parse_uuid("instance_mod_dependencies.instance_id", &inst_raw)?,
                provider: row.get("provider"),
                project_id: row.get("project_id"),
                dep_project_id: row.get("dep_project_id"),
                dep_version_id: row.get("dep_version_id"),
                dep_project_title: row.get("dep_project_title"),
                dep_file_name: row.get("dep_file_name"),
                dependency_type: MarketDependencyKind::parse_str(&dep_type_raw),
            });
        }
        Ok(out)
    }

    async fn rename_mod_file(
        &self,
        instance_id: Uuid,
        old_file_name: &str,
        new_file_name: &str,
    ) -> OreResult<()> {
        let inst = instance_id.to_string();
        sqlx::query(
            "UPDATE instance_mod_records
             SET file_name = ?1
             WHERE instance_id = ?2 AND file_name = ?3",
        )
        .bind(new_file_name)
        .bind(&inst)
        .bind(old_file_name)
        .execute(self.pool())
        .await
        .map_err(|err| db_err("mod_deps.rename_record_file", err))?;

        sqlx::query(
            "UPDATE instance_mod_dependencies
             SET dep_file_name = ?1
             WHERE instance_id = ?2 AND dep_file_name = ?3",
        )
        .bind(new_file_name)
        .bind(&inst)
        .bind(old_file_name)
        .execute(self.pool())
        .await
        .map_err(|err| db_err("mod_deps.rename_dep_file", err))?;

        Ok(())
    }

    async fn delete_by_file_name(&self, instance_id: Uuid, file_name: &str) -> OreResult<bool> {
        let res = sqlx::query(
            "DELETE FROM instance_mod_records
             WHERE instance_id = ?1 AND file_name = ?2",
        )
        .bind(instance_id.to_string())
        .bind(file_name)
        .execute(self.pool())
        .await
        .map_err(|err| db_err("mod_deps.delete_by_file_name", err))?;

        Ok(res.rows_affected() > 0)
    }
}
