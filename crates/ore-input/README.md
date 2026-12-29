# `ore-input` (L2 Capability Crate)

Cross-platform native gamepad ingestion (`gilrs` on Windows/Linux/macOS, clean fallback on Android/headless), pure-function analog stick deadzone & repeat filtering, controller glyph family detection, and SteamOS / Gamescope environment inspection.

## Decoupling Boundaries
- **Depends only on**: `ore-domain` (L0), `ore-ports` (L1), `parking_lot`, `tracing`, and `gilrs` (desktop targets only).
- **Zero dependency on**: `ore-app-core`, `ore-nsh-bridge`, `nsh-*`, `sqlx`, or any other L2 crate.
- **Public contract**: Implements `ore_ports::InputSource` via `OreInputService`.
