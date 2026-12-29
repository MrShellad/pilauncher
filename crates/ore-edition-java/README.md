# `ore-edition-java` (L2)

Minecraft: Java Edition runtime engine implementing [`ore_ports::EditionRuntime`].

## Responsibilities
- Resolve Vanilla deployment plans through injected [`ore_ports::JavaMetadataSource`].
- Execute multi-stage verified downloads (Client JAR, Log4j2 XML config, Maven libraries, native classifier JARs, and shared Mojang assets) through injected [`ore_ports::Downloader`].
- Scaffold isolated per-instance directories (`instances/<slug>/{saves,resourcepacks,shaderpacks,logs,screenshots,natives}`).
- Extract legacy OS native libraries safely (Zip-Slip protection + `extract.exclude` + `META-INF/` filtering) and materialize legacy `virtual` / `map_to_resources` assets.
- Verify deployed instance file integrity offline and emit structured [`ore_ports::InstanceReadinessReport`].

## Dependency Boundary
Depends strictly on `ore-domain`, `ore-ports`, and standard ecosystem crates—zero direct dependency on sibling L2 crates (`ore-meta-mojang`, `ore-download`, `ore-java`, `ore-storage-sqlite`).
