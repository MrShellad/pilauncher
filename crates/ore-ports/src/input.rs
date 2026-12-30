//! Platform-agnostic input modality, SteamOS detection, and gamepad navigation source contract.

use ore_domain::{
    DirectionRepeatSpeed, GamepadButtonLayout, InputModality, InputRoutingMode, NavAction,
    SteamOsEnvironment,
};

/// Supplies detected input modality, SteamOS environment details, and platform-agnostic
/// navigation actions with runtime suspension (e.g. while a Minecraft game process runs).
pub trait InputSource: Send + Sync {
    /// Returns the currently active input modality (KeyboardMouse / Gamepad / Touch).
    fn current_modality(&self) -> InputModality;

    /// Returns whether the runtime appears to be executing inside SteamOS / Gamescope.
    fn is_steam_deck_environment(&self) -> bool {
        self.steam_os_environment().is_steam_deck_or_gamescope()
    }

    /// Returns detailed Steam Deck hardware vs Gamescope Gaming Mode indicators.
    fn steam_os_environment(&self) -> SteamOsEnvironment;

    /// Returns the display name of the active/most recently used gamepad, if any.
    fn connected_gamepad_name(&self) -> Option<String>;

    /// Suspends or resumes native gamepad ingestion (used when the game is running or unfocused).
    fn set_suspended(&self, suspended: bool);

    /// Returns whether native gamepad ingestion is currently suspended.
    fn is_suspended(&self) -> bool;

    /// Updates how native gamepad events coordinate with keyboard / Steam Input layouts.
    fn set_routing_mode(&self, mode: InputRoutingMode);

    /// Returns the current input routing strategy.
    fn routing_mode(&self) -> InputRoutingMode;

    /// Applies live controller ergonomics tuning (face-button layout, analog stick deadzone,
    /// and directional hold-to-repeat cadence) without restarting the background poller.
    fn set_tuning(
        &self,
        button_layout: GamepadButtonLayout,
        stick_deadzone_pct: u8,
        repeat_speed: DirectionRepeatSpeed,
    );

    /// Polls any pending navigation actions emitted since the previous call.
    fn drain_actions(&self) -> Vec<NavAction>;

    /// Requests the platform's gamepad virtual keyboard (e.g. SteamOS Gaming Mode OSK)
    /// when applicable; returns `false` on platforms or sessions without an OSK trigger.
    fn open_virtual_keyboard(&self) -> bool {
        false
    }
}
