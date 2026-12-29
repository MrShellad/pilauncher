import { Text, View, cleanup, effect, signal } from "nsh";
import { Button, Dialog, ScrollArea, Tag, type TagTone } from "nsh-oreui";
import { LauncherDiagnostics, type LauncherLogEntryDto } from "ore/launcher";
import {
  FocusableSegmentedControl,
  type FocusableSegmentOption,
  useFocusScope,
  useFocusable,
} from "../../focus";
import { TYPO } from "../../layout/typography";
import type { SettingsUiStore } from "./settingsState";

const LOGS_SCOPE_ID = "dialog.launcher_logs";

type LauncherLogFilter = "all" | "ERROR" | "WARN" | "INFO" | "DEBUG";

const FILTER_OPTIONS: readonly FocusableSegmentOption[] = [
  { value: "all", label: "全部", autoFocus: true },
  { value: "ERROR", label: "错误" },
  { value: "WARN", label: "警告" },
  { value: "INFO", label: "信息" },
  { value: "DEBUG", label: "调试" },
];

function safeRecentLogs(): LauncherLogEntryDto[] {
  try {
    return LauncherDiagnostics.recentLogs(300);
  } catch {
    return [];
  }
}

function logsFingerprint(list: readonly LauncherLogEntryDto[]): string {
  const len = list.length;
  if (len === 0) return "0";
  const first = list[0];
  const last = list[len - 1];
  return `${len}|${first.timestamp}|${first.message}|${last.timestamp}|${last.level}|${last.target}|${last.message}`;
}

function levelTone(level: string): TagTone {
  const upper = level.toUpperCase();
  if (upper === "ERROR") return "danger";
  if (upper === "WARN") return "warning";
  if (upper === "INFO") return "info";
  return "neutral";
}

function formatTranscript(entries: readonly LauncherLogEntryDto[]): string {
  return entries
    .map((e) => `[${e.timestamp} ${e.level} ${e.target}] ${e.message}`)
    .join("\n");
}

/**
 * Real-time sanitized OreLauncher log viewer modal:
 * - Fixed-height recessed `#242425` viewport with a permanently mounted `<ScrollArea>` so
 *   periodic log refreshes NEVER unmount the scroll container or snap scroll position back to top;
 * - Fingerprint-deduplicated 1s polling avoids redundant reactive updates while reading logs;
 * - Displays newest entries first (`最新日志置顶`) while preserving chronological order on copy;
 * - Supports `LT` / `RT` trigger switching across severity filters and full modal focus trap.
 */
