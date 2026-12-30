# `ore-market-modrinth` (L2)

Modrinth Labrinth v2 public REST API marketplace adapter and `.mrpack` modpack format parser/extractor.

- **Layer**: L2 Infrastructure Adapter.
- **Public Contract**: `ModrinthMarketClient` (implementing `ore_ports::MarketplaceProvider`), `MrpackModpackAdapter` (implementing `ore_ports::ModpackFormatAdapter`), `build_search_url`, and `split_loaders_and_categories`.
- **Dependency Boundary**: Depends on `ore-domain`, `ore-ports`, `url`, `zip`, and `serde`. All network requests flow through injected `Arc<dyn Downloader>`; contains zero Modrinth brand assets or private client identifiers; forbids cross-L2 dependencies and UI crates.
