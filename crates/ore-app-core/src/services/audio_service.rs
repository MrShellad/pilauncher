//! Launcher background audio orchestration (**L3**): four-gate compliance checks,
//! read-only local Java main menu music & custom folder catalogs, smooth shuffle queue,
//! account logout revocation, and automatic game-launch muting.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use ore_domain::{
    AudioBlockReason, AudioError, AudioRuntimeSnapshot, AudioSettings, AuthProviderKind,
    CURRENT_GAME_MUSIC_CONSENT_VERSION, InstanceStatus, MusicPlaybackStatus, MusicSourceKind,
    OreResult,
};
use ore_event::{EventBus, OreEvent};
use ore_ports::{AccountRepository, AudioPlaybackBackend, AudioTrackEntry, MusicCatalogScanner};
use parking_lot::Mutex;
use tokio::sync::broadcast::error::RecvError;
use tracing::{info, warn};
use uuid::Uuid;

use crate::services::SettingsService;

/// Natural silence breathing gap between consecutive finished tracks (Minecraft-like pacing).
const INTER_TRACK_SILENCE: Duration = Duration::from_secs(4);

/// Partial update patch for launcher background audio configuration.
#[derive(Debug, Clone, Default)]
pub struct AudioSettingsPatch {
    /// Updated music source (`off` | `local_game_menu` | `custom_folder`).
    pub source: Option<MusicSourceKind>,
    /// Updated custom folder path (`Some(None)` clears).
    pub custom_folder_path: Option<Option<PathBuf>>,
    /// Updated volume (`0.0..=1.0`).
    pub volume: Option<f32>,
    /// Updated auto-mute while a game instance is running.
    pub pause_when_game_running: Option<bool>,
}

#[derive(Debug, Default)]
struct AudioEngineState {
    initialized: bool,
    local_menu_tracks: Vec<AudioTrackEntry>,
    custom_tracks: Vec<AudioTrackEntry>,
    active_source: MusicSourceKind,
    queue: Vec<AudioTrackEntry>,
    current_index: Option<usize>,
    playback_status: MusicPlaybackStatus,
    running_instances: HashSet<Uuid>,
    host_suspended: bool,
    track_ended_at: Option<Instant>,
    shuffle_nonce: u64,
}

impl AudioEngineState {
    fn current_track(&self) -> Option<&AudioTrackEntry> {
        let idx = self.current_index?;
        self.queue.get(idx)
    }

    fn rebuild_queue(&mut self, source: MusicSourceKind) {
        self.active_source = source;
        let tracks = match source {
            MusicSourceKind::Off => Vec::new(),
            MusicSourceKind::LocalGameMenu => self.local_menu_tracks.clone(),
            MusicSourceKind::CustomFolder => self.custom_tracks.clone(),
        };
        let prev_id = self.current_track().map(|t| t.info.id.clone());
        let mut queue = tracks;
        if queue.len() > 1 {
            self.shuffle_nonce = self.shuffle_nonce.wrapping_add(1);
            deterministic_shuffle(&mut queue, self.shuffle_nonce);
            // Avoid immediately repeating the previous track at index 0 when reshuffling.
            if let Some(prev) = prev_id
                && queue.first().is_some_and(|t| t.info.id == prev)
            {
                queue.rotate_left(1);
            }
        }
        self.queue = queue;
        self.current_index = if self.queue.is_empty() { None } else { Some(0) };
        self.track_ended_at = None;
    }
}

/// Deterministic Fisher-Yates shuffle seeded with a splitmix64 step (zero extra RNG crate needed).
fn deterministic_shuffle<T>(items: &mut [T], seed: u64) {
    let mut state = seed
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(0xBF58_476D_1CE4_E5B9);
    for i in (1..items.len()).rev() {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let j = (z as usize) % (i + 1);
        items.swap(i, j);
    }
}

/// Orchestrates launcher background music playback with strict official-account & consent gates.
pub struct AudioService {
    scanner: Arc<dyn MusicCatalogScanner>,
    accounts: Arc<dyn AccountRepository>,
    settings: Arc<SettingsService>,
    backend: Arc<dyn AudioPlaybackBackend>,
    events: EventBus,
    state: Mutex<AudioEngineState>,
}

