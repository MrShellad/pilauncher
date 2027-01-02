//! Pure, platform-agnostic parser & state machine for Android physical gamepad events
//! forwarded over the private Android UDS bridge (`LauncherActivity` -> `ore-input`).
//!
//! Keeps all Android `KeyEvent` / `MotionEvent` keycode & axis translation, polarity inversion,
//! button layout mapping (`Standard` vs `Swapped`), deadzone hysteresis, and repeat cadence
//! deterministic and unit-testable on every desktop host.

use std::time::Instant;

use ore_domain::{GamepadButtonLayout, NavAction};
use serde::Deserialize;

use crate::config::InputConfig;
use crate::core::stick_filter::{CardinalDirection, DirectionFilterState, RightStickScrollState};

/// Android `KeyEvent.KEYCODE_DPAD_UP`.
pub const ANDROID_KEYCODE_DPAD_UP: i32 = 19;
/// Android `KeyEvent.KEYCODE_DPAD_DOWN`.
pub const ANDROID_KEYCODE_DPAD_DOWN: i32 = 20;
/// Android `KeyEvent.KEYCODE_DPAD_LEFT`.
pub const ANDROID_KEYCODE_DPAD_LEFT: i32 = 21;
/// Android `KeyEvent.KEYCODE_DPAD_RIGHT`.
pub const ANDROID_KEYCODE_DPAD_RIGHT: i32 = 22;
/// Android `KeyEvent.KEYCODE_BUTTON_A` (south face button).
pub const ANDROID_KEYCODE_BUTTON_A: i32 = 96;
/// Android `KeyEvent.KEYCODE_BUTTON_B` (east face button).
pub const ANDROID_KEYCODE_BUTTON_B: i32 = 97;
/// Android `KeyEvent.KEYCODE_BUTTON_X` (west face button).
pub const ANDROID_KEYCODE_BUTTON_X: i32 = 99;
/// Android `KeyEvent.KEYCODE_BUTTON_Y` (north face button).
pub const ANDROID_KEYCODE_BUTTON_Y: i32 = 100;
/// Android `KeyEvent.KEYCODE_BUTTON_L1` (left bumper).
pub const ANDROID_KEYCODE_BUTTON_L1: i32 = 102;
/// Android `KeyEvent.KEYCODE_BUTTON_R1` (right bumper).
pub const ANDROID_KEYCODE_BUTTON_R1: i32 = 103;
/// Android `KeyEvent.KEYCODE_BUTTON_L2` (left trigger digital button).
pub const ANDROID_KEYCODE_BUTTON_L2: i32 = 104;
/// Android `KeyEvent.KEYCODE_BUTTON_R2` (right trigger digital button).
pub const ANDROID_KEYCODE_BUTTON_R2: i32 = 105;
/// Android `KeyEvent.KEYCODE_BUTTON_SELECT` (view / select button).
pub const ANDROID_KEYCODE_BUTTON_SELECT: i32 = 109;

/// Android `MotionEvent.AXIS_X` (left stick horizontal, `-1.0` left .. `+1.0` right).
pub const ANDROID_AXIS_X: i32 = 0;
/// Android `MotionEvent.AXIS_Y` (left stick vertical, `-1.0` up .. `+1.0` down).
pub const ANDROID_AXIS_Y: i32 = 1;
/// Android `MotionEvent.AXIS_RZ` (right stick vertical, `-1.0` up .. `+1.0` down).
pub const ANDROID_AXIS_RZ: i32 = 14;
/// Android `MotionEvent.AXIS_HAT_X` (POV hat horizontal, `-1.0` left .. `+1.0` right).
pub const ANDROID_AXIS_HAT_X: i32 = 15;
/// Android `MotionEvent.AXIS_HAT_Y` (POV hat vertical, `-1.0` up .. `+1.0` down).
pub const ANDROID_AXIS_HAT_Y: i32 = 16;
/// Android `MotionEvent.AXIS_LTRIGGER` (left analog trigger, `0.0..=1.0`).
pub const ANDROID_AXIS_LTRIGGER: i32 = 17;
/// Android `MotionEvent.AXIS_RTRIGGER` (right analog trigger, `0.0..=1.0`).
pub const ANDROID_AXIS_RTRIGGER: i32 = 18;
/// Android `MotionEvent.AXIS_GAS` (alternate right analog trigger, `0.0..=1.0`).
pub const ANDROID_AXIS_GAS: i32 = 22;
/// Android `MotionEvent.AXIS_BRAKE` (alternate left analog trigger, `0.0..=1.0`).
pub const ANDROID_AXIS_BRAKE: i32 = 23;

