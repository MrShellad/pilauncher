# `ore-audio` (L2)

Non-blocking launcher background music playback engine (`rodio`) and read-only Minecraft/custom-folder audio catalog scanner.

- **Layer**: L2 Infrastructure Adapter.
- **Public Contract**: `RodioAudioBackend` (implementing `ore_ports::AudioBackend`) and `DefaultMusicCatalogScanner` (implementing `ore_ports::MusicCatalogScanner`) supporting local Minecraft menu tracks (under explicit user consent) and user-selected custom music directories.
- **Dependency Boundary**: Depends on `ore-domain`, `ore-ports`, and `rodio`. Isolates audio thread lifecycle behind `ore-ports`; forbids cross-L2 dependencies and UI crates.