impl AudioService {
    /// Creates an [`AudioService`] and starts its lightweight EventBus watcher when a Tokio
    /// runtime is active.
    pub fn new(
        scanner: Arc<dyn MusicCatalogScanner>,
        accounts: Arc<dyn AccountRepository>,
        settings: Arc<SettingsService>,
        backend: Arc<dyn AudioPlaybackBackend>,
        events: EventBus,
    ) -> Arc<Self> {
        let svc = Arc::new(Self {
            scanner,
            accounts,
            settings,
            backend,
            events,
            state: Mutex::new(AudioEngineState::default()),
        });

        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            let watcher = Arc::clone(&svc);
            handle.spawn(async move {
                watcher.run_event_loop().await;
            });
        }

        svc
    }

    async fn run_event_loop(self: Arc<Self>) {
        let mut rx = self.events.subscribe();
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        loop {
            tokio::select! {
                event = rx.recv() => {
                    match event {
                        Ok(OreEvent::AccountsChanged) => {
                            self.handle_account_change().await;
                        }
                        Ok(OreEvent::InstanceStatusChanged { instance_id, status }) => {
                            self.handle_instance_status_change(instance_id, status).await;
                        }
                        Ok(_) => {}
                        Err(RecvError::Lagged(_)) => {
                            self.handle_account_change().await;
                        }
                        Err(RecvError::Closed) => break,
                    }
                }
                _ = tick.tick() => {
                    self.tick_auto_advance().await;
                }
            }
        }
    }

    /// Returns the current audio runtime snapshot, scanning local catalogs lazily on first read.
    pub async fn state(&self) -> OreResult<AudioRuntimeSnapshot> {
        let settings = self.settings.load().await?;
        let needs_init = !self.state.lock().initialized;
        if needs_init {
            self.scan_catalogs_into_state(&settings.audio)?;
            // If persisted settings had music enabled at startup, reconcile once safely.
            let has_msa = self.has_microsoft_account().await?;
            self.reconcile_playback(&settings.audio, has_msa, false);
        }
        let has_msa = self.has_microsoft_account().await?;
        Ok(self.build_snapshot(&settings.audio, has_msa))
    }

    /// Rescans both local Minecraft Java main menu assets and any configured custom music folder.
    pub async fn rescan_catalogs(&self) -> OreResult<AudioRuntimeSnapshot> {
        let settings = self.settings.load().await?;
        self.scan_catalogs_into_state(&settings.audio)?;
        let has_msa = self.has_microsoft_account().await?;
        self.reconcile_playback(&settings.audio, has_msa, false);
        let _ = self.events.publish(OreEvent::AudioStateChanged);
        Ok(self.build_snapshot(&settings.audio, has_msa))
    }

    /// Records explicit user consent for read-only local official main menu music and switches
    /// the active source to [`MusicSourceKind::LocalGameMenu`].
    pub async fn grant_game_music_consent_and_enable(&self) -> OreResult<AudioRuntimeSnapshot> {
        let has_msa = self.has_microsoft_account().await?;
        if !has_msa {
            return Err(AudioError::Blocked {
                reason:
                    "Sign in with a Microsoft account before authorizing local game music playback."
                        .to_owned(),
            }
            .into());
        }

        let mut app_settings = self.settings.load().await?;
        app_settings.audio.game_music_consent_accepted = true;
        app_settings.audio.game_music_consent_version = CURRENT_GAME_MUSIC_CONSENT_VERSION;
        app_settings.audio.game_music_consent_accepted_at = Some(Utc::now());
        app_settings.audio.source = MusicSourceKind::LocalGameMenu;
        self.settings.save(&app_settings).await?;

        self.scan_catalogs_into_state(&app_settings.audio)?;
        self.reconcile_playback(&app_settings.audio, has_msa, true);
        let _ = self.events.publish(OreEvent::AudioStateChanged);
        info!("User granted explicit consent for read-only local Minecraft menu music");
        Ok(self.build_snapshot(&app_settings.audio, has_msa))
    }

    /// Revokes previously granted official game music consent and stops playback immediately.
    pub async fn revoke_game_music_consent(&self) -> OreResult<AudioRuntimeSnapshot> {
        let mut app_settings = self.settings.load().await?;
        app_settings.audio.game_music_consent_accepted = false;
        app_settings.audio.game_music_consent_version = 0;
        app_settings.audio.game_music_consent_accepted_at = None;
        if app_settings.audio.source == MusicSourceKind::LocalGameMenu {
            app_settings.audio.source = MusicSourceKind::Off;
        }
        self.settings.save(&app_settings).await?;

        self.stop_internal();
        let has_msa = self.has_microsoft_account().await?;
        let _ = self.events.publish(OreEvent::AudioStateChanged);
        info!("User revoked consent for local Minecraft menu music");
        Ok(self.build_snapshot(&app_settings.audio, has_msa))
    }

    /// Updates audio configuration (source, custom folder, volume, auto-mute) while strictly
    /// enforcing official account + consent gates on `LocalGameMenu`.
    pub async fn update_config(
        &self,
        patch: AudioSettingsPatch,
    ) -> OreResult<AudioRuntimeSnapshot> {
        let mut app_settings = self.settings.load().await?;
        let has_msa = self.has_microsoft_account().await?;
        let prev_source = app_settings.audio.source;
        let prev_folder = app_settings.audio.custom_folder_path.clone();

        if let Some(target_source) = patch.source {
            if target_source == MusicSourceKind::LocalGameMenu {
                if !has_msa {
                    return Err(AudioError::Blocked {
                        reason: "Sign in with a Microsoft account before enabling local game menu music."
                            .to_owned(),
                    }
                    .into());
                }
                if !app_settings.audio.has_valid_game_music_consent() {
                    return Err(AudioError::Blocked {
                        reason: "Please review and accept the read-only access notice before enabling local game menu music."
                            .to_owned(),
                    }
                    .into());
                }
            }
            app_settings.audio.source = target_source;
        }

        if let Some(folder_opt) = patch.custom_folder_path {
            app_settings.audio.custom_folder_path = folder_opt.and_then(|p| {
                let trimmed = p.to_string_lossy().trim().to_owned();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(PathBuf::from(trimmed))
                }
            });
        }

        if let Some(vol) = patch.volume {
            app_settings.audio.volume = if vol.is_finite() {
                vol.clamp(0.0, 1.0)
            } else {
                app_settings.audio.clamped_volume()
            };
        }

        if let Some(pause_game) = patch.pause_when_game_running {
            app_settings.audio.pause_when_game_running = pause_game;
        }

        self.settings.save(&app_settings).await?;

        let folder_changed = app_settings.audio.custom_folder_path != prev_folder;
        let source_changed = app_settings.audio.source != prev_source;
        if folder_changed || !self.state.lock().initialized {
            self.scan_catalogs_into_state(&app_settings.audio)?;
        }

        if patch.volume.is_some() {
            let _ = self.backend.set_volume(app_settings.audio.clamped_volume());
        }

        self.reconcile_playback(
            &app_settings.audio,
            has_msa,
            source_changed || folder_changed,
        );
        let _ = self.events.publish(OreEvent::AudioStateChanged);
        Ok(self.build_snapshot(&app_settings.audio, has_msa))
    }

    /// Immediately updates the playback backend volume without touching SQLite or `settings.json`,
    /// enabling silky-smooth 60fps volume slider dragging before `update_config` persists on release.
    pub fn set_live_volume(&self, volume: f32) {
        if volume.is_finite() {
            let _ = self.backend.set_volume(volume.clamp(0.0, 1.0));
        }
    }

    /// Toggles between playing and user-paused states for the active source.
    pub async fn toggle_play_pause(&self) -> OreResult<AudioRuntimeSnapshot> {
        let app_settings = self.settings.load().await?;
        let has_msa = self.has_microsoft_account().await?;
        if !self.state.lock().initialized {
            self.scan_catalogs_into_state(&app_settings.audio)?;
        }

        if let Some(reason) = self.evaluate_block_reason(&app_settings.audio, has_msa) {
            self.stop_internal();
            return Err(AudioError::Blocked {
                reason: format!("Audio playback is currently blocked ({}).", reason.as_str()),
            }
            .into());
        }

        let action = {
            let st = self.state.lock();
            st.playback_status
        };

        match action {
            MusicPlaybackStatus::Playing => {
                let _ = self.backend.pause();
                self.state.lock().playback_status = MusicPlaybackStatus::PausedByUser;
            }
            MusicPlaybackStatus::PausedByUser => {
                let _ = self.backend.resume();
                self.state.lock().playback_status = MusicPlaybackStatus::Playing;
            }
            MusicPlaybackStatus::PausedByGame | MusicPlaybackStatus::PausedByHostBackground => {
                // Keep auto-paused state intact while game/background suspension holds.
            }
            MusicPlaybackStatus::Stopped => {
                self.start_current_track(&app_settings.audio);
            }
        }

        let _ = self.events.publish(OreEvent::AudioStateChanged);
        Ok(self.build_snapshot(&app_settings.audio, has_msa))
    }

    /// Advances to the next track in the active queue and starts playing immediately.
    pub async fn next_track(&self) -> OreResult<AudioRuntimeSnapshot> {
        self.step_track(1).await
    }

    /// Steps back to the previous track in the active queue and starts playing immediately.
    pub async fn prev_track(&self) -> OreResult<AudioRuntimeSnapshot> {
        self.step_track(-1).await
    }

    async fn step_track(&self, delta: isize) -> OreResult<AudioRuntimeSnapshot> {
        let app_settings = self.settings.load().await?;
        let has_msa = self.has_microsoft_account().await?;
        if !self.state.lock().initialized {
            self.scan_catalogs_into_state(&app_settings.audio)?;
        }
        if self
            .evaluate_block_reason(&app_settings.audio, has_msa)
            .is_some()
        {
            self.stop_internal();
            return Ok(self.build_snapshot(&app_settings.audio, has_msa));
        }

        {
            let mut st = self.state.lock();
            if st.active_source != app_settings.audio.source || st.queue.is_empty() {
                st.rebuild_queue(app_settings.audio.source);
            }
            let len = st.queue.len();
            if len > 0 {
                let cur = st.current_index.unwrap_or(0) as isize;
                let next = (cur + delta).rem_euclid(len as isize) as usize;
                st.current_index = Some(next);
                st.track_ended_at = None;
            }
        }

        let blocked_by_runtime = {
            let st = self.state.lock();
            st.host_suspended
                || (app_settings.audio.pause_when_game_running && !st.running_instances.is_empty())
        };
        if !blocked_by_runtime {
            self.start_current_track(&app_settings.audio);
        }

        let _ = self.events.publish(OreEvent::AudioStateChanged);
        Ok(self.build_snapshot(&app_settings.audio, has_msa))
    }

    /// Suspends or resumes launcher audio when the host app enters/leaves background (e.g. Android).
    pub async fn set_host_suspended(&self, suspended: bool) -> OreResult<AudioRuntimeSnapshot> {
        let app_settings = self.settings.load().await?;
        let has_msa = self.has_microsoft_account().await?;
        {
            let mut st = self.state.lock();
            st.host_suspended = suspended;
        }
        self.reconcile_playback(&app_settings.audio, has_msa, false);
        let _ = self.events.publish(OreEvent::AudioStateChanged);
        Ok(self.build_snapshot(&app_settings.audio, has_msa))
    }

    /// Reacts to account login/logout changes: immediately stops official game music if the
    /// last Microsoft account was removed.
    pub async fn handle_account_change(&self) {
        let Ok(app_settings) = self.settings.load().await else {
            return;
        };
        let Ok(has_msa) = self.has_microsoft_account().await else {
            return;
        };
        if !has_msa && app_settings.audio.source == MusicSourceKind::LocalGameMenu {
            self.stop_internal();
        } else {
            self.reconcile_playback(&app_settings.audio, has_msa, false);
        }
        let _ = self.events.publish(OreEvent::AudioStateChanged);
    }

    /// Reacts to instance launch/exit events so launcher music never overlaps in-game music.
    pub async fn handle_instance_status_change(&self, instance_id: Uuid, status: InstanceStatus) {
        {
            let mut st = self.state.lock();
            match status {
                InstanceStatus::Running => {
                    st.running_instances.insert(instance_id);
                }
                InstanceStatus::Draft
                | InstanceStatus::Ready
                | InstanceStatus::Installing
                | InstanceStatus::Broken => {
                    st.running_instances.remove(&instance_id);
                }
            }
        }
        if let Ok(app_settings) = self.settings.load().await
            && let Ok(has_msa) = self.has_microsoft_account().await
        {
            self.reconcile_playback(&app_settings.audio, has_msa, false);
            let _ = self.events.publish(OreEvent::AudioStateChanged);
        }
    }

    /// Polls end-of-track state and advances to the next shuffled track after a brief natural pause.
    pub async fn tick_auto_advance(&self) {
        let should_advance = {
            let mut st = self.state.lock();
            if st.playback_status != MusicPlaybackStatus::Playing || st.queue.is_empty() {
                st.track_ended_at = None;
                false
            } else if self.backend.is_finished() {
                match st.track_ended_at {
                    None => {
                        st.track_ended_at = Some(Instant::now());
                        false
                    }
                    Some(ended) if ended.elapsed() >= INTER_TRACK_SILENCE => {
                        let len = st.queue.len();
                        let next = (st.current_index.unwrap_or(0) + 1) % len;
                        if next == 0 && len > 1 {
                            let src = st.active_source;
                            st.rebuild_queue(src);
                        } else {
                            st.current_index = Some(next);
                        }
                        st.track_ended_at = None;
                        true
                    }
                    Some(_) => false,
                }
            } else {
                st.track_ended_at = None;
                false
            }
        };

        if should_advance
            && let Ok(app_settings) = self.settings.load().await
            && let Ok(has_msa) = self.has_microsoft_account().await
            && self
                .evaluate_block_reason(&app_settings.audio, has_msa)
                .is_none()
        {
            self.start_current_track(&app_settings.audio);
            let _ = self.events.publish(OreEvent::AudioStateChanged);
        }
    }

    /// Test-friendly helper that forces an immediate auto-advance check without waiting for the
    /// 4-second inter-track breathing delay.
    #[cfg(test)]
    async fn advance_if_finished_immediately_for_test(&self) {
        {
            let mut st = self.state.lock();
            if st.playback_status == MusicPlaybackStatus::Playing && self.backend.is_finished() {
                st.track_ended_at =
                    Some(Instant::now() - INTER_TRACK_SILENCE - Duration::from_secs(1));
            }
        }
        self.tick_auto_advance().await;
    }

    async fn has_microsoft_account(&self) -> OreResult<bool> {
        let accounts = self.accounts.list().await?;
        Ok(accounts
            .iter()
            .any(|acc| acc.provider == AuthProviderKind::Microsoft))
    }

    fn scan_catalogs_into_state(&self, audio: &AudioSettings) -> OreResult<()> {
        let local_menu_tracks = self.scanner.scan_local_game_menu()?;
        let custom_tracks = self
            .scanner
            .scan_custom_folder(audio.custom_folder_path.as_deref())?;

        let mut st = self.state.lock();
        st.local_menu_tracks = local_menu_tracks;
        st.custom_tracks = custom_tracks;
        st.initialized = true;
        st.rebuild_queue(audio.source);
        Ok(())
    }

    fn evaluate_block_reason(
        &self,
        audio: &AudioSettings,
        has_microsoft_account: bool,
    ) -> Option<AudioBlockReason> {
        let st = self.state.lock();
        evaluate_block_reason_locked(audio, has_microsoft_account, &st, self.backend.as_ref())
    }

    fn reconcile_playback(
        &self,
        audio: &AudioSettings,
        has_microsoft_account: bool,
        force_restart: bool,
    ) {
        let block = {
            let st = self.state.lock();
            evaluate_block_reason_locked(audio, has_microsoft_account, &st, self.backend.as_ref())
        };

        if block.is_some() {
            self.stop_internal();
            return;
        }

        let (needs_queue_rebuild, should_pause_bg, should_pause_game, status) = {
            let st = self.state.lock();
            (
                st.active_source != audio.source || st.queue.is_empty(),
                st.host_suspended,
                audio.pause_when_game_running && !st.running_instances.is_empty(),
                st.playback_status,
            )
        };

        if needs_queue_rebuild {
            self.state.lock().rebuild_queue(audio.source);
        }

        if should_pause_bg {
            if status == MusicPlaybackStatus::Playing {
                let _ = self.backend.pause();
                self.state.lock().playback_status = MusicPlaybackStatus::PausedByHostBackground;
            }
            return;
        }

        if should_pause_game {
            if status == MusicPlaybackStatus::Playing {
                let _ = self.backend.pause();
                self.state.lock().playback_status = MusicPlaybackStatus::PausedByGame;
            }
            return;
        }

        match status {
            MusicPlaybackStatus::PausedByGame | MusicPlaybackStatus::PausedByHostBackground => {
                if self.backend.is_finished() || force_restart {
                    self.start_current_track(audio);
                } else {
                    let _ = self.backend.resume();
                    self.state.lock().playback_status = MusicPlaybackStatus::Playing;
                }
            }
            MusicPlaybackStatus::Stopped => {
                self.start_current_track(audio);
            }
            MusicPlaybackStatus::Playing if force_restart || needs_queue_rebuild => {
                self.start_current_track(audio);
            }
            MusicPlaybackStatus::Playing | MusicPlaybackStatus::PausedByUser => {}
        }
    }

    fn start_current_track(&self, audio: &AudioSettings) {
        let track_opt = {
            let mut st = self.state.lock();
            if st.active_source != audio.source || st.queue.is_empty() {
                st.rebuild_queue(audio.source);
            }
            st.current_track().cloned()
        };

        let Some(track) = track_opt else {
            self.stop_internal();
            return;
        };

        match self
            .backend
            .play_file(&track.local_path, audio.clamped_volume())
        {
            Ok(()) => {
                let mut st = self.state.lock();
                st.playback_status = MusicPlaybackStatus::Playing;
                st.track_ended_at = None;
            }
            Err(err) => {
                warn!(
                    track_id = %track.info.id,
                    error = %err,
                    "Failed to start background music track"
                );
                self.stop_internal();
            }
        }
    }

    fn stop_internal(&self) {
        let _ = self.backend.stop();
        let mut st = self.state.lock();
        st.playback_status = MusicPlaybackStatus::Stopped;
        st.track_ended_at = None;
    }

    fn build_snapshot(
        &self,
        audio: &AudioSettings,
        has_microsoft_account: bool,
    ) -> AudioRuntimeSnapshot {
        let st = self.state.lock();
        let block_reason =
            evaluate_block_reason_locked(audio, has_microsoft_account, &st, self.backend.as_ref());
        let active_track_count = match audio.source {
            MusicSourceKind::Off => 0,
            MusicSourceKind::LocalGameMenu => st.local_menu_tracks.len(),
            MusicSourceKind::CustomFolder => st.custom_tracks.len(),
        };
        let current_track = if audio.source == MusicSourceKind::Off || block_reason.is_some() {
            None
        } else {
            st.current_track().map(|t| t.info.clone())
        };

        AudioRuntimeSnapshot {
            source: audio.source,
            playback_status: st.playback_status,
            block_reason,
            has_microsoft_account,
            consent_accepted: audio.has_valid_game_music_consent(),
            local_game_menu_track_count: st.local_menu_tracks.len(),
            custom_folder_track_count: st.custom_tracks.len(),
            custom_folder_path: audio
                .custom_folder_path
                .as_ref()
                .map(|p| p.display().to_string()),
            volume: audio.clamped_volume(),
            pause_when_game_running: audio.pause_when_game_running,
            current_track,
            active_track_count,
        }
    }
}

