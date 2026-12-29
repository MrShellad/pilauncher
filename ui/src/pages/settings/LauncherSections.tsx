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

/** 1. 通用与行为（含语言与区域、启动后行为、版本筛选与运行反馈） */
export function GeneralSection(props: { store: SettingsUiStore }) {
  const { store } = props;

  const showSnapshotsFocus = useSwitchFocus(
    SETTINGS_SCOPE_ID,
    "settings.general.show_snapshots",
    { onToggle: () => store.setGeneralShowSnapshots(!store.showSnapshots()) },
  );
  const showOldVersionsFocus = useSwitchFocus(
    SETTINGS_SCOPE_ID,
    "settings.general.show_old_versions",
    { onToggle: () => store.setGeneralShowOldVersions(!store.showOldVersions()) },
  );
  const openLogOnLaunchFocus = useSwitchFocus(
    SETTINGS_SCOPE_ID,
    "settings.general.open_log_on_launch",
    { onToggle: () => store.setGeneralOpenLogOnLaunch(!store.openLogOnLaunch()) },
  );
  const openCrashReportFocus = useSwitchFocus(
    SETTINGS_SCOPE_ID,
    "settings.general.open_crash_report",
    {
      onToggle: () =>
        store.setGeneralOpenCrashReportOnCrash(!store.openCrashReportOnCrash()),
    },
  );
  const highContrastFocus = useSwitchFocus(
    SETTINGS_SCOPE_ID,
    "settings.general.high_contrast",
    { onToggle: () => store.setAppearanceHighContrast(!store.highContrast()) },
  );
  const reducedMotionFocus = useSwitchFocus(
    SETTINGS_SCOPE_ID,
    "settings.general.reduced_motion",
    { onToggle: () => store.setAppearanceReducedMotion(!store.reducedMotion()) },
  );
  const restartOnboardingFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.general.restart_onboarding",
    {
      isDisabled: () => !store.hasRestartOnboarding,
      onActivate: store.restartOnboarding,
    },
  );

  return (
    <View style={{ flexDirection: "column", width: "100%" }}>
      <SettingsGroupHeader first={true} title="语言与启动" />
      <SettingsRow title="界面语言">
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.general.locale"
          value={store.locale}
          options={() => [
            { value: "system", label: "跟随系统", focusId: "settings.general.locale.system" },
            { value: "zh-CN", label: "简体中文", focusId: "settings.general.locale.zh_cn" },
            { value: "en", label: "English", focusId: "settings.general.locale.en" },
          ]}
          onChange={(value) => store.setGeneralLocale(value)}
        />
      </SettingsRow>

      <SettingsRow title="默认起始页面">
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.general.default_page"
          value={store.defaultPage}
          options={() => [
            { value: "home", label: "首页" },
            { value: "instances", label: "实例列表" },
          ]}
          onChange={(value) => store.setGeneralDefaultPage(value)}
        />
      </SettingsRow>

      {!store.isAndroid ? (
        <SettingsRow title="启动游戏后启动器行为">
          <FocusableSegmentedControl
            scopeId={SETTINGS_SCOPE_ID}
            groupId="settings.general.after_launch"
            value={store.afterLaunchAction}
            options={() => [
              { value: "keep_open", label: "保持打开" },
              { value: "minimize", label: "最小化" },
              { value: "hide_until_exit", label: "隐藏至退出后恢复" },
            ]}
            onChange={(value) => store.setGeneralAfterLaunchAction(value)}
          />
        </SettingsRow>
      ) : null}

      <SettingsGroupHeader title="版本列表偏好" />
      <SettingsRow
        title="默认显示快照版（Snapshot）"
        trailing={
          <Switch
            {...showSnapshotsFocus}
            checked={store.showSnapshots()}
            accessibilityLabel="默认显示快照版"
            onChange={({ checked }) => store.setGeneralShowSnapshots(checked)}
          />
        }
      />

      <SettingsRow
        title="默认显示远古版本（Old Beta / Alpha）"
        trailing={
          <Switch
            {...showOldVersionsFocus}
            checked={store.showOldVersions()}
            accessibilityLabel="默认显示远古版本"
            onChange={({ checked }) => store.setGeneralShowOldVersions(checked)}
          />
        }
      />

      <SettingsGroupHeader title="运行与崩溃反馈" />
      <SettingsRow
        title="启动游戏时自动打开日志控制台"
        trailing={
          <Switch
            {...openLogOnLaunchFocus}
            checked={store.openLogOnLaunch()}
            accessibilityLabel="启动游戏时自动打开日志控制台"
            onChange={({ checked }) => store.setGeneralOpenLogOnLaunch(checked)}
          />
        }
      />

      <SettingsRow
        title="游戏崩溃时自动弹出崩溃诊断"
        trailing={
          <Switch
            {...openCrashReportFocus}
            checked={store.openCrashReportOnCrash()}
            accessibilityLabel="游戏崩溃时自动弹出崩溃诊断"
            onChange={({ checked }) => store.setGeneralOpenCrashReportOnCrash(checked)}
          />
        }
      />

      <SettingsGroupHeader title="无障碍" />
      <SettingsRow
        title="高对比度模式"
        trailing={
          <Switch
            {...highContrastFocus}
            checked={store.highContrast()}
            accessibilityLabel="高对比度模式"
            onChange={({ checked }) => store.setAppearanceHighContrast(checked)}
          />
        }
      />

      <SettingsRow
        title="减弱动态效果（Reduced Motion）"
        trailing={
          <Switch
            {...reducedMotionFocus}
            checked={store.reducedMotion()}
            accessibilityLabel="减弱动态效果"
            onChange={({ checked }) => store.setAppearanceReducedMotion(checked)}
          />
        }
      />

      {store.hasRestartOnboarding ? (
        <View style={{ flexDirection: "column", width: "100%" }}>
          <SettingsGroupHeader title="初始化向导" />
          <SettingsRow>
            <Button
              {...restartOnboardingFocus}
              variant="secondary"
              size="md"
              fullWidth={true}
              onPress={store.restartOnboarding}
            >
              重新运行新用户引导
            </Button>
          </SettingsRow>
        </View>
      ) : null}
    </View>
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
      <SettingsGroupHeader first={true} title="缩放与主题" />
      <SettingsRow
        title="界面缩放（UI Scale）"
        valueLabel={`${store.previewUiScalePct() ?? Math.round(store.settings().uiScale * 100)}%`}
      >
        <Slider
          {...uiScaleSliderFocus}
          min={0}
          max={UI_SCALE_PRESETS_PCT.length - 1}
          step={1}
          segmented={true}
          showValue={false}
          accessibilityLabel="界面缩放比例"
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

      <SettingsRow title="主题风格">
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.appearance.theme"
          value={store.theme}
          options={() => [
            { value: "dark", label: "深色 OreUI" },
            { value: "light", label: "浅色" },
            { value: "system", label: "跟随系统" },
          ]}
          onChange={(value) => store.setAppearanceTheme(value)}
        />
      </SettingsRow>

      <SettingsRow title="界面字体">
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.appearance.font"
          value={store.uiFontPreset}
          options={() => [
            { value: "system", label: "系统默认" },
            { value: "pixel", label: "像素风格" },
            { value: "oppo", label: "OPPO Sans" },
          ]}
          onChange={(value) => store.setAppearanceFontPreset(value)}
        />
      </SettingsRow>

      <SettingsGroupHeader title="掌机、大屏与首页视觉" />
      <SettingsRow title="掌机 / 大屏模式（10-Foot UI）">
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.appearance.big_screen"
          value={store.bigScreenMode}
          options={() => [
            { value: "auto", label: "自动检测" },
            { value: "always_on", label: "始终开启" },
            { value: "off", label: "关闭" },
          ]}
          onChange={(value) => store.setAppearanceBigScreenMode(value)}
        />
      </SettingsRow>

      <SettingsRow
        title="首页 3D 玩家皮肤展示"
        trailing={
          <Switch
            {...showHomeSkin3dFocus}
            checked={store.showHomeSkin3d()}
            accessibilityLabel="首页 3D 玩家皮肤展示"
            onChange={({ checked }) => store.setAppearanceShowHomeSkin3d(checked)}
          />
        }
      />

      <SettingsGroupHeader title="壁纸与音效" />
      <SettingsRow title="背景模式">
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.appearance.backdrop_mode"
          value={() => store.backdropState().mode}
          options={() => [
            { value: "off", label: "关闭" },
            { value: "scenic", label: "视差壁纸" },
            { value: "panorama", label: "MC 全景" },
            { value: "custom_image", label: "自定义图片" },
          ]}
          onChange={(value) => store.setBackdropMode(value)}
        />
      </SettingsRow>

      {store.backdropState().mode !== "off" ? (
        <SettingsLinkedGroup level={1}>
          {store.backdropState().mode === "scenic" ? (
            <SettingsRow title="当前壁纸主题" valueLabel="极光雪夜（5 层视差）" />
          ) : null}

          {store.backdropState().mode === "custom_image" ? (
            <View style={{ flexDirection: "column", width: "100%" }}>
              {store.backdropState().customWallpaperUri ? (
                <SettingsRow
                  title="当前自定义壁纸"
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
                      ? "暂未设置自定义壁纸，当前已自动回退至默认 5 层视差壁纸。可在实例「截图管理」中选择任意截图设为壁纸。"
                      : "暂未选择自定义壁纸图片，当前已自动回退至默认 5 层视差壁纸；也可在实例「截图管理」中直接将截图设为壁纸。"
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
                    选择本地壁纸图片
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
                    恢复默认 5 层视差壁纸
                  </Button>
                </SettingsRow>
              ) : null}
            </View>
          ) : null}

          {store.backdropState().mode === "scenic" ||
          store.backdropState().mode === "custom_image" ? (
            <View style={{ flexDirection: "column", width: "100%" }}>
              <SettingsRow
                title="背景视差效果"
                trailing={
                  <Switch
                    {...backdropParallaxFocus}
                    checked={store.backdropState().parallaxEnabled && !store.reducedMotion()}
                    isDisabled={store.reducedMotion()}
                    accessibilityLabel="背景视差效果"
                    onChange={({ checked }) => store.setBackdropParallaxEnabled(checked)}
                  />
                }
              />

              <SettingsRow
                title="视差移动强度"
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
                  accessibilityLabel="视差移动强度"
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
                  text="已开启「减弱动态效果」，视差位移已自动暂停；壁纸仍保持完整分层静态展示。"
                />
              ) : null}
            </View>
          ) : null}

          {store.backdropState().mode === "panorama" ? (
            <View style={{ flexDirection: "column", width: "100%" }}>
              <SettingsRow title="全景来源">
                <FocusableSegmentedControl
                  scopeId={SETTINGS_SCOPE_ID}
                  groupId="settings.appearance.panorama_source"
                  value={() => store.backdropState().panoramaSource}
                  options={() => [
                    { value: "follow_selected_instance", label: "跟随当前实例" },
                    { value: "installed_version", label: "已安装版本" },
                    { value: "custom_path", label: "自定义目录 / ZIP" },
                  ]}
                  onChange={(value) => store.selectPanoramaSource(value)}
                />
              </SettingsRow>

              {store.backdropState().panoramaSource === "follow_selected_instance" ? (
                <SettingsRow
                  title="优先使用实例材质包全景"
                  trailing={
                    <Switch
                      {...panoramaUseRpFocus}
                      checked={store.backdropState().panoramaUseResourcePack}
                      accessibilityLabel="优先使用实例材质包全景"
                      onChange={({ checked }) => store.setPanoramaUseResourcePack(checked)}
                    />
                  }
                />
              ) : null}

              {store.backdropState().panoramaSource === "installed_version" &&
              store.backdropState().installedVersions.length > 0 ? (
                <SettingsRow title="指定游戏版本">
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
                    accessibilityLabel="选择本机已安装全景版本"
                    onChange={(value) => store.selectPanoramaVersion(value)}
                  />
                </SettingsRow>
              ) : null}

              {store.backdropState().panoramaSource === "custom_path" ? (
                <View style={{ flexDirection: "column", width: "100%" }}>
                  <SettingsRow title="自定义全景路径">
                    <TextFieldWithButton
                      {...panoramaCustomPathFocus}
                      value={store.backdropCustomPathInput()}
                      placeholder="选择包含 panorama_0..5.png 的文件夹或 .zip 材质包"
                      isReadOnly={store.isAndroid}
                      isButtonDisabled={store.isPickingBackdropPath()}
                      buttonLabel={store.isAndroid ? "重新扫描" : "选择目录"}
                      buttonVariant="secondary"
                      accessibilityLabel="自定义全景目录或压缩包路径"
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
                        选择 .zip / .jar 材质包
                      </Button>
                    </SettingsRow>
                  ) : null}
                </View>
              ) : null}

              {store.backdropState().blockReason === "microsoft_account_required" ? (
                <SettingsNoticeBox
                  level={1}
                  text="需先登录微软正版账号后，方可只读加载本机已安装的 Minecraft 全景背景；当前已自动回退至默认 5 层视差壁纸。"
                />
              ) : null}

              {store.backdropState().blockReason === "consent_required" ? (
                <View style={{ flexDirection: "column", width: "100%" }}>
                  <SettingsNoticeBox
                    level={1}
                    text="读取本机已安装的 Minecraft 全景图需完成一次性只读授权确认；授权前将自动回退至默认 5 层视差壁纸。"
                  />
                  <SettingsRow>
                    <Button
                      {...panoramaConsentBtnFocus}
                      variant="primary"
                      size="md"
                      fullWidth={true}
                      onPress={store.openPanoramaConsentDialog}
                    >
                      授权启用 MC 动态全景
                    </Button>
                  </SettingsRow>
                </View>
              ) : null}

              {store.backdropState().blockReason === "selected_instance_not_deployed" ? (
                <View style={{ flexDirection: "column", width: "100%" }}>
                  <SettingsNoticeBox
                    level={1}
                    text="当前首页选中实例尚未部署客户端核心，部署完成后将自动展示该版本全景；当前已回退至默认 5 层视差壁纸。"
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
                      重新检测本机游戏全景
                    </Button>
                  </SettingsRow>
                </View>
              ) : null}

              {store.backdropState().blockReason === "no_installed_panorama_found" ? (
                <View style={{ flexDirection: "column", width: "100%" }}>
                  <SettingsNoticeBox
                    level={1}
                    text="暂未在本机 versions 目录检测到包含完整全景图的 Minecraft 客户端，安装任意 Java 版实例后即可自动展示；当前已回退至默认 5 层视差壁纸。"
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
                      重新检测本机游戏全景
                    </Button>
                  </SettingsRow>
                </View>
              ) : null}

              {store.backdropState().blockReason === "custom_path_not_configured" ? (
                <SettingsNoticeBox
                  level={1}
                  text="请选择包含 6 面标准 PNG 全景图（panorama_0..5.png）的本地文件夹或 .zip 材质包；未配置前将展示默认 5 层视差壁纸。"
                />
              ) : null}

              {store.backdropState().blockReason === "custom_path_invalid" ? (
                <SettingsNoticeBox
                  level={1}
                  text="所选路径内未检测到完整的 6 面标准 PNG 全景图（panorama_0..5.png），当前已回退至默认 5 层视差壁纸。"
                />
              ) : null}

              {!store.backdropState().blockReason && store.backdropState().activeLabel ? (
                <SettingsRow
                  title="当前全景"
                  valueLabel={store.backdropState().activeLabel ?? ""}
                />
              ) : null}

              <SettingsRow
                title="全景虚化程度"
                valueLabel={`${store.backdropBlurPreviewPct() ?? Math.round(store.backdropState().panoramaBlur * 100)}%`}
              >
                <Slider
                  {...panoramaBlurSliderFocus}
                  min={0}
                  max={100}
                  step={5}
                  segmented={false}
                  showValue={false}
                  accessibilityLabel="全景虚化程度"
                  value={
                    store.backdropBlurPreviewPct() ??
                    Math.round(store.backdropState().panoramaBlur * 100)
                  }
                  onChange={({ value }) => store.setPanoramaBlurPreviewPct(value)}
                  onChangeEnd={({ value }) => store.setPanoramaBlurPct(value)}
                />
              </SettingsRow>

              <SettingsRow
                title="全景旋转速度"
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
                  accessibilityLabel="全景旋转速度"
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
                    撤回游戏全景授权
                  </Button>
                </SettingsRow>
              ) : null}
            </View>
          ) : null}
        </SettingsLinkedGroup>
      ) : null}

      <SettingsRow title="背景音乐来源">
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.appearance.audio"
          value={() => store.audioState().source}
          options={() => [
            { value: "off", label: "关闭" },
            { value: "local_game_menu", label: "正版主菜单音乐" },
            { value: "custom_folder", label: "自定义文件夹" },
          ]}
          onChange={(value) => store.selectAudioSource(value)}
        />
      </SettingsRow>

      {store.audioState().source !== "off" ? (
        <SettingsLinkedGroup level={1}>
          {store.audioState().source === "custom_folder" ? (
            <SettingsRow title="自定义音乐文件夹">
              <TextFieldWithButton
                {...audioFolderFocus}
                value={store.audioCustomFolderInput()}
                placeholder="选择包含 .ogg / .mp3 / .flac / .wav 的本地目录"
                isReadOnly={store.isAndroid}
                isButtonDisabled={store.isPickingAudioFolder()}
                buttonLabel={store.isAndroid ? "重新扫描" : "选择目录"}
                buttonVariant="secondary"
                accessibilityLabel="自定义背景音乐目录路径"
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
              text="需先登录微软正版账号后，方可只读播放本机已安装的 Minecraft 主菜单音乐。"
            />
          ) : null}
          {store.audioState().blockReason === "no_local_game_music_found" ? (
            <View style={{ flexDirection: "column", width: "100%" }}>
              <SettingsNoticeBox
                level={1}
                text="暂未在本机资源目录检测到已下载的 Minecraft 主菜单音乐，安装任意 Java 版实例后即可自动播放。"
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
                  重新检测本机游戏音乐
                </Button>
              </SettingsRow>
            </View>
          ) : null}
          {store.audioState().blockReason === "custom_folder_not_configured" ? (
            <SettingsNoticeBox
              level={1}
              text="请选择一个本地音乐文件夹（支持 .ogg、.mp3、.flac、.wav 格式）。"
            />
          ) : null}
          {store.audioState().blockReason === "custom_folder_empty" ? (
            <SettingsNoticeBox
              level={1}
              text="当前文件夹内未扫描到受支持的音频文件（.ogg / .mp3 / .flac / .wav）。"
            />
          ) : null}
          {store.audioState().blockReason === "audio_device_unavailable" ? (
            <SettingsNoticeBox
              level={1}
              text="未检测到可用的系统音频输出设备，已自动暂停背景音乐。"
            />
          ) : null}

          {!store.audioState().blockReason && store.audioState().activeTrackCount > 0 ? (
            <SettingsRow
              title="当前播放"
              valueLabel={
                store.audioState().playbackStatus === "paused_by_game"
                  ? "游戏运行中已自动静音"
                  : store.audioState().playbackStatus === "paused_by_user"
                    ? `已暂停 · ${store.audioState().currentTrackTitle ?? "未知曲目"}`
                    : `正在播放 · ${store.audioState().currentTrackTitle ?? "未知曲目"}`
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
                    上一首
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
                    {store.audioState().playbackStatus === "playing" ? "暂停" : "继续播放"}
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
                    下一首
                  </Button>
                </View>
              </View>
            </SettingsRow>
          ) : null}

          <SettingsRow
            title="背景音乐音量"
            valueLabel={`${store.audioVolumePreviewPct() ?? Math.round(store.audioState().volume * 100)}%`}
          >
            <Slider
              {...audioVolumeSliderFocus}
              min={0}
              max={100}
              step={1}
              segmented={false}
              showValue={false}
              accessibilityLabel="背景音乐音量"
              value={
                store.audioVolumePreviewPct() ?? Math.round(store.audioState().volume * 100)
              }
              onChange={({ value }) => store.setAudioVolumePreviewPct(value)}
              onChangeEnd={({ value }) => store.setAudioVolumePct(value)}
            />
          </SettingsRow>

          <SettingsRow
            title="启动游戏时自动静音"
            trailing={
              <Switch
                {...pauseAudioOnGameFocus}
                checked={store.audioState().pauseWhenGameRunning}
                accessibilityLabel="启动游戏时自动静音"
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
                撤回游戏音乐授权并关闭
              </Button>
            </SettingsRow>
          ) : null}
        </SettingsLinkedGroup>
      ) : null}
    </View>
  );
}

