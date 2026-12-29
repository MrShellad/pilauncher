import { Text, View } from "nsh";
import {
  Accordion,
  Button,
  CalloutBanner,
  Tag,
  TextField,
} from "nsh-oreui";
import { OreIcon } from "../../../components/OreIcon";
import {
  FocusableSegmentedControl,
  useFocusable,
  useTextFieldFocus,
} from "../../../focus";
import type { LayoutMetrics } from "../../../layout/breakpoints";
import { uiThemePalette } from "../../../layout/themePalette";
import { TYPO } from "../../../layout/typography";
import { pxBorder, rem } from "../../../layout/uiScale";
import { OnboardingStepLayout } from "../OnboardingStepLayout";
import type { OnboardingStore } from "../onboardingState";

export const NETWORK_STORAGE_SCOPE_ID = "onboarding.network_storage";

function mirrorModeLabel(mode: string): string {
  switch (mode) {
    case "auto_fallback":
      return "自动回退（BMCLAPI 优先）";
    case "bmclapi":
      return "BMCLAPI 镜像";
    case "custom":
      return "自定义镜像";
    default:
      return "官方源";
  }
}

/**
 * Step 3 (Network Mirror & Data Storage Root):
 * - Left pane: Scrollable live connectivity probe readout (`Mojang` / `BMCLAPI` / `Modrinth`) & active root summary.
 * - Right pane: Mirror selection, optional collapsible proxy settings, and desktop storage directory picker.
 */
