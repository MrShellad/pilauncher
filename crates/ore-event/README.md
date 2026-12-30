# `ore-event` (L1)

Lightweight broadcast event bus decoupled from storage, networking, and UI frameworks.

- **Layer**: L1 Event Bus.
- **Public Contract**: `EventBus` and `OreEvent` (covering accounts, instances, settings, tasks, Java runtimes, and game lifecycle notifications).
- **Dependency Boundary**: Depends only on `ore-domain`, `tokio::sync`, and `uuid`. Zero dependency on any L2, L3, L4, or UI crate.
