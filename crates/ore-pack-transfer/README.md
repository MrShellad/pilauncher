# `ore-pack-transfer` (L2)

Bidirectional modpack archive codecs and read-only external launcher migration adapters implementing `ore-ports::{PackArchiveReader, PackArchiveWriter, ExternalLauncherAdapter}`.

## Responsibilities
- **Native `.pipack` codec**: parses, validates, clamps, extracts, and writes `pipack.index.json` alongside declarative `pipack/theme.json` visual assets (layered parallax, 3D cubemap panorama, HeroLogo, HomePage layout presets, docs, optional BGM).
- **Cross-launcher pack codecs**: bidirectional support for `.mrpack`, CurseForge `.zip`, MultiMC/Prism `.zip`, and MCBBS/HMCL `.zip` via canonical `ore-domain::PortablePackSpec`.
- **Read-only external launcher migration**: discovers and plans safe, credential-free file migrations from PrismLauncher (including Steam Deck Flatpak), MultiMC, Modrinth App, CurseForge App, HMCL, PCL2, Official `.minecraft`, ATLauncher, and GDLauncher.

## Dependency Boundaries
- Allowed internal crates: `ore-domain` (L0) and `ore-ports` (L1) only.
- OS-specific path discovery (`#[cfg(target_os = ...)]`) is isolated strictly inside `src/platform/`.
- Blocking archive and filesystem traversal is always offloaded via `tokio::task::spawn_blocking`.
