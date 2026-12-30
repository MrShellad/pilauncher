//! Thread-safe [`OreInputService`] implementing [`ore_ports::InputSource`].

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use ore_android_sensors::AndroidMotionSensor;
use ore_domain::{
    DirectionRepeatSpeed, GamepadButtonLayout, GamepadGlyphStyle, InputModality, InputRoutingMode,
    NavAction, SteamOsEnvironment,
};
use ore_ports::InputSource;
use parking_lot::Mutex;

use crate::config::InputConfig;
use crate::core::{GyroParallaxFilter, GyroParallaxSample, detect_steam_os_env};
use crate::platform::spawn_platform_backend;

pub(crate) struct SharedInputState {
    steam_env: SteamOsEnvironment,
    config: Mutex<InputConfig>,
    modality: Mutex<InputModality>,
    routing_mode: Mutex<InputRoutingMode>,
    connected_gamepad: Mutex<Option<String>>,
    queue: Mutex<VecDeque<NavAction>>,
    suspended: AtomicBool,
    shutdown: AtomicBool,
}

impl SharedInputState {
    fn new(steam_env: SteamOsEnvironment, config: InputConfig) -> Self {
        Self {
            steam_env,
            config: Mutex::new(config),
            modality: Mutex::new(InputModality::KeyboardMouse),
            routing_mode: Mutex::new(InputRoutingMode::Auto),
            connected_gamepad: Mutex::new(None),
            queue: Mutex::new(VecDeque::new()),
            suspended: AtomicBool::new(false),
            shutdown: AtomicBool::new(false),
        }
    }

    #[allow(dead_code)]
    pub(crate) fn steam_os_environment(&self) -> SteamOsEnvironment {
        self.steam_env
    }

    pub(crate) fn config(&self) -> InputConfig {
        *self.config.lock()
    }

    pub(crate) fn set_config(&self, config: InputConfig) {
        *self.config.lock() = config;
    }

    pub(crate) fn is_suspended(&self) -> bool {
        self.suspended.load(Ordering::Relaxed)
    }

    #[allow(dead_code)]
    pub(crate) fn is_shutdown(&self) -> bool {
        self.shutdown.load(Ordering::Relaxed)
    }

    pub(crate) fn routing_mode(&self) -> InputRoutingMode {
        *self.routing_mode.lock()
    }

    pub(crate) fn set_modality(&self, modality: InputModality) {
        *self.modality.lock() = modality;
    }

    pub(crate) fn set_connected_gamepad(&self, name: Option<String>) {
        *self.connected_gamepad.lock() = name;
    }

    pub(crate) fn push_action(&self, action: NavAction, max_queued: usize) {
        if self.is_suspended() {
            return;
        }
        let mut queue = self.queue.lock();
        if queue.len() >= max_queued {
            queue.pop_front();
        }
        queue.push_back(action);
    }
}

/// Production [`InputSource`] implementation combining background native gamepad polling
/// (`gilrs` on desktop), Android gyroscope parallax sensors, SteamOS environment detection,
/// and game-running suspension.
pub struct OreInputService {
    state: Arc<SharedInputState>,
    gyro_sensor: AndroidMotionSensor,
    gyro_filter: Mutex<GyroParallaxFilter>,
    gyro_active: AtomicBool,
    gyro_test_override: Mutex<Option<GyroParallaxSample>>,
}

impl OreInputService {
    /// Creates and starts the background native gamepad worker with default configuration.
    pub fn start_default() -> Self {
        Self::start(InputConfig::default(), detect_steam_os_env(), true)
    }

    /// Creates a headless/test instance without spawning OS hardware polling threads.
    pub fn new_headless(steam_env: SteamOsEnvironment) -> Self {
        Self::start(InputConfig::default(), steam_env, false)
    }

    /// Starts an input service with explicit configuration and SteamOS environment snapshot.
    pub fn start(
        config: InputConfig,
        steam_env: SteamOsEnvironment,
        spawn_hardware_worker: bool,
    ) -> Self {
        let state = Arc::new(SharedInputState::new(steam_env, config));
        if spawn_hardware_worker {
            spawn_platform_backend(state.clone(), config);
        }
        Self {
            state,
            gyro_sensor: AndroidMotionSensor::new(),
            gyro_filter: Mutex::new(GyroParallaxFilter::new()),
            gyro_active: AtomicBool::new(false),
            gyro_test_override: Mutex::new(None),
        }
    }

    /// Returns whether hardware gyroscope/tilt parallax is supported on this host (or mocked in tests).
    pub fn is_gyro_parallax_supported(&self) -> bool {
        self.gyro_sensor.is_supported() || self.gyro_test_override.lock().is_some()
    }

    /// Enables or disables mobile gyroscope parallax polling (automatically resets filter baseline).
    pub fn set_gyro_parallax_active(&self, active: bool) {
        let prev = self.gyro_active.swap(active, Ordering::AcqRel);
        if prev != active {
            self.gyro_filter.lock().reset();
            self.gyro_sensor.set_active(active);
        }
    }

