# `ore-market-curseforge` (L2)

CurseForge Core API v1 marketplace adapter and CurseForge `.zip` (`manifest.json`) modpack format parser/extractor.

- **Layer**: L2 Infrastructure Adapter.
- **Public Contract**: `CurseForgeMarketClient` (implementing `ore_ports::MarketplaceProvider`), `CurseForgeModpackAdapter` (implementing `ore_ports::ModpackFormatAdapter`), `resolve_curseforge_api_key` (`ORE_CURSEFORGE_API_KEY`, wrapped in `Redacted`), and `build_search_url`.
- **Dependency Boundary**: Depends on `ore-domain`, `ore-ports`, `url`, `zip`, and `serde`. All network requests flow through injected `Arc<dyn Downloader>` without bypassing author distribution flags; forbids cross-L2 dependencies and UI crates.
