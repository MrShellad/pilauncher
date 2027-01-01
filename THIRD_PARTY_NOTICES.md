# Third-Party Notices & Attributions

PiLauncher is licensed under the **GNU General Public License v3.0 only (`GPL-3.0-only`)**.
See [LICENSE](LICENSE) for full terms.

This document acknowledges upstream open-source projects whose libraries, design systems,
or architectural references contribute to PiLauncher.

---

## 1. Native Shell (`longbridge/nsh`)
- **Repository**: https://github.com/longbridge/nsh
- **Usage**: Cross-platform native UI engine (`nsh-core`, `nsh-base`, `nsh-engine`, `nsh-testing`, and platform renderers).

## 2. `nsh-oreui` (OreUI-NSH)
- **Repository**: https://github.com/MrShellad/OreUI-NSH
- **License**: MIT
- **Usage**: Minecraft Bedrock Ore UI cross-platform component library and theme system for NSH.

## 3. Modrinth Open-Source Packages (`modrinth/code`)
- **Repository**: https://github.com/modrinth/code
- **Modrinth Branding Notice**: PiLauncher does **not** use any Modrinth branding assets, logos,
  trademarks, or Modrinth-exclusive API Client IDs (`All rights reserved. © 2020-2025 Rinth, Inc.`).
- **Modrinth Public API v2 (`https://api.modrinth.com/v2`)**:
  - **Usage**: Live mod/shader/resourcepack/modpack catalog search, project details, version & dependency resolution, and verified CDN downloads via `crates/ore-market-modrinth` using PiLauncher's own `User-Agent` header. Zero Modrinth logos, trademarks, or proprietary brand assets are used.
- **`daedalus`** (`packages/daedalus`):
  - **License**: MIT (Copyright © 2024 Rinth, Inc.)
  - **Usage**: Architectural reference for partial mod loader profile merging (`crates/ore-meta-mojang/src/loaders.rs` referencing `packages/daedalus/src/modded.rs`: Vanilla + Loader library override deduplication, `arguments.{jvm,game}` concatenation, and Forge/NeoForge `processors` + `data` models).
- **`@modrinth/assets` (`packages/assets/icons/`)**:
  - **License**: GNU GPL v3.0 (Copyright © Rinth, Inc. and contributors)
  - **Usage**: Non-brand open-source loader, marketplace category, and action SVG icons (`vanilla`, `neoforge`, `fabric`, `forge`, `quilt`, `box-import`, `package-open`, and `cat-*` category icons adapted from `packages/assets/icons/tags/categories/`) rendered via `ui/src/components/OreIcon.tsx`. Modrinth proprietary branding (`packages/assets/branding/`) is strictly excluded.
