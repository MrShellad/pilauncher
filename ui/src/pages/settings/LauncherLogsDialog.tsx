import { Text, View, cleanup, effect, signal } from "nsh";
import { Button, Dialog, ScrollArea, Tag, type TagTone } from "nsh-oreui";
import { diagnosticsBridge, type LauncherLogEntryDto } from "../../bridge";
import {
  FocusableSegmentedControl,
  type FocusableSegmentOption,
  useFocusScope,
  useFocusable,
} from "../../focus";
import { t } from "../../i18n";
import { TYPO } from "../../layout/typography";
import type { SettingsUiStore } from "./settingsState";

const LOGS_SCOPE_ID = "dialog.launcher_logs";

type LauncherLogFilter = "all" | "ERROR" | "WARN" | "INFO" | "DEBUG";

function filterOptions(): FocusableSegmentOption[] {
  return [
    { value: "all", label: t("common.all"), autoFocus: true },
    { value: "ERROR", label: t("settings.logs_dialog.filter_error") },
    { value: "WARN", label: t("settings.logs_dialog.filter_warn") },
    { value: "INFO", label: t("settings.logs_dialog.filter_info") },
    { value: "DEBUG", label: t("settings.logs_dialog.filter_debug") },
  ];
}

function safeRecentLogs(): LauncherLogEntryDto[] {
  try {
    return diagnosticsBridge.recentLogs(300);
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
 * - Displays newest entries first while preserving chronological order on copy;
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
    void diagnosticsBridge.copyReport(formatTranscript(list))
      .then((ok) => {
        if (ok) {
          store.showToast(
            t("settings.logs_dialog.copied_title"),
            t("settings.logs_dialog.copied_desc", { count: list.length }),
            "success",
          );
        } else {
          store.showToast(
            t("settings.state.diag_copy_unavailable_title"),
            t("settings.state.diag_copy_unavailable_desc"),
            "warning",
          );
        }
      })
      .catch((err) => {
        store.showToast(
          t("settings.state.diag_copy_unavailable_title"),
          err instanceof Error ? err.message : String(err),
          "danger",
        );
      });
  };

  const handleClear = () => {
    try {
      diagnosticsBridge.clearLogs();
      lastFingerprint = "0";
      entries.set([]);
      store.showToast(
        t("settings.logs_dialog.cleared_title"),
        t("settings.logs_dialog.cleared_desc"),
        "info",
      );
    } catch (err) {
      store.showToast(
        t("settings.logs_dialog.clear_failed"),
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
        { action: "confirm", label: t("legend.confirm") },
        { action: "back", label: t("settings.logs_dialog.legend_close") },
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
      title={t("settings.logs_dialog.dialog_title")}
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
                {t("settings.logs_dialog.btn_copy")}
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
                {t("common.refresh")}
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
                {t("settings.logs_dialog.btn_clear")}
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
            options={filterOptions}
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
            {t("settings.logs_dialog.count_summary", {
              shown: filteredChronological().length,
              total: entries().length,
            })}
          </Text>
          <Tag tone="info" label={t("settings.logs_dialog.tag_redacted")} />
        </View>

        <View
          accessibilityLabel={t("settings.logs_dialog.list_a11y")}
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
          <ScrollArea accessibilityLabel={t("settings.logs_dialog.scroll_a11y")}>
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
                  <Text style={TYPO.meta}>{t("settings.logs_dialog.empty")}</Text>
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
