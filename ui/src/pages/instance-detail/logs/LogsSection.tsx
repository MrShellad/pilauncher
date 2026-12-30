import { Text, View, cleanup } from "nsh";
import {
  Button,
  CalloutBanner,
  EmptyState,
  IconButton,
  Tag,
  TextField,
} from "nsh-oreui";
import {
  BedrockSettingsSheet,
  SettingsDivider,
} from "../../../components/BedrockSettingsSheet";
import { formatLocalizedCrashSummary } from "../../../components/CrashDiagnosticsDialog";
import { OreIcon } from "../../../components/OreIcon";
import {
  FocusableSegmentedControl,
  useFocusable,
  useTextFieldFocus,
} from "../../../focus";
import { t, type LocalizedTextLike } from "../../../i18n";
import type { InstanceDetailStore } from "../instanceDetailState";
import { LogConsoleView } from "./LogConsoleView";
import type { LogFilterTab } from "./logParser";

/**
 * 3. 实例实时运行日志与崩溃诊断面板（重构版）
 *
 * - 100% 满高铺满右侧视口（窗口放大时控制台底部始终贴边平铺）；
 * - 顶部单行栏：左侧精简标题「控制台」+ 运行状态标签，右上角放置等宽 `size="md"` 导出/刷新/暂停与清空按钮；
 * - 格式化解析 Log4j2 文本/XML 与 JVM 堆栈，支持严重级别高亮、关键词搜索高亮、可暂停环形缓冲与窗口化渲染。
 */
