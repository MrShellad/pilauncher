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
      "已切换活跃账号",
      `当前使用账号已切换为 ${acc.username}。`,
      "success",
    );
  };
  const handleLogout = () => {
    store.onLogoutAccount(acc.id);
    store.showToast(
      "已注销登录",
      `已移除账号 ${acc.username} 及其本地加密凭据。`,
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
      accessibilityLabel={`设置页账号项 ${acc.username}`}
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
                正版玩家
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
                离线玩家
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
            accessibilityLabel={`设置页切换到 ${acc.username}`}
            onPress={handleSelect}
          >
            切换到
          </Button>
        ) : null}
        <Button
          {...logoutFocus}
          variant="danger"
          size="md"
          minWidth={100}
          accessibilityLabel={`注销登录 ${acc.username}`}
          onPress={handleLogout}
        >
          注销登录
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
    if (os === "windows") return "Windows 凭据管理器";
    if (os === "macos") return "macOS 钥匙串";
    if (os === "android") return "Android Keystore";
    return "Linux Secret Service";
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
      <SettingsGroupHeader first={true} title="微软正版账号" />

      <SettingsRow title={`已登录账号管理 (${store.accounts().length})`}>
        {store.accounts().length === 0 ? (
          <View class="flex-col gap-3 w-full">
            <Text style={TYPO.meta}>当前尚未登录任何账号，点击下方按钮扫码或使用一次性验证码完成微软正版登录。</Text>
            <Button
              {...loginMicrosoftFocus}
              variant="gold"
              size="md"
              fullWidth={true}
              prefix={<OreIcon name="badge-check" size={scaled(16)} color="#1E1E1F" />}
              onPress={store.onOpenLogin}
            >
              登录微软正版账号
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
              添加微软正版账号
            </Button>
          </View>
        )}
      </SettingsRow>

      <SettingsGroupHeader title="凭据安全与续期" />
      <SettingsRow
        title="启动游戏前自动静默续期"
        trailing={
          <Switch
            {...autoRefreshFocus}
            checked={store.autoRefreshToken()}
            accessibilityLabel="启动游戏前自动静默续期"
            onChange={({ checked }) => store.autoRefreshToken.set(checked)}
          />
        }
      />

      <SettingsRow>
        <DescriptionList bordered={false}>
          <StatItem label="敏感令牌保管方式" value={storageBackendLabel()} />
          <StatItem label="日志与诊断脱敏" value="强制开启" striped={true} />
        </DescriptionList>
      </SettingsRow>

      <SettingsRow title="清理已缓存的认证令牌">
        <Button
          {...clearTokensFocus}
          variant="danger"
          size="md"
          fullWidth={true}
          onPress={() => store.clearTokensDialogOpen.set(true)}
        >
          清理缓存的认证令牌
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
      <SettingsGroupHeader first={true} title="日志与排错策略" />
      <SettingsRow title="启动器日志级别">
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.diag.log_level"
          value={store.logLevel}
          options={() => [
            { value: "info", label: "标准（Info）" },
            { value: "debug", label: "详细（Debug）" },
          ]}
          onChange={store.setDiagnosticsLogLevel}
        />
      </SettingsRow>

      <SettingsRow title="历史日志保留天数">
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.diag.retention"
          value={store.logRetentionDays}
          options={() => [
            { value: "3", label: "3 天" },
            { value: "7", label: "7 天" },
            { value: "30", label: "30 天" },
          ]}
          onChange={store.setDiagnosticsLogRetentionDays}
        />
      </SettingsRow>

      <SettingsRow title="实时日志查看器">
        <Button
          {...liveLogsFocus}
          variant="secondary"
          size="md"
          fullWidth={true}
          onPress={() => store.liveLogsDialogOpen.set(true)}
        >
          查看实时启动器日志
        </Button>
      </SettingsRow>

      <SettingsGroupHeader title="脱敏诊断报告" />
      {/* Parent action on Level 0 (#48494A) */}
      <SettingsRow>
        <Button
          {...generateReportFocus}
          variant="secondary"
          size="md"
          fullWidth={true}
          onPress={store.generateDiagnosticReport}
        >
          生成脱敏诊断报告
        </Button>
      </SettingsRow>

      {/* Linked report preview & export controls on Level 1 recessed surface (#313233) */}
      {store.reportPreview().length > 0 ? (
        <SettingsLinkedGroup level={1}>
          <SettingsRow>
            <View
              accessibilityLabel="脱敏诊断报告预览"
              style={{
                width: "100%",
                backgroundColor: "#242425",
                borderWidth: 2,
                borderColor: "#1E1E1F",
                paddingHorizontal: 12,
                paddingVertical: 10,
              }}
            >
              <ScrollArea maxHeight={220} accessibilityLabel="诊断报告预览滚动区">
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
                  复制到剪贴板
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
                  导出诊断文件
                </Button>
              </View>
            </View>
          </SettingsRow>
        </SettingsLinkedGroup>
      ) : null}

      <SettingsGroupHeader
        title="运行环境与关于"
        trailing={<Tag tone="primary" label="Alpha" />}
      />
      <SettingsRow>
        <DescriptionList bordered={false}>
          <StatItem label="启动器版本" value={store.platformInfo.version} />
          <StatItem
            label="平台 / 架构"
            value={`${store.platformInfo.os} / ${store.platformInfo.arch}`}
            striped={true}
          />
          <StatItem
            label="掌机环境检测"
            value={store.platformInfo.isSteamDeck ? "SteamOS / Steam Deck" : "标准宿主环境"}
          />
          <StatItem
            label="设置持久化方式"
            value="settings.json（内存缓存）"
            striped={true}
          />
          <StatItem label="开源许可证" value="GNU GPL v3.0-only" />
          <StatItem
            label="用户协议与隐私政策"
            value={
              store.settings().legalAcceptedVersion > 0
                ? `已确认 v${store.settings().legalAcceptedVersion}（${formatConsentDate(store.settings().legalAcceptedAtMs)}）`
                : "尚未确认"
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
          查看用户协议与隐私政策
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
          查看第三方开源许可声明（THIRD_PARTY_NOTICES）
        </Button>
      </SettingsRow>

      <SettingsGroupHeader title="开发者模式（Alpha）" />
      {/* Parent developer mode toggle on Level 0 (#48494A) */}
      <SettingsRow
        title="启用开发者模式"
        trailing={
          <Switch
            {...devModeFocus}
            checked={store.developerMode()}
            accessibilityLabel="启用开发者模式"
            onChange={({ checked }) => store.setDiagnosticsDeveloperMode(checked)}
          />
        }
      />

      {/* Linked Alpha dev tools on Level 1 recessed surface (#313233) */}
      {store.developerMode() ? (
        <SettingsLinkedGroup level={1}>
          <SettingsRow title="Alpha 开发工具">
            <Button
              {...resetAllFocus}
              variant="danger"
              size="md"
              fullWidth={true}
              isLoading={store.isResettingAll()}
              onPress={() => store.resetAllDialogOpen.set(true)}
            >
              恢复默认设置并重载配置
            </Button>
          </SettingsRow>
        </SettingsLinkedGroup>
      ) : null}
    </View>
  );
}
