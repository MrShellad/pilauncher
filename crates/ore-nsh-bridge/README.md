# `ore-nsh-bridge` (L4)

Thin NSH (`nsh-core`) native-module presentation bridge exposing `ore-app-core` use cases as `#[module]` APIs (`ore/launcher`) and `JsObject` DTOs for the TSX frontend.

- **Layer**: L4 Presentation Bridge.
- **Public Contract**: `register_all` / `typescript_declarations`, domain `modules/*` (`LauncherAccounts`, `LauncherApp`, `LauncherAudio`, `LauncherBackdrop`, `LauncherDiagnostics`, `LauncherDownloads`, `LauncherInput`, `LauncherInstances`, `LauncherJava`, `LauncherMarket`, `LauncherMods`, `LauncherPacks`, `LauncherScreenshots`, `LauncherSettings`, `LauncherStorage`, `LauncherTasks`, `LauncherVersions`), domain `dto/*`, and `ore-gpu-renderers` registration.
- **Dependency Boundary**: Depends on `ore-app-core`, `ore-domain`, `ore-ports`, `ore-event`, `ore-input`, `ore-diagnostics`, `ore-gpu-renderers`, and `nsh-core`. Strictly forbids direct SQLite, HTTP, Mojang metadata, or OS subprocess spawning.
