//! NSH `#[module]` surface for `app`.

use nsh_core::prelude::*;
use ore_app_core::is_msa_client_configured;
use ore_input::detect_steam_os_env;

use crate::dto::{HostMemoryBudgetDto, PlatformSummaryDto};
use crate::runtime::current_host_memory_budget;

/// Application bootstrap and host platform inspection module.
#[module]
pub struct LauncherApp;

#[module]
impl LauncherApp {
    /// Returns host platform, architecture, Steam Deck / Gamescope detection, and MSA client status.
    pub fn platform_summary() -> PlatformSummaryDto {
        let msa_client_configured = is_msa_client_configured();
        let steam_env = detect_steam_os_env();
        let force_onboarding = std::env::var("ORE_FORCE_ONBOARDING")
            .ok()
            .map(|raw| {
                matches!(
                    raw.trim().to_ascii_lowercase().as_str(),
                    "1" | "true" | "yes" | "on"
                )
            })
            .unwrap_or(false);

        PlatformSummaryDto {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            os: std::env::consts::OS.to_owned(),
            arch: std::env::consts::ARCH.to_owned(),
            is_steam_deck: steam_env.is_steam_deck_or_gamescope(),
            is_gamescope_session: steam_env.is_gamescope_session,
            msa_client_configured,
            force_onboarding,
        }
    }

    /// Reads the host OS's actual physical RAM and current available memory, returning
    /// safe JVM `-Xmx` / `-Xms` allocation bounds with OS & occupancy headroom reserved.
    pub fn host_memory() -> HostMemoryBudgetDto {
        HostMemoryBudgetDto::from(current_host_memory_budget())
    }

    /// Registers the embedded Fusion Pixel 12px Proportional font with NSH's native text renderer
    /// and returns its exact registered `fontFamily` name for TSX `style={{ fontFamily }}`.
    pub async fn register_pixel_font() -> Result<String, String> {
        let bytes = crate::embedded_fonts::pixel_font_bytes().await?;
        nsh_core::prelude::register_font(bytes)
            .await
            .map_err(|err| format!("failed to register pixel font: {err}"))
    }

    /// Registers the embedded OPPO Sans 4.0 font (`OPPOSans4.ttf`) with NSH's native text
    /// renderer and returns its exact registered `fontFamily` name.
    pub async fn register_oppo_font() -> Result<String, String> {
        let bytes = crate::embedded_fonts::oppo_font_bytes().await?;
        nsh_core::prelude::register_font(bytes)
            .await
            .map_err(|err| format!("failed to register OPPO Sans font: {err}"))
    }
}