export function LogsSection(props: { store: InstanceDetailStore }) {
  const { store } = props;
  const logsStore = store.getLogsStore();

  // Refresh immediately on mount and poll every 400ms while mounted (auto-cleaned on unmount).
  logsStore.pollLogs(false);
  const timer = setInterval(() => logsStore.pollLogs(false), 400);
  cleanup(() => clearInterval(timer));

  const logsExportFocus = useFocusable("instance_detail", "instance_detail.logs.export", {
    isDisabled: () => logsStore.exporting(),
    onActivate: () => void logsStore.exportBundleToDesktop(),
  });
  const logsRefreshFocus = useFocusable("instance_detail", "instance_detail.logs.refresh", {
    onActivate: () => logsStore.pollLogs(true),
  });
  const logsPauseFocus = useFocusable("instance_detail", "instance_detail.logs.pause", {
    onActivate: logsStore.togglePause,
  });
  const logsClearFocus = useFocusable("instance_detail", "instance_detail.logs.clear", {
    isDisabled: () => logsStore.counts().all === 0,
    onActivate: logsStore.clearLogs,
  });
  const logsResetFilterFocus = useFocusable(
    "instance_detail",
    "instance_detail.logs.reset_filters",
    {
      isDisabled: () => !hasActiveFilter() || matchedCount() > 0,
      onActivate: logsStore.resetFilters,
    },
  );
  const logsSearchFocus = useTextFieldFocus("instance_detail", "instance_detail.logs.search");
  const state = () => logsStore.runtimeState();
  const isRunning = () => state().status === "running";
  const counts = () => logsStore.counts();
  const matchedCount = () => logsStore.filteredEntries().length;
  const hasActiveFilter = () =>
    logsStore.filterTab() !== "all" ||
    logsStore.searchQuery().trim().length > 0;
  const uiScale = () => store.settings().uiScale || 1;
  const actionBtnWidth = () => Math.round(148 * uiScale());

  return (
    <View class="flex-1 flex-col gap-3 w-full min-h-0">
      {state().lastCrashSummary ? (
        <View style={{ flexShrink: 0, width: "100%" }}>
          <CalloutBanner
            tone="danger"
            title={t("instanceDetail.logs.crash_banner_title")}
            description={formatLocalizedCrashSummary(
              (state() as ReturnType<typeof state> & { lastCrashI18n?: LocalizedTextLike | null })
                .lastCrashI18n,
              state().lastCrashSummary,
            )}
          />
        </View>
      ) : null}

      <BedrockSettingsSheet fillHeight={true}>
        {/* Zone 1: Compact Single-Row Header (`控制台` + Status on Left, Actions on Top-Right) */}
        <View
          style={{
            width: "100%",
            flexShrink: 0,
            paddingHorizontal: 16,
            paddingVertical: 12,
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 12,
            flexWrap: "wrap",
          }}
        >
          <View class="flex-row items-center gap-2 shrink-0">
            <Text
              style={{
                fontSize: Math.round(16 * uiScale()),
                lineHeight: Math.round(22 * uiScale()),
                fontWeight: "400",
                color: "#FFFFFF",
              }}
            >
              {t("instanceDetail.logs.console_title")}
            </Text>
            {isRunning() ? (
              <Tag
                tone="success"
                label={
                  state().pid != null
                    ? t("instanceDetail.logs.status_running_pid", {
                        pid: state().pid!,
                      })
                    : t("instanceDetail.logs.status_running")
                }
              />
            ) : state().lastExitCode != null ? (
              <Tag
                tone={state().lastExitCode === 0 ? "info" : "danger"}
                label={t("instanceDetail.logs.status_exited", {
                  code: state().lastExitCode!,
                })}
              />
            ) : (
              <Tag tone="neutral" label={t("instanceDetail.logs.status_idle")} />
            )}
          </View>

          <View class="flex-row items-center gap-2 flex-wrap shrink-0">
            <View style={{ width: actionBtnWidth() }}>
              <Button
                {...logsExportFocus}
                variant="primary"
                size="md"
                fullWidth={true}
                isLoading={logsStore.exporting()}
                prefix={<OreIcon name="download" size={16} color="#FFFFFF" />}
                onPress={() => void logsStore.exportBundleToDesktop()}
              >
                {t("instanceDetail.logs.export_bundle")}
              </Button>
            </View>

            <View style={{ width: actionBtnWidth() }}>
              <Button
                {...logsRefreshFocus}
                variant="neutral"
                size="md"
                fullWidth={true}
                prefix={
                  <OreIcon name="refresh-cw" size={16} color="#FFFFFF" />
                }
                onPress={() => logsStore.pollLogs(true)}
              >
                {t("instanceDetail.logs.refresh_logs")}
              </Button>
            </View>

            <View style={{ width: actionBtnWidth() }}>
              <Button
                {...logsPauseFocus}
                variant={logsStore.paused() ? "secondary" : "neutral"}
                size="md"
                fullWidth={true}
                prefix={
                  <OreIcon
                    name={logsStore.paused() ? "play" : "clock"}
                    size={16}
                    color={logsStore.paused() ? "#1E1E1F" : "#FFFFFF"}
                  />
                }
                onPress={logsStore.togglePause}
              >
                {logsStore.paused()
                  ? logsStore.pendingCount() > 0
                    ? t("instanceDetail.logs.resume_pending", {
                        count: logsStore.pendingCount(),
                      })
                    : t("instanceDetail.logs.resume_live")
                  : t("instanceDetail.logs.pause_buffer")}
              </Button>
            </View>

            <IconButton
              {...logsClearFocus}
              variant="neutral"
              size="md"
              isDisabled={counts().all === 0}
              accessibilityLabel={t("instanceDetail.logs.clear_a11y")}
              onPress={logsStore.clearLogs}
            >
              <OreIcon name="trash" size={16} color="#FFFFFF" />
            </IconButton>
          </View>
        </View>

        <SettingsDivider level={0} />

        {/* Zone 2: Search Highlight & Severity Filter */}
        <View
          style={{
            width: "100%",
            flexShrink: 0,
            paddingHorizontal: 16,
            paddingVertical: 12,
            flexDirection: "column",
            gap: 10,
          }}
        >
          <TextField
            {...logsSearchFocus}
            value={logsStore.searchQuery()}
            placeholder={t("instanceDetail.logs.search_placeholder")}
            clearable={true}
            accessibilityLabel={t("instanceDetail.logs.search_a11y")}
            onChange={({ value }) => logsStore.searchQuery.set(value)}
          />

          <FocusableSegmentedControl
            scopeId="instance_detail"
            groupId="instance_detail.logs.filter"
            value={logsStore.filterTab}
            accessibilityLabel={t("instanceDetail.logs.filter_a11y")}
            options={() => [
              {
                value: "all",
                label: t("instanceDetail.logs.filter_all", { count: counts().all }),
              },
              {
                value: "error",
                label: t("instanceDetail.logs.filter_error", { count: counts().error }),
              },
              {
                value: "warn",
                label: t("instanceDetail.logs.filter_warn", { count: counts().warn }),
              },
              {
                value: "info",
                label: t("instanceDetail.logs.filter_info", { count: counts().info }),
              },
              {
                value: "launcher",
                label: t("instanceDetail.logs.filter_launcher", {
                  count: counts().launcher,
                }),
              },
            ]}
            onChange={(value) => logsStore.filterTab.set(value as LogFilterTab)}
          />
        </View>

        <SettingsDivider level={0} />

        {/* Zone 3: Full-Height Formatted Pixel-Aligned Console Viewport */}
        <View
          style={{
            flex: 1,
            minHeight: 0,
            width: "100%",
            padding: 16,
            flexDirection: "column",
          }}
        >
          {counts().all === 0 ? (
            <View
              style={{
                flex: 1,
                minHeight: 0,
                width: "100%",
                alignItems: "center",
                justifyContent: "center",
              }}
            >
              <EmptyState
                title={t("instanceDetail.logs.empty_title")}
                description={t("instanceDetail.logs.empty_desc")}
                bordered={true}
              />
            </View>
          ) : matchedCount() === 0 ? (
            <View
              style={{
                flex: 1,
                minHeight: 0,
                width: "100%",
                alignItems: "center",
                justifyContent: "center",
              }}
            >
              <EmptyState
                title={t("instanceDetail.logs.no_match_title")}
                description={t("instanceDetail.logs.no_match_desc")}
                bordered={true}
                action={
                  hasActiveFilter() ? (
                    <View style={{ width: "70%", maxWidth: 320 }}>
                      <Button
                        {...logsResetFilterFocus}
                        variant="secondary"
                        size="md"
                        fullWidth={true}
                        onPress={logsStore.resetFilters}
                      >
                        {t("instanceDetail.logs.clear_filters")}
                      </Button>
                    </View>
                  ) : undefined
                }
              />
            </View>
          ) : (
            <LogConsoleView store={logsStore} />
          )}
        </View>
      </BedrockSettingsSheet>
    </View>
  );
}
