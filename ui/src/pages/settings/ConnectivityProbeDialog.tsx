import { Text, View } from "nsh";
import {
  Button,
  Dialog,
  ScrollArea,
  Spinner,
  Tag,
  type TagTone,
} from "nsh-oreui";
import type { ConnectivityProbeEntryDto } from "ore/launcher";
import { FocusableSegmentedControl, useFocusScope, useFocusable } from "../../focus";
import { TYPO } from "../../layout/typography";
import type { ConnectivityFilterTab, SettingsUiStore } from "./settingsState";

const PROBE_SCOPE_ID = "dialog.connectivity_probe";

function categoryLabel(cat: string): string {
  if (cat === "dns") return "DNS";
  if (cat === "meta") return "下载源";
  if (cat === "cdn") return "CDN";
  if (cat === "proxy") return "代理";
  return cat;
}

function categoryTone(cat: string): TagTone {
  if (cat === "dns") return "info";
  if (cat === "cdn") return "realms";
  if (cat === "proxy") return "warning";
  return "neutral";
}

function latencyTone(entry: ConnectivityProbeEntryDto): TagTone {
  if (!entry.reachable) return "danger";
  if (entry.latencyMs <= 150) return "primary";
  if (entry.latencyMs <= 400) return "info";
  return "warning";
}

function mirrorModeLabel(mode: string): string {
  if (mode === "bmclapi") return "BMCLAPI";
  if (mode === "auto_fallback") return "自动回退";
  if (mode === "custom") return "自定义镜像";
  return "官方源";
}

function proxyModeLabel(mode: string): string {
  if (mode === "direct") return "直连";
  if (mode === "http") return "HTTP 代理";
  if (mode === "socks5") return "SOCKS5 代理";
  return "跟随系统";
}

function buildEntryDetails(entry: ConnectivityProbeEntryDto): string {
  const parts: string[] = [entry.host];
  if (entry.resolvedIp) {
    parts.push(`IP ${entry.resolvedIp}`);
  }
  if (entry.category !== "dns" && entry.dnsMs != null) {
    parts.push(`DNS ${entry.dnsMs}ms`);
  }
  if (entry.cdnEdge) {
    parts.push(entry.cdnEdge);
  }
  if (entry.statusCode != null) {
    parts.push(`HTTP ${entry.statusCode}`);
  }
  return parts.join(" · ");
}

function ConnectivityEntryRow(props: {
  entry: ConnectivityProbeEntryDto;
  store: SettingsUiStore;
}) {
  const { entry, store } = props;
  const isSingleTesting = () => store.probingTargetId() === entry.id;
  const isDisabled = () => store.isProbingNetwork() && !isSingleTesting();

  const retestFocus = useFocusable(PROBE_SCOPE_ID, `probe.entry.${entry.id}`, {
    isDisabled,
    onActivate: () => void store.probeDownloadConnectivity("all", entry.id),
  });

  return (
    <View
      style={{
        width: "100%",
        backgroundColor: "#313233",
        borderWidth: 2,
        borderColor: "#1E1E1F",
        paddingHorizontal: 14,
        paddingVertical: 10,
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 12,
      }}
    >
      <View style={{ flex: 1, minWidth: 0, flexDirection: "column", gap: 4 }}>
        <View class="flex-row items-center gap-2">
          <Tag tone={categoryTone(entry.category)} label={categoryLabel(entry.category)} />
          <Text style={TYPO.body}>{entry.label}</Text>
        </View>
        <Text style={TYPO.caption}>{buildEntryDetails(entry)}</Text>
        {entry.error ? (
          <Text style={{ ...TYPO.caption, color: "#FF8A80" }}>{entry.error}</Text>
        ) : null}
      </View>

      <View class="flex-row items-center gap-2 shrink-0">
        <Tag
          tone={latencyTone(entry)}
          label={entry.reachable ? `${entry.latencyMs} ms` : "不可达"}
        />
        <Button
          {...retestFocus}
          variant="neutral"
          size="sm"
          isLoading={isSingleTesting()}
          isDisabled={isDisabled()}
          accessibilityLabel={`重新测试 ${entry.label}`}
          onPress={() => {
            void store.probeDownloadConnectivity("all", entry.id);
          }}
        >
          单测
        </Button>
      </View>
    </View>
  );
}

