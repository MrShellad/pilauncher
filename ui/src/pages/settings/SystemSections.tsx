import { Text, View } from "nsh";
import {
  Button,
  DescriptionList,
  ScrollArea,
  StatItem,
  Switch,
  Tag,
} from "nsh-oreui";
import type { AccountDto } from "ore/launcher";
import { OreIcon } from "../../components/OreIcon";
import { formatConsentDate } from "../../data/legalDocuments";
import {
  FocusableSegmentedControl,
  useFocusable,
  useSwitchFocus,
} from "../../focus";
import { t } from "../../i18n";
import { pixelFontFamily } from "../../layout/pixelFont";
import { TYPO } from "../../layout/typography";
import { pxBorder, scaled } from "../../layout/uiScale";
import {
  SettingsGroupHeader,
  SettingsLinkedGroup,
  SettingsRow,
} from "./SettingsPrimitives";
import type { SettingsUiStore } from "./settingsState";

const SETTINGS_SCOPE_ID = "settings";

function SettingsAccountRow(props: { acc: AccountDto; store: SettingsUiStore }) {
  const { acc, store } = props;
  const isOfficial = acc.provider === "microsoft";

  const handleSelect = () => {
    store.onSelectAccount(acc.id);
    store.showToast(
      t("settings.account.switched_title"),
      t("settings.account.switched_desc", { name: acc.username }),
      "success",
    );
  };
  const handleLogout = () => {
    store.onLogoutAccount(acc.id);
    store.showToast(
      t("settings.account.logged_out_title"),
      t("settings.account.logged_out_desc", { name: acc.username }),
      "info",
    );
  };

  const selectFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    `settings.account.select.${acc.id}`,
    {
      isDisabled: () => acc.isActive,
      onActivate: handleSelect,
    },
  );
  const logoutFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    `settings.account.logout.${acc.id}`,
    { onActivate: handleLogout },
  );

  return (
    <View
      accessibilityLabel={t("settings.account.row_a11y", { name: acc.username })}
      style={{
        width: "100%",
        backgroundColor: "#313233",
        borderWidth: pxBorder(acc.isActive ? 3 : 2),
        borderColor: acc.isActive ? "#6CC349" : "#1E1E1F",
        paddingHorizontal: scaled(12),
        paddingVertical: scaled(10),
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        gap: scaled(12),
      }}
    >
      <View class="flex-col gap-1 flex-1 min-w-0">
        <View class="flex-row items-center gap-2 flex-wrap">
          <Text
            class="truncate"
            style={{
              fontFamily: pixelFontFamily(),
              fontSize: scaled(18),
              lineHeight: scaled(22),
              fontWeight: "400",
              color: "#FFFFFF",
            }}
          >
            {acc.username}
          </Text>
          {isOfficial ? (
            <View
              style={{
                flexDirection: "row",
                alignItems: "center",
                gap: scaled(5),
                backgroundColor: "#FFD953",
                borderWidth: pxBorder(2),
                borderColor: "#3A2907",
                paddingHorizontal: scaled(8),
                paddingVertical: scaled(2),
              }}
            >
              <OreIcon
                name="badge-check"
                size={scaled(14)}
                color="#1E1E1F"
                strokeWidth={2.2}
              />
              <Text
                style={{
                  fontSize: scaled(13),
                  lineHeight: scaled(17),
                  fontWeight: "400",
                  color: "#1E1E1F",
                }}
              >
                {t("accounts.official_badge")}
              </Text>
            </View>
          ) : (
            <View
              style={{
                flexDirection: "row",
                alignItems: "center",
                backgroundColor: "#0E0F10",
                borderWidth: pxBorder(2),
                borderColor: "#58585A",
                paddingHorizontal: scaled(8),
                paddingVertical: scaled(2),
              }}
            >
              <Text
                style={{
                  fontSize: scaled(13),
                  lineHeight: scaled(17),
                  fontWeight: "400",
                  color: "#FFFFFF",
                }}
              >
                {t("accounts.offline_badge")}
              </Text>
            </View>
          )}
        </View>
        <Text class="truncate" style={TYPO.caption}>
          {acc.mcUuid}
        </Text>
      </View>

      <View
        style={{
          flexDirection: "row",
          alignItems: "center",
          gap: scaled(8),
          flexShrink: 0,
        }}
      >
        {!acc.isActive ? (
          <Button
            {...selectFocus}
            variant="primary"
            size="md"
            minWidth={84}
            accessibilityLabel={t("settings.account.switch_to_a11y", {
              name: acc.username,
            })}
            onPress={handleSelect}
          >
            {t("accounts.switch_to")}
          </Button>
        ) : null}
        <Button
          {...logoutFocus}
          variant="danger"
          size="md"
          minWidth={100}
          accessibilityLabel={t("settings.account.logout_a11y", {
            name: acc.username,
          })}
          onPress={handleLogout}
        >
          {t("settings.account.logout_btn")}
        </Button>
      </View>
    </View>
  );
}