const TRIGGER_PRESS_THRESHOLD: f32 = 0.55;
const TRIGGER_RELEASE_THRESHOLD: f32 = 0.30;
const HAT_THRESHOLD: f32 = 0.50;

/// Kind of Android gamepad event emitted by `LauncherActivity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AndroidGamepadEventKind {
    /// Physical button or D-Pad pressed.
    KeyDown,
    /// Physical button or D-Pad released.
    KeyUp,
    /// Analog stick, trigger, or POV hat axis changed.
    Axis,
}

/// NDJSON frame pushed by `AndroidBridgeServer` to `subscribe_gamepad` clients.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AndroidGamepadBridgeFrame {
    /// Live physical controller event from `LauncherActivity`.
    GamepadEvent,
}

#[derive(Debug, Deserialize)]
struct RawAndroidGamepadFrame {
    #[serde(rename = "type")]
    frame_type: String,
    device_name: String,
    kind: AndroidGamepadEventKind,
    code: i32,
    #[serde(default)]
    value: f32,
}

/// Normalized Android controller input event received over the private bridge socket.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct AndroidGamepadEvent {
    /// Android `InputDevice.getName()` string used for Xbox/PS/Nintendo glyph detection.
    pub device_name: String,
    /// Event kind (`key_down`, `key_up`, or `axis`).
    pub kind: AndroidGamepadEventKind,
    /// Android `KeyEvent.KEYCODE_*` or `MotionEvent.AXIS_*` integer code.
    pub code: i32,
    /// Axis value in `[-1.0, 1.0]` (or `1.0`/`0.0` for key events).
    #[serde(default)]
    pub value: f32,
}

/// Parses one NDJSON line emitted by `AndroidBridgeServer` for a `subscribe_gamepad` stream.
///
/// Deserializes flatly instead of via `#[serde(tag = "type")]` so `f32`/`i32` fields stay
/// immune to `serde_json/arbitrary_precision` feature unification across workspace crates.
pub fn parse_android_gamepad_frame(line: &str) -> Option<AndroidGamepadEvent> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let raw = serde_json::from_str::<RawAndroidGamepadFrame>(trimmed).ok()?;
    if raw.frame_type != "gamepad_event" {
        return None;
    }
    Some(AndroidGamepadEvent {
        device_name: raw.device_name,
        kind: raw.kind,
        code: raw.code,
        value: raw.value,
    })
}

/// Maps an Android gamepad button keycode into a platform-agnostic [`NavAction`].
pub const fn map_android_button_to_nav(
    keycode: i32,
    layout: GamepadButtonLayout,
) -> Option<NavAction> {
    match keycode {
        ANDROID_KEYCODE_BUTTON_A => Some(match layout {
            GamepadButtonLayout::Standard => NavAction::Confirm,
            GamepadButtonLayout::Swapped => NavAction::Back,
        }),
        ANDROID_KEYCODE_BUTTON_B => Some(match layout {
            GamepadButtonLayout::Standard => NavAction::Back,
            GamepadButtonLayout::Swapped => NavAction::Confirm,
        }),
        ANDROID_KEYCODE_BUTTON_X => Some(NavAction::PrimaryAction),
        ANDROID_KEYCODE_BUTTON_Y => Some(NavAction::ContextAction),
        ANDROID_KEYCODE_BUTTON_L1 => Some(NavAction::TabPrev),
        ANDROID_KEYCODE_BUTTON_R1 => Some(NavAction::TabNext),
        ANDROID_KEYCODE_BUTTON_L2 => Some(NavAction::ScrollUp),
        ANDROID_KEYCODE_BUTTON_R2 => Some(NavAction::ScrollDown),
        ANDROID_KEYCODE_BUTTON_SELECT => Some(NavAction::ToggleTasks),
        _ => None,
    }
}

/// Maps an Android D-Pad keycode to a cardinal direction.
pub const fn map_android_dpad_keycode(keycode: i32) -> Option<CardinalDirection> {
    match keycode {
        ANDROID_KEYCODE_DPAD_UP => Some(CardinalDirection::Up),
        ANDROID_KEYCODE_DPAD_DOWN => Some(CardinalDirection::Down),
        ANDROID_KEYCODE_DPAD_LEFT => Some(CardinalDirection::Left),
        ANDROID_KEYCODE_DPAD_RIGHT => Some(CardinalDirection::Right),
        _ => None,
    }
}

/// Stateful processor turning Android gamepad key & axis events into filtered [`NavAction`]s.
#[derive(Debug, Default)]
pub struct AndroidGamepadProcessor {
    dir_filter: DirectionFilterState,
    scroll_filter: RightStickScrollState,
    hat_x: f32,
    hat_y: f32,
    l2_held: bool,
    r2_held: bool,
}

