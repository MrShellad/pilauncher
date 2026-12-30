//! Hardware-accelerated `nsh-gpu` (`wgpu`) renderers for OreLauncher:
//! - [`Skin3DRenderer`] (`"ore.skin3d"`): articulated Minecraft humanoid + cape renderer.
//! - [`PanoramaRenderer`] (`"ore.panorama"`): 6-face Minecraft cubemap panorama renderer.

pub mod panorama;
pub mod skin3d;

pub use panorama::PanoramaRenderer;
pub use skin3d::Skin3DRenderer;
