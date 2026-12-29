//! SQLite implementation of [`MetaCacheRepository`].

use async_trait::async_trait;
use ore_domain::OreResult;
use ore_ports::{MetaCacheEntry, MetaCacheRepository};
use sqlx::Row;

use crate::SqliteDatabase;
use crate::convert::{db_err, parse_dt};

#[async_trait]
impl MetaCacheRepository for SqliteDatabase {
    async fn get(&self, cache_key: &str) -> OreResult<Option<MetaCacheEntry>> {
        let row = sqlx::query(
            "SELECT cache_key, etag, payload_json, fetched_at FROM meta_cache WHERE cache_key = ?1",
        )
        .bind(cache_key)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| db_err("meta_cache.get", err))?;

        row.map(|r| {
            Ok(MetaCacheEntry {
                cache_key: r.get::<String, _>("cache_key"),
                etag: r.get::<Option<String>, _>("etag"),
                payload_json: r.get::<String, _>("payload_json"),
                fetched_at: parse_dt("meta_cache.fetched_at", r.get::<&str, _>("fetched_at"))?,
            })
        })
        .transpose()
    }

    async fn put(&self, entry: &MetaCacheEntry) -> OreResult<()> {
        sqlx::query(
            "INSERT INTO meta_cache (cache_key, etag, payload_json, fetched_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(cache_key) DO UPDATE SET
               etag = excluded.etag,
               payload_json = excluded.payload_json,
               fetched_at = excluded.fetched_at",
        )
        .bind(&entry.cache_key)
        .bind(&entry.etag)
        .bind(&entry.payload_json)
        .bind(entry.fetched_at.to_rfc3339())
        .execute(self.pool())
        .await
        .map_err(|err| db_err("meta_cache.put", err))?;
        Ok(())
    }

    async fn count(&self) -> OreResult<u64> {
        let count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM meta_cache")
            .fetch_one(self.pool())
            .await
            .map_err(|err| db_err("meta_cache.count", err))?;
        Ok(u64::try_from(count).unwrap_or(0))
    }

    async fn clear(&self) -> OreResult<u64> {
        let result = sqlx::query("DELETE FROM meta_cache")
            .execute(self.pool())
            .await
            .map_err(|err| db_err("meta_cache.clear", err))?;
        Ok(result.rows_affected())
    }
}
