mod defaults;
mod queries;
mod schema;
mod translations;

pub use defaults::default_site_config;
pub use queries::{load_push_messages, load_releases, load_site_config, parse_dt, promote_due_scheduled_releases};
pub use translations::default_site_translations;

use std::path::Path;
use std::str::FromStr;

use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};

use crate::{
    config::AppConfig,
    error::{AppError, AppResult},
};

pub async fn init_pool_and_migrate(config: &AppConfig) -> AppResult<SqlitePool> {
    if let Some(file_part) = config
        .database_url
        .strip_prefix("sqlite://")
        .map(|s| s.split('?').next().unwrap_or(s))
        && !file_part.is_empty()
        && file_part != ":memory:"
        && let Some(parent) = Path::new(file_part).parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| AppError::Storage(e.to_string()))?;
    }

    let opts = SqliteConnectOptions::from_str(&config.database_url)
        .map_err(|e| AppError::Internal(format!("invalid database url: {e}")))?
        .create_if_missing(true)
        .foreign_keys(true);

    let pool = SqlitePool::connect_with(opts).await?;

    sqlx::query("PRAGMA journal_mode = WAL;").execute(&pool).await?;
    sqlx::query("PRAGMA synchronous = NORMAL;").execute(&pool).await?;
    sqlx::query("PRAGMA temp_store = MEMORY;").execute(&pool).await?;
    sqlx::query("PRAGMA busy_timeout = 5000;").execute(&pool).await?;
    sqlx::query("PRAGMA cache_size = -32000;").execute(&pool).await?;
    let _ = sqlx::query("PRAGMA mmap_size = 134217728;").execute(&pool).await;

    schema::run_schema(&pool).await?;
    defaults::seed_defaults(&pool, config).await?;
    Ok(pool)
}

