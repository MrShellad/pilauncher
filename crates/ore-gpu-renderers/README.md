# `ore-gpu-renderers`

Hardware-accelerated `nsh-gpu` (`wgpu`) renderers for OreLauncher (`ore.skin3d` articulated Minecraft character renderer and `ore.panorama` 6-face cubemap panorama renderer).

- **Layer**: L4-GPU presentation adapter (registered into NSH by `ore-nsh-bridge`).
- **Public Contract**: Exports [`Skin3DRenderer`] and [`PanoramaRenderer`] implementing `nsh_gpu::GpuRenderer`.
- **Dependency Boundary**: Depends only on `ore-domain`, `nsh-core`, `nsh-gpu`, and local image/archive decoding crates (`png`, `zip`, `serde_json`); zero dependency on `ore-app-core`, SQLite, or networking.