/** 3. 控制与输入 */
export function InputSection(props: { store: SettingsUiStore }) {
  const { store } = props;
  const legendHidden = () => store.legendMode() === "hidden";
  const gamepadDisabled = () => !store.enableGamepad();
  const swappedButtons = () => store.buttonLayout() === "swapped";
  const deadzoneDisplayPct = () =>
    store.stickDeadzonePreviewPct() ?? store.stickDeadzonePct();

  const enableGamepadFocus = useSwitchFocus(
    SETTINGS_SCOPE_ID,
    "settings.input.enable_gamepad",
    { onToggle: () => store.setInputEnableGamepad(!store.enableGamepad()) },
  );
  const deadzoneSliderFocus = useSliderFocus(
    SETTINGS_SCOPE_ID,
    "settings.input.deadzone",
    {
      isDisabled: gamepadDisabled,
      onAdjust: (delta) => {
        const next = Math.max(15, Math.min(60, store.stickDeadzonePct() + delta * 5));
        store.setInputStickDeadzonePct(next);
      },
    },
  );

  return (
    <View style={{ flexDirection: "column", width: "100%" }}>
      <SettingsGroupHeader first={true} title="控制器与手柄导航" />
      {/* Parent control on Level 0 (#48494A) */}
      <SettingsRow
        title="启用原生手柄轮询"
        trailing={
          <Switch
            {...enableGamepadFocus}
            checked={store.enableGamepad()}
            accessibilityLabel="启用原生手柄轮询"
            onChange={({ checked }) => store.setInputEnableGamepad(checked)}
          />
        }
      />

      {/* Linked child controls on Level 1 recessed surface (#313233) */}
      <SettingsLinkedGroup level={1}>
        <SettingsRow title="输入路由策略（兼容 Steam Input）">
          <FocusableSegmentedControl
            scopeId={SETTINGS_SCOPE_ID}
            groupId="settings.input.routing"
            value={store.inputRoutingMode}
            isDisabled={gamepadDisabled}
            options={() => [
              { value: "auto", label: "自动（推荐）" },
              { value: "gamepad_only", label: "仅原生手柄" },
              { value: "keyboard_steam_input", label: "键鼠与 Steam 映射" },
            ]}
            onChange={(value) => store.setInputRoutingMode(value)}
          />
        </SettingsRow>

        <SettingsRow title="确认 / 返回键位布局">
          <FocusableSegmentedControl
            scopeId={SETTINGS_SCOPE_ID}
            groupId="settings.input.layout"
            value={store.buttonLayout}
            isDisabled={gamepadDisabled}
            options={() => [
              { value: "standard", label: "标准（A 确认 / B 返回）" },
              { value: "swapped", label: "Nintendo（B 确认 / A 返回）" },
            ]}
            onChange={(value) => store.setInputButtonLayout(value)}
          />
        </SettingsRow>

        <SettingsRow
          title="左摇杆死区（Deadzone）"
          valueLabel={`${deadzoneDisplayPct()}%`}
        >
          <Slider
            {...deadzoneSliderFocus}
            min={15}
            max={60}
            step={1}
            segmented={false}
            showValue={false}
            isDisabled={gamepadDisabled()}
            accessibilityLabel="左摇杆死区阈值"
            value={deadzoneDisplayPct()}
            onChange={({ value }) => store.setInputStickDeadzonePreviewPct(value)}
            onChangeEnd={({ value }) => store.setInputStickDeadzonePct(value)}
          />
        </SettingsRow>

        <SettingsRow title="方向键长按连发速度">
          <FocusableSegmentedControl
            scopeId={SETTINGS_SCOPE_ID}
            groupId="settings.input.repeat"
            value={store.repeatSpeed}
            isDisabled={gamepadDisabled}
            options={() => [
              { value: "slow", label: "较慢" },
              { value: "normal", label: "标准" },
              { value: "fast", label: "较快" },
            ]}
            onChange={(value) => store.setInputRepeatSpeed(value)}
          />
        </SettingsRow>
      </SettingsLinkedGroup>

      <SettingsGroupHeader title="按键提示栏（InputLegend）" />
      {/* Parent control on Level 0 (#48494A) */}
      <SettingsRow title="提示栏显示模式">
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.input.legend"
          value={store.legendMode}
          options={() => [
            { value: "auto", label: "自动" },
            { value: "always", label: "始终显示" },
            { value: "hidden", label: "隐藏" },
          ]}
          onChange={(value) => store.setInputLegendMode(value)}
        />
      </SettingsRow>

      {/* Linked child control on Level 1 recessed surface (#313233) */}
      <SettingsLinkedGroup level={1}>
        <SettingsRow title="手柄键帽图标风格">
          <FocusableSegmentedControl
            scopeId={SETTINGS_SCOPE_ID}
            groupId="settings.input.glyph"
            value={store.glyphStyle}
            isDisabled={legendHidden}
            options={() => [
              { value: "auto", label: "自动" },
              { value: "xbox", label: "Xbox" },
              { value: "steam_deck", label: "Steam Deck" },
              { value: "playstation", label: "PS" },
              { value: "nintendo", label: "Switch" },
            ]}
            onChange={(value) => store.setInputGlyphStyle(value)}
          />
        </SettingsRow>
      </SettingsLinkedGroup>

      <SettingsGroupHeader title="通用导航键位速查" />
      <SettingsRow>
        <DescriptionList bordered={false}>
          <StatItem label="移动焦点" value="方向键 / Tab / 十字键 / 左摇杆" />
          <StatItem
            label="确认 / 激活"
            value={swappedButtons() ? "Enter / Space / B（○）" : "Enter / Space / A（✕）"}
            striped={true}
          />
          <StatItem
            label="返回 / 关闭浮层"
            value={swappedButtons() ? "Esc / Backspace / A（✕）" : "Esc / Backspace / B（○）"}
          />
          <StatItem label="快速启动实例" value="P / F5 / X（□）" striped={true} />
          <StatItem label="实例快捷菜单" value="M / 右键 / Y（△）" />
          <StatItem label="切换顶部主标签" value="Ctrl+Tab / LB · RB（L1 · R1）" striped={true} />
          <StatItem label="切换分段选项" value="PgUp · PgDn / LT · RT（L2 · R2）" />
        </DescriptionList>
      </SettingsRow>
    </View>
  );
}
