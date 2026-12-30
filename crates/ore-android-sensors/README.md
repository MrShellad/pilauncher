# `ore-android-sensors`

Isolated Android NDK `ASensorManager` / `ALooper` motion-sensor leaf crate powering mobile gyroscope wallpaper parallax.

- **Platform boundary**: All `unsafe` NDK FFI calls are confined to `src/platform/android.rs` under `#[cfg(target_os = "android")]` with explicit `// SAFETY:` comments, keeping the rest of the OreLauncher workspace 100% `unsafe_code = "forbid"`.
- **Non-Android targets**: Compiles as a zero-`unsafe`, zero-thread no-op stub on Windows, Linux, and macOS.
- **Dependency direction**: Leaf crate with zero `ore-*` dependencies; consumed exclusively by `ore-input`.
