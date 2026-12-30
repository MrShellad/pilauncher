import { View } from "nsh";
import { Button, Switch } from "nsh-oreui";
import {
  FocusableSegmentedControl,
  FocusableSelect,
  useFocusable,
  useSwitchFocus,
} from "../../focus";
import { t } from "../../i18n";
import {
  SettingsGroupHeader,
  SettingsLinkedGroup,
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
      <SettingsGroupHeader first={true} title={t("settings.general.group_lang_startup")} />
      <SettingsRow title={t("settings.general.language_title")}>
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.general.locale"
          value={store.locale}
          options={() => [
            { value: "system", label: t("common.system"), focusId: "settings.general.locale.system" },
            { value: "zh-CN", label: "简体中文", focusId: "settings.general.locale.zh_cn" },
            { value: "en", label: "English", focusId: "settings.general.locale.en" },
          ]}
          onChange={(value) => store.setGeneralLocale(value)}
        />
      </SettingsRow>

      <SettingsRow title={t("settings.general.default_page_title")}>
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.general.default_page"
          value={store.defaultPage}
          options={() => [
            { value: "home", label: t("settings.general.default_page_home") },
            { value: "instances", label: t("settings.general.default_page_instances") },
          ]}
          onChange={(value) => store.setGeneralDefaultPage(value)}
        />
      </SettingsRow>

      {!store.isAndroid ? (
        <SettingsRow title={t("settings.general.after_launch_title")}>
          <FocusableSegmentedControl
            scopeId={SETTINGS_SCOPE_ID}
            groupId="settings.general.after_launch"
            value={store.afterLaunchAction}
            options={() => [
              { value: "keep_open", label: t("settings.general.after_launch_keep_open") },
              { value: "minimize", label: t("settings.general.after_launch_minimize") },
              { value: "hide_until_exit", label: t("settings.general.after_launch_hide") },
            ]}
            onChange={(value) => store.setGeneralAfterLaunchAction(value)}
          />
        </SettingsRow>
      ) : null}

      <SettingsGroupHeader title={t("settings.general.group_versions")} />
      <SettingsRow
        title={t("settings.general.show_snapshots_title")}
        trailing={
          <Switch
            {...showSnapshotsFocus}
            checked={store.showSnapshots()}
            accessibilityLabel={t("settings.general.show_snapshots_a11y")}
            onChange={({ checked }) => store.setGeneralShowSnapshots(checked)}
          />
        }
      />

      <SettingsRow
        title={t("settings.general.show_old_versions_title")}
        trailing={
          <Switch
            {...showOldVersionsFocus}
            checked={store.showOldVersions()}
            accessibilityLabel={t("settings.general.show_old_versions_a11y")}
            onChange={({ checked }) => store.setGeneralShowOldVersions(checked)}
          />
        }
      />

      <SettingsGroupHeader title={t("settings.general.group_feedback")} />
      <SettingsRow
        title={t("settings.general.open_log_title")}
        trailing={
          <Switch
            {...openLogOnLaunchFocus}
            checked={store.openLogOnLaunch()}
            accessibilityLabel={t("settings.general.open_log_title")}
            onChange={({ checked }) => store.setGeneralOpenLogOnLaunch(checked)}
          />
        }
      />

      <SettingsRow
        title={t("settings.general.open_crash_title")}
        trailing={
          <Switch
            {...openCrashReportFocus}
            checked={store.openCrashReportOnCrash()}
            accessibilityLabel={t("settings.general.open_crash_title")}
            onChange={({ checked }) => store.setGeneralOpenCrashReportOnCrash(checked)}
          />
        }
      />

      <SettingsGroupHeader title={t("settings.general.group_accessibility")} />
      <SettingsRow
        title={t("settings.general.high_contrast_title")}
        trailing={
          <Switch
            {...highContrastFocus}
            checked={store.highContrast()}
            accessibilityLabel={t("settings.general.high_contrast_title")}
            onChange={({ checked }) => store.setAppearanceHighContrast(checked)}
          />
        }
      />

      <SettingsRow
        title={t("settings.general.reduced_motion_title")}
        trailing={
          <Switch
            {...reducedMotionFocus}
            checked={store.reducedMotion()}
            accessibilityLabel={t("settings.general.reduced_motion_a11y")}
            onChange={({ checked }) => store.setAppearanceReducedMotion(checked)}
          />
        }
      />

      {store.hasRestartOnboarding ? (
        <View style={{ flexDirection: "column", width: "100%" }}>
          <SettingsGroupHeader title={t("settings.general.group_onboarding")} />
          <SettingsRow>
            <Button
              {...restartOnboardingFocus}
              variant="secondary"
              size="md"
              fullWidth={true}
              onPress={store.restartOnboarding}
            >
              {t("settings.general.restart_onboarding")}
            </Button>
          </SettingsRow>
        </View>
      ) : null}
    </View>
  );
}
