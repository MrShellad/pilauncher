//! NSH `#[module]` surface for `input`.

use nsh_core::prelude::*;
use ore_domain::{GamepadGlyphStyle, InputRoutingMode};
use ore_ports::InputSource;

use crate::dto::{GyroParallaxDto, InputPollStateDto};
use crate::runtime::shared_input_service;

/// Native gamepad ingestion, game-running mute gate, and SteamOS virtual keyboard bridge module.
#[module]
pub struct LauncherInput;

#[module]
impl LauncherInput {
    /// Drains queued semantic gamepad navigation actions and returns live modality/controller state
    /// in a single throttled bridge snapshot.
    pub fn poll_state() -> InputPollStateDto {
        let svc = shared_input_service();
        let modality = svc.current_modality();
        let actions: Vec<String> = svc
            .drain_actions()
            .into_iter()
            .map(|a| a.as_str().to_owned())
            .collect();
        let glyph_style = modality
            .glyph_style()
            .unwrap_or_else(|| {
                if svc.steam_os_environment().is_steam_deck_or_gamescope() {
                    GamepadGlyphStyle::SteamDeck
                } else {
                    GamepadGlyphStyle::Xbox
                }
            })
            .as_str()
            .to_owned();

        InputPollStateDto {
            modality: modality.kind_str().to_owned(),
            glyph_style,
            connected_gamepad: svc.connected_gamepad_name(),
            is_suspended: svc.is_suspended(),
            routing_mode: svc.routing_mode().as_str().to_owned(),
            actions,
        }
    }

    /// Suspends or resumes native gamepad polling (called automatically while Minecraft runs
    /// or the launcher window loses focus).
    pub fn set_suspended(suspended: bool) {
        shared_input_service().set_suspended(suspended);
    }

    /// Switches input routing strategy at runtime (`"auto"` | `"gamepad_only"` | `"keyboard_steam_input"`).
    pub fn set_routing_mode(mode: String) -> Result<String, String> {
        let parsed = InputRoutingMode::parse_str(&mode)
            .ok_or_else(|| format!("unsupported input routing mode: {mode}"))?;
        shared_input_service().set_routing_mode(parsed);
        Ok(parsed.as_str().to_owned())
    }

    /// Requests the SteamOS Gaming Mode virtual keyboard (`steam://open/keyboard`) when running
    /// inside a Gamescope session; returns `false` cleanly on all other platforms.
    pub fn open_virtual_keyboard() -> bool {
        shared_input_service().open_virtual_keyboard()
    }

    /// Enables or disables mobile gyroscope / tilt sensor polling for parallax wallpapers.
    ///
    /// Disabling immediately stops the Android `ASensorEventQueue` to save battery.
    pub fn set_gyro_parallax_active(active: bool) {
        shared_input_service().set_gyro_parallax_active(active);
    }

    /// Polls the latest normalized mobile gyroscope parallax target `(x, y) ∈ [-1.0, 1.0]`.
    pub fn poll_gyro_parallax() -> Option<GyroParallaxDto> {
        let svc = shared_input_service();
        let sample = svc.poll_gyro_parallax()?;
        Some(GyroParallaxDto {
            x: f64::from(sample.x),
            y: f64::from(sample.y),
            available: svc.is_gyro_parallax_supported(),
        })
    }
}
