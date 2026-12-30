import { Text, View } from "nsh";
import {
  Button,
  Dialog,
  ScrollArea,
  Spinner,
  Tag,
  type TagTone,
} from "nsh-oreui";
import type { ConnectivityProbeDto, ConnectivityProbeEntryDto } from "ore/launcher";
import { FocusableSegmentedControl, useFocusScope, useFocusable } from "../../focus";
import { resolveLocalizedText, t, type LocalizedTextLike } from "../../i18n";

type ProbeEntryWithI18n = ConnectivityProbeEntryDto & {
  labelI18n?: LocalizedTextLike | null;
  cdnEdgeI18n?: LocalizedTextLike | null;
  errorI18n?: LocalizedTextLike | null;
};

type ProbeReportWithI18n = ConnectivityProbeDto & {
  recommendationReasonI18n?: LocalizedTextLike | null;
};

function probeEntryLabel(entry: ConnectivityProbeEntryDto): string {
  const ext = entry as ProbeEntryWithI18n;
  return resolveLocalizedText(ext.labelI18n, entry.label);
}

function probeEntryEdge(entry: ConnectivityProbeEntryDto): string {
  const ext = entry as ProbeEntryWithI18n;
  return resolveLocalizedText(ext.cdnEdgeI18n, entry.cdnEdge);
}

function probeEntryError(entry: ConnectivityProbeEntryDto): string {
  const ext = entry as ProbeEntryWithI18n;
  return resolveLocalizedText(ext.errorI18n, entry.error);
}

function probeReportReason(report: ConnectivityProbeDto | null | undefined): string {
  if (!report) return "";
  const ext = report as ProbeReportWithI18n;
  return resolveLocalizedText(ext.recommendationReasonI18n, report.recommendationReason);
}
import { TYPO } from "../../layout/typography";
import type { ConnectivityFilterTab, SettingsUiStore } from "./settingsState";

const PROBE_SCOPE_ID = "dialog.connectivity_probe";

function categoryLabel(cat: string): string {
  if (cat === "dns") return "DNS";
  if (cat === "meta") return t("settings.probe.cat_meta");
  if (cat === "cdn") return "CDN";
  if (cat === "proxy") return t("settings.probe.cat_proxy");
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
  if (mode === "auto_fallback") return t("settings.probe.mirror_auto_fallback");
  if (mode === "custom") return t("settings.probe.mirror_custom");
  return t("settings.probe.mirror_official");
}

function proxyModeLabel(mode: string): string {
  if (mode === "direct") return t("settings.probe.proxy_direct");
  if (mode === "http") return t("settings.probe.proxy_http");
  if (mode === "socks5") return t("settings.probe.proxy_socks5");
  return t("common.system");
}

function buildEntryDetails(entry: ConnectivityProbeEntryDto): string {
  const parts: string[] = [entry.host];
  if (entry.resolvedIp) {
    parts.push(`IP ${entry.resolvedIp}`);
  }
  if (entry.category !== "dns" && entry.dnsMs != null) {
    parts.push(`DNS ${entry.dnsMs}ms`);
  }
  const edge = probeEntryEdge(entry);
  if (edge) {
    parts.push(edge);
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
          <Text style={TYPO.body}>{probeEntryLabel(entry)}</Text>
        </View>
        <Text style={TYPO.caption}>{buildEntryDetails(entry)}</Text>
        {probeEntryError(entry) ? (
          <Text style={{ ...TYPO.caption, color: "#FF8A80" }}>{probeEntryError(entry)}</Text>
        ) : null}
      </View>

      <View class="flex-row items-center gap-2 shrink-0">
        <Tag
          tone={latencyTone(entry)}
          label={
            entry.reachable
              ? `${entry.latencyMs} ms`
              : t("settings.probe.unreachable")
          }
        />
        <Button
          {...retestFocus}
          variant="neutral"
          size="sm"
          isLoading={isSingleTesting()}
          isDisabled={isDisabled()}
          accessibilityLabel={t("settings.probe.retest_a11y", {
            label: entry.label,
          })}
          onPress={() => {
            void store.probeDownloadConnectivity("all", entry.id);
          }}
        >
          {t("settings.probe.btn_single_test")}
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
        { action: "confirm", label: t("legend.confirm") },
        { action: "back", label: t("settings.probe.legend_close") },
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
    if (tab === "dns") return t("settings.probe.retest_dns");
    if (tab === "meta") return t("settings.probe.retest_meta");
    if (tab === "cdn") return t("settings.probe.retest_cdn");
    return t("settings.probe.retest_all");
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
      title={t("settings.probe.dialog_title")}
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
                {t("settings.probe.full_retest")}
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
            {t("common.close")}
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
                <Spinner size={16} accessibilityLabel={t("settings.probe.spinner_a11y")} />
                <Text style={TYPO.meta}>{t("settings.probe.probing_text")}</Text>
              </View>
            ) : store.connectivityError() ? (
              <Tag tone="danger" label={t("settings.probe.config_error")} />
            ) : totalCount() > 0 ? (
              <Tag
                tone={
                  okCount() === totalCount()
                    ? "primary"
                    : okCount() > 0
                      ? "warning"
                      : "danger"
                }
                label={t("settings.probe.summary_ok", {
                  ok: okCount(),
                  total: totalCount(),
                  ms: report()?.totalDurationMs ?? 0,
                })}
              />
            ) : (
              <Tag tone="neutral" label={t("settings.probe.pending")} />
            )}
          </View>

          {store.connectivityError() ? (
            <Text style={{ ...TYPO.meta, color: "#FF8A80" }}>
              {store.connectivityError() ?? ""}
            </Text>
          ) : probeReportReason(report()) ? (
            <Text style={TYPO.meta}>{probeReportReason(report())}</Text>
          ) : (
            <Text style={TYPO.meta}>{t("settings.probe.default_desc")}</Text>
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
              {t("settings.probe.apply_recommended", {
                mirror: mirrorModeLabel(report()?.recommendedMirror ?? ""),
              })}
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
              { value: "all", label: t("common.all"), autoFocus: true },
              { value: "dns", label: t("settings.probe.tab_dns") },
              { value: "meta", label: t("settings.probe.tab_meta") },
              { value: "cdn", label: t("settings.probe.tab_cdn") },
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
                <Spinner
                  size={18}
                  accessibilityLabel={t("settings.probe.concurrent_spinner_a11y")}
                />
              ) : null}
              <Text style={TYPO.meta}>
                {store.isProbingNetwork()
                  ? t("settings.probe.concurrent_probing")
                  : t("settings.probe.empty_group")}
              </Text>
            </View>
          ) : (
            <ScrollArea accessibilityLabel={t("settings.probe.list_a11y")}>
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