export function LauncherLogsDialog(props: { store: SettingsUiStore }) {
  const { store } = props;
  const filter = signal<LauncherLogFilter>("all");
  const entries = signal<LauncherLogEntryDto[]>([]);
  const closeDialog = () => store.liveLogsDialogOpen.set(false);

  let lastFingerprint = "";

  const refreshLogs = (force = false) => {
    const next = safeRecentLogs();
    const fp = logsFingerprint(next);
    if (!force && fp === lastFingerprint) {
      return;
    }
    lastFingerprint = fp;
    entries.set(next);
  };

  let wasOpen = false;
  effect(() => {
    const isOpen = store.liveLogsDialogOpen();
    if (isOpen && !wasOpen) {
      wasOpen = true;
      queueMicrotask(() => {
        if (store.liveLogsDialogOpen()) {
          refreshLogs(true);
        }
      });
    } else if (!isOpen && wasOpen) {
      wasOpen = false;
    }
  });

  const pollTimer = setInterval(() => {
    if (store.liveLogsDialogOpen()) {
      refreshLogs(false);
    }
  }, 1000);
  cleanup(() => clearInterval(pollTimer));

  const filteredChronological = (): LauncherLogEntryDto[] => {
    const list = entries();
    const active = filter();
    if (active === "all") return list;
    return list.filter((e) => e.level.toUpperCase() === active);
  };

  const displayEntries = (): LauncherLogEntryDto[] => {
    const list = filteredChronological();
    return list.length <= 1 ? list : [...list].reverse();
  };

  const handleCopyVisible = () => {
    const list = filteredChronological();
    if (list.length === 0) return;
    void LauncherDiagnostics.copyReport(formatTranscript(list))
      .then((ok) => {
        if (ok) {
          store.showToast(
            "已复制启动器日志",
            `已将 ${list.length} 条脱敏日志复制到剪贴板。`,
            "success",
          );
        } else {
          store.showToast("复制失败", "系统剪贴板当前不可用。", "warning");
        }
      })
      .catch((err) => {
        store.showToast(
          "复制失败",
          err instanceof Error ? err.message : String(err),
          "danger",
        );
      });
  };

  const handleClear = () => {
    try {
      LauncherDiagnostics.clearLogs();
      lastFingerprint = "0";
      entries.set([]);
      store.showToast("已清空内存日志缓冲", "后续新的启动器日志将继续实时记录。", "info");
    } catch (err) {
      store.showToast(
        "清空日志失败",
        err instanceof Error ? err.message : String(err),
        "danger",
      );
    }
  };

  useFocusScope(
    {
      id: LOGS_SCOPE_ID,
      trap: true,
      defaultFocusId: "launcher_logs.filter.all",
      onBack: closeDialog,
      legend: () => [
        { action: "confirm", label: "确认" },
        { action: "back", label: "关闭日志" },
      ],
    },
    () => store.liveLogsDialogOpen(),
  );

  const copyFocus = useFocusable(LOGS_SCOPE_ID, "launcher_logs.copy", {
    isDisabled: () => filteredChronological().length === 0,
    onActivate: handleCopyVisible,
  });
  const refreshFocus = useFocusable(LOGS_SCOPE_ID, "launcher_logs.refresh", {
    onActivate: () => refreshLogs(true),
  });
  const clearFocus = useFocusable(LOGS_SCOPE_ID, "launcher_logs.clear", {
    isDisabled: () => entries().length === 0,
    onActivate: handleClear,
  });
  const closeFocus = useFocusable(LOGS_SCOPE_ID, "launcher_logs.close", {
    onActivate: closeDialog,
  });

  return (
    <Dialog
      open={store.liveLogsDialogOpen()}
      title="实时启动器日志（已强制脱敏）"
      footerLayout="stacked"
      maxWidth={720}
      onOpenChange={({ open }) => {
        if (!open) closeDialog();
      }}
      footer={
        <View class="flex-col gap-2 w-full">
          <View class="flex-row items-center gap-3 w-full">
            <View style={{ flex: 1 }}>
              <Button
                {...copyFocus}
                variant="primary"
                size="md"
                fullWidth={true}
                isDisabled={filteredChronological().length === 0}
                onPress={handleCopyVisible}
              >
                复制当前日志
              </Button>
            </View>
            <View style={{ flex: 1 }}>
              <Button
                {...refreshFocus}
                variant="neutral"
                size="md"
                fullWidth={true}
                onPress={() => refreshLogs(true)}
              >
                刷新
              </Button>
            </View>
            <View style={{ flex: 1 }}>
              <Button
                {...clearFocus}
                variant="neutral"
                size="md"
                fullWidth={true}
                isDisabled={entries().length === 0}
                onPress={handleClear}
              >
                清空缓冲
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
          gap: 10,
          width: "100%",
          height: 420,
        }}
      >
        <View style={{ width: "100%", flexShrink: 0 }}>
          <FocusableSegmentedControl
            scopeId={LOGS_SCOPE_ID}
            groupId="launcher_logs.filter"
            size="sm"
            value={filter}
            options={() => FILTER_OPTIONS}
            onChange={(val) => {
              if (
                val === "ERROR" ||
                val === "WARN" ||
                val === "INFO" ||
                val === "DEBUG"
              ) {
                filter.set(val);
              } else {
                filter.set("all");
              }
            }}
          />
        </View>

        <View class="flex-row items-center justify-between gap-2 w-full shrink-0">
          <Text style={TYPO.caption}>
            {`显示 ${filteredChronological().length} / ${entries().length} 条（最新日志置顶）`}
          </Text>
          <Tag tone="info" label="实时脱敏缓冲" />
        </View>

        <View
          accessibilityLabel="启动器实时日志列表"
          style={{
            flex: 1,
            minHeight: 0,
            width: "100%",
            flexDirection: "column",
            backgroundColor: "#242425",
            borderWidth: 2,
            borderColor: "#1E1E1F",
            paddingHorizontal: 10,
            paddingVertical: 8,
          }}
        >
          {/* Permanently mounted ScrollArea: updating entries never unmounts or resets scroll position */}
          <ScrollArea accessibilityLabel="启动器日志滚动区">
            <View class="flex-col gap-2 w-full">
              {displayEntries().length === 0 ? (
                <View
                  style={{
                    width: "100%",
                    paddingVertical: 64,
                    alignItems: "center",
                    justifyContent: "center",
                  }}
                >
                  <Text style={TYPO.meta}>当前筛选条件下暂无启动器日志记录。</Text>
                </View>
              ) : (
                displayEntries().map((entry) => (
                  <View
                    style={{
                      width: "100%",
                      backgroundColor: "#313233",
                      borderWidth: 2,
                      borderColor: "#1E1E1F",
                      paddingHorizontal: 10,
                      paddingVertical: 6,
                      flexDirection: "column",
                      gap: 4,
                    }}
                  >
                    <View class="flex-row items-center gap-2 w-full">
                      <Tag tone={levelTone(entry.level)} label={entry.level} />
                      <Text style={TYPO.caption}>{entry.timestamp}</Text>
                      <Text class="truncate" style={TYPO.caption}>
                        {entry.target}
                      </Text>
                    </View>
                    <Text style={TYPO.meta}>{entry.message}</Text>
                  </View>
                ))
              )}
            </View>
          </ScrollArea>
        </View>
      </View>
    </Dialog>
  );
}
