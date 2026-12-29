//! Persistence repository traits isolating SQLite from domain orchestration.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use ore_domain::{
    AccountSummary, AppSettings, InstalledModDependencyEdge, InstalledModRecord, Instance,
    InstanceStatus, JavaRuntime, OreResult, Redacted,
};
use uuid::Uuid;

/// Recorded play session entry for play-time tracking and crash history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaySessionRecord {
    /// Unique session ID.
    pub id: Uuid,
    /// Target instance ID.
    pub instance_id: Uuid,
    /// Optional account ID used during the session.
    pub account_id: Option<Uuid>,
    /// Launch timestamp (UTC).
    pub started_at: DateTime<Utc>,
    /// Exit timestamp (UTC), `None` while running.
    pub ended_at: Option<DateTime<Utc>>,
    /// Elapsed play duration in seconds.
    pub duration_secs: u64,
    /// OS process exit code.
    pub exit_code: Option<i32>,
    /// Sanitized crash summary if exited abnormally.
    pub crash_summary: Option<String>,
}

/// Cached upstream JSON metadata entry (e.g., Mojang version manifest).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaCacheEntry {
    /// Logical cache key.
    pub cache_key: String,
    /// Optional HTTP ETag header.
    pub etag: Option<String>,
    /// Raw JSON payload string.
    pub payload_json: String,
    /// Fetch timestamp (UTC).
    pub fetched_at: DateTime<Utc>,
}

/// Persistence contract for [`Instance`] records.
#[async_trait]
pub trait InstanceRepository: Send + Sync {
    /// Lists all instances ordered by `last_played_at DESC, created_at DESC`.
    async fn list(&self) -> OreResult<Vec<Instance>>;

    /// Finds an instance by ID.
    async fn get(&self, id: Uuid) -> OreResult<Option<Instance>>;

    /// Inserts or updates an instance record.
    async fn upsert(&self, instance: &Instance) -> OreResult<()>;

    /// Updates only the lifecycle status and `updated_at` timestamp.
    async fn update_status(&self, id: Uuid, status: InstanceStatus) -> OreResult<()>;

    /// Records added play time and updates `last_played_at`.
    async fn add_play_time(
        &self,
        id: Uuid,
        delta_secs: u64,
        played_at: DateTime<Utc>,
    ) -> OreResult<()>;

    /// Deletes an instance record by ID. Returns `true` if a row was deleted.
    async fn delete(&self, id: Uuid) -> OreResult<bool>;
}

/// Persistence contract for [`AccountSummary`] metadata.
#[async_trait]
pub trait AccountRepository: Send + Sync {
    /// Lists all saved accounts.
    async fn list(&self) -> OreResult<Vec<AccountSummary>>;

    /// Finds an account by internal ID.
    async fn get(&self, id: Uuid) -> OreResult<Option<AccountSummary>>;

    /// Returns the currently active account, if any.
    async fn get_active(&self) -> OreResult<Option<AccountSummary>>;

    /// Inserts or updates an account summary.
    async fn upsert(&self, account: &AccountSummary) -> OreResult<()>;

    /// Marks `id` as the single active account atomically.
    async fn set_active(&self, id: Uuid) -> OreResult<()>;

    /// Removes an account metadata row. Returns `true` if deleted.
    async fn delete(&self, id: Uuid) -> OreResult<bool>;
}

/// Persistence contract for discovered/managed [`JavaRuntime`] records.
#[async_trait]
pub trait JavaRepository: Send + Sync {
    /// Lists all cached Java runtimes.
    async fn list(&self) -> OreResult<Vec<JavaRuntime>>;

    /// Inserts or updates a Java runtime record keyed by executable path.
    async fn upsert(&self, runtime: &JavaRuntime) -> OreResult<()>;

    /// Removes a Java runtime record by ID.
    async fn delete(&self, id: Uuid) -> OreResult<bool>;
}

/// Persistence contract for [`AppSettings`].
#[async_trait]
pub trait SettingsRepository: Send + Sync {
    /// Loads the full settings object, falling back to defaults for missing sections.
    async fn load(&self) -> OreResult<AppSettings>;

    /// Persists all settings sections atomically.
    async fn save(&self, settings: &AppSettings) -> OreResult<()>;
}

/// Persistence contract for [`PlaySessionRecord`] history.
#[async_trait]
pub trait PlaySessionRepository: Send + Sync {
    /// Inserts a newly started session.
    async fn record_start(&self, session: &PlaySessionRecord) -> OreResult<()>;

    /// Finalizes a session on game exit.
    async fn record_finish(&self, session: &PlaySessionRecord) -> OreResult<()>;

    /// Lists the most recent sessions for an instance.
    async fn list_recent(&self, instance_id: Uuid, limit: u32)
    -> OreResult<Vec<PlaySessionRecord>>;
}

/// Persistence contract for cached upstream metadata JSON payloads.
#[async_trait]
pub trait MetaCacheRepository: Send + Sync {
    /// Reads a cached payload by `cache_key`.
    async fn get(&self, cache_key: &str) -> OreResult<Option<MetaCacheEntry>>;

    /// Inserts or replaces a cached payload.
    async fn put(&self, entry: &MetaCacheEntry) -> OreResult<()>;

    /// Returns the number of cached metadata entries currently persisted.
    async fn count(&self) -> OreResult<u64>;

    /// Deletes all cached metadata entries and returns the number of rows removed.
    async fn clear(&self) -> OreResult<u64>;
}

/// Encrypted key-value persistence contract for non-account application secrets
/// (such as optional HTTP/SOCKS5 proxy passwords) that must never be stored in plaintext JSON.
#[async_trait]
pub trait AppSecretStore: Send + Sync {
    /// Encrypts and persists `value` under `key`.
    async fn set_secret(&self, key: &str, value: &Redacted<String>) -> OreResult<()>;

    /// Loads and decrypts the secret stored under `key`, if present.
    async fn get_secret(&self, key: &str) -> OreResult<Option<Redacted<String>>>;

    /// Deletes the secret stored under `key`. Returns `true` if a row was removed.
    async fn delete_secret(&self, key: &str) -> OreResult<bool>;
}

/// Persistence contract for marketplace-installed mod metadata and directed dependency edges.
#[async_trait]
pub trait ModDependencyRepository: Send + Sync {
    /// Atomically upserts an installed mod record and replaces its outgoing dependency edges.
    async fn upsert_mod_with_dependencies(
        &self,
        record: &InstalledModRecord,
        dependencies: &[InstalledModDependencyEdge],
    ) -> OreResult<()>;

    /// Lists all persisted marketplace mod records for `instance_id`.
    async fn list_mods(&self, instance_id: Uuid) -> OreResult<Vec<InstalledModRecord>>;

    /// Lists all persisted dependency edges for `instance_id`.
    async fn list_dependencies(
        &self,
        instance_id: Uuid,
    ) -> OreResult<Vec<InstalledModDependencyEdge>>;

    /// Updates `file_name` when a mod is enabled/disabled (`.jar` <-> `.jar.disabled`).
    async fn rename_mod_file(
        &self,
        instance_id: Uuid,
        old_file_name: &str,
        new_file_name: &str,
    ) -> OreResult<()>;

    /// Deletes persisted mod record (and cascades its outgoing dependency edges) when its file is removed.
    async fn delete_by_file_name(&self, instance_id: Uuid, file_name: &str) -> OreResult<bool>;
}