export function NetworkStorageStep(props: {
  store: OnboardingStore;
  metrics: () => LayoutMetrics;
}) {
  const { store } = props;
  const pal = () => uiThemePalette();
  const compact = () => props.metrics().compactHeight;

  const usesCustomProxy = () => {
    const mode = store.settings().proxyMode;
    return mode === "http" || mode === "socks5";
  };

  const probeFocus = useFocusable(NETWORK_STORAGE_SCOPE_ID, "ob.net.probe", {
    isDisabled: () => store.probeLoading(),
    onActivate: () => void store.runConnectivityProbe(),
  });
  const applyRecommendedFocus = useFocusable(
    NETWORK_STORAGE_SCOPE_ID,
    "ob.net.apply_recommended",
    {
      isDisabled: () => !store.probeReport()?.recommendedMirror,
      onActivate: () => {
        const rec = store.probeReport()?.recommendedMirror;
        if (rec) store.setMirrorMode(rec);
      },
    },
  );
  const pickRootFocus = useFocusable(NETWORK_STORAGE_SCOPE_ID, "ob.net.pick_root", {
    isDisabled: () => store.changingDataRoot(),
    onActivate: () => void store.pickDataRoot(),
  });
  const resetRootFocus = useFocusable(NETWORK_STORAGE_SCOPE_ID, "ob.net.reset_root", {
    isDisabled: () => store.changingDataRoot(),
    onActivate: () => void store.resetDataRoot(),
  });
  const proxyHostFocus = useTextFieldFocus(NETWORK_STORAGE_SCOPE_ID, "ob.net.proxy_host", {
    isDisabled: () => !usesCustomProxy(),
  });
  const proxyPortFocus = useTextFieldFocus(NETWORK_STORAGE_SCOPE_ID, "ob.net.proxy_port", {
    isDisabled: () => !usesCustomProxy(),
  });
  const backFocus = useFocusable(NETWORK_STORAGE_SCOPE_ID, "ob.net.back", {
    onActivate: store.goBack,
  });
  const nextFocus = useFocusable(NETWORK_STORAGE_SCOPE_ID, "ob.net.next", {
    autoFocus: true,
    onActivate: store.goNext,
  });

  const summaryEntries = () => {
    const entries = store.probeReport()?.entries ?? [];
    return entries.filter((e) => e.category === "meta" || e.category === "cdn").slice(0, 5);
  };

  return (
    <OnboardingStepLayout
      compact={compact}
      leftWidthCompact="35%"
      leftWidthRegular="38%"
      leftScrollLabel="网络与存储概览列表"
      rightScrollable={true}
      rightScrollLabel="网络与目录配置项"
      leftHeader={
        <View class="flex-row items-center justify-between gap-2 w-full">
          <View class="flex-row items-center gap-2 flex-1 min-w-0">
            <OreIcon name="download" size={18} color="#FFA94D" />
            <Text class="truncate" style={{ ...TYPO.heading, color: pal().textPrimary }}>
              网络与存储概览
            </Text>
          </View>
          <Tag
            tone="info"
            label={mirrorModeLabel(store.settings().mirrorMode || "official")}
          />
        </View>
      }
      leftBody={
        <>
          <View
            style={{
              backgroundColor: pal().level1Bg,
              borderWidth: pxBorder(2),
              borderColor: pal().border,
              padding: compact() ? rem(0.9) : rem(1.1),
              flexDirection: "column",
              gap: rem(0.7),
            }}
          >
            <Text style={{ ...TYPO.bodyActive, color: pal().textPrimary }}>
              节点连通性检测
            </Text>
            {store.probeError() ? (
              <Text style={{ ...TYPO.caption, color: "#FF8B8B" }}>
                测速失败：{store.probeError()}
              </Text>
            ) : store.probeReport() ? (
              <View style={{ flexDirection: "column", gap: rem(0.5) }}>
                {summaryEntries().map((entry) => (
                  <View class="flex-row items-center justify-between gap-2 w-full">
                    <Text
                      class="truncate"
                      style={{ ...TYPO.caption, color: pal().textSecondary, flex: 1 }}
                    >
                      {entry.label}
                    </Text>
                    <Tag
                      tone={entry.reachable ? "primary" : "danger"}
                      label={entry.reachable ? `${entry.latencyMs} ms` : "不可达"}
                    />
                  </View>
                ))}
                {store.probeReport()?.recommendationReason ? (
                  <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
                    {store.probeReport()?.recommendationReason}
                  </Text>
                ) : null}
                {store.probeReport()?.recommendedMirror &&
                store.probeReport()?.recommendedMirror !== store.settings().mirrorMode ? (
                  <Button
                    {...applyRecommendedFocus}
                    variant="primary"
                    size="sm"
                    fullWidth={true}
                    onPress={() => {
                      const rec = store.probeReport()?.recommendedMirror;
                      if (rec) store.setMirrorMode(rec);
                    }}
                  >
                    一键切换推荐源（{mirrorModeLabel(store.probeReport()?.recommendedMirror ?? "")}）
                  </Button>
                ) : null}
              </View>
            ) : (
              <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
                点击右侧「测试下载源连通性」可实测 Mojang、BMCLAPI 与 Modrinth 节点延迟，或直接使用当前推荐策略。
              </Text>
            )}
          </View>

          <View
            style={{
              backgroundColor: pal().level1Bg,
              borderWidth: pxBorder(2),
              borderColor: pal().border,
              padding: compact() ? rem(0.9) : rem(1.1),
              flexDirection: "column",
              gap: rem(0.6),
            }}
          >
            <Text style={{ ...TYPO.bodyActive, color: pal().textPrimary }}>
              当前数据目录
            </Text>
            <View
              style={{
                width: "100%",
                backgroundColor: pal().level2Bg,
                borderWidth: pxBorder(2),
                borderColor: pal().border,
                paddingHorizontal: rem(0.9),
                paddingVertical: rem(0.6),
              }}
            >
              <Text style={{ ...TYPO.value, color: pal().textPrimary }}>
                {(store.storageSummary().configuredRoot ?? store.storageSummary().activeRoot) ||
                  "默认启动器数据目录"}
              </Text>
            </View>
            <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
              用于存放游戏共享资源池（assets / libraries）、托管 Java 与隔离实例目录。
            </Text>
          </View>
        </>
      }
      rightContent={
        <>
          {/* Mirror selector */}
          <View style={{ flexDirection: "column", gap: rem(0.6) }}>
            <View class="flex-row items-center justify-between gap-2">
              <Text style={{ ...TYPO.body, color: pal().textPrimary }}>
                下载源与镜像策略
              </Text>
              <Tag
                tone="primary"
                label={
                  store.effectiveLocale().toLowerCase().startsWith("zh")
                    ? "推荐自动回退"
                    : "推荐官方源"
                }
              />
            </View>
            <FocusableSegmentedControl
              scopeId={NETWORK_STORAGE_SCOPE_ID}
              groupId="ob.net.mirror"
              size={compact() ? "sm" : "md"}
              value={() => store.settings().mirrorMode || "official"}
              options={() => [
                { value: "auto_fallback", label: "自动回退" },
                { value: "official", label: "官方源" },
                { value: "bmclapi", label: "BMCLAPI" },
              ]}
              onChange={store.setMirrorMode}
            />
            <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
              自动回退会优先使用国内高速镜像，遇到异常或哈希不一致时自动回退至 Mojang 官方源并执行全量校验。
            </Text>
            <Button
              {...probeFocus}
              variant="secondary"
              size={compact() ? "sm" : "md"}
              fullWidth={true}
              isLoading={store.probeLoading()}
              onPress={() => void store.runConnectivityProbe()}
            >
              测试下载源连通性（DNS · 源 · CDN）
            </Button>
          </View>

          {/* Collapsible Proxy Section */}
          <Accordion title="需要配置 HTTP / SOCKS5 代理？（可选）" defaultExpanded={false}>
            <View style={{ flexDirection: "column", gap: rem(1.0), width: "100%", paddingTop: rem(0.6) }}>
              <FocusableSegmentedControl
                scopeId={NETWORK_STORAGE_SCOPE_ID}
                groupId="ob.net.proxy"
                size={compact() ? "sm" : "md"}
                value={() => store.settings().proxyMode || "system"}
                options={() => [
                  { value: "system", label: "跟随系统" },
                  { value: "direct", label: "直连" },
                  { value: "http", label: "HTTP" },
                  { value: "socks5", label: "SOCKS5" },
                ]}
                onChange={store.setProxyMode}
              />

              {usesCustomProxy() ? (
                <View class="flex-row items-center gap-3 w-full">
                  <View style={{ flex: 2 }}>
                    <TextField
                      {...proxyHostFocus}
                      label="代理主机"
                      value={store.proxyHostDraft()}
                      placeholder="127.0.0.1"
                      onChange={({ value }) => store.proxyHostDraft.set(value)}
                      onSubmit={store.commitProxyEndpoint}
                    />
                  </View>
                  <View style={{ flex: 1 }}>
                    <TextField
                      {...proxyPortFocus}
                      label="端口"
                      value={store.proxyPortDraft()}
                      placeholder="7890"
                      onChange={({ value }) => store.proxyPortDraft.set(value)}
                      onSubmit={store.commitProxyEndpoint}
                    />
                  </View>
                </View>
              ) : null}
            </View>
          </Accordion>

          {/* Desktop Storage Root Selection */}
          {!store.isAndroid ? (
            <View style={{ flexDirection: "column", gap: rem(0.7) }}>
              <Text style={{ ...TYPO.body, color: pal().textPrimary }}>
                启动器数据存储位置
              </Text>
              <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
                在首次下载游戏前确认数据盘符可避免后续迁移大体积资源池；如无特殊需求保持默认即可。
              </Text>
              <View class="flex-row items-center gap-3 w-full">
                <View style={{ flex: 1 }}>
                  <Button
                    {...pickRootFocus}
                    variant="secondary"
                    size="md"
                    fullWidth={true}
                    isLoading={store.changingDataRoot()}
                    onPress={() => void store.pickDataRoot()}
                  >
                    更改数据目录
                  </Button>
                </View>
                {store.storageSummary().configuredRoot ||
                store.storageSummary().restartRequired ? (
                  <View style={{ flex: 1 }}>
                    <Button
                      {...resetRootFocus}
                      variant="neutral"
                      size="md"
                      fullWidth={true}
                      isDisabled={store.changingDataRoot()}
                      onPress={() => void store.resetDataRoot()}
                    >
                      恢复默认目录
                    </Button>
                  </View>
                ) : null}
              </View>

              {store.storageSummary().restartRequired || store.dataRootNotice() ? (
                <CalloutBanner
                  tone={store.storageSummary().restartRequired ? "warning" : "info"}
                  title={
                    store.storageSummary().restartRequired
                      ? "新数据目录将在重启后生效"
                      : "存储目录已更新"
                  }
                  description={
                    store.dataRootNotice() ??
                    "您已指定新的数据目录，重启启动器后所有下载与实例都将写入新路径。"
                  }
                />
              ) : null}
            </View>
          ) : null}
        </>
      }
      footer={
        <>
          <Button
            {...backFocus}
            variant="secondary"
            size={compact() ? "sm" : "md"}
            minWidth={compact() ? undefined : 130}
            onPress={store.goBack}
          >
            上一步
          </Button>

          <Button
            {...nextFocus}
            variant="primary"
            size={compact() ? "sm" : "md"}
            minWidth={compact() ? undefined : 200}
            onPress={store.goNext}
          >
            下一步：微软账号
          </Button>
        </>
      }
    />
  );
}
