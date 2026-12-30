# `ore-meta-mojang` (L2)

Official Mojang `version_manifest_v2.json`, per-version metadata, major-version catalog grouping, version key-art caching, and Vanilla asset/library download plan builder.

- **Layer**: L2 Infrastructure Adapter.
- **Public Contract**: `MojangMetaClient`, `MojangMetadataSource` (implementing `ore_ports::VersionCatalogSource`), `VersionArtSpec`, and pure version grouping/metadata parsers.
- **Dependency Boundary**: Depends on `ore-domain`, `ore-ports`, and `serde`. All HTTP requests flow strictly through injected `Arc<dyn Downloader>` (zero direct `reqwest` dependency); forbids cross-L2 dependencies and UI crates.
