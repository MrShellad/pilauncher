# `ore-download` (L2)

Universal, business-agnostic download engine implementing `ore_ports::Downloader` and `ore_ports::MirrorProvider`.

## Responsibilities
- Dual-semaphore bounded concurrency (`net_semaphore` + `io_semaphore`) for Minecraft clients, libraries, game assets, mod loaders, mods/modpacks, and managed Java runtimes.
- Streaming zero-buffer downloads with on-the-fly multi-algorithm cryptographic verification (`SHA-1` / `SHA-256` / `SHA-512`).
- Single-stream HTTP `Range` resume (`>= 4 MiB`) and multi-part concurrent chunk acceleration (`>= 16 MiB`) with atomic `.part` -> `rename` replacement.
- Pure mirror URL routing (`official`, `bmclapi`, `auto_fallback`, `custom`) with automatic fallback on HTTP error or checksum mismatch.
- Per-host 429 `Retry-After` cooldown & circuit breaker (`HostGuard`), per-destination write serialization (`PathLockTable`), safe archive extraction (`Zip`/`Tar.Gz` with Zip-Slip rejection), and 100ms throttled progress snapshots.
