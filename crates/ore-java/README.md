# `ore-java` (L2 Capability Crate)

Cross-platform Java runtime discovery, binary inspection, version matching, and managed JRE download implementation of `ore_ports::JavaManager`.

## Responsibilities
- Discover system-installed JDK/JRE runtimes across Windows, macOS, and Linux/SteamOS (`platform/`).
- Probe Java executables safely via `<java_home>/release` and `java -XshowSettings:properties -version` without external helper JARs (`core/parser.rs`).
- Select the highest-priority matching runtime for a target major version & CPU architecture (`core/matcher.rs`).
- Download, checksum-verify (SHA-256 / SHA-1), and atomically extract launcher-managed JREs from Eclipse Adoptium, Mojang Official Runtime Manifest, and Azul Zulu (`download.rs`).

## Dependency Boundary
Depends only on `ore-domain`, `ore-ports`, and mature Rust crates. Zero dependencies on SQLite, NSH, UI, or other L2 crates.
