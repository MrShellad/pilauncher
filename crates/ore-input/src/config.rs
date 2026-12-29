//! Pure configuration values for analog stick filtering, repeat cadence, and queue bounds.

use std::time::Duration;

use ore_domain::{
    DEFAULT_STICK_DEADZONE_PCT, DirectionRepeatSpeed, GamepadButtonLayout, MAX_STICK_DEADZONE_PCT,
    MIN_STICK_DEADZONE_PCT,
};

/// Tuning parameters for native gamepad polling and analog-to-directional translation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputConfig {
    /// Face-button mapping (`Standard`: South=Confirm/East=Back; `Swapped`: East=Confirm/South=Back).
    pub button_layout: GamepadButtonLayout,
    /// Axis magnitude threshold (`0.15..=0.60`) required to enter a directional press.
    pub stick_enter_deadzone: f32,
    /// Lower axis threshold required to release an active direction (prevents rebound chatter).
    pub stick_exit_hysteresis: f32,
    /// Initial delay before a held direction begins auto-repeating.
    pub repeat_initial_delay: Duration,
    /// Interval between subsequent auto-repeat ticks while a direction remains held.
    pub repeat_interval: Duration,
    /// Minimum interval between right-stick scroll actions (caps bridge traffic).
    pub scroll_interval: Duration,
    /// Maximum buffered [`ore_domain::NavAction`] events retained between UI drains.
    pub max_queued_actions: usize,
    /// Background polling tick interval on desktop platforms.
    pub poll_interval: Duration,
}

impl InputConfig {
    /// Builds a runtime [`InputConfig`] from user preferences, guaranteeing valid hysteresis
    /// separation below `stick_enter_deadzone`.
    pub fn from_preferences(
        button_layout: GamepadButtonLayout,
        stick_deadzone_pct: u8,
        repeat_speed: DirectionRepeatSpeed,
    ) -> Self {
        let clamped_pct = stick_deadzone_pct.clamp(MIN_STICK_DEADZONE_PCT, MAX_STICK_DEADZONE_PCT);
        let enter = f32::from(clamped_pct) / 100.0;
        let exit = (enter * 0.63).clamp(0.08, (enter - 0.05).max(0.08));
        let (initial_ms, interval_ms) = repeat_speed.timing_ms();
        Self {
            button_layout,
            stick_enter_deadzone: enter,
            stick_exit_hysteresis: exit,
            repeat_initial_delay: Duration::from_millis(initial_ms),
            repeat_interval: Duration::from_millis(interval_ms),
            scroll_interval: Duration::from_millis(45),
            max_queued_actions: 64,
            poll_interval: Duration::from_millis(12),
        }
    }
}

impl Default for InputConfig {
    fn default() -> Self {
        Self::from_preferences(
            GamepadButtonLayout::Standard,
            DEFAULT_STICK_DEADZONE_PCT,
            DirectionRepeatSpeed::Normal,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_preferences_maps_deadzone_hysteresis_and_repeat_speeds() {
        let slow = InputConfig::from_preferences(
            GamepadButtonLayout::Swapped,
            50,
            DirectionRepeatSpeed::Slow,
        );
        assert_eq!(slow.button_layout, GamepadButtonLayout::Swapped);
        assert!((slow.stick_enter_deadzone - 0.50).abs() < 0.001);
        assert!(slow.stick_exit_hysteresis < slow.stick_enter_deadzone);
        assert_eq!(slow.repeat_initial_delay, Duration::from_millis(480));
        assert_eq!(slow.repeat_interval, Duration::from_millis(160));

        let fast = InputConfig::from_preferences(
            GamepadButtonLayout::Standard,
            15,
            DirectionRepeatSpeed::Fast,
        );
        assert!((fast.stick_enter_deadzone - 0.15).abs() < 0.001);
        assert!(fast.stick_exit_hysteresis >= 0.08);
        assert!(fast.stick_exit_hysteresis <= fast.stick_enter_deadzone - 0.049);
        assert_eq!(fast.repeat_initial_delay, Duration::from_millis(240));
        assert_eq!(fast.repeat_interval, Duration::from_millis(70));
    }
}
