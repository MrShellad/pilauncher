//! Pure analog stick deadzone/hysteresis and hold-to-repeat directional filter state machines.

use std::time::Instant;

use ore_domain::NavAction;

use crate::config::InputConfig;

/// Discrete cardinal direction derived from left analog stick or D-Pad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardinalDirection {
    /// Upward direction (`NavAction::Up`).
    Up,
    /// Downward direction (`NavAction::Down`).
    Down,
    /// Leftward direction (`NavAction::Left`).
    Left,
    /// Rightward direction (`NavAction::Right`).
    Right,
}

impl CardinalDirection {
    /// Converts this cardinal direction into its platform-agnostic [`NavAction`].
    pub const fn to_nav_action(self) -> NavAction {
        match self {
            Self::Up => NavAction::Up,
            Self::Down => NavAction::Down,
            Self::Left => NavAction::Left,
            Self::Right => NavAction::Right,
        }
    }
}

/// Pure hysteresis + hold-to-repeat state machine for left analog stick / D-Pad directions.
#[derive(Debug, Default)]
pub struct DirectionFilterState {
    stick_x: f32,
    stick_y: f32,
    dpad_dir: Option<CardinalDirection>,
    active_dir: Option<CardinalDirection>,
    pressed_at: Option<Instant>,
    last_emitted_at: Option<Instant>,
    repeating: bool,
}

impl DirectionFilterState {
    /// Updates left-stick X (`-1.0` left .. `+1.0` right) and returns an immediate action if triggered.
    pub fn set_stick_x(&mut self, x: f32, now: Instant, cfg: &InputConfig) -> Option<NavAction> {
        self.stick_x = x.clamp(-1.0, 1.0);
        self.recompute(now, cfg)
    }

    /// Updates left-stick Y (`+1.0` up .. `-1.0` down, matching `gilrs` convention).
    pub fn set_stick_y(&mut self, y: f32, now: Instant, cfg: &InputConfig) -> Option<NavAction> {
        self.stick_y = y.clamp(-1.0, 1.0);
        self.recompute(now, cfg)
    }

    /// Updates D-Pad pressed/released state (`None` when released).
    pub fn set_dpad(
        &mut self,
        dir: Option<CardinalDirection>,
        now: Instant,
        cfg: &InputConfig,
    ) -> Option<NavAction> {
        self.dpad_dir = dir;
        self.recompute(now, cfg)
    }

    /// Evaluates hold-to-repeat cadence on each poll tick.
    pub fn tick_repeat(&mut self, now: Instant, cfg: &InputConfig) -> Option<NavAction> {
        let dir = self.active_dir?;
        let pressed_at = self.pressed_at?;
        let last_emitted = self.last_emitted_at.unwrap_or(pressed_at);
        let threshold = if self.repeating {
            cfg.repeat_interval
        } else {
            cfg.repeat_initial_delay
        };
        if now.saturating_duration_since(last_emitted) >= threshold {
            self.repeating = true;
            self.last_emitted_at = Some(now);
            return Some(dir.to_nav_action());
        }
        None
    }

    /// Clears all active held directions (used when suspending input while the game runs).
    pub fn reset(&mut self) {
        self.stick_x = 0.0;
        self.stick_y = 0.0;
        self.dpad_dir = None;
        self.active_dir = None;
        self.pressed_at = None;
        self.last_emitted_at = None;
        self.repeating = false;
    }

    fn resolve_stick_direction(&self, cfg: &InputConfig) -> Option<CardinalDirection> {
        let abs_x = self.stick_x.abs();
        let abs_y = self.stick_y.abs();
        let peak = abs_x.max(abs_y);
        let threshold = if self.active_dir.is_some() && self.dpad_dir.is_none() {
            cfg.stick_exit_hysteresis
        } else {
            cfg.stick_enter_deadzone
        };
        if peak < threshold {
            return None;
        }
        if abs_x >= abs_y {
            if self.stick_x > 0.0 {
                Some(CardinalDirection::Right)
            } else {
                Some(CardinalDirection::Left)
            }
        } else if self.stick_y > 0.0 {
            Some(CardinalDirection::Up)
        } else {
            Some(CardinalDirection::Down)
        }
    }

