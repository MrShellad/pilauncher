//! Read-only third-party desktop launcher adapters (**L2**).

mod at_gd_launcher;
mod copy_planner;
mod curseforge_app;
mod hmcl_pcl_official;
mod modrinth_app;
mod prism_mmc;

use std::sync::Arc;

use ore_ports::ExternalLauncherAdapter;

pub use at_gd_launcher::AtGdLauncherAdapter;
pub use curseforge_app::CurseForgeAppAdapter;
pub use hmcl_pcl_official::DotMinecraftAdapter;
pub use modrinth_app::ModrinthAppAdapter;
pub use prism_mmc::PrismMmcAdapter;

/// Builds the default pluggable registry of read-only external launcher adapters.
pub fn default_external_launcher_adapters() -> Vec<Arc<dyn ExternalLauncherAdapter>> {
    vec![
        Arc::new(PrismMmcAdapter::prism()),
        Arc::new(PrismMmcAdapter::multimc()),
        Arc::new(ModrinthAppAdapter),
        Arc::new(CurseForgeAppAdapter),
        Arc::new(DotMinecraftAdapter::hmcl()),
        Arc::new(DotMinecraftAdapter::pcl2()),
        Arc::new(DotMinecraftAdapter::official()),
        Arc::new(AtGdLauncherAdapter::atlauncher()),
        Arc::new(AtGdLauncherAdapter::gdlauncher()),
    ]
}
