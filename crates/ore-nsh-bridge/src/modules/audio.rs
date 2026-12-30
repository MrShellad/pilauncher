//! NSH `#[module]` surface for `audio`.

use nsh_core::prelude::*;
use ore_app_core::AudioSettingsPatch;
use ore_domain::MusicSourceKind;

use super::host_data_root;
use crate::dto::{AudioStateDto, UpdateAudioConfigInputDto};
use crate::runtime::{block_on_core, get_or_init_context, spawn_on_core};

/// Launcher background audio controls, compliance consent gates, and custom music folder selection.
#[module]
pub struct LauncherAudio;

#[module]
impl LauncherAudio {
    /// Returns the current sanitized background audio runtime state.
    pub fn state() -> Result<AudioStateDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx.audio.state().await.map_err(|err| err.to_string())?;
            Ok(AudioStateDto::from(&snap))
        })
    }

    /// Asynchronously rescans local Minecraft Java main menu assets and any custom folder.
    pub async fn rescan() -> Result<AudioStateDto, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .audio
                .rescan_catalogs()
                .await
                .map_err(|err| err.to_string())?;
            Ok(AudioStateDto::from(&snap))
        })
        .await
    }

    /// Records explicit user consent for read-only local official main menu music and enables playback.
    pub fn grant_consent_and_enable() -> Result<AudioStateDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .audio
                .grant_game_music_consent_and_enable()
                .await
                .map_err(|err| err.to_string())?;
            Ok(AudioStateDto::from(&snap))
        })
    }

    /// Revokes previously granted official game music consent and immediately stops playback.
    pub fn revoke_consent() -> Result<AudioStateDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .audio
                .revoke_game_music_consent()
                .await
                .map_err(|err| err.to_string())?;
            Ok(AudioStateDto::from(&snap))
        })
    }

    /// Updates background audio source, custom folder path, volume, or game auto-mute toggle.
    pub fn update_config(input: UpdateAudioConfigInputDto) -> Result<AudioStateDto, String> {
        let source = match input.source {
            Some(raw) => Some(
                MusicSourceKind::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported music source: {raw}"))?,
            ),
            None => None,
        };
        let custom_folder_path = input.custom_folder_path.map(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(std::path::PathBuf::from(trimmed))
            }
        });
        let patch = AudioSettingsPatch {
            source,
            custom_folder_path,
            volume: input.volume.map(|v| v as f32),
            pause_when_game_running: input.pause_when_game_running,
        };
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .audio
                .update_config(patch)
                .await
                .map_err(|err| err.to_string())?;
            Ok(AudioStateDto::from(&snap))
        })
    }

    /// Immediately updates the live playback volume without writing `settings.json` or querying
    /// SQLite, used for lag-free interactive volume slider dragging before persisting on release.
    pub fn set_live_volume(volume: f64) -> Result<(), String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.audio.set_live_volume(volume as f32);
            Ok(())
        })
    }

    /// Opens the native OS folder chooser to select a custom local music directory (`None` if cancelled).
    pub async fn pick_custom_folder() -> Result<Option<AudioStateDto>, String> {
        let picked = nsh_core::prelude::file_dialog()
            .title(nsh_core::i18n::translate(
                "dialogs.pick_music_dir_title",
                None,
                &[],
            ))
            .button_label(nsh_core::i18n::translate(
                "dialogs.pick_folder_btn",
                None,
                &[],
            ))
            .open_folder()
            .await?;
        let Some(chosen) = picked else {
            return Ok(None);
        };
        let root = host_data_root();
        let snap = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .audio
                .update_config(AudioSettingsPatch {
                    source: Some(MusicSourceKind::CustomFolder),
                    custom_folder_path: Some(Some(chosen)),
                    ..Default::default()
                })
                .await
                .map_err(|err| err.to_string())?;
            Ok(AudioStateDto::from(&snap))
        })
        .await?;
        Ok(Some(snap))
    }

    /// Toggles between playing and paused states for the active music source.
    pub fn toggle_play_pause() -> Result<AudioStateDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .audio
                .toggle_play_pause()
                .await
                .map_err(|err| err.to_string())?;
            Ok(AudioStateDto::from(&snap))
        })
    }

    /// Advances to the next track in the active music queue.
    pub fn next_track() -> Result<AudioStateDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .audio
                .next_track()
                .await
                .map_err(|err| err.to_string())?;
            Ok(AudioStateDto::from(&snap))
        })
    }

    /// Steps back to the previous track in the active music queue.
    pub fn prev_track() -> Result<AudioStateDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .audio
                .prev_track()
                .await
                .map_err(|err| err.to_string())?;
            Ok(AudioStateDto::from(&snap))
        })
    }
}