impl AndroidGamepadProcessor {
    /// Processes a single incoming Android gamepad event and returns an immediate [`NavAction`]
    /// if the event triggered one.
    pub fn process_event(
        &mut self,
        event: &AndroidGamepadEvent,
        now: Instant,
        cfg: &InputConfig,
    ) -> Option<NavAction> {
        match event.kind {
            AndroidGamepadEventKind::KeyDown => {
                if let Some(dpad) = map_android_dpad_keycode(event.code) {
                    self.dir_filter.set_dpad(Some(dpad), now, cfg)
                } else {
                    map_android_button_to_nav(event.code, cfg.button_layout)
                }
            }
            AndroidGamepadEventKind::KeyUp => {
                if map_android_dpad_keycode(event.code).is_some() {
                    let _ = self.dir_filter.set_dpad(None, now, cfg);
                }
                None
            }
            AndroidGamepadEventKind::Axis => self.process_axis(event.code, event.value, now, cfg),
        }
    }

    /// Evaluates hold-to-repeat and right-stick scroll timers on each poll interval.
    pub fn tick(&mut self, now: Instant, cfg: &InputConfig) -> Vec<NavAction> {
        let mut out = Vec::new();
        if let Some(action) = self.dir_filter.tick_repeat(now, cfg) {
            out.push(action);
        }
        if let Some(action) = self.scroll_filter.tick(now, cfg) {
            out.push(action);
        }
        out
    }

    /// Clears all held directions and trigger latches (called when muted/suspended).
    pub fn reset(&mut self) {
        self.dir_filter.reset();
        self.scroll_filter.reset();
        self.hat_x = 0.0;
        self.hat_y = 0.0;
        self.l2_held = false;
        self.r2_held = false;
    }

    fn process_axis(
        &mut self,
        axis: i32,
        value: f32,
        now: Instant,
        cfg: &InputConfig,
    ) -> Option<NavAction> {
        match axis {
            ANDROID_AXIS_X => self.dir_filter.set_stick_x(value, now, cfg),
            // Android MotionEvent AXIS_Y is -1.0 up / +1.0 down; DirectionFilterState expects +1.0 up.
            ANDROID_AXIS_Y => self.dir_filter.set_stick_y(-value, now, cfg),
            // Android MotionEvent AXIS_RZ is -1.0 up / +1.0 down; RightStickScrollState expects +1.0 up.
            ANDROID_AXIS_RZ => {
                self.scroll_filter.set_axis_y(-value);
                None
            }
            ANDROID_AXIS_HAT_X => {
                self.hat_x = value;
                self.dir_filter.set_dpad(self.resolve_hat_dir(), now, cfg)
            }
            ANDROID_AXIS_HAT_Y => {
                self.hat_y = value;
                self.dir_filter.set_dpad(self.resolve_hat_dir(), now, cfg)
            }
            ANDROID_AXIS_LTRIGGER | ANDROID_AXIS_BRAKE => {
                if !self.l2_held && value >= TRIGGER_PRESS_THRESHOLD {
                    self.l2_held = true;
                    Some(NavAction::ScrollUp)
                } else {
                    if self.l2_held && value <= TRIGGER_RELEASE_THRESHOLD {
                        self.l2_held = false;
                    }
                    None
                }
            }
            ANDROID_AXIS_RTRIGGER | ANDROID_AXIS_GAS => {
                if !self.r2_held && value >= TRIGGER_PRESS_THRESHOLD {
                    self.r2_held = true;
                    Some(NavAction::ScrollDown)
                } else {
                    if self.r2_held && value <= TRIGGER_RELEASE_THRESHOLD {
                        self.r2_held = false;
                    }
                    None
                }
            }
            _ => None,
        }
    }

