//! SQLite implementation of [`PlaySessionRepository`].

use async_trait::async_trait;
use ore_domain::OreResult;
use ore_ports::{PlaySessionRecord, PlaySessionRepository};
use sqlx::Row;
use uuid::Uuid;

use crate::SqliteDatabase;
use crate::convert::{db_err, parse_dt, parse_uuid};

fn row_to_session(row: &sqlx::sqlite::SqliteRow) -> OreResult<PlaySessionRecord> {
    let account_id = row
        .get::<Option<String>, _>("account_id")
        .as_deref()
        .map(|s| parse_uuid("play_sessions.account_id", s))
        .transpose()?;
    let ended_at = row
        .get::<Option<String>, _>("ended_at")
        .as_deref()
        .map(|s| parse_dt("play_sessions.ended_at", s))
        .transpose()?;

    Ok(PlaySessionRecord {
        id: parse_uuid("play_sessions.id", row.get::<&str, _>("id"))?,
        instance_id: parse_uuid(
            "play_sessions.instance_id",
            row.get::<&str, _>("instance_id"),
        )?,
        account_id,
        started_at: parse_dt("play_sessions.started_at", row.get::<&str, _>("started_at"))?,
        ended_at,
        duration_secs: row.get::<i64, _>("duration_secs").max(0) as u64,
        exit_code: row.get::<Option<i64>, _>("exit_code").map(|c| c as i32),
        crash_summary: row.get::<Option<String>, _>("crash_summary"),
    })
}

#[async_trait]
impl PlaySessionRepository for SqliteDatabase {
    async fn record_start(&self, session: &PlaySessionRecord) -> OreResult<()> {
        sqlx::query(
            "INSERT INTO play_sessions (id, instance_id, account_id, started_at, duration_secs)
             VALUES (?1, ?2, ?3, ?4, 0)",
        )
        .bind(session.id.to_string())
        .bind(session.instance_id.to_string())
        .bind(session.account_id.map(|id| id.to_string()))
        .bind(session.started_at.to_rfc3339())
        .execute(self.pool())
        .await
        .map_err(|err| db_err("play_sessions.record_start", err))?;
        Ok(())
    }

    async fn record_finish(&self, session: &PlaySessionRecord) -> OreResult<()> {
        sqlx::query(
            "UPDATE play_sessions
             SET ended_at = ?1, duration_secs = ?2, exit_code = ?3, crash_summary = ?4
             WHERE id = ?5",
        )
        .bind(session.ended_at.map(|dt| dt.to_rfc3339()))
        .bind(session.duration_secs as i64)
        .bind(session.exit_code.map(i64::from))
        .bind(&session.crash_summary)
        .bind(session.id.to_string())
        .execute(self.pool())
        .await
        .map_err(|err| db_err("play_sessions.record_finish", err))?;
        Ok(())
    }

    async fn list_recent(
        &self,
        instance_id: Uuid,
        limit: u32,
    ) -> OreResult<Vec<PlaySessionRecord>> {
        let rows = sqlx::query(
            "SELECT id, instance_id, account_id, started_at, ended_at, duration_secs, exit_code, crash_summary
             FROM play_sessions
             WHERE instance_id = ?1
             ORDER BY started_at DESC
             LIMIT ?2",
        )
        .bind(instance_id.to_string())
        .bind(i64::from(limit))
        .fetch_all(self.pool())
        .await
        .map_err(|err| db_err("play_sessions.list_recent", err))?;

        rows.iter().map(row_to_session).collect()
    }
}
