import { signal } from "nsh";
import {
  audioBridge,
  backdropBridge,
  settingsBridge,
  type AudioStateDto,
  type BackdropStateDto,
} from "../../../bridge";
import { t } from "../../../i18n";
import { triggerHapticImpact } from "../../../utils/haptics";
import { formatErrorMessage, type SettingsSliceContext } from "./types";

export function createMediaSettingsSlice(ctx: SettingsSliceContext) {
  const { init, initialSettings: s, showToast } = ctx;

  const defaultBackdropState: BackdropStateDto = {
    mode: s.backdropMode || "scenic",
    panoramaSource: "follow_selected_instance",
    panoramaVersionId: undefined,
    panoramaCustomPath: undefined,
    panoramaUseResourcePack: true,
    panoramaRotationSpeed: 1.0,
    panoramaBlur: 0.2,
    parallaxEnabled: true,
    parallaxStrength: 0.5,
    parallaxGyroEnabled: true,
    customWallpaperPath: undefined,
    customWallpaperUri: undefined,
    hasMicrosoftAccount: false,
    consentAccepted: false,
    blockReason: "disabled",
    installedVersions: [],
    activeLabel: undefined,
    activeArchiveKind: undefined,
    activeSourcePath: undefined,
    activeEntryPrefix: undefined,
  };
  const activeSelectedInstanceId = () => init.selectedInstanceId?.() ?? null;
  const initialBackdropState = init.peekBackdropState?.() ?? defaultBackdropState;
  const backdropState = signal<BackdropStateDto>(initialBackdropState);
  const backdropBlurPreviewPct = signal<number | null>(null);
  const backdropSpeedPreviewPct = signal<number | null>(null);
  const backdropParallaxStrengthPreviewPct = signal<number | null>(null);
  const backdropCustomPathInput = signal<string>(
    initialBackdropState.panoramaCustomPath ?? "",
  );
  const panoramaConsentDialogOpen = signal(false);
  const pendingPanoramaSource = signal<string | null>(null);
  const isRescanningBackdrop = signal(false);
  const isPickingBackdropPath = signal(false);

  const syncBackdropState = (next: BackdropStateDto) => {
    backdropState.set(next);
    backdropCustomPathInput.set(next.panoramaCustomPath ?? "");
    init.onBackdropChange?.(next);
    try {
      init.onSettingsChange?.(settingsBridge.load());
    } catch {
      // Ignore transient settings refresh errors.
    }
  };

  const refreshBackdropState = () => {
    try {
      const fresh = backdropBridge.state(activeSelectedInstanceId());
      backdropState.set(fresh);
      backdropCustomPathInput.set(fresh.panoramaCustomPath ?? "");
      init.onBackdropChange?.(fresh);
      return fresh;
    } catch {
      return backdropState();
    }
  };

  const setBackdropMode = (nextMode: string) => {
    const latest = refreshBackdropState();
    try {
      const updated = backdropBridge.updateConfig(
        { mode: nextMode },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
      if (
        nextMode === "panorama" &&
        updated.panoramaSource !== "custom_path" &&
        latest.hasMicrosoftAccount &&
        !updated.consentAccepted
      ) {
        pendingPanoramaSource.set(updated.panoramaSource);
        panoramaConsentDialogOpen.set(true);
      }
    } catch (err) {
      showToast(
        t("settings.state.backdrop_mode_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    }
  };

  const selectPanoramaSource = (nextSource: string) => {
    const latest = refreshBackdropState();
    const needsOfficialGate =
      nextSource === "follow_selected_instance" || nextSource === "installed_version";
    if (needsOfficialGate && latest.hasMicrosoftAccount && !latest.consentAccepted) {
      pendingPanoramaSource.set(nextSource);
      panoramaConsentDialogOpen.set(true);
      return;
    }
    try {
      const updated = backdropBridge.updateConfig(
        { mode: "panorama", panoramaSource: nextSource },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
      if (needsOfficialGate && !updated.hasMicrosoftAccount) {
        showToast(
          t("settings.state.msa_required_title"),
          t("settings.state.panorama_msa_required_desc"),
          "warning",
          4000,
        );
      }
    } catch (err) {
      showToast(
        t("settings.state.panorama_source_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    }
  };

  const openPanoramaConsentDialog = () => {
    const latest = refreshBackdropState();
    if (!latest.hasMicrosoftAccount) {
      showToast(
        t("settings.state.msa_required_title"),
        t("settings.state.panorama_consent_msa_required_desc"),
        "warning",
        4000,
      );
      return;
    }
    pendingPanoramaSource.set(
      latest.panoramaSource === "custom_path"
        ? "follow_selected_instance"
        : latest.panoramaSource,
    );
    panoramaConsentDialogOpen.set(true);
  };

  const confirmGamePanoramaConsent = () => {
    try {
      let updated = backdropBridge.grantConsent(activeSelectedInstanceId());
      const desiredSource = pendingPanoramaSource();
      pendingPanoramaSource.set(null);
      if (
        desiredSource &&
        (desiredSource === "follow_selected_instance" ||
          desiredSource === "installed_version") &&
        updated.panoramaSource !== desiredSource
      ) {
        updated = backdropBridge.updateConfig(
          { panoramaSource: desiredSource },
          activeSelectedInstanceId(),
        );
      }
      syncBackdropState(updated);
      panoramaConsentDialogOpen.set(false);
      if (updated.activeLabel) {
        showToast(
          t("settings.state.panorama_enabled_title"),
          t("settings.state.panorama_enabled_desc", { label: updated.activeLabel }),
          "success",
        );
      } else {
        showToast(
          t("settings.state.panorama_consent_recorded_title"),
          t("settings.state.panorama_consent_recorded_desc"),
          "info",
          4200,
        );
      }
    } catch (err) {
      panoramaConsentDialogOpen.set(false);
      showToast(
        t("settings.state.panorama_enable_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    }
  };

  const revokeGamePanoramaConsent = () => {
    try {
      const updated = backdropBridge.revokeConsent(activeSelectedInstanceId());
      syncBackdropState(updated);
      showToast(
        t("settings.state.panorama_revoked_title"),
        t("settings.state.panorama_revoked_desc"),
        "info",
      );
    } catch (err) {
      showToast(
        t("settings.state.panorama_revoke_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    }
  };

  const selectPanoramaVersion = (versionId: string) => {
    try {
      const updated = backdropBridge.updateConfig(
        {
          mode: "panorama",
          panoramaSource: "installed_version",
          panoramaVersionId: versionId,
        },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
    } catch (err) {
      showToast(
        t("settings.state.panorama_version_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    }
  };

  const setPanoramaUseResourcePack = (checked: boolean) => {
    try {
      const updated = backdropBridge.updateConfig(
        { panoramaUseResourcePack: checked },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
    } catch (err) {
      showToast(
        t("settings.state.panorama_rp_failed"),
        formatErrorMessage(err),
        "danger",
        3500,
      );
    }
  };

  const setPanoramaBlurPreviewPct = (pct: number) => {
    backdropBlurPreviewPct.set(Math.min(100, Math.max(0, Math.round(pct))));
  };

  const setPanoramaBlurPct = (pct: number) => {
    const clamped = Math.min(100, Math.max(0, Math.round(pct)));
    backdropBlurPreviewPct.set(null);
    try {
      const updated = backdropBridge.updateConfig(
        { panoramaBlur: clamped / 100 },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
    } catch (err) {
      showToast(
        t("settings.state.panorama_blur_failed"),
        formatErrorMessage(err),
        "danger",
        3500,
      );
    }
  };

  const setPanoramaSpeedPreviewPct = (pct: number) => {
    backdropSpeedPreviewPct.set(Math.min(200, Math.max(0, Math.round(pct))));
  };

  const setPanoramaSpeedPct = (pct: number) => {
    const clamped = Math.min(200, Math.max(0, Math.round(pct)));
    backdropSpeedPreviewPct.set(null);
    try {
      const updated = backdropBridge.updateConfig(
        { panoramaRotationSpeed: clamped / 100 },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
    } catch (err) {
      showToast(
        t("settings.state.panorama_speed_failed"),
        formatErrorMessage(err),
        "danger",
        3500,
      );
    }
  };

  const setBackdropParallaxEnabled = (checked: boolean) => {
    triggerHapticImpact("light");
    try {
      const updated = backdropBridge.updateConfig(
        { parallaxEnabled: checked },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
    } catch (err) {
      showToast(
        t("settings.state.parallax_save_failed"),
        formatErrorMessage(err),
        "danger",
        3500,
      );
    }
  };

  const setBackdropParallaxGyroEnabled = (checked: boolean) => {
    triggerHapticImpact("light");
    try {
      const updated = backdropBridge.updateConfig(
        { parallaxGyroEnabled: checked },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
    } catch (err) {
      showToast(
        t("settings.state.parallax_gyro_failed"),
        formatErrorMessage(err),
        "danger",
        3500,
      );
    }
  };

  const setBackdropParallaxStrengthPreviewPct = (pct: number) => {
    backdropParallaxStrengthPreviewPct.set(Math.min(100, Math.max(0, Math.round(pct))));
  };

  const setBackdropParallaxStrengthPct = (pct: number) => {
    const clamped = Math.min(100, Math.max(0, Math.round(pct)));
    backdropParallaxStrengthPreviewPct.set(null);
    try {
      const updated = backdropBridge.updateConfig(
        { parallaxStrength: clamped / 100 },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
    } catch (err) {
      showToast(
        t("settings.state.parallax_strength_failed"),
        formatErrorMessage(err),
        "danger",
        3500,
      );
    }
  };

  const pickCustomWallpaperImage = async () => {
    if (isPickingBackdropPath()) return;
    isPickingBackdropPath.set(true);
    try {
      const picked = await backdropBridge.pickCustomWallpaper(
        activeSelectedInstanceId(),
      );
      if (picked) {
        syncBackdropState(picked);
        showToast(
          t("settings.state.wallpaper_applied_title"),
          picked.activeLabel
            ? t("settings.state.wallpaper_applied_label", {
                label: picked.activeLabel,
              })
            : t("settings.state.wallpaper_applied_default"),
          "success",
        );
      }
    } catch (err) {
      showToast(
        t("settings.state.wallpaper_pick_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    } finally {
      isPickingBackdropPath.set(false);
    }
  };

  const clearCustomWallpaperImage = () => {
    try {
      const updated = backdropBridge.updateConfig(
        { mode: "scenic", customWallpaperPath: "" },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
      showToast(
        t("settings.state.wallpaper_restored_title"),
        t("settings.state.wallpaper_restored_desc"),
        "info",
      );
    } catch (err) {
      showToast(
        t("settings.state.wallpaper_restore_failed"),
        formatErrorMessage(err),
        "danger",
        3500,
      );
    }
  };

  const applyBackdropCustomPath = (path: string) => {
    backdropCustomPathInput.set(path);
    try {
      const updated = backdropBridge.updateConfig(
        {
          mode: "panorama",
          panoramaSource: "custom_path",
          panoramaCustomPath: path,
        },
        activeSelectedInstanceId(),
      );
      syncBackdropState(updated);
    } catch (err) {
      showToast(
        t("settings.state.panorama_custom_path_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    }
  };

  const pickBackdropCustomFolder = async () => {
    if (isPickingBackdropPath()) return;
    isPickingBackdropPath.set(true);
    try {
      const picked = await backdropBridge.pickCustomFolder(
        activeSelectedInstanceId(),
      );
      if (picked) {
        syncBackdropState(picked);
        showToast(
          t("settings.state.panorama_custom_folder_title"),
          picked.activeLabel
            ? t("settings.state.panorama_custom_folder_loaded", {
                label: picked.activeLabel,
              })
            : t("settings.state.panorama_custom_folder_invalid"),
          picked.activeLabel ? "success" : "warning",
        );
      }
    } catch (err) {
      showToast(
        t("settings.state.panorama_custom_folder_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    } finally {
      isPickingBackdropPath.set(false);
    }
  };

  const pickBackdropCustomArchive = async () => {
    if (isPickingBackdropPath()) return;
    isPickingBackdropPath.set(true);
    try {
      const picked = await backdropBridge.pickCustomArchive(
        activeSelectedInstanceId(),
      );
      if (picked) {
        syncBackdropState(picked);
        showToast(
          t("settings.state.panorama_custom_archive_title"),
          picked.activeLabel
            ? t("settings.state.panorama_custom_archive_loaded", {
                label: picked.activeLabel,
              })
            : t("settings.state.panorama_custom_archive_invalid"),
          picked.activeLabel ? "success" : "warning",
        );
      }
    } catch (err) {
      showToast(
        t("settings.state.panorama_custom_archive_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    } finally {
      isPickingBackdropPath.set(false);
    }
  };

  const rescanBackdropCatalog = async () => {
    if (isRescanningBackdrop()) return;
    isRescanningBackdrop.set(true);
    try {
      const fresh = await backdropBridge.rescan(activeSelectedInstanceId());
      syncBackdropState(fresh);
      showToast(
        t("settings.state.panorama_rescan_title"),
        fresh.installedVersions.length > 0
          ? t("settings.state.panorama_rescan_found", {
              count: fresh.installedVersions.length,
            })
          : t("settings.state.panorama_rescan_none"),
        fresh.installedVersions.length > 0 ? "success" : "info",
      );
    } catch (err) {
      showToast(
        t("settings.state.panorama_rescan_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    } finally {
      isRescanningBackdrop.set(false);
    }
  };

  // 2b. Background Audio (real backend-wired state with official account + consent gates)
  const defaultAudioState: AudioStateDto = {
    source: "off",
    playbackStatus: "stopped",
    blockReason: "disabled",
    hasMicrosoftAccount: false,
    consentAccepted: false,
    localGameMenuTrackCount: 0,
    customFolderTrackCount: 0,
    customFolderPath: undefined,
    volume: 0.35,
    pauseWhenGameRunning: true,
    currentTrackId: undefined,
    currentTrackTitle: undefined,
    activeTrackCount: 0,
  };
  let initialAudioState = defaultAudioState;
  try {
    initialAudioState = audioBridge.state();
  } catch {
    initialAudioState = defaultAudioState;
  }

  const audioState = signal<AudioStateDto>(initialAudioState);
  const audioVolumePreviewPct = signal<number | null>(null);
  const audioCustomFolderInput = signal<string>(initialAudioState.customFolderPath ?? "");
  const musicConsentDialogOpen = signal(false);
  const isRescanningAudio = signal(false);
  const isPickingAudioFolder = signal(false);

  const syncAudioState = (next: AudioStateDto) => {
    audioState.set(next);
    audioCustomFolderInput.set(next.customFolderPath ?? "");
  };

  const refreshAudioState = () => {
    try {
      const fresh = audioBridge.state();
      syncAudioState(fresh);
      return fresh;
    } catch {
      return audioState();
    }
  };

  const selectAudioSource = (nextSource: string) => {
    const latest = refreshAudioState();
    if (nextSource === "local_game_menu") {
      if (!latest.hasMicrosoftAccount) {
        showToast(
          t("settings.state.msa_required_title"),
          t("settings.state.audio_msa_required_desc"),
          "warning",
          4000,
        );
        return;
      }
      if (!latest.consentAccepted) {
        musicConsentDialogOpen.set(true);
        return;
      }
    }

    try {
      const updated = audioBridge.updateConfig({ source: nextSource });
      syncAudioState(updated);
    } catch (err) {
      showToast(
        t("settings.state.audio_source_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    }
  };

  const confirmGameMusicConsent = () => {
    try {
      const updated = audioBridge.grantConsentAndEnable();
      syncAudioState(updated);
      musicConsentDialogOpen.set(false);
      if (updated.localGameMenuTrackCount > 0) {
        showToast(
          t("settings.state.audio_enabled_title"),
          t("settings.state.audio_enabled_desc", {
            count: updated.localGameMenuTrackCount,
          }),
          "success",
        );
      } else {
        showToast(
          t("settings.state.audio_consent_recorded_title"),
          t("settings.state.audio_consent_recorded_desc"),
          "info",
          4200,
        );
      }
    } catch (err) {
      musicConsentDialogOpen.set(false);
      showToast(
        t("settings.state.audio_enable_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    }
  };

  const revokeGameMusicConsent = () => {
    try {
      const updated = audioBridge.revokeConsent();
      syncAudioState(updated);
      showToast(
        t("settings.state.audio_revoked_title"),
        t("settings.state.audio_revoked_desc"),
        "info",
      );
    } catch (err) {
      showToast(
        t("settings.state.audio_revoke_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    }
  };

  const setAudioVolumePreviewPct = (pct: number) => {
    const clamped = Math.min(100, Math.max(0, Math.round(pct)));
    audioVolumePreviewPct.set(clamped);
    try {
      audioBridge.setLiveVolume(clamped / 100);
    } catch {
      // Ignore transient live volume updates during drag.
    }
  };

  const setAudioVolumePct = (pct: number) => {
    const clamped = Math.min(100, Math.max(0, Math.round(pct)));
    audioVolumePreviewPct.set(null);
    try {
      const updated = audioBridge.updateConfig({ volume: clamped / 100 });
      syncAudioState(updated);
    } catch (err) {
      showToast(
        t("settings.state.audio_volume_failed"),
        formatErrorMessage(err),
        "danger",
        3500,
      );
    }
  };

  const setAudioPauseWhenGameRunning = (checked: boolean) => {
    try {
      const updated = audioBridge.updateConfig({ pauseWhenGameRunning: checked });
      syncAudioState(updated);
    } catch (err) {
      showToast(
        t("settings.state.audio_pause_on_game_failed"),
        formatErrorMessage(err),
        "danger",
        3500,
      );
    }
  };

  const applyAudioCustomFolderPath = (path: string) => {
    audioCustomFolderInput.set(path);
    try {
      const updated = audioBridge.updateConfig({
        source: "custom_folder",
        customFolderPath: path,
      });
      syncAudioState(updated);
    } catch (err) {
      showToast(
        t("settings.state.audio_custom_folder_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    }
  };

  const pickAudioCustomFolder = async () => {
    if (isPickingAudioFolder()) return;
    isPickingAudioFolder.set(true);
    try {
      const picked = await audioBridge.pickCustomFolder();
      if (picked) {
        syncAudioState(picked);
        showToast(
          t("settings.state.audio_custom_folder_title"),
          picked.customFolderTrackCount > 0
            ? t("settings.state.audio_custom_folder_found", {
                count: picked.customFolderTrackCount,
              })
            : t("settings.state.audio_custom_folder_empty"),
          picked.customFolderTrackCount > 0 ? "success" : "warning",
        );
      }
    } catch (err) {
      showToast(
        t("settings.state.audio_pick_folder_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    } finally {
      isPickingAudioFolder.set(false);
    }
  };

  const toggleAudioPlayPause = () => {
    try {
      const updated = audioBridge.togglePlayPause();
      syncAudioState(updated);
    } catch (err) {
      showToast(
        t("settings.state.audio_toggle_failed"),
        formatErrorMessage(err),
        "warning",
        3500,
      );
    }
  };

  const nextAudioTrack = () => {
    try {
      const updated = audioBridge.nextTrack();
      syncAudioState(updated);
    } catch (err) {
      showToast(
        t("settings.state.audio_switch_track_failed"),
        formatErrorMessage(err),
        "warning",
        3500,
      );
    }
  };

  const prevAudioTrack = () => {
    try {
      const updated = audioBridge.prevTrack();
      syncAudioState(updated);
    } catch (err) {
      showToast(
        t("settings.state.audio_switch_track_failed"),
        formatErrorMessage(err),
        "warning",
        3500,
      );
    }
  };

  const rescanAudioCatalog = async () => {
    if (isRescanningAudio()) return;
    isRescanningAudio.set(true);
    try {
      const updated = await audioBridge.rescan();
      syncAudioState(updated);
      showToast(
        t("settings.state.audio_rescan_title"),
        updated.source === "custom_folder"
          ? t("settings.state.audio_rescan_custom", {
              count: updated.customFolderTrackCount,
            })
          : t("settings.state.audio_rescan_game", {
              count: updated.localGameMenuTrackCount,
            }),
        "info",
      );
    } catch (err) {
      showToast(
        t("settings.state.audio_rescan_failed"),
        formatErrorMessage(err),
        "danger",
        4000,
      );
    } finally {
      isRescanningAudio.set(false);
    }
  };

  return {
    // 2a. Backdrop & Panorama
    backdropState,
    backdropBlurPreviewPct,
    backdropSpeedPreviewPct,
    backdropParallaxStrengthPreviewPct,
    backdropCustomPathInput,
    panoramaConsentDialogOpen,
    isRescanningBackdrop,
    isPickingBackdropPath,
    refreshBackdropState,
    setBackdropMode,
    selectPanoramaSource,
    openPanoramaConsentDialog,
    confirmGamePanoramaConsent,
    revokeGamePanoramaConsent,
    selectPanoramaVersion,
    setPanoramaUseResourcePack,
    setPanoramaBlurPreviewPct,
    setPanoramaBlurPct,
    setPanoramaSpeedPreviewPct,
    setPanoramaSpeedPct,
    setBackdropParallaxEnabled,
    setBackdropParallaxGyroEnabled,
    setBackdropParallaxStrengthPreviewPct,
    setBackdropParallaxStrengthPct,
    pickCustomWallpaperImage,
    clearCustomWallpaperImage,
    applyBackdropCustomPath,
    pickBackdropCustomFolder,
    pickBackdropCustomArchive,
    rescanBackdropCatalog,

    // 2b. Background Audio
    audioState,
    audioVolumePreviewPct,
    audioCustomFolderInput,
    musicConsentDialogOpen,
    isRescanningAudio,
    isPickingAudioFolder,
    refreshAudioState,
    selectAudioSource,
    confirmGameMusicConsent,
    revokeGameMusicConsent,
    setAudioVolumePreviewPct,
    setAudioVolumePct,
    setAudioPauseWhenGameRunning,
    applyAudioCustomFolderPath,
    pickAudioCustomFolder,
    toggleAudioPlayPause,
    nextAudioTrack,
    prevAudioTrack,
    rescanAudioCatalog,
  };
}
