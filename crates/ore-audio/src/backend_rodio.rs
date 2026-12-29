//! Cross-platform `rodio` + pure-Rust `symphonia` playback backend (**L2**).
//!
//! - Lazy actor thread (`"ore-audio-player"`): spawns zero background threads and opens
//!   zero OS audio handles until the user explicitly starts playback.
//! - Smooth perceptual fade-in / fade-out (`300ms` quadratic curve) on play, pause,
//!   resume, and stop to avoid audible clicks.
//! - Immediately drops the active [`rodio::Player`] and its underlying read-only file
//!   handle on `stop()` so Windows never retains locks on `assets/objects` or custom folders.

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use ore_domain::{AudioError, OreResult};
use ore_ports::AudioPlaybackBackend;
use parking_lot::Mutex;
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player};
use tracing::warn;

const FADE_STEPS: u32 = 12;
const FADE_STEP_DELAY: Duration = Duration::from_millis(24);
const IDLE_POLL_INTERVAL: Duration = Duration::from_millis(120);

enum BackendCmd {
    Play {
        path: PathBuf,
        volume: f32,
        reply: Sender<OreResult<()>>,
    },
    Pause,
    Resume,
    Stop,
    SetVolume(f32),
}

/// Cross-platform audio backend powered by `rodio` + `symphonia` (Ogg Vorbis, MP3, FLAC, WAV).
pub struct RodioAudioBackend {
    cmd_tx: Mutex<Option<Sender<BackendCmd>>>,
    finished: Arc<AtomicBool>,
    device_available: Arc<AtomicBool>,
}

impl std::fmt::Debug for RodioAudioBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RodioAudioBackend")
            .field("finished", &self.finished.load(Ordering::Relaxed))
            .field(
                "device_available",
                &self.device_available.load(Ordering::Relaxed),
            )
            .finish()
    }
}

impl Default for RodioAudioBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl RodioAudioBackend {
    /// Creates a lazy `rodio` playback backend without opening any OS audio stream yet.
    pub fn new() -> Self {
        Self {
            cmd_tx: Mutex::new(None),
            finished: Arc::new(AtomicBool::new(true)),
            device_available: Arc::new(AtomicBool::new(true)),
        }
    }

    fn ensure_worker(&self) -> OreResult<Sender<BackendCmd>> {
        let mut guard = self.cmd_tx.lock();
        if let Some(tx) = guard.as_ref() {
            return Ok(tx.clone());
        }

        let (tx, rx) = mpsc::channel::<BackendCmd>();
        let finished = Arc::clone(&self.finished);
        let device_available = Arc::clone(&self.device_available);

        thread::Builder::new()
            .name("ore-audio-player".to_owned())
            .spawn(move || run_audio_actor(rx, finished, device_available))
            .map_err(|err| AudioError::DeviceUnavailable {
                message: format!("failed to spawn audio worker thread: {err}"),
            })?;

        *guard = Some(tx.clone());
        Ok(tx)
    }
}

impl AudioPlaybackBackend for RodioAudioBackend {
    fn play_file(&self, path: &Path, volume: f32) -> OreResult<()> {
        let tx = self.ensure_worker()?;
        let (reply_tx, reply_rx) = mpsc::channel();
        tx.send(BackendCmd::Play {
            path: path.to_path_buf(),
            volume: volume.clamp(0.0, 1.0),
            reply: reply_tx,
        })
        .map_err(|_| AudioError::DeviceUnavailable {
            message: "audio worker thread exited unexpectedly".to_owned(),
        })?;

        reply_rx.recv_timeout(Duration::from_secs(5)).map_err(|_| {
            AudioError::DeviceUnavailable {
                message: "timed out waiting for audio playback initialization".to_owned(),
            }
        })?
    }

    fn pause(&self) -> OreResult<()> {
        if let Some(tx) = self.cmd_tx.lock().as_ref() {
            let _ = tx.send(BackendCmd::Pause);
        }
        Ok(())
    }

    fn resume(&self) -> OreResult<()> {
        if let Some(tx) = self.cmd_tx.lock().as_ref() {
            let _ = tx.send(BackendCmd::Resume);
        }
        Ok(())
    }

    fn stop(&self) -> OreResult<()> {
        if let Some(tx) = self.cmd_tx.lock().as_ref() {
            let _ = tx.send(BackendCmd::Stop);
        }
        self.finished.store(true, Ordering::Relaxed);
        Ok(())
    }

    fn set_volume(&self, volume: f32) -> OreResult<()> {
        if let Some(tx) = self.cmd_tx.lock().as_ref() {
            let _ = tx.send(BackendCmd::SetVolume(volume.clamp(0.0, 1.0)));
        }
        Ok(())
    }

    fn is_finished(&self) -> bool {
        self.finished.load(Ordering::Relaxed)
    }