    fn resolve_hat_dir(&self) -> Option<CardinalDirection> {
        if self.hat_y <= -HAT_THRESHOLD {
            Some(CardinalDirection::Up)
        } else if self.hat_y >= HAT_THRESHOLD {
            Some(CardinalDirection::Down)
        } else if self.hat_x <= -HAT_THRESHOLD {
            Some(CardinalDirection::Left)
        } else if self.hat_x >= HAT_THRESHOLD {
            Some(CardinalDirection::Right)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn key_event(code: i32, down: bool) -> AndroidGamepadEvent {
        AndroidGamepadEvent {
            device_name: "Xbox Wireless Controller".to_owned(),
            kind: if down {
                AndroidGamepadEventKind::KeyDown
            } else {
                AndroidGamepadEventKind::KeyUp
            },
            code,
            value: if down { 1.0 } else { 0.0 },
        }
    }

    fn axis_event(code: i32, value: f32) -> AndroidGamepadEvent {
        AndroidGamepadEvent {
            device_name: "DualSense Wireless Controller".to_owned(),
            kind: AndroidGamepadEventKind::Axis,
            code,
            value,
        }
    }

    #[test]
    fn button_layout_and_ndjson_parsing_work_cleanly() {
        let raw = r#"{"type":"gamepad_event","device_name":"Nintendo Switch Pro Controller","kind":"key_down","code":96,"value":1.0}"#;
        assert_eq!(
            parse_android_gamepad_frame(raw),
            Some(AndroidGamepadEvent {
                device_name: "Nintendo Switch Pro Controller".to_owned(),
                kind: AndroidGamepadEventKind::KeyDown,
                code: ANDROID_KEYCODE_BUTTON_A,
                value: 1.0,
            })
        );

        let mut proc = AndroidGamepadProcessor::default();
        let now = Instant::now();
        let std_cfg = InputConfig::default();
        assert_eq!(
            proc.process_event(&key_event(ANDROID_KEYCODE_BUTTON_A, true), now, &std_cfg),
            Some(NavAction::Confirm)
        );
        assert_eq!(
            proc.process_event(&key_event(ANDROID_KEYCODE_BUTTON_B, true), now, &std_cfg),
            Some(NavAction::Back)
        );

        let swapped_cfg = InputConfig {
            button_layout: GamepadButtonLayout::Swapped,
            ..InputConfig::default()
        };
        assert_eq!(
            proc.process_event(
                &key_event(ANDROID_KEYCODE_BUTTON_A, true),
                now,
                &swapped_cfg
            ),
            Some(NavAction::Back)
        );
        assert_eq!(
            proc.process_event(
                &key_event(ANDROID_KEYCODE_BUTTON_B, true),
                now,
                &swapped_cfg
            ),
            Some(NavAction::Confirm)
        );
    }

    #[test]
    fn android_axis_polarity_hat_and_triggers_map_accurately() {
        let mut proc = AndroidGamepadProcessor::default();
        let cfg = InputConfig::default();
        let t0 = Instant::now();

        // Android AXIS_Y = -0.8 means stick pushed UP.
        assert_eq!(
            proc.process_event(&axis_event(ANDROID_AXIS_Y, -0.8), t0, &cfg),
            Some(NavAction::Up)
        );
        // Release stick back to neutral.
        assert_eq!(
            proc.process_event(
                &axis_event(ANDROID_AXIS_Y, 0.0),
                t0 + Duration::from_millis(20),
                &cfg
            ),
            None
        );

        // POV Hat Down (AXIS_HAT_Y = +1.0) maps to NavAction::Down.
        assert_eq!(
            proc.process_event(
                &axis_event(ANDROID_AXIS_HAT_Y, 1.0),
                t0 + Duration::from_millis(40),
                &cfg
            ),
            Some(NavAction::Down)
        );
        assert_eq!(
            proc.process_event(
                &axis_event(ANDROID_AXIS_HAT_Y, 0.0),
                t0 + Duration::from_millis(60),
                &cfg
            ),
            None
        );

        // Right stick down (AXIS_RZ = +0.9) emits ScrollDown on tick.
        assert_eq!(
            proc.process_event(
                &axis_event(ANDROID_AXIS_RZ, 0.9),
                t0 + Duration::from_millis(80),
                &cfg
            ),
            None
        );
        assert_eq!(
            proc.tick(t0 + Duration::from_millis(90), &cfg),
            vec![NavAction::ScrollDown]
        );

        // Analog R2 trigger edge fires once until released below hysteresis.
        assert_eq!(
            proc.process_event(
                &axis_event(ANDROID_AXIS_RTRIGGER, 0.8),
                t0 + Duration::from_millis(100),
                &cfg
            ),
            Some(NavAction::ScrollDown)
        );
        assert_eq!(
            proc.process_event(
                &axis_event(ANDROID_AXIS_RTRIGGER, 0.9),
                t0 + Duration::from_millis(110),
                &cfg
            ),
            None
        );
        assert_eq!(
            proc.process_event(
                &axis_event(ANDROID_AXIS_RTRIGGER, 0.1),
                t0 + Duration::from_millis(120),
                &cfg
            ),
            None
        );
        assert_eq!(
            proc.process_event(
                &axis_event(ANDROID_AXIS_RTRIGGER, 0.7),
                t0 + Duration::from_millis(130),
                &cfg
            ),
            Some(NavAction::ScrollDown)
        );
    }
}