    fn recompute(&mut self, now: Instant, cfg: &InputConfig) -> Option<NavAction> {
        let desired = self.dpad_dir.or_else(|| self.resolve_stick_direction(cfg));

        if desired == self.active_dir {
            return None;
        }

        self.active_dir = desired;
        self.repeating = false;
        if let Some(dir) = desired {
            self.pressed_at = Some(now);
            self.last_emitted_at = Some(now);
            Some(dir.to_nav_action())
        } else {
            self.pressed_at = None;
            self.last_emitted_at = None;
            None
        }
    }
}

/// Pure throttled right-stick vertical scroll state machine (`+Y` up, `-Y` down).
#[derive(Debug, Default)]
pub struct RightStickScrollState {
    axis_y: f32,
    last_emitted_at: Option<Instant>,
}

impl RightStickScrollState {
    /// Updates right-stick vertical deflection.
    pub fn set_axis_y(&mut self, y: f32) {
        self.axis_y = y.clamp(-1.0, 1.0);
    }

    /// Emits a rate-limited `ScrollUp` / `ScrollDown` action when deflected past deadzone.
    pub fn tick(&mut self, now: Instant, cfg: &InputConfig) -> Option<NavAction> {
        if self.axis_y.abs() < cfg.stick_enter_deadzone {
            return None;
        }
        if let Some(last) = self.last_emitted_at
            && now.saturating_duration_since(last) < cfg.scroll_interval
        {
            return None;
        }
        self.last_emitted_at = Some(now);
        if self.axis_y > 0.0 {
            Some(NavAction::ScrollUp)
        } else {
            Some(NavAction::ScrollDown)
        }
    }

    /// Resets scroll state when suspended.
    pub fn reset(&mut self) {
        self.axis_y = 0.0;
        self.last_emitted_at = None;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn deadzone_hysteresis_and_repeat_cadence_behave_deterministically() {
        let cfg = InputConfig::default();
        let mut filter = DirectionFilterState::default();
        let t0 = Instant::now();

        // Inside deadzone emits nothing.
        assert_eq!(filter.set_stick_x(0.30, t0, &cfg), None);
        // Crossing enter threshold (0.35) fires immediately.
        assert_eq!(filter.set_stick_x(0.55, t0, &cfg), Some(NavAction::Right));
        // Slight relaxation above exit hysteresis (0.22) keeps direction held without re-triggering.
        assert_eq!(
            filter.set_stick_x(0.28, t0 + Duration::from_millis(50), &cfg),
            None
        );
        // Before initial delay (360ms), repeat does not fire.
        assert_eq!(
            filter.tick_repeat(t0 + Duration::from_millis(300), &cfg),
            None
        );
        // After 360ms initial delay, repeat fires once.
        assert_eq!(
            filter.tick_repeat(t0 + Duration::from_millis(370), &cfg),
            Some(NavAction::Right)
        );
        // Subsequent repeats follow 110ms interval.
        assert_eq!(
            filter.tick_repeat(t0 + Duration::from_millis(450), &cfg),
            None
        );
        assert_eq!(
            filter.tick_repeat(t0 + Duration::from_millis(485), &cfg),
            Some(NavAction::Right)
        );
        // Dropping below exit hysteresis (0.22) releases cleanly.
        assert_eq!(
            filter.set_stick_x(0.10, t0 + Duration::from_millis(500), &cfg),
            None
        );
        assert_eq!(
            filter.tick_repeat(t0 + Duration::from_millis(700), &cfg),
            None
        );
    }

    #[test]
    fn right_stick_scroll_throttles_output() {
        let cfg = InputConfig::default();
        let mut scroll = RightStickScrollState::default();
        let t0 = Instant::now();

        scroll.set_axis_y(-0.8);
        assert_eq!(scroll.tick(t0, &cfg), Some(NavAction::ScrollDown));
        assert_eq!(scroll.tick(t0 + Duration::from_millis(20), &cfg), None);
        assert_eq!(
            scroll.tick(t0 + Duration::from_millis(50), &cfg),
            Some(NavAction::ScrollDown)
        );
    }
}