fn evaluate_block_reason_locked(
    audio: &AudioSettings,
    has_microsoft_account: bool,
    st: &AudioEngineState,
    backend: &dyn AudioPlaybackBackend,
) -> Option<AudioBlockReason> {
    match audio.source {
        MusicSourceKind::Off => Some(AudioBlockReason::Disabled),
        MusicSourceKind::LocalGameMenu => {
            if !has_microsoft_account {
                return Some(AudioBlockReason::MicrosoftAccountRequired);
            }
            if !audio.has_valid_game_music_consent() {
                return Some(AudioBlockReason::ConsentRequired);
            }
            if st.local_menu_tracks.is_empty() {
                return Some(AudioBlockReason::NoLocalGameMusicFound);
            }
            if !backend.is_device_available() {
                return Some(AudioBlockReason::AudioDeviceUnavailable);
            }
            None
        }
        MusicSourceKind::CustomFolder => {
            if audio.custom_folder_path.is_none() {
                return Some(AudioBlockReason::CustomFolderNotConfigured);
            }
            if st.custom_tracks.is_empty() {
                return Some(AudioBlockReason::CustomFolderEmpty);
            }
            if !backend.is_device_available() {
                return Some(AudioBlockReason::AudioDeviceUnavailable);
            }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use ore_audio::NullAudioBackend;
    use ore_domain::{AccountSummary, AuthProviderKind};
    use ore_ports::AccountRepository;
    use ore_storage_sqlite::SqliteDatabase;

    use super::*;
    use crate::services::InMemoryAppSecretStore;
    use crate::settings_store::InMemorySettingsRepository;

    fn temp_assets_root(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("ore-audio-svc-{tag}-{}", Uuid::new_v4()))
    }

    fn seed_local_menu_assets(
        assets_dir: &std::path::Path,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let indexes = assets_dir.join("indexes");
        let objects = assets_dir.join("objects");
        fs::create_dir_all(&indexes)?;

        let h1 = "aa11223344556677889900aabbccddeeff001122";
        let h2 = "bb223344556677889900aabbccddeeff00112233";
        for h in [h1, h2] {
            let dir = objects.join(&h[..2]);
            fs::create_dir_all(&dir)?;
            fs::write(dir.join(h), b"OggS-test")?;
        }
        let size = b"OggS-test".len();
        fs::write(
            indexes.join("24.json"),
            format!(
                r#"{{
                    "objects": {{
                        "minecraft/sounds/music/menu/menu1.ogg": {{ "hash": "{h1}", "size": {size} }},
                        "minecraft/sounds/music/menu/menu2.ogg": {{ "hash": "{h2}", "size": {size} }}
                    }}
                }}"#
            ),
        )?;
        Ok(())
    }

    fn make_account(provider: AuthProviderKind, username: &str) -> AccountSummary {
        let now = Utc::now();
        AccountSummary {
            id: Uuid::new_v4(),
            provider,
            mc_uuid: Uuid::new_v4(),
            username: username.to_owned(),
            avatar_url: None,
            is_active: true,
            token_expires_at: now + chrono::Duration::hours(24),
            created_at: now,
            updated_at: now,
        }
    }

    #[tokio::test]
    async fn enforces_microsoft_account_and_consent_gates_and_pauses_during_gameplay()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = temp_assets_root("gates");
        let assets_dir = root.join("assets");
        seed_local_menu_assets(&assets_dir)?;

        let db = Arc::new(SqliteDatabase::open_in_memory().await?);
        let account_repo: Arc<dyn AccountRepository> = db.clone();
        let events = EventBus::default();
        let settings = Arc::new(SettingsService::new(
            Arc::new(InMemorySettingsRepository::default()),
            Arc::new(InMemoryAppSecretStore::default()),
            events.clone(),
        ));
        let backend = Arc::new(NullAudioBackend::new(true));
        let scanner: Arc<dyn MusicCatalogScanner> =
            Arc::new(ore_audio::DefaultMusicCatalogScanner::new(&assets_dir));
        let svc = AudioService::new(
            scanner,
            account_repo.clone(),
            settings.clone(),
            backend.clone(),
            events.clone(),
        );

        // 1. Default state is Off and discovers 2 local menu tracks without playing.
        let initial = svc.state().await?;
        assert_eq!(initial.source, MusicSourceKind::Off);
        assert_eq!(initial.playback_status, MusicPlaybackStatus::Stopped);
        assert_eq!(initial.block_reason, Some(AudioBlockReason::Disabled));
        assert_eq!(initial.local_game_menu_track_count, 2);
        assert_eq!(backend.play_count(), 0);

        // 2. Offline account alone cannot pass the Microsoft official gate.
        account_repo
            .upsert(&make_account(AuthProviderKind::Offline, "OfflineSteve"))
            .await?;
        assert!(svc.grant_game_music_consent_and_enable().await.is_err());

        // 3. Adding Microsoft official account still blocks enabling without explicit consent.
        let msa = make_account(AuthProviderKind::Microsoft, "OfficialAlex");
        account_repo.upsert(&msa).await?;
        assert!(
            svc.update_config(AudioSettingsPatch {
                source: Some(MusicSourceKind::LocalGameMenu),
                ..Default::default()
            })
            .await
            .is_err()
        );

        // 4. Granting explicit consent enables and starts local main menu playback.
        let playing = svc.grant_game_music_consent_and_enable().await?;
        assert_eq!(playing.source, MusicSourceKind::LocalGameMenu);
        assert_eq!(playing.playback_status, MusicPlaybackStatus::Playing);
        assert!(playing.consent_accepted);
        assert!(playing.current_track.is_some());
        assert_eq!(backend.play_count(), 1);

        // 5. Game launch auto-pauses; exit auto-resumes.
        let inst_id = Uuid::new_v4();
        svc.handle_instance_status_change(inst_id, InstanceStatus::Running)
            .await;
        assert_eq!(
            svc.state().await?.playback_status,
            MusicPlaybackStatus::PausedByGame
        );
        svc.handle_instance_status_change(inst_id, InstanceStatus::Ready)
            .await;
        assert_eq!(
            svc.state().await?.playback_status,
            MusicPlaybackStatus::Playing
        );

        // 6. Track end advances cleanly to the next track.
        let first_track_id = svc
            .state()
            .await?
            .current_track
            .map(|t| t.id)
            .unwrap_or_default();
        backend.simulate_track_finished();
        svc.advance_if_finished_immediately_for_test().await;
        let second_track_id = svc
            .state()
            .await?
            .current_track
            .map(|t| t.id)
            .unwrap_or_default();
        assert_ne!(first_track_id, second_track_id);

        // 7. Logging out the last Microsoft account immediately stops playback and blocks.
        account_repo.delete(msa.id).await?;
        svc.handle_account_change().await;
        let blocked = svc.state().await?;
        assert_eq!(blocked.playback_status, MusicPlaybackStatus::Stopped);
        assert_eq!(
            blocked.block_reason,
            Some(AudioBlockReason::MicrosoftAccountRequired)
        );

        // 8. Custom folder works independently without Microsoft account or game consent.
        let custom_dir = root.join("my_music");
        fs::create_dir_all(&custom_dir)?;
        fs::write(custom_dir.join("Lofi Block.mp3"), b"mp3-bytes")?;
        let custom_state = svc
            .update_config(AudioSettingsPatch {
                source: Some(MusicSourceKind::CustomFolder),
                custom_folder_path: Some(Some(custom_dir)),
                volume: Some(0.6),
                ..Default::default()
            })
            .await?;
        assert_eq!(custom_state.source, MusicSourceKind::CustomFolder);
        assert_eq!(custom_state.playback_status, MusicPlaybackStatus::Playing);
        assert_eq!(custom_state.custom_folder_track_count, 1);
        assert!((backend.current_volume() - 0.6).abs() < 0.01);

        // 9. Revoking consent clears persisted consent metadata cleanly.
        let revoked = svc.revoke_game_music_consent().await?;
        assert!(!revoked.consent_accepted);

        let _ = fs::remove_dir_all(&root);
        Ok(())
    }
}
