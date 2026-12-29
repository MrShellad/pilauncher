//! SQLite implementation of [`JavaRepository`].

use std::path::PathBuf;

use async_trait::async_trait;
use ore_domain::{JavaRuntime, OreResult};
use ore_ports::JavaRepository;
use sqlx::Row;
use uuid::Uuid;

use crate::SqliteDatabase;
use crate::convert::{db_err, parse_arch, parse_dt, parse_uuid};

fn row_to_java(row: &sqlx::sqlite::SqliteRow) -> OreResult<JavaRuntime> {
    Ok(JavaRuntime {
        id: parse_uuid("java_runtimes.id", row.get::<&str, _>("id"))?,
        path: PathBuf::from(row.get::<String, _>("path")),
        major_version: row.get::<i64, _>("major_version").max(0) as u32,
        full_version: row.get::<String, _>("full_version"),
        vendor: row.get::<String, _>("vendor"),
        arch: parse_arch(row.get::<&str, _>("arch"))?,
        is_managed: row.get::<i64, _>("is_managed") != 0,
        is_valid: row.get::<i64, _>("is_valid") != 0,
        last_verified_at: parse_dt(
            "java_runtimes.last_verified_at",
            row.get::<&str, _>("last_verified_at"),
        )?,
    })
}

#[async_trait]
impl JavaRepository for SqliteDatabase {
    async fn list(&self) -> OreResult<Vec<JavaRuntime>> {
        let rows = sqlx::query(
            "SELECT id, path, major_version, full_version, vendor, arch, is_managed, is_valid, last_verified_at
             FROM java_runtimes
             ORDER BY major_version DESC, is_managed DESC",
        )
        .fetch_all(self.pool())
        .await
        .map_err(|err| db_err("java_runtimes.list", err))?;

        rows.iter().map(row_to_java).collect()
    }

    async fn upsert(&self, runtime: &JavaRuntime) -> OreResult<()> {
        sqlx::query(
            "INSERT INTO java_runtimes (
                id, path, major_version, full_version, vendor, arch, is_managed, is_valid, last_verified_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(path) DO UPDATE SET
                major_version = excluded.major_version,
                full_version = excluded.full_version,
                vendor = excluded.vendor,
                arch = excluded.arch,
                is_managed = excluded.is_managed,
                is_valid = excluded.is_valid,
                last_verified_at = excluded.last_verified_at",
        )
        .bind(runtime.id.to_string())
        .bind(runtime.path.to_string_lossy().as_ref())
        .bind(i64::from(runtime.major_version))
        .bind(&runtime.full_version)
        .bind(&runtime.vendor)
        .bind(runtime.arch.as_str())
        .bind(i64::from(runtime.is_managed))
        .bind(i64::from(runtime.is_valid))
        .bind(runtime.last_verified_at.to_rfc3339())
        .execute(self.pool())
        .await
        .map_err(|err| db_err("java_runtimes.upsert", err))?;
        Ok(())
    }

    async fn delete(&self, id: Uuid) -> OreResult<bool> {
        let result = sqlx::query("DELETE FROM java_runtimes WHERE id = ?1")
            .bind(id.to_string())
            .execute(self.pool())
            .await
            .map_err(|err| db_err("java_runtimes.delete", err))?;
        Ok(result.rows_affected() > 0)
    }
}
