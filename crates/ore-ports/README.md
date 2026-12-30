# `ore-ports` (L1)

Abstract trait contracts (Hexagonal Architecture ports) decoupling L3 application orchestration (`ore-app-core`) from all L2 infrastructure adapters.

- **Layer**: L1 Ports & Contracts.
- **Public Contract**: `InstanceRepository`, `AccountRepository`, `SettingsRepository`, `MetaCacheRepository`, `JavaRuntimeRepository`, `InstalledModRepository`, `SecretStore`, `AppSecretStore`, `Downloader`, `MirrorProvider`, `AuthProvider`, `EditionRuntime`, `InstanceFilesystemGuard`, `ContentArchiveInspector`, `VersionCatalogSource`, `MarketplaceProvider`, `ModpackFormatAdapter`, `JavaRuntimeManager`, `InputSource`, `AudioBackend`, `MusicCatalogScanner`, `PanoramaCatalogSource`, and `ProcessHandle`.
- **Dependency Boundary**: Depends only on `ore-domain`, `async-trait`, and `tokio_util::sync::CancellationToken`. Zero dependency on any L2, L3, L4, or UI crate.