/**
 * Interactive Bedrock OreUI Network Connectivity Diagnostic modal:
 * - Concurrent probes across DNS resolution, Proxy TCP channel, Official/Mirror sources, and CDN edges
 * - Category filter tabs (`全部` / `DNS 解析` / `下载源` / `CDN 节点`)
 * - Individual single-node re-testing & scoped category re-testing
 * - Smart mirror recommendation with one-click apply + instant re-probe
 */
export function ConnectivityProbeDialog(props: { store: SettingsUiStore }) {
  const { store } = props;
  const closeDialog = () => store.connectivityDialogOpen.set(false);

  useFocusScope(
    {
      id: PROBE_SCOPE_ID,
      trap: true,
      defaultFocusId: "probe.filter.all",
      onBack: closeDialog,
      legend: () => [
        { action: "confirm", label: "确认" },
        { action: "back", label: "关闭探测" },
      ],
    },
    () => store.connectivityDialogOpen(),
  );

  const report = () => store.connectivityReport();
  const activeTab = () => store.connectivityFilter();

  const visibleEntries = (): ConnectivityProbeEntryDto[] => {
    const entries = report()?.entries ?? [];
    const tab = activeTab();
    if (tab === "all") return entries;
    return entries.filter((e) => e.category === tab);
  };

  const okCount = () => (report()?.entries ?? []).filter((e) => e.reachable).length;
  const totalCount = () => (report()?.entries ?? []).length;

  const canApplyRecommendation = () => {
    const rec = report()?.recommendedMirror;
    return Boolean(rec && rec.length > 0 && rec !== store.mirrorSource());
  };

  const tabActionLabel = () => {
    const tab = activeTab();
    if (tab === "dns") return "仅重测 DNS";
    if (tab === "meta") return "仅重测下载源";
    if (tab === "cdn") return "仅重测 CDN";
    return "重新测试全部";
  };

  const applyRecFocus = useFocusable(PROBE_SCOPE_ID, "probe.apply_recommendation", {
    isDisabled: () => store.isProbingNetwork() || !canApplyRecommendation(),
    onActivate: () => {
      const rec = report()?.recommendedMirror;
      if (rec) store.applyRecommendedMirrorAndReprobe(rec);
    },
  });
  const retestScopedFocus = useFocusable(PROBE_SCOPE_ID, "probe.retest_scoped", {
    isDisabled: () => store.isProbingNetwork() || activeTab() === "all",
    onActivate: () => void store.probeDownloadConnectivity(activeTab(), null),
  });
  const retestAllFocus = useFocusable(PROBE_SCOPE_ID, "probe.retest_all", {
    isDisabled: () => store.isProbingNetwork(),
    onActivate: () => void store.probeDownloadConnectivity("all", null),
  });
  const closeFocus = useFocusable(PROBE_SCOPE_ID, "probe.close", {
    onActivate: closeDialog,
  });

  return (
    <Dialog
      open={store.connectivityDialogOpen()}
      title="下载连通性诊断"
      footerLayout="stacked"
      maxWidth={700}
      onOpenChange={({ open }) => {
        if (!open) closeDialog();
      }}
      footer={
        <View class="flex-col gap-2 w-full">
          <View class="flex-row items-center gap-3 w-full">
            {activeTab() !== "all" ? (
              <View style={{ flex: 1 }}>
                <Button
                  {...retestScopedFocus}
                  variant="neutral"
                  size="md"
                  fullWidth={true}
                  isLoading={store.isProbingNetwork() && store.probingTargetId() === null}
                  isDisabled={store.isProbingNetwork()}
                  onPress={() => {
                    void store.probeDownloadConnectivity(activeTab(), null);
                  }}
                >
                  {tabActionLabel()}
                </Button>
              </View>
            ) : null}
            <View style={{ flex: 1 }}>
              <Button
                {...retestAllFocus}
                variant="primary"
                size="md"
                fullWidth={true}
                isLoading={store.isProbingNetwork() && store.probingTargetId() === null}
                isDisabled={store.isProbingNetwork()}
                onPress={() => {
                  void store.probeDownloadConnectivity("all", null);
                }}
              >
                全面重测（DNS · 源 · CDN）
              </Button>
            </View>
          </View>
          <Button
            {...closeFocus}
            variant="secondary"
            size="md"
            fullWidth={true}
            onPress={closeDialog}
          >
            关闭
          </Button>
        </View>
      }
    >
      <View
        style={{
          flexDirection: "column",
          gap: 12,
          width: "100%",
          height: 460,
        }}
      >
        {/* Top Summary & Smart Recommendation Panel */}
        <View
          style={{
            width: "100%",
            flexShrink: 0,
            backgroundColor: "#313233",
            borderWidth: 2,
            borderColor: "#1E1E1F",
            paddingHorizontal: 14,
            paddingVertical: 12,
            flexDirection: "column",
            gap: 10,
          }}
        >
          <View class="flex-row items-center justify-between gap-2 w-full">
            <View class="flex-row items-center gap-2">
              <Tag tone="neutral" label={mirrorModeLabel(store.mirrorSource())} />
              <Tag tone="neutral" label={proxyModeLabel(store.proxyMode())} />
            </View>
            {store.isProbingNetwork() ? (
              <View class="flex-row items-center gap-2">
                <Spinner size={16} accessibilityLabel="正在探测网络节点" />
                <Text style={TYPO.meta}>正在检测中...</Text>
              </View>
            ) : store.connectivityError() ? (
              <Tag tone="danger" label="配置异常" />
            ) : totalCount() > 0 ? (
              <Tag
                tone={
                  okCount() === totalCount()
                    ? "primary"
                    : okCount() > 0
                      ? "warning"
                      : "danger"
                }
                label={`${okCount()}/${totalCount()} 畅通 · ${report()?.totalDurationMs ?? 0}ms`}
              />
            ) : (
              <Tag tone="neutral" label="待检测" />
            )}
          </View>

          {store.connectivityError() ? (
            <Text style={{ ...TYPO.meta, color: "#FF8A80" }}>
              {store.connectivityError() ?? ""}
            </Text>
          ) : report()?.recommendationReason ? (
            <Text style={TYPO.meta}>{report()?.recommendationReason ?? ""}</Text>
          ) : (
            <Text style={TYPO.meta}>
              将并发检测核心域名 DNS 解析、官方/镜像下载源以及资源/Mod/Java CDN 边缘节点延迟。
            </Text>
          )}

          {canApplyRecommendation() ? (
            <Button
              {...applyRecFocus}
              variant="primary"
              size="sm"
              fullWidth={true}
              isDisabled={store.isProbingNetwork()}
              onPress={() => {
                const rec = report()?.recommendedMirror;
                if (rec) {
                  store.applyRecommendedMirrorAndReprobe(rec);
                }
              }}
            >
              {`一键切换为推荐源（${mirrorModeLabel(report()?.recommendedMirror ?? "")}）并重测`}
            </Button>
          ) : null}
        </View>

        {/* Interactive Category Filter Bar */}
        <View style={{ width: "100%", flexShrink: 0 }}>
          <FocusableSegmentedControl
            scopeId={PROBE_SCOPE_ID}
            groupId="probe.filter"
            size="sm"
            value={store.connectivityFilter}
            options={() => [
              { value: "all", label: "全部", autoFocus: true },
              { value: "dns", label: "DNS 解析" },
              { value: "meta", label: "下载源" },
              { value: "cdn", label: "CDN 节点" },
            ]}
            onChange={(value) => {
              if (value === "dns" || value === "meta" || value === "cdn") {
                store.connectivityFilter.set(value as ConnectivityFilterTab);
              } else {
                store.connectivityFilter.set("all");
              }
            }}
          />
        </View>

        {/* Fixed-height Node Viewport (prevents modal height jumps across tabs/states) */}
        <View
          style={{
            flex: 1,
            minHeight: 0,
            width: "100%",
            flexDirection: "column",
          }}
        >
          {visibleEntries().length === 0 ? (
            <View
              style={{
                flex: 1,
                width: "100%",
                backgroundColor: "#313233",
                borderWidth: 2,
                borderColor: "#1E1E1F",
                paddingHorizontal: 14,
                paddingVertical: 18,
                alignItems: "center",
                justifyContent: "center",
                flexDirection: "row",
                gap: 10,
              }}
            >
              {store.isProbingNetwork() ? (
                <Spinner size={18} accessibilityLabel="正在并发探测" />
              ) : null}
              <Text style={TYPO.meta}>
                {store.isProbingNetwork()
                  ? "正在并发探测 DNS、下载源与 CDN 节点..."
                  : "该分组暂无检测记录，可点击下方按钮发起检测。"}
              </Text>
            </View>
          ) : (
            <ScrollArea accessibilityLabel="连通性检测节点列表">
              <View class="flex-col gap-2 w-full" style={{ paddingTop: 2 }}>
                {visibleEntries().map((entry) => (
                  <ConnectivityEntryRow entry={entry} store={store} />
                ))}
              </View>
            </ScrollArea>
          )}
        </View>
      </View>
    </Dialog>
  );
}
