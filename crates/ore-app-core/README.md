# `ore-app-core` (L3)

UI-agnostic application orchestration layer (UseCase services, task pipeline coordination, and composition root `bootstrap.rs`).

- **Layer**: L3 Application Core.
- **Public Contract**: `AppContext` (bootstrapped via `AppContext::open_data_dir` / `open_ephemeral`) exposing `AccountService`, `InstanceService`, `VersionService`, `JavaService`, `SettingsService`, `StorageService`, `MarketplaceService`, `ModService`, `PackService`, `ScreenshotService`, `AudioService`, `BackdropService`, `TaskService`, and `DownloadService`.
- **Dependency Boundary**: All service business logic depends strictly on `ore-domain`, `ore-ports`, and `ore-event` traits; only `bootstrap.rs` (composition root) wires concrete L2 adapters. Strictly forbids `ore-nsh-bridge` and all `nsh-*` UI crates.