/** 8. 账号与安全 */
export function AccountSection(props: { store: SettingsUiStore }) {
  const { store } = props;
  const storageBackendLabel = () => {
    const os = store.platformInfo.os.toLowerCase();
    if (os === "windows") return t("settings.account.vault_windows");
    if (os === "macos") return t("settings.account.vault_macos");
    if (os === "android") return t("settings.account.vault_android");
    return t("settings.account.vault_linux");
  };

  const loginMicrosoftFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.account.login_microsoft",
    { onActivate: store.onOpenLogin },
  );
  const autoRefreshFocus = useSwitchFocus(
    SETTINGS_SCOPE_ID,
    "settings.account.auto_refresh",
    { onToggle: () => store.autoRefreshToken.set(!store.autoRefreshToken()) },
  );
  const clearTokensFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.account.clear_tokens",
    { onActivate: () => store.clearTokensDialogOpen.set(true) },
  );

  return (
    <View style={{ flexDirection: "column", width: "100%" }}>
      <SettingsGroupHeader first={true} title={t("settings.account.group_microsoft")} />

      <SettingsRow
        title={t("settings.account.manage_accounts_title", {
          count: store.accounts().length,
        })}
      >
        {store.accounts().length === 0 ? (
          <View class="flex-col gap-3 w-full">
            <Text style={TYPO.meta}>{t("settings.account.empty_desc")}</Text>
            <Button
              {...loginMicrosoftFocus}
              variant="gold"
              size="md"
              fullWidth={true}
              prefix={<OreIcon name="badge-check" size={scaled(16)} color="#1E1E1F" />}
              onPress={store.onOpenLogin}
            >
              {t("accounts.sign_in_microsoft")}
            </Button>
          </View>
        ) : (
          <View class="flex-col gap-3 w-full">
            {store.accounts().map((acc) => (
              <SettingsAccountRow acc={acc} store={store} />
            ))}

            <Button
              {...loginMicrosoftFocus}
              variant="gold"
              size="md"
              fullWidth={true}
              prefix={<OreIcon name="badge-check" size={scaled(16)} color="#1E1E1F" />}
              onPress={store.onOpenLogin}
            >
              {t("settings.account.add_microsoft_account")}
            </Button>
          </View>
        )}
      </SettingsRow>

      <SettingsGroupHeader title={t("settings.account.group_security")} />
      <SettingsRow
        title={t("settings.account.auto_refresh_title")}
        trailing={
          <Switch
            {...autoRefreshFocus}
            checked={store.autoRefreshToken()}
            accessibilityLabel={t("settings.account.auto_refresh_title")}
            onChange={({ checked }) => store.autoRefreshToken.set(checked)}
          />
        }
      />

      <SettingsRow>
        <DescriptionList bordered={false}>
          <StatItem label={t("settings.account.stat_vault")} value={storageBackendLabel()} />
          <StatItem
            label={t("settings.account.stat_redaction")}
            value={t("settings.account.stat_redaction_value")}
            striped={true}
          />
        </DescriptionList>
      </SettingsRow>

      <SettingsRow title={t("settings.account.clear_tokens_title")}>
        <Button
          {...clearTokensFocus}
          variant="danger"
          size="md"
          fullWidth={true}
          onPress={() => store.clearTokensDialogOpen.set(true)}
        >
          {t("settings.account.clear_tokens_btn")}
        </Button>
      </SettingsRow>
    </View>
  );
}

