# `ore-storage-sqlite` (L2)

Sole SQLite (`sqlx`, WAL + foreign keys) persistence and encrypted secret vault adapter for OreLauncher.

- **Layer**: L2 Infrastructure Adapter.
- **Public Contract**: `SqliteStorage`, `SqliteInstanceRepo`, `SqliteAccountRepo`, `SqliteJavaRepo`, `SqliteMetaCacheRepo`, `SqliteInstalledModRepo`, `SqliteSecretVault` (implementing `SecretStore` and `AppSecretStore` with AES-256-GCM encryption and platform-isolated key material in `platform.rs`).
- **Dependency Boundary**: Depends on `ore-domain`, `ore-ports`, `sqlx`, `tokio`, and cryptography crates. Only crate in the workspace permitted to depend on `sqlx`; forbids cross-L2 dependencies and UI crates.
