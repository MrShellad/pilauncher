//! SQLite connection pool setup, PRAGMA configuration, and Alpha schema bootstrap.

use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

use ore_domain::{OreError, OreResult, StorageError};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Executor, SqlitePool};
use tracing::{info, warn};

use crate::convert::db_err;
use crate::secrets::{ephemeral_vault_key, load_or_create_vault_key};

/// Current Alpha schema version. Mismatch triggers a clean rebuild in Alpha stage.
pub const SCHEMA_VERSION: &str = "1";

const SCHEMA_SQL: &str = include_str!("schema.sql");

/// Shared SQLite database handle implementing all `ore_ports` repository traits.
#[derive(Clone)]
pub struct SqliteDatabase {
    pool: SqlitePool,
    vault_key: [u8; 32],
}

impl std::fmt::Debug for SqliteDatabase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SqliteDatabase")
            .field("pool", &self.pool)
            .field("vault_key", &"***REDACTED***")
            .finish()
    }
}

impl SqliteDatabase {
    /// Opens or creates a SQLite database file at `path` with WAL mode and foreign keys enabled.
    pub async fn open_path(path: &Path) -> OreResult<Self> {
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(|err| {
                OreError::Storage(StorageError::Io {
                    path: parent.to_path_buf(),
                    message: err.to_string(),
                })
            })?;
        }

        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .foreign_keys(true)
            .busy_timeout(Duration::from_secs(5));

        let pool = SqlitePoolOptions::new()
            .max_connections(8)
            .connect_with(options)
            .await
            .map_err(|err| db_err("open_path", err))?;

        let vault_key = load_or_create_vault_key(path).await?;
        let db = Self { pool, vault_key };
        db.ensure_schema().await?;
        info!(path = %path.display(), schema_version = SCHEMA_VERSION, "SQLite database ready");
        Ok(db)
    }

    /// Opens an isolated in-memory SQLite database (intended for unit and integration tests).
    pub async fn open_in_memory() -> OreResult<Self> {
        let options = SqliteConnectOptions::from_str("sqlite::memory:")
            .map_err(|err| db_err("parse_memory_uri", err))?
            .foreign_keys(true);

        // Single connection ensures all queries share the exact same in-memory SQLite instance.
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .map_err(|err| db_err("open_in_memory", err))?;

        let db = Self {
            pool,
            vault_key: ephemeral_vault_key(),
        };
        db.ensure_schema().await?;
        Ok(db)
    }

    pub(crate) fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    pub(crate) fn vault_key(&self) -> [u8; 32] {
        self.vault_key
    }

    async fn ensure_schema(&self) -> OreResult<()> {
        let mut conn = self
            .pool
            .acquire()
            .await
            .map_err(|err| db_err("acquire_conn", err))?;

        conn.execute(SCHEMA_SQL)
            .await
            .map_err(|err| db_err("apply_schema", err))?;

        let existing: Option<String> =
            sqlx::query_scalar("SELECT value FROM schema_meta WHERE key = 'schema_version'")
                .fetch_optional(&mut *conn)
                .await
                .map_err(|err| db_err("read_schema_version", err))?;

        match existing.as_deref() {
            Some(SCHEMA_VERSION) => {}
            Some(old_ver) => {
                warn!(
                    old_ver,
                    expected = SCHEMA_VERSION,
                    "Alpha schema version mismatch; resetting tables cleanly"
                );
                drop(conn);
                self.reset_alpha_schema().await?;
            }
            None => {
                sqlx::query("INSERT INTO schema_meta (key, value) VALUES ('schema_version', ?1)")
                    .bind(SCHEMA_VERSION)
                    .execute(&mut *conn)
                    .await
                    .map_err(|err| db_err("write_schema_version", err))?;
            }
        }

        Ok(())
    }

    async fn reset_alpha_schema(&self) -> OreResult<()> {
        const DROP_SQL: &str = "
            PRAGMA foreign_keys = OFF;
            DROP TABLE IF EXISTS instance_mod_dependencies;
            DROP TABLE IF EXISTS instance_mod_records;
            DROP TABLE IF EXISTS app_secrets;
            DROP TABLE IF EXISTS secret_vault_fallback;
            DROP TABLE IF EXISTS play_sessions;
            DROP TABLE IF EXISTS meta_cache;
            DROP TABLE IF EXISTS app_settings;
            DROP TABLE IF EXISTS java_runtimes;
            DROP TABLE IF EXISTS instances;
            DROP TABLE IF EXISTS accounts;
            DROP TABLE IF EXISTS schema_meta;
            PRAGMA foreign_keys = ON;
        ";

        let mut conn = self
            .pool
            .acquire()
            .await
            .map_err(|err| db_err("acquire_reset_conn", err))?;

        conn.execute(DROP_SQL)
            .await
            .map_err(|err| db_err("drop_alpha_tables", err))?;
        conn.execute(SCHEMA_SQL)
            .await
            .map_err(|err| db_err("recreate_alpha_tables", err))?;
        sqlx::query("INSERT INTO schema_meta (key, value) VALUES ('schema_version', ?1)")
            .bind(SCHEMA_VERSION)
            .execute(&mut *conn)
            .await
            .map_err(|err| db_err("write_reset_schema_version", err))?;
        Ok(())
    }
}
