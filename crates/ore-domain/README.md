# `ore-domain` (L0)

Pure, IO-free core domain models, structured errors, redaction wrappers, and deterministic helper functions shared across all layers of OreLauncher.

- **Layer**: L0 Domain (bottom of the dependency graph).
- **Public Contract**: `OreError` / `OreResult`, `Redacted<T>` & `redact_sensitive_text`, `LocalizedText`, `Instance` & `EditionInstanceConfig`, `AccountSummary` / `AccountTokens` / `XboxFriend`, `AppSettings` (general, appearance, input, download, java, audio, backdrop, diagnostics), `TaskSnapshot` / `TaskStep`, `VersionCatalog`, `Market*` DTO models, `InstalledMod` / `InstalledContentPack`, and pure Java/version matching helpers.
- **Dependency Boundary**: Pure data crates only (`serde`, `uuid`, `chrono`, `thiserror`, `md-5`, `sha1`, `sha2`, `hex`). Strictly forbids any IO, HTTP, SQLite, Tokio runtime, OS API, or UI framework dependencies.