    /// Polls the latest normalized gyroscope parallax target `(x, y) ∈ [-1.0, 1.0]` when active.
    pub fn poll_gyro_parallax(&self) -> Option<GyroParallaxSample> {
        if !self.gyro_active.load(Ordering::Acquire) || self.is_suspended() {
            return None;
        }
        if let Some(sample) = *self.gyro_test_override.lock() {
            return Some(sample);
        }
        let reading = self.gyro_sensor.drain_reading()?;
        let mut filter = self.gyro_filter.lock();
        Some(filter.ingest(reading, Instant::now()))
    }

    /// Test-only helper injecting a deterministic normalized gyroscope sample `(x, y)`.
    pub fn inject_gyro_parallax_for_test(&self, sample: Option<(f32, f32)>) {
        *self.gyro_test_override.lock() = sample.map(|(x, y)| GyroParallaxSample::clamped(x, y));
    }

    /// Returns the currently active runtime [`InputConfig`] snapshot.
    pub fn current_config(&self) -> InputConfig {
        self.state.config()
    }

    /// Injects a synthetic gamepad action and glyph style (used by headless integration tests).
    pub fn inject_gamepad_action(
        &self,
        action: NavAction,
        glyphs: GamepadGlyphStyle,
        controller_name: Option<String>,
    ) {
        if self.is_suspended() || self.routing_mode() == InputRoutingMode::KeyboardSteamInput {
            return;
        }
        if let Some(name) = controller_name {
            self.state.set_connected_gamepad(Some(name));
        }
        self.state.set_modality(InputModality::Gamepad(glyphs));
        let max_queued = self.state.config().max_queued_actions;
        self.state.push_action(action, max_queued);
    }
}

impl Drop for OreInputService {
    fn drop(&mut self) {
        self.state.shutdown.store(true, Ordering::Relaxed);
        self.gyro_sensor.set_active(false);
    }
}

impl InputSource for OreInputService {
    fn current_modality(&self) -> InputModality {
        *self.state.modality.lock()
    }

    fn steam_os_environment(&self) -> SteamOsEnvironment {
        self.state.steam_env
    }

    fn connected_gamepad_name(&self) -> Option<String> {
        self.state.connected_gamepad.lock().clone()
    }

    fn set_suspended(&self, suspended: bool) {
        self.state.suspended.store(suspended, Ordering::Relaxed);
        if suspended {
            self.state.queue.lock().clear();
        }
    }

    fn is_suspended(&self) -> bool {
        self.state.is_suspended()
    }

    fn set_routing_mode(&self, mode: InputRoutingMode) {
        *self.state.routing_mode.lock() = mode;
        if mode == InputRoutingMode::KeyboardSteamInput {
            self.state.queue.lock().clear();
        }
    }

    fn routing_mode(&self) -> InputRoutingMode {
        self.state.routing_mode()
    }

    fn set_tuning(
        &self,
        button_layout: GamepadButtonLayout,
        stick_deadzone_pct: u8,
        repeat_speed: DirectionRepeatSpeed,
    ) {
        let next = InputConfig::from_preferences(button_layout, stick_deadzone_pct, repeat_speed);
        self.state.set_config(next);
    }

    fn drain_actions(&self) -> Vec<NavAction> {
        if self.is_suspended() {
            return Vec::new();
        }
        self.state.queue.lock().drain(..).collect()
    }

    fn open_virtual_keyboard(&self) -> bool {
        crate::platform::open_virtual_keyboard(self.steam_os_environment().is_gamescope_session)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn suspension_and_keyboard_steam_input_routing_block_queued_gamepad_actions() {
        let svc = OreInputService::new_headless(SteamOsEnvironment::default());
        svc.inject_gamepad_action(
            NavAction::Down,
            GamepadGlyphStyle::Xbox,
            Some("Xbox Controller".to_owned()),
        );
        assert_eq!(svc.drain_actions(), vec![NavAction::Down]);
        assert_eq!(
            svc.current_modality(),
            InputModality::Gamepad(GamepadGlyphStyle::Xbox)
        );
        assert_eq!(
            svc.connected_gamepad_name().as_deref(),
            Some("Xbox Controller")
        );

        // Live tuning updates take effect immediately without restarting the service.
        svc.set_tuning(GamepadButtonLayout::Swapped, 50, DirectionRepeatSpeed::Fast);
        let cfg = svc.current_config();
        assert_eq!(cfg.button_layout, GamepadButtonLayout::Swapped);
        assert!((cfg.stick_enter_deadzone - 0.50).abs() < 0.001);
        assert_eq!(cfg.repeat_initial_delay, Duration::from_millis(240));
        assert_eq!(cfg.repeat_interval, Duration::from_millis(70));

        // Suspending while Minecraft runs drops queued/new gamepad actions immediately.
        svc.set_suspended(true);
        svc.inject_gamepad_action(NavAction::Confirm, GamepadGlyphStyle::Xbox, None);
        assert!(svc.drain_actions().is_empty());

        svc.set_suspended(false);
        // KeyboardSteamInput mode mutes native gamepad ingestion for zero-mod community layouts.
        svc.set_routing_mode(InputRoutingMode::KeyboardSteamInput);
        svc.inject_gamepad_action(NavAction::Confirm, GamepadGlyphStyle::SteamDeck, None);
        assert!(svc.drain_actions().is_empty());
    }
}