- **`theseus` (`packages/app-lib`) & `app-frontend` (`apps/app-frontend`)**:
  - **License**: GNU GPL v3.0-only (Copyright © Rinth, Inc. and contributors)
  - **Usage**: Architectural reference for per-setting atomic auto-save in instance configuration (`InstanceDetailPage.tsx`), global default game settings & launch hooks (`crates/ore-domain/src/settings.rs` referencing `packages/app-lib/src/state/settings.rs`), JRE platform discovery conventions (`crates/ore-java` referencing `packages/app-lib/src/util/jre.rs`), dual network/IO semaphore & `Retry-After` / sliding-window failure fence patterns (`crates/ore-download/src/core/retry.rs` & `crates/ore-download/src/host_guard.rs` referencing `packages/app-lib/src/util/fetch.rs`), Mojang OS/arch platform rule evaluation (`crates/ore-meta-mojang/src/rules.rs` referencing `packages/app-lib/src/util/platform.rs`), Mojang Vanilla & Mod Loader client/libraries/natives/log4j/legacy-assets download planning edge cases (`crates/ore-meta-mojang/src/planner.rs` referencing `packages/app-lib/src/launcher/download.rs`), Forge/NeoForge installer processor execution & `[maven:coord]`/`{KEY}` resolution (`crates/ore-edition-java/src/core/processors.rs` referencing `packages/app-lib/src/launcher/mod.rs` & `args.rs`), Java launch argument assembly (`crates/ore-edition-java/src/core/args.rs` referencing `packages/app-lib/src/launcher/args.rs`), external launcher instance discovery & metadata schemas for MultiMC/PrismLauncher/CurseForge/ATLauncher/GDLauncher (`crates/ore-pack-transfer/src/core/{mmc_codec,external_parsers}.rs` & `crates/ore-pack-transfer/src/launchers/{prism_mmc,curseforge_app,at_gd_launcher}.rs` referencing `packages/app-lib/src/api/pack/import/`), toggle-invariant `(normalized_name, size, mtime_ns)` mod file fingerprint caching, batch SHA-1 version/update lookups (`POST /v2/version_files` & `POST /v2/version_files/update`), same-hash update false-positive filtering, and `.disabled`-preserving mod update application (`crates/ore-app-core/src/services/mod_service/`, `mod_icons.rs`, `mod_platform_cache.rs`, and `crates/ore-market-modrinth/src/client.rs` referencing `packages/app-lib/src/state/instances/commands/{sync_content_files,check_content_updates,apply_content_update}.rs` & `state/cache.rs`), official vanilla Minecraft default skin CDN texture keys (`crates/ore-app-core/src/services/wardrobe.rs` referencing `packages/app-lib/src/api/minecraft_skins/assets/default/default_skins.rs`, excluding all Modrinth-branded skin packs), and Microsoft/Xbox/Minecraft authentication protocol reference.
    Every adapted source file carries an explicit module-level attribution header noting upstream source and modifications.

## 4. Lucide Icons
- **Repository**: https://github.com/lucide-icons/lucide
- **License**: ISC License (Copyright © Lucide Contributors)
- **Usage**: Standard 24×24 SVG vector icon paths adapted in `ui/src/components/OreIcon.tsx` and rendered natively via NSH `Canvas` / `Path2D`.

## 5. Mojang Metadata & Minecraft Wiki Artwork
- **Mojang Piston Meta**: Official Java Edition version catalog fetched from `https://piston-meta.mojang.com/mc/game/version_manifest_v2.json` via `crates/ore-meta-mojang`.
- **Minecraft Wiki (`https://minecraft.wiki/`)**: Official update Key Artwork thumbnails resolved and locally cached via `crates/ore-meta-mojang` (`artwork.rs`) solely for displaying update cover previews. Minecraft is a trademark of Mojang Synergies AB; PiLauncher is an unofficial open-source launcher not affiliated with Mojang or Microsoft.

## 6. Fusion Pixel Font (`TakWolf/fusion-pixel-font`)
- **Repository**: https://github.com/TakWolf/fusion-pixel-font
- **License**: SIL Open Font License 1.1 (`ui/assets/fonts/OFL.txt`)
- **Usage**: `fusion-pixel-12px-proportional-zh_hans.ttf` bundled under `ui/assets/fonts/` and registered dynamically via NSH for crisp Minecraft Bedrock-style proportional pixel player names and badges.

## 7. `qrcode` (Rust QR Code Generator)
- **Repository**: https://github.com/kennytm/qrcode-rust
- **License**: MIT / Apache-2.0
- **Usage**: Pure-Rust ISO/IEC 18004 QR code matrix generation (`crates/ore-nsh-bridge/src/dto.rs`) for Microsoft Device Code sign-in modal scanning.

## 8. `sysinfo` (Cross-Platform System Information)
- **Repository**: https://github.com/GuillaumeGomez/sysinfo
- **License**: MIT
- **Usage**: Lightweight cross-platform physical RAM & available memory inspection (`crates/ore-app-core/src/system_memory.rs`) powering dynamic JVM memory limits and OS headroom reservation.