/** 9. 诊断与关于 */
export function DiagnosticsSection(props: { store: SettingsUiStore }) {
  const { store } = props;

  const liveLogsFocus = useFocusable(SETTINGS_SCOPE_ID, "settings.diag.live_logs", {
    onActivate: () => store.liveLogsDialogOpen.set(true),
  });
  const generateReportFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.diag.generate_report",
    { onActivate: store.generateDiagnosticReport },
  );
  const copyReportFocus = useFocusable(SETTINGS_SCOPE_ID, "settings.diag.copy_report", {
    isDisabled: () => store.reportPreview().length === 0,
    onActivate: () => void store.copyDiagnosticReport(),
  });
  const exportReportFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.diag.export_report",
    {
      isDisabled: () => store.reportPreview().length === 0 || store.isExportingReport(),
      onActivate: () => void store.exportDiagnosticReport(),
    },
  );
  const noticesFocus = useFocusable(SETTINGS_SCOPE_ID, "settings.diag.notices", {
    onActivate: store.openThirdPartyNotices,
  });
  const legalFocus = useFocusable(SETTINGS_SCOPE_ID, "settings.diag.legal", {
    onActivate: store.openLegalDialog,
  });
  const devModeFocus = useSwitchFocus(SETTINGS_SCOPE_ID, "settings.diag.dev_mode", {
    onToggle: () => store.setDiagnosticsDeveloperMode(!store.developerMode()),
  });
  const resetAllFocus = useFocusable(SETTINGS_SCOPE_ID, "settings.diag.reset_all", {
    isDisabled: () => !store.developerMode() || store.isResettingAll(),
    onActivate: () => store.resetAllDialogOpen.set(true),
  });

  return (
    <View style={{ flexDirection: "column", width: "100%" }}>
      <SettingsGroupHeader first={true} title={t("settings.diagnostics.group_logs")} />
      <SettingsRow title={t("settings.diagnostics.log_level_title")}>
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.diag.log_level"
          value={store.logLevel}
          options={() => [
            { value: "info", label: t("settings.diagnostics.log_level_info") },
            { value: "debug", label: t("settings.diagnostics.log_level_debug") },
          ]}
          onChange={store.setDiagnosticsLogLevel}
        />
      </SettingsRow>

      <SettingsRow title={t("settings.diagnostics.retention_title")}>
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.diag.retention"
          value={store.logRetentionDays}
          options={() => [
            { value: "3", label: t("settings.diagnostics.retention_days", { days: 3 }) },
            { value: "7", label: t("settings.diagnostics.retention_days", { days: 7 }) },
            { value: "30", label: t("settings.diagnostics.retention_days", { days: 30 }) },
          ]}
          onChange={store.setDiagnosticsLogRetentionDays}
        />
      </SettingsRow>

      <SettingsRow title={t("settings.diagnostics.live_logs_title")}>
        <Button
          {...liveLogsFocus}
          variant="secondary"
          size="md"
          fullWidth={true}
          onPress={() => store.liveLogsDialogOpen.set(true)}
        >
          {t("settings.diagnostics.open_live_logs")}
        </Button>
      </SettingsRow>

      <SettingsGroupHeader title={t("settings.diagnostics.group_report")} />
      {/* Parent action on Level 0 (#48494A) */}
      <SettingsRow>
        <Button
          {...generateReportFocus}
          variant="secondary"
          size="md"
          fullWidth={true}
          onPress={store.generateDiagnosticReport}
        >
          {t("settings.diagnostics.generate_report")}
        </Button>
      </SettingsRow>

      {/* Linked report preview & export controls on Level 1 recessed surface (#313233) */}
      {store.reportPreview().length > 0 ? (
        <SettingsLinkedGroup level={1}>
          <SettingsRow>
            <View
              accessibilityLabel={t("settings.diagnostics.preview_a11y")}
              style={{
                width: "100%",
                backgroundColor: "#242425",
                borderWidth: 2,
                borderColor: "#1E1E1F",
                paddingHorizontal: 12,
                paddingVertical: 10,
              }}
            >
              <ScrollArea
                maxHeight={220}
                accessibilityLabel={t("settings.diagnostics.preview_scroll_a11y")}
              >
                <Text style={TYPO.caption}>{store.reportPreview()}</Text>
              </ScrollArea>
            </View>
            <View class="flex-row items-center gap-3 w-full">
              <View style={{ flex: 1 }}>
                <Button
                  {...copyReportFocus}
                  variant="neutral"
                  size="md"
                  fullWidth={true}
                  onPress={() => void store.copyDiagnosticReport()}
                >
                  {t("settings.diagnostics.copy_clipboard")}
                </Button>
              </View>
              <View style={{ flex: 1 }}>
                <Button
                  {...exportReportFocus}
                  variant="primary"
                  size="md"
                  fullWidth={true}
                  isLoading={store.isExportingReport()}
                  onPress={() => void store.exportDiagnosticReport()}
                >
                  {t("settings.diagnostics.export_file")}
                </Button>
              </View>
            </View>
          </SettingsRow>
        </SettingsLinkedGroup>
      ) : null}

      <SettingsGroupHeader
        title={t("settings.diagnostics.group_about")}
        trailing={<Tag tone="primary" label="Alpha" />}
      />
      <SettingsRow>
        <DescriptionList bordered={false}>
          <StatItem
            label={t("settings.diagnostics.stat_version")}
            value={store.platformInfo.version}
          />
          <StatItem
            label={t("settings.diagnostics.stat_platform")}
            value={`${store.platformInfo.os} / ${store.platformInfo.arch}`}
            striped={true}
          />
          <StatItem
            label={t("settings.diagnostics.stat_handheld")}
            value={
              store.platformInfo.isSteamDeck
                ? t("settings.diagnostics.handheld_steam_deck")
                : t("settings.diagnostics.handheld_standard")
            }
          />
          <StatItem
            label={t("settings.diagnostics.stat_persistence")}
            value={t("settings.storage.stat_config_value")}
            striped={true}
          />
          <StatItem
            label={t("settings.diagnostics.stat_license")}
            value="GNU GPL v3.0-only"
          />
          <StatItem
            label={t("settings.diagnostics.stat_legal")}
            value={
              store.settings().legalAcceptedVersion > 0
                ? t("settings.diagnostics.legal_accepted_value", {
                    version: store.settings().legalAcceptedVersion,
                    date: formatConsentDate(store.settings().legalAcceptedAtMs),
                  })
                : t("settings.diagnostics.legal_unaccepted")
            }
            striped={true}
          />
        </DescriptionList>
      </SettingsRow>

      <SettingsRow>
        <Button
          {...legalFocus}
          variant="secondary"
          size="md"
          fullWidth={true}
          onPress={store.openLegalDialog}
        >
          {t("settings.diagnostics.view_legal")}
        </Button>
      </SettingsRow>

      <SettingsRow>
        <Button
          {...noticesFocus}
          variant="secondary"
          size="md"
          fullWidth={true}
          onPress={store.openThirdPartyNotices}
        >
          {t("settings.diagnostics.view_notices")}
        </Button>
      </SettingsRow>

      <SettingsGroupHeader title={t("settings.diagnostics.group_dev_mode")} />
      {/* Parent developer mode toggle on Level 0 (#48494A) */}
      <SettingsRow
        title={t("settings.diagnostics.enable_dev_mode")}
        trailing={
          <Switch
            {...devModeFocus}
            checked={store.developerMode()}
            accessibilityLabel={t("settings.diagnostics.enable_dev_mode")}
            onChange={({ checked }) => store.setDiagnosticsDeveloperMode(checked)}
          />
        }
      />

      {/* Linked Alpha dev tools on Level 1 recessed surface (#313233) */}
      {store.developerMode() ? (
        <SettingsLinkedGroup level={1}>
          <SettingsRow title={t("settings.diagnostics.dev_tools_title")}>
            <Button
              {...resetAllFocus}
              variant="danger"
              size="md"
              fullWidth={true}
              isLoading={store.isResettingAll()}
              onPress={() => store.resetAllDialogOpen.set(true)}
            >
              {t("settings.diagnostics.reset_all_btn")}
            </Button>
          </SettingsRow>
        </SettingsLinkedGroup>
      ) : null}
    </View>
  );
}
