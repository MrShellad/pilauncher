# OreLauncher Android Runner (`platforms/android-runner`)

Single-APK dual-process Android host for OreLauncher (`minSdk = 26`, `targetSdk = 35`, `arm64-v8a`), designed per [docs/android-runtime-plan.md](../../docs/android-runtime-plan.md).

## Process Topology

1. **Main Process (`org.orelauncher.app` — `LauncherActivity`)**
   - Forces `sensorLandscape` edge-to-edge layout and embeds NSH 0.11's `com.longbridge.nsh.NshView`.
   - Starts `AndroidBridgeServer` listening on app-private `<filesDir>/run/android-bridge.sock` (`0700` dir, `0600` socket, kernel `SO_PEERCRED` UID check + random 256-bit `ORE_ANDROID_BRIDGE_TOKEN` handshake).
   - Injects `ORE_ANDROID_BRIDGE_SOCK` and `ORE_ANDROID_BRIDGE_TOKEN` before `libnsh.so` loads so Rust core crates (`ore-edition-java`, `ore-app-core`) communicate over pure-safe `tokio::net::UnixStream` with zero Rust JNI `unsafe`.
2. **Isolated Game Process (`org.orelauncher.app:game` — `GameActivity`)**
   - Receives **only** a single-use random `session_id` + private `game-link.sock` path via `Intent` (zero Microsoft tokens or raw JVM args ever enter Android `Intent`s or `logcat`).
   - Claims the launch payload once over `GameProcessLink`, streams live logs back to OreUI, and cleanly frees OpenJDK/EGL state upon process exit.
3. **Isolated Worker Process (`org.orelauncher.app:worker` — `HeadlessJavaService`)**
   - Executes short-lived Forge / NeoForge installer processors without polluting the main process.

## Prerequisites

- Rust toolchain with `aarch64-linux-android` target (`rustup target add aarch64-linux-android`)
- Android SDK (`API 35+`) & Android NDK (`r26+` / `r30`)
- JDK 17 or 21 (Android Studio JBR works out of the box)

## Build Commands

```powershell
# Stage UI bundle + cross-compile libnsh.so + sync NSH Java runtime + assemble Debug APK
powershell -File platforms/android-runner/build-android.ps1

# Stage UI + Rust arm64-v8a libnsh.so only (when building APK inside Android Studio)
powershell -File platforms/android-runner/build-android.ps1 -SkipGradle
```

To build directly inside Android Studio, run `build-android.ps1 -SkipGradle` once and open `platforms/android-runner/` as an Android Gradle project.

## Native & Runtime Artifact Staging (For Live Minecraft Launch)

`libore_jre_exec.so` is compiled automatically via Gradle CMake from `app/src/main/cpp/ore_jre_exec.cpp`.
To run live Minecraft Java Edition on a physical ARM64 Android device, stage the following open-source binary artifacts:

| Artifact | Target Path | Purpose |
| :--- | :--- | :--- |
| `libmobileglues.so` | `app/src/main/jniLibs/arm64-v8a/libmobileglues.so` | Default OpenGL -> GLES 3.2 renderer (MC 1.17–1.21+) |
| `libgl4es_114.so` | `app/src/main/jniLibs/arm64-v8a/libgl4es_114.so` | Legacy OpenGL fallback renderer (MC 1.7.10–1.16.5) |
| `libopenal.so` | `app/src/main/jniLibs/arm64-v8a/libopenal.so` | OpenAL Soft audio backend |
| `lwjgl-glfw-classes.jar` | `<app filesDir>/runtime/lwjgl-glfw-classes.jar` | LWJGL3-Android class bridge |
| Managed Android OpenJDK 8/17/21 | Downloaded automatically by `ore-java` into `<managed_root>` | ARM64 bionic OpenJDK runtime (`libjli.so` / `libjvm.so`) |

Without those runtime binaries staged, `GameActivity` gracefully stays in interactive dual-process verification mode so you can still test UDS handshakes, live log streaming, OreUI virtual touch controls, PointerCapture, and gamepad routing on any device or emulator.