    fn is_device_available(&self) -> bool {
        self.device_available.load(Ordering::Relaxed)
    }
}

fn perceptual_gain(volume: f32) -> f32 {
    let clamped = volume.clamp(0.0, 1.0);
    clamped * clamped
}

fn fade_player(player: &Player, from_vol: f32, to_vol: f32) {
    let from = perceptual_gain(from_vol);
    let to = perceptual_gain(to_vol);
    if (from - to).abs() < 0.001 {
        player.set_volume(to);
        return;
    }
    for step in 1..=FADE_STEPS {
        let t = step as f32 / FADE_STEPS as f32;
        player.set_volume(from + (to - from) * t);
        thread::sleep(FADE_STEP_DELAY);
    }
}

fn run_audio_actor(
    rx: mpsc::Receiver<BackendCmd>,
    finished: Arc<AtomicBool>,
    device_available: Arc<AtomicBool>,
) {
    let mut device_sink: Option<MixerDeviceSink> = None;
    let mut active_player: Option<Player> = None;
    let mut target_volume: f32 = 0.35;
    let mut paused = false;

    loop {
        match rx.recv_timeout(IDLE_POLL_INTERVAL) {
            Ok(BackendCmd::Play {
                path,
                volume,
                reply,
            }) => {
                target_volume = volume.clamp(0.0, 1.0);
                paused = false;

                if let Some(old_player) = active_player.take() {
                    fade_player(&old_player, target_volume, 0.0);
                    old_player.stop();
                    drop(old_player);
                }

                if device_sink.is_none() {
                    match DeviceSinkBuilder::open_default_sink() {
                        Ok(mut opened) => {
                            opened.log_on_drop(false);
                            device_available.store(true, Ordering::Relaxed);
                            device_sink = Some(opened);
                        }
                        Err(err) => {
                            warn!(error = %err, "Failed to open default OS audio output device");
                            device_available.store(false, Ordering::Relaxed);
                            finished.store(true, Ordering::Relaxed);
                            let _ = reply.send(Err(AudioError::DeviceUnavailable {
                                message: err.to_string(),
                            }
                            .into()));
                            continue;
                        }
                    }
                }

                let opened_file = match File::open(&path) {
                    Ok(file) => file,
                    Err(err) => {
                        finished.store(true, Ordering::Relaxed);
                        let _ = reply.send(Err(AudioError::DecodeFailed {
                            track_id: path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("unknown")
                                .to_owned(),
                            message: err.to_string(),
                        }
                        .into()));
                        continue;
                    }
                };

                let decoder = match Decoder::new(BufReader::new(opened_file)) {
                    Ok(dec) => dec,
                    Err(err) => {
                        finished.store(true, Ordering::Relaxed);
                        let _ = reply.send(Err(AudioError::DecodeFailed {
                            track_id: path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("unknown")
                                .to_owned(),
                            message: err.to_string(),
                        }
                        .into()));
                        continue;
                    }
                };

                if let Some(sink) = device_sink.as_ref() {
                    let player = Player::connect_new(sink.mixer());
                    player.set_volume(0.0);
                    player.append(decoder);
                    finished.store(false, Ordering::Relaxed);
                    fade_player(&player, 0.0, target_volume);
                    active_player = Some(player);
                    let _ = reply.send(Ok(()));
                }
            }
            Ok(BackendCmd::Pause) => {
                if !paused && let Some(player) = active_player.as_ref() {
                    fade_player(player, target_volume, 0.0);
                    player.pause();
                    paused = true;
                }
            }
            Ok(BackendCmd::Resume) => {
                if paused && let Some(player) = active_player.as_ref() {
                    player.set_volume(0.0);
                    player.play();
                    fade_player(player, 0.0, target_volume);
                    paused = false;
                }
            }
            Ok(BackendCmd::Stop) => {
                if let Some(player) = active_player.take() {
                    if !paused {
                        fade_player(&player, target_volume, 0.0);
                    }
                    player.stop();
                    drop(player);
                }
                paused = false;
                finished.store(true, Ordering::Relaxed);
            }
            Ok(BackendCmd::SetVolume(vol)) => {
                target_volume = vol.clamp(0.0, 1.0);
                if !paused && let Some(player) = active_player.as_ref() {
                    // Apply interactive slider volume changes immediately without blocking
                    // the actor queue on multi-step fade sleeps.
                    player.set_volume(perceptual_gain(target_volume));
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                if !paused
                    && let Some(player) = active_player.as_ref()
                    && player.empty()
                {
                    active_player = None;
                    finished.store(true, Ordering::Relaxed);
                }
            }
            Err(RecvTimeoutError::Disconnected) => {
                if let Some(player) = active_player.take() {
                    player.stop();
                }
                drop(device_sink);
                break;
            }
        }
    }
}
