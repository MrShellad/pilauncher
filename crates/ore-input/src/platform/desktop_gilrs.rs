//! Desktop (Windows / Linux / SteamOS / macOS) background `gilrs` gamepad polling thread.

use std::sync::Arc;
use std::time::Instant;

use gilrs::{Axis, Button, Event, EventType, Gilrs};
use ore_domain::{GamepadButtonLayout, InputModality, InputRoutingMode, NavAction};

use crate::config::InputConfig;
use crate::core::detect_glyph_style;
use crate::core::stick_filter::{CardinalDirection, DirectionFilterState, RightStickScrollState};
use crate::service::SharedInputState;

fn map_button_to_nav(button: Button, layout: GamepadButtonLayout) -> Option<NavAction> {
    match button {
        Button::South => Some(match layout {
            GamepadButtonLayout::Standard => NavAction::Confirm,
            GamepadButtonLayout::Swapped => NavAction::Back,
        }),
        Button::East => Some(match layout {
            GamepadButtonLayout::Standard => NavAction::Back,
            GamepadButtonLayout::Swapped => NavAction::Confirm,
        }),
        Button::West => Some(NavAction::PrimaryAction),
        Button::North => Some(NavAction::ContextAction),
        Button::LeftTrigger => Some(NavAction::TabPrev),
        Button::RightTrigger => Some(NavAction::TabNext),
        Button::LeftTrigger2 => Some(NavAction::ScrollUp),
        Button::RightTrigger2 => Some(NavAction::ScrollDown),
        Button::Select => Some(NavAction::ToggleTasks),
        _ => None,
    }
}

fn map_dpad_button(button: Button) -> Option<CardinalDirection> {
    match button {
        Button::DPadUp => Some(CardinalDirection::Up),
        Button::DPadDown => Some(CardinalDirection::Down),
        Button::DPadLeft => Some(CardinalDirection::Left),
        Button::DPadRight => Some(CardinalDirection::Right),
        _ => None,
    }
}

/// Launches a lightweight, non-blocking background thread that polls `gilrs` events and
/// feeds filtered [`NavAction`]s into `state`. Gracefully degrades to idle if no OS gamepad
/// subsystem is available (e.g. headless CI or restricted container).
pub(crate) fn spawn_gilrs_worker(state: Arc<SharedInputState>, initial_config: InputConfig) {
    state.set_config(initial_config);
    let builder = std::thread::Builder::new().name("ore-input-gilrs".to_owned());
    if let Err(err) = builder.spawn(move || run_gilrs_loop(state)) {
        tracing::warn!(error = %err, "Failed to spawn ore-input gamepad polling thread");
    }
}

fn run_gilrs_loop(state: Arc<SharedInputState>) {
    let mut gilrs = match Gilrs::new() {
        Ok(instance) => instance,
        Err(err) => {
            tracing::info!(
                error = %err,
                "Native gamepad subsystem unavailable; staying in keyboard/pointer mode"
            );
            return;
        }
    };

    let mut dir_filter = DirectionFilterState::default();
    let mut scroll_filter = RightStickScrollState::default();
    let mut was_muted = false;

    loop {
        if state.is_shutdown() {
            break;
        }

        let config = state.config();
        let muted =
            state.is_suspended() || state.routing_mode() == InputRoutingMode::KeyboardSteamInput;
        let now = Instant::now();

        if muted {
            if !was_muted {
                dir_filter.reset();
                scroll_filter.reset();
                was_muted = true;
            }
            // Drain underlying OS events while muted so stale presses never fire upon resume.
            while gilrs.next_event().is_some() {}
            std::thread::sleep(config.poll_interval);
            continue;
        }
        was_muted = false;

        while let Some(Event { id, event, .. }) = gilrs.next_event() {
            let gamepad_name = gilrs.gamepad(id).name().to_owned();
            let steam_env = state.steam_os_environment();

            match event {
                EventType::Connected => {
                    state.set_connected_gamepad(Some(gamepad_name));
                }
                EventType::Disconnected => {
                    let remaining = gilrs
                        .gamepads()
                        .find(|(_, pad)| pad.is_connected())
                        .map(|(_, pad)| pad.name().to_owned());
                    state.set_connected_gamepad(remaining);
                    dir_filter.reset();
                    scroll_filter.reset();
                }
                EventType::ButtonPressed(button, _) => {
                    let glyphs = detect_glyph_style(Some(&gamepad_name), steam_env);
                    state.set_connected_gamepad(Some(gamepad_name));
                    state.set_modality(InputModality::Gamepad(glyphs));

                    if let Some(dpad) = map_dpad_button(button) {
                        if let Some(action) = dir_filter.set_dpad(Some(dpad), now, &config) {
                            state.push_action(action, config.max_queued_actions);
                        }
                    } else if let Some(action) = map_button_to_nav(button, config.button_layout) {
                        state.push_action(action, config.max_queued_actions);
                    }
                }
                EventType::ButtonReleased(button, _) => {
                    if map_dpad_button(button).is_some() {
                        let _ = dir_filter.set_dpad(None, now, &config);
                    }
                }
                EventType::AxisChanged(axis, value, _) => match axis {
                    Axis::LeftStickX => {
                        if let Some(action) = dir_filter.set_stick_x(value, now, &config) {
                            let glyphs = detect_glyph_style(Some(&gamepad_name), steam_env);
                            state.set_connected_gamepad(Some(gamepad_name));
                            state.set_modality(InputModality::Gamepad(glyphs));
                            state.push_action(action, config.max_queued_actions);
                        }
                    }
                    Axis::LeftStickY => {
                        if let Some(action) = dir_filter.set_stick_y(value, now, &config) {
                            let glyphs = detect_glyph_style(Some(&gamepad_name), steam_env);
                            state.set_connected_gamepad(Some(gamepad_name));
                            state.set_modality(InputModality::Gamepad(glyphs));
                            state.push_action(action, config.max_queued_actions);
                        }
                    }
                    Axis::RightStickY => {
                        scroll_filter.set_axis_y(value);
                    }
                    _ => {}
                },
                _ => {}
            }
        }

        if let Some(action) = dir_filter.tick_repeat(now, &config) {
            state.push_action(action, config.max_queued_actions);
        }
        if let Some(action) = scroll_filter.tick(now, &config) {
            state.push_action(action, config.max_queued_actions);
        }

        std::thread::sleep(config.poll_interval);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_layout_swaps_confirm_and_back_cleanly() {
        assert_eq!(
            map_button_to_nav(Button::South, GamepadButtonLayout::Standard),
            Some(NavAction::Confirm)
        );
        assert_eq!(
            map_button_to_nav(Button::East, GamepadButtonLayout::Standard),
            Some(NavAction::Back)
        );
        assert_eq!(
            map_button_to_nav(Button::South, GamepadButtonLayout::Swapped),
            Some(NavAction::Back)
        );
        assert_eq!(
            map_button_to_nav(Button::East, GamepadButtonLayout::Swapped),
            Some(NavAction::Confirm)
        );
    }
}