## 9. Motion Prompt (`showheyohtaki/motion-prompt`)
- **Repository**: https://github.com/showheyohtaki/motion-prompt
- **License**: MIT (Copyright © Shohei Ohtaki)
- **Usage**: Named landing-page and UI micro-interaction choreography vocabulary, timing, and easing inspiration adapted into `piportal/ore-ui-web` (`src/styles/motion.css`, `src/motion/primitives.tsx`) alongside `nsh-oreui` Bedrock 1.27 design tokens.

## 10. Android Minecraft Runtime & Controls Ecosystem References
- **PojavLauncher (`PojavLauncherTeam/PojavLauncher`) & ZalithLauncher 2 (`ZalithLauncher/ZalithLauncher2` v2.9.3)**:
  - **Repositories**: https://github.com/PojavLauncherTeam/PojavLauncher · https://github.com/ZalithLauncher/ZalithLauncher2
  - **License**: GNU GPL v3.0
  - **Usage**: Open-source Android bionic OpenJDK JNI execution core (`libpojavexec.so`, `libpojavexec_awt.so`, `libawt_xawt.so`, `libawt_headless.so`, `libdriver_helper.so`, `liblinkerhook.so`, `libexithook.so`, `libbytehook.so`, `libjsound.so`, `libflite*.so`, `libunpack200.so`, JNA 5.19.1 `libjnidispatch.so`), `MioLibPatcher.jar` (GPL-3.0 JVM agent patching LWJGL native hash checks & Java 25 OSHI FFM libc calls on Android), and LWJGL 3.3.3 / 3.4.1 Android runtime bundles staged via `platforms/android-runner/sync-android-runtime.ps1`, alongside JNI bridge adapters (`CallbackBridge.java`, `ZLBridge.java`, `LoggerBridge.java`, `ZLNativeInvoker.java`, `SdlBridge.java`, `VMLauncher.java`) and community `controlDataList` touch layout JSON import (`ControlLayoutCodec.kt`). Zero upstream launcher UI, brand assets, or package identifiers are used.
- **Simple DirectMedia Layer 3 (`libsdl-org/SDL` Android Java bindings & `libSDL3.so` / `libSDL2.so`)**:
  - **Repository**: https://github.com/libsdl-org/SDL
  - **License**: zlib License (with Android SDL3 surface/IME integration adapted from ZalithLauncher 2 under GNU GPL v3.0)
  - **Usage**: `org.libsdl.app.*` Android Java bindings and `libSDL3.so` / `libSDL2.so` required by Minecraft 26.3+ / LWJGL 3.4.1 SDL3 windowing and input subsystems.
- **Android OpenJDK Builds (`AngelAuraMC/angelauramc-openjdk-build` & `PojavLauncherTeam/android-openjdk-build-multiarch`)**:
  - **Repositories**: https://github.com/AngelAuraMC/angelauramc-openjdk-build · https://github.com/PojavLauncherTeam/android-openjdk-build-multiarch
  - **License**: GNU GPL v2.0 with Classpath Exception
  - **Usage**: Managed Android bionic OpenJDK 8/17/21/25 runtime downloads (`crates/ore-java/src/core/android_openjdk.rs` & `crates/ore-java/src/download.rs`), fetched on demand at runtime and never statically linked into PiLauncher.
- **MobileGlues & GL4ES**:
  - **Usage**: Dynamically loaded OpenGL-to-GLES renderer targets registered in `RendererRegistry.kt` (`libmobileglues.so` for modern Minecraft 1.17–1.21+ over GLES 3.2; `libgl4es_114.so` MIT-licensed legacy fallback for Minecraft 1.7.10–1.16.5).
- **TouchController (`TouchController/TouchController`)**:
  - **Repository**: https://github.com/TouchController/TouchController
  - **License**: LGPL-3.0 / MIT (upstream protocol & mod)
  - **Usage**: Open local-socket multi-touch proxy protocol implemented in `platforms/android-runner/app/src/main/kotlin/org/orelauncher/android/controls/TouchControllerBridge.kt` to deliver native Bedrock-style touch events when a user installs the optional TouchController mod.

