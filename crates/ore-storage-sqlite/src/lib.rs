//! SQLite (`sqlx`) persistence crate (**L2**).
//!
//! This is the **only** crate in the workspace allowed to depend on `sqlx`.
//! All consumers interact strictly through `ore_ports` repository traits.

mod accounts;
mod convert;
mod instances;
mod java_runtimes;
mod meta_cache;
mod mod_dependencies;
mod platform;
mod pool;
mod secrets;
mod sessions;
mod settings;

pub use pool::{SCHEMA_VERSION, SqliteDatabase};
