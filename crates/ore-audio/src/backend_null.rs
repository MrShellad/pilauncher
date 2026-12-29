//! Deterministic no-op audio playback backend for headless tests, CI, and
//! environments without an audio output device.

use std::path::{Path, PathBuf};

use ore_domain::{AudioError, OreResult};
use ore_ports::AudioPlaybackBackend;
use parking_lot::Mutex;

#[derive(Debug)]
struct NullState {
    device_available: bool,
    current_path: Option<PathBuf>,
    volume: f32,
    is_playing: bool,
    is_paused: bool,
    is_finished: bool,
    play_count: u32,
}

/// Deterministic in-memory [`AudioPlaybackBackend`] that never opens OS audio hardware.
#[derive(Debug)]
pub struct NullAudioBackend {
    state: Mutex<NullState>,
}

impl Default for NullAudioBackend {
    fn default() -> Self {
        Self::new(true)
    }
}

impl NullAudioBackend {
    /// Creates a null backend reporting `device_available` as its hardware availability.
    pub fn new(device_available: bool) -> Self {
        Self {
            state: Mutex::new(NullState {
                device_available,
                current_path: None,
                volume: 0.35,
                is_playing: false,
                is_paused: false,
                is_finished: true,
                play_count: 0,
            }),
        }
    }

    /// Returns the number of `play_file` invocations observed so far.
    pub fn play_count(&self) -> u32 {
        self.state.lock().play_count
    }

    /// Returns the currently loaded path, if any.
    pub fn current_path(&self) -> Option<PathBuf> {
        self.state.lock().current_path.clone()
    }

    /// Returns the last applied volume (`0.0..=1.0`).
    pub fn current_volume(&self) -> f32 {
        self.state.lock().volume
    }

    /// Marks the active track as finished to exercise auto-advance behavior in tests.
    pub fn simulate_track_finished(&self) {
        let mut st = self.state.lock();
        st.is_playing = false;
        st.is_finished = true;
    }
}

impl AudioPlaybackBackend for NullAudioBackend {
    fn play_file(&self, path: &Path, volume: f32) -> OreResult<()> {
        let mut st = self.state.lock();
        if !st.device_available {
            return Err(AudioError::DeviceUnavailable {
                message: "simulated unavailable audio device".to_owned(),
            }
            .into());
        }
        st.current_path = Some(path.to_path_buf());
        st.volume = volume.clamp(0.0, 1.0);
        st.is_playing = true;
        st.is_paused = false;
        st.is_finished = false;
        st.play_count += 1;
        Ok(())
    }

    fn pause(&self) -> OreResult<()> {
        let mut st = self.state.lock();
        if st.is_playing {
            st.is_playing = false;
            st.is_paused = true;
        }
        Ok(())
    }

    fn resume(&self) -> OreResult<()> {
        let mut st = self.state.lock();
        if st.is_paused && st.current_path.is_some() {
            st.is_paused = false;
            st.is_playing = true;
        }
        Ok(())
    }

    fn stop(&self) -> OreResult<()> {
        let mut st = self.state.lock();
        st.current_path = None;
        st.is_playing = false;
        st.is_paused = false;
        st.is_finished = true;
        Ok(())
    }

    fn set_volume(&self, volume: f32) -> OreResult<()> {
        let mut st = self.state.lock();
        st.volume = volume.clamp(0.0, 1.0);
        Ok(())
    }

    fn is_finished(&self) -> bool {
        self.state.lock().is_finished
    }

    fn is_device_available(&self) -> bool {
        self.state.lock().device_available
    }
}
