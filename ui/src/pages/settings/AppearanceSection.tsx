import { View } from "nsh";
import {
  Button,
  DescriptionList,
  Slider,
  StatItem,
  Switch,
  TextFieldWithButton,
} from "nsh-oreui";
import {
  FocusableSegmentedControl,
  FocusableSelect,
  useFocusable,
  useSliderFocus,
  useSwitchFocus,
  useTextFieldFocus,
} from "../../focus";
import { t } from "../../i18n";
import {
  UI_SCALE_PRESETS_PCT,
  presetIndexToUiScalePct,
  stepUiScalePct,
  uiScalePctToPresetIndex,
} from "../../layout/uiScale";
import {
  SettingsGroupHeader,
  SettingsLinkedGroup,
  SettingsNoticeBox,
  SettingsRow,
} from "./SettingsPrimitives";
import type { SettingsUiStore } from "./settingsState";

const SETTINGS_SCOPE_ID = "settings";

function MobileGyroParallaxRow(props: { store: SettingsUiStore }) {
  const { store } = props;
  const gyroDisabled = () =>
    !store.backdropState().parallaxEnabled || store.reducedMotion();
  const backdropParallaxGyroFocus = useSwitchFocus(
    SETTINGS_SCOPE_ID,
    "settings.appearance.backdrop_parallax_gyro",
    {
      isDisabled: gyroDisabled,
      onToggle: () =>
        store.setBackdropParallaxGyroEnabled(!store.backdropState().parallaxGyroEnabled),
    },
  );

  return (
    <SettingsRow
      title={t("settings.appearance.parallax_gyro_title")}
      trailing={
        <Switch
          {...backdropParallaxGyroFocus}
          checked={
            store.backdropState().parallaxGyroEnabled &&
            store.backdropState().parallaxEnabled &&
            !store.reducedMotion()
          }
          isDisabled={gyroDisabled()}
          accessibilityLabel={t("settings.appearance.parallax_gyro_title")}
          onChange={({ checked }) => store.setBackdropParallaxGyroEnabled(checked)}
        />
      }
    />
  );
}

/** 2. 外观与显示 */
export function AppearanceSection(props: { store: SettingsUiStore }) {
  const { store } = props;
  const uiScaleSliderFocus = useSliderFocus(
    SETTINGS_SCOPE_ID,
    "settings.appearance.ui_scale",
    {
      onAdjust: (delta) => {
        const cur = store.previewUiScalePct() ?? Math.round(store.settings().uiScale * 100);
        const next = stepUiScalePct(cur, delta);
        store.setAppearanceUiScale(next / 100);
      },
    },
  );
  const showHomeSkin3dFocus = useSwitchFocus(
    SETTINGS_SCOPE_ID,
    "settings.appearance.home_skin_3d",
    { onToggle: () => store.setAppearanceShowHomeSkin3d(!store.showHomeSkin3d()) },
  );
  const allowPackThemeFocus = useSwitchFocus(
    SETTINGS_SCOPE_ID,
    "settings.appearance.allow_instance_pack_theme",
    {
      onToggle: () =>
        store.setAppearanceAllowInstancePackTheme(!store.allowInstancePackTheme()),
    },
  );
  const backdropParallaxFocus = useSwitchFocus(
    SETTINGS_SCOPE_ID,
    "settings.appearance.backdrop_parallax",
    {
      isDisabled: () => {
        const mode = store.backdropState().mode;
        return (mode !== "scenic" && mode !== "custom_image") || store.reducedMotion();
      },
      onToggle: () =>
        store.setBackdropParallaxEnabled(!store.backdropState().parallaxEnabled),
    },
  );
  const backdropParallaxStrengthSliderFocus = useSliderFocus(
    SETTINGS_SCOPE_ID,
    "settings.appearance.backdrop_parallax_strength",
    {
      isDisabled: () => {
        const bd = store.backdropState();
        return (
          (bd.mode !== "scenic" && bd.mode !== "custom_image") ||
          !bd.parallaxEnabled ||
          store.reducedMotion()
        );
      },
      onAdjust: (delta) => {
        const cur =
          store.backdropParallaxStrengthPreviewPct() ??
          Math.round(store.backdropState().parallaxStrength * 100);
        const next = Math.max(0, Math.min(100, cur + delta * 10));
        store.setBackdropParallaxStrengthPct(next);
      },
    },
  );
  const pickCustomWallpaperFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.appearance.custom_wallpaper_pick",
    {
      isDisabled: () => store.isPickingBackdropPath(),
      onActivate: () => void store.pickCustomWallpaperImage(),
    },
  );
  const clearCustomWallpaperFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.appearance.custom_wallpaper_clear",
    {
      isDisabled: () => !store.backdropState().customWallpaperPath,
      onActivate: store.clearCustomWallpaperImage,
    },
  );
  const panoramaUseRpFocus = useSwitchFocus(
    SETTINGS_SCOPE_ID,
    "settings.appearance.panorama_use_rp",
    {
      isDisabled: () =>
        store.backdropState().mode !== "panorama" ||
        store.backdropState().panoramaSource !== "follow_selected_instance",
      onToggle: () =>
        store.setPanoramaUseResourcePack(
          !store.backdropState().panoramaUseResourcePack,
        ),
    },
  );
  const panoramaCustomPathFocus = useTextFieldFocus(
    SETTINGS_SCOPE_ID,
    "settings.appearance.panorama_custom_path",
    {
      isDisabled: () =>
        store.backdropState().mode !== "panorama" ||
        store.backdropState().panoramaSource !== "custom_path",
      onActivate: () => {
        if (store.isAndroid) {
          void store.rescanBackdropCatalog();
        } else {
          void store.pickBackdropCustomFolder();
        }
      },
    },
  );
  const panoramaPickArchiveFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.appearance.panorama_pick_archive",
    {
      isDisabled: () => store.isPickingBackdropPath(),
      onActivate: () => void store.pickBackdropCustomArchive(),
    },
  );
  const panoramaConsentBtnFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.appearance.panorama_grant_consent",
    { onActivate: store.openPanoramaConsentDialog },
  );
  const panoramaRescanFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.appearance.panorama_rescan",
    {
      isDisabled: () => store.isRescanningBackdrop(),
      onActivate: () => void store.rescanBackdropCatalog(),
    },
  );
  const panoramaBlurSliderFocus = useSliderFocus(
    SETTINGS_SCOPE_ID,
    "settings.appearance.panorama_blur",
    {
      isDisabled: () => store.backdropState().mode !== "panorama",
      onAdjust: (delta) => {
        const cur =
          store.backdropBlurPreviewPct() ??
          Math.round(store.backdropState().panoramaBlur * 100);
        const next = Math.max(0, Math.min(100, cur + delta * 10));
        store.setPanoramaBlurPct(next);
      },
    },
  );
  const panoramaSpeedSliderFocus = useSliderFocus(
    SETTINGS_SCOPE_ID,
    "settings.appearance.panorama_speed",
    {
      isDisabled: () =>
        store.backdropState().mode !== "panorama" || store.reducedMotion(),
      onAdjust: (delta) => {
        const cur =
          store.backdropSpeedPreviewPct() ??
          Math.round(store.backdropState().panoramaRotationSpeed * 100);
        const next = Math.max(0, Math.min(200, cur + delta * 20));
        store.setPanoramaSpeedPct(next);
      },
    },
  );
  const panoramaRevokeConsentFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.appearance.panorama_revoke_consent",
    { onActivate: store.revokeGamePanoramaConsent },
  );
  const audioFolderFocus = useTextFieldFocus(
    SETTINGS_SCOPE_ID,
    "settings.appearance.audio_folder",
    {
      isDisabled: () => store.audioState().source !== "custom_folder",
      onActivate: () => {
        if (store.isAndroid) {
          void store.rescanAudioCatalog();
        } else {
          void store.pickAudioCustomFolder();
        }
      },
    },
  );
  const rescanAudioFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.appearance.audio_rescan",
    {
      isDisabled: () => store.isRescanningAudio(),
      onActivate: () => void store.rescanAudioCatalog(),
    },
  );
  const prevAudioFocus = useFocusable(SETTINGS_SCOPE_ID, "settings.appearance.audio_prev", {
    onActivate: store.prevAudioTrack,
  });
  const toggleAudioFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.appearance.audio_toggle",
    { onActivate: store.toggleAudioPlayPause },
  );
  const nextAudioFocus = useFocusable(SETTINGS_SCOPE_ID, "settings.appearance.audio_next", {
    onActivate: store.nextAudioTrack,
  });
  const audioVolumeSliderFocus = useSliderFocus(
    SETTINGS_SCOPE_ID,
    "settings.appearance.audio_volume",
    {
      isDisabled: () => store.audioState().source === "off",
      onAdjust: (delta) => {
        const cur =
          store.audioVolumePreviewPct() ?? Math.round(store.audioState().volume * 100);
        const next = Math.max(0, Math.min(100, cur + delta * 5));
        store.setAudioVolumePct(next);
      },
    },
  );
  const pauseAudioOnGameFocus = useSwitchFocus(
    SETTINGS_SCOPE_ID,
    "settings.appearance.audio_pause_on_game",
    {
      isDisabled: () => store.audioState().source === "off",
      onToggle: () =>
        store.setAudioPauseWhenGameRunning(!store.audioState().pauseWhenGameRunning),
    },
  );
  const revokeAudioConsentFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.appearance.audio_revoke",
    { onActivate: store.revokeGameMusicConsent },
  );

  return (
    <View style={{ flexDirection: "column", width: "100%" }}>
      <SettingsGroupHeader first={true} title={t("settings.appearance.group_scale_theme")} />
      <SettingsRow
        title={t("settings.appearance.ui_scale_title")}
        valueLabel={`${store.previewUiScalePct() ?? Math.round(store.settings().uiScale * 100)}%`}
      >
        <Slider
          {...uiScaleSliderFocus}
          min={0}
          max={UI_SCALE_PRESETS_PCT.length - 1}
          step={1}
          segmented={true}
          showValue={false}
          accessibilityLabel={t("settings.appearance.ui_scale_a11y")}
          value={uiScalePctToPresetIndex(
            store.previewUiScalePct() ?? Math.round(store.settings().uiScale * 100),
          )}
          onChange={({ value }) =>
            store.setAppearanceUiScalePreview(presetIndexToUiScalePct(value))
          }
          onChangeEnd={({ value }) =>
            store.setAppearanceUiScale(presetIndexToUiScalePct(value) / 100)
          }
        />
      </SettingsRow>

      <SettingsRow title={t("settings.appearance.theme_title")}>
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.appearance.theme"
          value={store.theme}
          options={() => [
            { value: "dark", label: t("settings.appearance.theme_dark") },
            { value: "light", label: t("settings.appearance.theme_light") },
            { value: "system", label: t("common.system") },
          ]}
          onChange={(value) => store.setAppearanceTheme(value)}
        />
      </SettingsRow>

      <SettingsRow title={t("settings.appearance.font_title")}>
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.appearance.font"
          value={store.uiFontPreset}
          options={() => [
            { value: "system", label: t("settings.appearance.font_system") },
            { value: "pixel", label: t("settings.appearance.font_pixel") },
            { value: "oppo", label: t("settings.appearance.font_oppo") },
          ]}
          onChange={(value) => store.setAppearanceFontPreset(value)}
        />
      </SettingsRow>

      <SettingsGroupHeader title={t("settings.appearance.group_handheld_home")} />
      <SettingsRow title={t("settings.appearance.big_screen_title")}>
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.appearance.big_screen"
          value={store.bigScreenMode}
          options={() => [
            { value: "auto", label: t("settings.appearance.big_screen_auto") },
            { value: "always_on", label: t("settings.appearance.big_screen_always") },
            { value: "off", label: t("common.off") },
          ]}
          onChange={(value) => store.setAppearanceBigScreenMode(value)}
        />
      </SettingsRow>

      <SettingsRow
        title={t("settings.appearance.home_skin_3d_title")}
        trailing={
          <Switch
            {...showHomeSkin3dFocus}
            checked={store.showHomeSkin3d()}
            accessibilityLabel={t("settings.appearance.home_skin_3d_title")}
            onChange={({ checked }) => store.setAppearanceShowHomeSkin3d(checked)}
          />
        }
      />

      <SettingsRow
        title={t("settings.appearance.allow_pack_theme_title")}
        trailing={
          <Switch
            {...allowPackThemeFocus}
            checked={store.allowInstancePackTheme()}
            accessibilityLabel={t("settings.appearance.allow_pack_theme_title")}
            onChange={({ checked }) => store.setAppearanceAllowInstancePackTheme(checked)}
          />
        }
      />

      <SettingsGroupHeader title={t("settings.appearance.group_backdrop_audio")} />
      <SettingsRow title={t("settings.appearance.backdrop_mode_title")}>
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.appearance.backdrop_mode"
          value={() => store.backdropState().mode}
          options={() => [
            { value: "off", label: t("common.off") },
            { value: "scenic", label: t("settings.appearance.backdrop_scenic") },
            { value: "panorama", label: t("settings.appearance.backdrop_panorama") },
            { value: "custom_image", label: t("settings.appearance.backdrop_custom_image") },
          ]}
          onChange={(value) => store.setBackdropMode(value)}
        />
      </SettingsRow>

      {store.backdropState().mode !== "off" ? (
        <SettingsLinkedGroup level={1}>
          {store.backdropState().mode === "scenic" ? (
            <SettingsRow
              title={t("settings.appearance.scenic_theme_title")}
              valueLabel={t("settings.appearance.scenic_theme_value")}
            />
          ) : null}

          {store.backdropState().mode === "custom_image" ? (
            <View style={{ flexDirection: "column", width: "100%" }}>
              {store.backdropState().customWallpaperUri ? (
                <SettingsRow
                  title={t("settings.appearance.custom_wallpaper_title")}
                  valueLabel={
                    store.backdropState().activeLabel ??
                    store.backdropState().customWallpaperPath ??
                    ""
                  }
                />
              ) : (
                <SettingsNoticeBox
                  level={1}
                  text={
                    store.isAndroid
                      ? t("settings.appearance.custom_wallpaper_empty_android")
                      : t("settings.appearance.custom_wallpaper_empty_desktop")
                  }
                />
              )}
              {!store.isAndroid ? (
                <SettingsRow>
                  <Button
                    {...pickCustomWallpaperFocus}
                    variant="secondary"
                    size="md"
                    fullWidth={true}
                    isLoading={store.isPickingBackdropPath()}
                    onPress={() => void store.pickCustomWallpaperImage()}
                  >
                    {t("settings.appearance.pick_custom_wallpaper")}
                  </Button>
                </SettingsRow>
              ) : null}
              {store.backdropState().customWallpaperPath ? (
                <SettingsRow>
                  <Button
                    {...clearCustomWallpaperFocus}
                    variant="neutral"
                    size="md"
                    fullWidth={true}
                    onPress={store.clearCustomWallpaperImage}
                  >
                    {t("settings.appearance.restore_default_wallpaper")}
                  </Button>
                </SettingsRow>
              ) : null}
            </View>
          ) : null}

          {store.backdropState().mode === "scenic" ||
          store.backdropState().mode === "custom_image" ? (
            <View style={{ flexDirection: "column", width: "100%" }}>
              <SettingsRow
                title={t("settings.appearance.parallax_title")}
                trailing={
                  <Switch
                    {...backdropParallaxFocus}
                    checked={store.backdropState().parallaxEnabled && !store.reducedMotion()}
                    isDisabled={store.reducedMotion()}
                    accessibilityLabel={t("settings.appearance.parallax_title")}
                    onChange={({ checked }) => store.setBackdropParallaxEnabled(checked)}
                  />
                }
              />

              {store.isMobile ? <MobileGyroParallaxRow store={store} /> : null}

              <SettingsRow
                title={t("settings.appearance.parallax_strength_title")}
                valueLabel={`${store.backdropParallaxStrengthPreviewPct() ?? Math.round(store.backdropState().parallaxStrength * 100)}%`}
              >
                <Slider
                  {...backdropParallaxStrengthSliderFocus}
                  min={0}
                  max={100}
                  step={10}
                  segmented={true}
                  showValue={false}
                  isDisabled={
                    !store.backdropState().parallaxEnabled || store.reducedMotion()
                  }
                  accessibilityLabel={t("settings.appearance.parallax_strength_title")}
                  value={
                    store.backdropParallaxStrengthPreviewPct() ??
                    Math.round(store.backdropState().parallaxStrength * 100)
                  }
                  onChange={({ value }) =>
                    store.setBackdropParallaxStrengthPreviewPct(value)
                  }
                  onChangeEnd={({ value }) => store.setBackdropParallaxStrengthPct(value)}
                />
              </SettingsRow>

              {store.reducedMotion() ? (
                <SettingsNoticeBox
                  level={1}
                  text={t("settings.appearance.parallax_reduced_motion_notice")}
                />
              ) : null}
            </View>
          ) : null}

          {store.backdropState().mode === "panorama" ? (
            <View style={{ flexDirection: "column", width: "100%" }}>
              <SettingsRow title={t("settings.appearance.panorama_source_title")}>
                <FocusableSegmentedControl
                  scopeId={SETTINGS_SCOPE_ID}
                  groupId="settings.appearance.panorama_source"
                  value={() => store.backdropState().panoramaSource}
                  options={() => [
                    { value: "follow_selected_instance", label: t("settings.appearance.panorama_source_follow") },
                    { value: "installed_version", label: t("settings.appearance.panorama_source_installed") },
                    { value: "custom_path", label: t("settings.appearance.panorama_source_custom") },
                  ]}
                  onChange={(value) => store.selectPanoramaSource(value)}
                />
              </SettingsRow>

              {store.backdropState().panoramaSource === "follow_selected_instance" ? (
                <SettingsRow
                  title={t("settings.appearance.panorama_use_rp_title")}
                  trailing={
                    <Switch
                      {...panoramaUseRpFocus}
                      checked={store.backdropState().panoramaUseResourcePack}
                      accessibilityLabel={t("settings.appearance.panorama_use_rp_title")}
                      onChange={({ checked }) => store.setPanoramaUseResourcePack(checked)}
                    />
                  }
                />
              ) : null}

              {store.backdropState().panoramaSource === "installed_version" &&
              store.backdropState().installedVersions.length > 0 ? (
                <SettingsRow title={t("settings.appearance.panorama_version_title")}>
                  <FocusableSelect
                    scopeId={SETTINGS_SCOPE_ID}
                    focusId="settings.appearance.panorama_version"
                    size="md"
                    value={() =>
                      store.backdropState().panoramaVersionId ??
                      store.backdropState().installedVersions[0]?.id ??
                      ""
                    }
                    options={() =>
                      store.backdropState().installedVersions.map((ver) => ({
                        value: ver.id,
                        label: ver.label,
                      }))
                    }
                    accessibilityLabel={t("settings.appearance.panorama_version_a11y")}
                    onChange={(value) => store.selectPanoramaVersion(value)}
                  />
                </SettingsRow>
              ) : null}

              {store.backdropState().panoramaSource === "custom_path" ? (
                <View style={{ flexDirection: "column", width: "100%" }}>
                  <SettingsRow title={t("settings.appearance.panorama_custom_path_title")}>
                    <TextFieldWithButton
                      {...panoramaCustomPathFocus}
                      value={store.backdropCustomPathInput()}
                      placeholder={t("settings.appearance.panorama_custom_path_placeholder")}
                      isReadOnly={store.isAndroid}
                      isButtonDisabled={store.isPickingBackdropPath()}
                      buttonLabel={
                        store.isAndroid
                          ? t("settings.appearance.btn_rescan")
                          : t("settings.appearance.btn_choose_folder")
                      }
                      buttonVariant="secondary"
                      accessibilityLabel={t("settings.appearance.panorama_custom_path_a11y")}
                      onChange={({ value }) => store.backdropCustomPathInput.set(value)}
                      onSubmit={({ value }) => store.applyBackdropCustomPath(value)}
                      onAction={() => {
                        if (store.isAndroid) {
                          void store.rescanBackdropCatalog();
                        } else {
                          void store.pickBackdropCustomFolder();
                        }
                      }}
                    />
                  </SettingsRow>
                  {!store.isAndroid ? (
                    <SettingsRow>
                      <Button
                        {...panoramaPickArchiveFocus}
                        variant="secondary"
                        size="md"
                        fullWidth={true}
                        isLoading={store.isPickingBackdropPath()}
                        onPress={() => void store.pickBackdropCustomArchive()}
                      >
                        {t("settings.appearance.panorama_pick_archive")}
                      </Button>
                    </SettingsRow>
                  ) : null}
                </View>
              ) : null}

              {store.backdropState().blockReason === "microsoft_account_required" ? (
                <SettingsNoticeBox
                  level={1}
                  text={t("settings.appearance.panorama_block_msa")}
                />
              ) : null}

              {store.backdropState().blockReason === "consent_required" ? (
                <View style={{ flexDirection: "column", width: "100%" }}>
                  <SettingsNoticeBox
                    level={1}
                    text={t("settings.appearance.panorama_block_consent")}
                  />
                  <SettingsRow>
                    <Button
                      {...panoramaConsentBtnFocus}
                      variant="primary"
                      size="md"
                      fullWidth={true}
                      onPress={store.openPanoramaConsentDialog}
                    >
                      {t("settings.appearance.panorama_grant_consent")}
                    </Button>
                  </SettingsRow>
                </View>
              ) : null}

              {store.backdropState().blockReason === "selected_instance_not_deployed" ? (
                <View style={{ flexDirection: "column", width: "100%" }}>
                  <SettingsNoticeBox
                    level={1}
                    text={t("settings.appearance.panorama_block_not_deployed")}
                  />
                  <SettingsRow>
                    <Button
                      {...panoramaRescanFocus}
                      variant="secondary"
                      size="md"
                      fullWidth={true}
                      isLoading={store.isRescanningBackdrop()}
                      onPress={() => void store.rescanBackdropCatalog()}
                    >
                      {t("settings.appearance.panorama_rescan_btn")}
                    </Button>
                  </SettingsRow>
                </View>
              ) : null}

              {store.backdropState().blockReason === "no_installed_panorama_found" ? (
                <View style={{ flexDirection: "column", width: "100%" }}>
                  <SettingsNoticeBox
                    level={1}
                    text={t("settings.appearance.panorama_block_none_found")}
                  />
                  <SettingsRow>
                    <Button
                      {...panoramaRescanFocus}
                      variant="secondary"
                      size="md"
                      fullWidth={true}
                      isLoading={store.isRescanningBackdrop()}
                      onPress={() => void store.rescanBackdropCatalog()}
                    >
                      {t("settings.appearance.panorama_rescan_btn")}
                    </Button>
                  </SettingsRow>
                </View>
              ) : null}

              {store.backdropState().blockReason === "custom_path_not_configured" ? (
                <SettingsNoticeBox
                  level={1}
                  text={t("settings.appearance.panorama_block_custom_unconfigured")}
                />
              ) : null}

              {store.backdropState().blockReason === "custom_path_invalid" ? (
                <SettingsNoticeBox
                  level={1}
                  text={t("settings.appearance.panorama_block_custom_invalid")}
                />
              ) : null}

              {!store.backdropState().blockReason && store.backdropState().activeLabel ? (
                <SettingsRow
                  title={t("settings.appearance.panorama_current_title")}
                  valueLabel={store.backdropState().activeLabel ?? ""}
                />
              ) : null}

              <SettingsRow
                title={t("settings.appearance.panorama_blur_title")}
                valueLabel={`${store.backdropBlurPreviewPct() ?? Math.round(store.backdropState().panoramaBlur * 100)}%`}
              >
                <Slider
                  {...panoramaBlurSliderFocus}
                  min={0}
                  max={100}
                  step={5}
                  segmented={false}
                  showValue={false}
                  accessibilityLabel={t("settings.appearance.panorama_blur_title")}
                  value={
                    store.backdropBlurPreviewPct() ??
                    Math.round(store.backdropState().panoramaBlur * 100)
                  }
                  onChange={({ value }) => store.setPanoramaBlurPreviewPct(value)}
                  onChangeEnd={({ value }) => store.setPanoramaBlurPct(value)}
                />
              </SettingsRow>

              <SettingsRow
                title={t("settings.appearance.panorama_speed_title")}
                valueLabel={`${((store.backdropSpeedPreviewPct() ?? Math.round(store.backdropState().panoramaRotationSpeed * 100)) / 100).toFixed(1)}×`}
              >
                <Slider
                  {...panoramaSpeedSliderFocus}
                  min={0}
                  max={200}
                  step={10}
                  segmented={false}
                  showValue={false}
                  isDisabled={store.reducedMotion()}
                  accessibilityLabel={t("settings.appearance.panorama_speed_title")}
                  value={
                    store.backdropSpeedPreviewPct() ??
                    Math.round(store.backdropState().panoramaRotationSpeed * 100)
                  }
                  onChange={({ value }) => store.setPanoramaSpeedPreviewPct(value)}
                  onChangeEnd={({ value }) => store.setPanoramaSpeedPct(value)}
                />
              </SettingsRow>

              {store.backdropState().panoramaSource !== "custom_path" &&
              store.backdropState().consentAccepted ? (
                <SettingsRow>
                  <Button
                    {...panoramaRevokeConsentFocus}
                    variant="neutral"
                    size="md"
                    fullWidth={true}
                    onPress={store.revokeGamePanoramaConsent}
                  >
                    {t("settings.appearance.panorama_revoke_consent")}
                  </Button>
                </SettingsRow>
              ) : null}
            </View>
          ) : null}
        </SettingsLinkedGroup>
      ) : null}

      <SettingsRow title={t("settings.appearance.audio_source_title")}>
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.appearance.audio"
          value={() => store.audioState().source}
          options={() => [
            { value: "off", label: t("common.off") },
            { value: "local_game_menu", label: t("settings.appearance.audio_source_game_menu") },
            { value: "custom_folder", label: t("settings.appearance.audio_source_custom_folder") },
          ]}
          onChange={(value) => store.selectAudioSource(value)}
        />
      </SettingsRow>

      {store.audioState().source !== "off" ? (
        <SettingsLinkedGroup level={1}>
          {store.audioState().source === "custom_folder" ? (
            <SettingsRow title={t("settings.appearance.audio_folder_title")}>
              <TextFieldWithButton
                {...audioFolderFocus}
                value={store.audioCustomFolderInput()}
                placeholder={t("settings.appearance.audio_folder_placeholder")}
                isReadOnly={store.isAndroid}
                isButtonDisabled={store.isPickingAudioFolder()}
                buttonLabel={
                  store.isAndroid
                    ? t("settings.appearance.btn_rescan")
                    : t("settings.appearance.btn_choose_folder")
                }
                buttonVariant="secondary"
                accessibilityLabel={t("settings.appearance.audio_folder_a11y")}
                onChange={({ value }) => store.audioCustomFolderInput.set(value)}
                onSubmit={({ value }) => store.applyAudioCustomFolderPath(value)}
                onAction={() => {
                  if (store.isAndroid) {
                    void store.rescanAudioCatalog();
                  } else {
                    void store.pickAudioCustomFolder();
                  }
                }}
              />
            </SettingsRow>
          ) : null}

          {store.audioState().blockReason === "microsoft_account_required" ? (
            <SettingsNoticeBox
              level={1}
              text={t("settings.appearance.audio_block_msa")}
            />
          ) : null}
          {store.audioState().blockReason === "no_local_game_music_found" ? (
            <View style={{ flexDirection: "column", width: "100%" }}>
              <SettingsNoticeBox
                level={1}
                text={t("settings.appearance.audio_block_none_found")}
              />
              <SettingsRow>
                <Button
                  {...rescanAudioFocus}
                  variant="secondary"
                  size="md"
                  fullWidth={true}
                  isLoading={store.isRescanningAudio()}
                  onPress={() => void store.rescanAudioCatalog()}
                >
                  {t("settings.appearance.audio_rescan_btn")}
                </Button>
              </SettingsRow>
            </View>
          ) : null}
          {store.audioState().blockReason === "custom_folder_not_configured" ? (
            <SettingsNoticeBox
              level={1}
              text={t("settings.appearance.audio_block_custom_unconfigured")}
            />
          ) : null}
          {store.audioState().blockReason === "custom_folder_empty" ? (
            <SettingsNoticeBox
              level={1}
              text={t("settings.appearance.audio_block_custom_empty")}
            />
          ) : null}
          {store.audioState().blockReason === "audio_device_unavailable" ? (
            <SettingsNoticeBox
              level={1}
              text={t("settings.appearance.audio_block_no_device")}
            />
          ) : null}

          {!store.audioState().blockReason && store.audioState().activeTrackCount > 0 ? (
            <SettingsRow
              title={t("settings.appearance.audio_now_playing_title")}
              valueLabel={
                store.audioState().playbackStatus === "paused_by_game"
                  ? t("settings.appearance.audio_status_muted_by_game")
                  : store.audioState().playbackStatus === "paused_by_user"
                    ? t("settings.appearance.audio_status_paused", {
                        track:
                          store.audioState().currentTrackTitle ??
                          t("settings.appearance.audio_unknown_track"),
                      })
                    : t("settings.appearance.audio_status_playing", {
                        track:
                          store.audioState().currentTrackTitle ??
                          t("settings.appearance.audio_unknown_track"),
                      })
              }
            >
              <View class="flex-row items-center gap-3 w-full">
                <View style={{ flex: 1 }}>
                  <Button
                    {...prevAudioFocus}
                    variant="neutral"
                    size="md"
                    fullWidth={true}
                    onPress={store.prevAudioTrack}
                  >
                    {t("settings.appearance.audio_prev")}
                  </Button>
                </View>
                <View style={{ flex: 1 }}>
                  <Button
                    {...toggleAudioFocus}
                    variant="secondary"
                    size="md"
                    fullWidth={true}
                    onPress={store.toggleAudioPlayPause}
                  >
                    {store.audioState().playbackStatus === "playing"
                      ? t("settings.appearance.audio_pause")
                      : t("settings.appearance.audio_resume")}
                  </Button>
                </View>
                <View style={{ flex: 1 }}>
                  <Button
                    {...nextAudioFocus}
                    variant="neutral"
                    size="md"
                    fullWidth={true}
                    onPress={store.nextAudioTrack}
                  >
                    {t("settings.appearance.audio_next")}
                  </Button>
                </View>
              </View>
            </SettingsRow>
          ) : null}

          <SettingsRow
            title={t("settings.appearance.audio_volume_title")}
            valueLabel={`${store.audioVolumePreviewPct() ?? Math.round(store.audioState().volume * 100)}%`}
          >
            <Slider
              {...audioVolumeSliderFocus}
              min={0}
              max={100}
              step={1}
              segmented={false}
              showValue={false}
              accessibilityLabel={t("settings.appearance.audio_volume_title")}
              value={
                store.audioVolumePreviewPct() ?? Math.round(store.audioState().volume * 100)
              }
              onChange={({ value }) => store.setAudioVolumePreviewPct(value)}
              onChangeEnd={({ value }) => store.setAudioVolumePct(value)}
            />
          </SettingsRow>

          <SettingsRow
            title={t("settings.appearance.audio_pause_on_game_title")}
            trailing={
              <Switch
                {...pauseAudioOnGameFocus}
                checked={store.audioState().pauseWhenGameRunning}
                accessibilityLabel={t("settings.appearance.audio_pause_on_game_title")}
                onChange={({ checked }) => store.setAudioPauseWhenGameRunning(checked)}
              />
            }
          />

          {store.audioState().source === "local_game_menu" &&
          store.audioState().consentAccepted ? (
            <SettingsRow>
              <Button
                {...revokeAudioConsentFocus}
                variant="neutral"
                size="md"
                fullWidth={true}
                onPress={store.revokeGameMusicConsent}
              >
                {t("settings.appearance.audio_revoke_consent")}
              </Button>
            </SettingsRow>
          ) : null}
        </SettingsLinkedGroup>
      ) : null}
    </View>
  );
}
