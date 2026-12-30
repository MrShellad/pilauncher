import { Text, View, signal } from "nsh";
import { Button, Dialog, ScrollArea, Tag } from "nsh-oreui";
import { instancesBridge, type GameLogLineDto } from "../bridge";
import { useFocusScope, useFocusable } from "../focus";
import { t, tOptional, type LocalizedTextLike } from "../i18n";
import { uiThemePalette } from "../layout/themePalette";
import { TYPO } from "../layout/typography";
import { pxBorder, rem } from "../layout/uiScale";

export interface CrashDiagnosticsPayload {
  instanceId: string;
  instanceName: string;
  exitCode: number | null;
  crashSummary: string | null;
  crashSummaryI18n?: LocalizedTextLike | null;
  recentLogs: GameLogLineDto[];
}

export function formatLocalizedCrashSummary(
  loc?: LocalizedTextLike | null,
  fallback?: string | null,
): string {
  if (loc && loc.key) {
    const hint = tOptional(loc.key);
    if (hint) {
      let code: string | null = null;
      let err: string | null = null;
      for (const p of loc.params ?? []) {
        if (p.key === "code") code = p.value;
        if (p.key === "error") err = p.value;
      }
      const prefix =
        code != null ? t("crash.exit_code", { code }) : t("crash.terminated_prefix");
      return err
        ? t("crash.format_with_error", { prefix, hint, error: err })
        : t("crash.format_plain", { prefix, hint });
    }
    if (loc.fallback) return loc.fallback;
  }
  return (fallback ?? "").trim();
}

interface CrashDiagnosticsDialogProps {
  payload: () => CrashDiagnosticsPayload | null;
  onClose: () => void;
  onOpenInstanceLogs: (instanceId: string) => void;
}

/**
 * Automatic crash diagnostics modal displayed when a supervised game process exits abnormally
 * and `openCrashReportOnCrash` is enabled in General & Behavior settings.
 *
 * Follows Bedrock 1.27 modal conventions: stacked full-width gamepad-friendly buttons,
 * >= 2px crisp borders, sanitized log preview, and 1-click jump to the instance log console.
 */
export function CrashDiagnosticsDialog(props: CrashDiagnosticsDialogProps) {
  const pal = () => uiThemePalette();
  const exporting = signal(false);
  const exportFeedback = signal<string | null>(null);
  const exportError = signal<string | null>(null);

  const handleClose = () => {
    exportFeedback.set(null);
    exportError.set(null);
    props.onClose();
  };

  const handleExportBundle = () => {
    const current = props.payload();
    if (!current || exporting()) return;
    exporting.set(true);
    exportFeedback.set(null);
    exportError.set(null);
    void instancesBridge.exportLogBundle(current.instanceId)
      .then((res) => {
        exportFeedback.set(t("crash.exported_feedback", { path: res.bundlePath }));
      })
      .catch((err) => {
        exportError.set(err instanceof Error ? err.message : String(err));
      })
      .finally(() => {
        exporting.set(false);
      });
  };

  const handleOpenLogs = () => {
    const current = props.payload();
    if (!current) return;
    const id = current.instanceId;
    handleClose();
    props.onOpenInstanceLogs(id);
  };

  const current = () => props.payload();
  const isOpen = () => current() !== null;
  const CRASH_SCOPE_ID = "dialog.crash_diagnostics";

  useFocusScope(
    {
      id: CRASH_SCOPE_ID,
      trap: true,
      defaultFocusId: "crash.open_logs",
      onBack: handleClose,
      legend: () => [
        { action: "confirm", label: t("common.confirm") },
        { action: "back", label: t("crash.legend_close") },
      ],
    },
    isOpen,
  );

  const openLogsFocus = useFocusable(CRASH_SCOPE_ID, "crash.open_logs", {
    autoFocus: true,
    onActivate: handleOpenLogs,
  });
  const exportFocus = useFocusable(CRASH_SCOPE_ID, "crash.export", {
    isDisabled: () => exporting(),
    onActivate: handleExportBundle,
  });
  const closeFocus = useFocusable(CRASH_SCOPE_ID, "crash.close", {
    onActivate: handleClose,
  });

  return (
    <Dialog
      open={isOpen()}
      title={t("crash.dialog_title")}
      footerLayout="stacked"
      maxWidth={620}
      onOpenChange={({ open }) => {
        if (!open) handleClose();
      }}
      footer={
        <View class="flex-col gap-2 w-full">
          <Button
            {...openLogsFocus}
            variant="primary"
            size="md"
            fullWidth={true}
            onPress={handleOpenLogs}
          >
            {t("crash.open_logs_cta")}
          </Button>
          <Button
            {...exportFocus}
            variant="secondary"
            size="md"
            fullWidth={true}
            isLoading={exporting()}
            isDisabled={exporting()}
            onPress={handleExportBundle}
          >
            {t("crash.export_bundle_cta")}
          </Button>
          <Button
            {...closeFocus}
            variant="neutral"
            size="md"
            fullWidth={true}
            onPress={handleClose}
          >
            {t("common.close")}
          </Button>
        </View>
      }
    >
      {current() ? (
        <View style={{ flexDirection: "column", gap: rem(1.2), width: "100%" }}>
          <View class="flex-row items-center justify-between gap-3 w-full">
            <Text class="truncate" style={{ ...TYPO.heading, color: pal().textPrimary }}>
              {current()?.instanceName ?? ""}
            </Text>
            <Tag
              tone="danger"
              outlined={true}
              label={
                current()?.exitCode != null
                  ? t("crash.exit_code", { code: current()!.exitCode! })
                  : t("crash.abnormal_exit")
              }
            />
          </View>

          <View
            style={{
              width: "100%",
              backgroundColor: pal().level1Bg,
              borderWidth: pxBorder(2),
              borderColor: "#8E2929",
              paddingHorizontal: rem(1.4),
              paddingVertical: rem(1.1),
              flexDirection: "column",
              gap: rem(0.6),
            }}
          >
            <Text style={{ ...TYPO.body, color: "#FF8A8A" }}>
              {t("crash.summary_title")}
            </Text>
            <Text style={{ ...TYPO.bodyDimmer, color: pal().textPrimary }}>
              {formatLocalizedCrashSummary(
                current()?.crashSummaryI18n,
                current()?.crashSummary,
              ) || t("crash.summary_fallback")}
            </Text>
          </View>

          {(current()?.recentLogs.length ?? 0) > 0 ? (
            <View
              style={{
                width: "100%",
                backgroundColor: pal().level0Bg,
                borderWidth: pxBorder(2),
                borderColor: pal().border,
                paddingHorizontal: rem(1.2),
                paddingVertical: rem(1.0),
                flexDirection: "column",
                gap: rem(0.6),
              }}
            >
              <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
                {t("crash.recent_logs_title")}
              </Text>
              <View style={{ width: "100%", height: rem(15) }}>
                <ScrollArea accessibilityLabel={t("crash.recent_logs_a11y")}>
                  <View style={{ flexDirection: "column", gap: rem(0.3), width: "100%" }}>
                    {(current()?.recentLogs ?? []).slice(-10).map((entry) => (
                      <Text
                        style={{
                          ...TYPO.caption,
                          color:
                            entry.stream === "stderr"
                              ? "#FF9B9B"
                              : pal().textSecondary,
                        }}
                      >
                        {entry.line}
                      </Text>
                    ))}
                  </View>
                </ScrollArea>
              </View>
            </View>
          ) : null}

          {exportFeedback() ? (
            <Text style={{ ...TYPO.caption, color: "#7EE05A" }}>
              {exportFeedback()!}
            </Text>
          ) : null}
          {exportError() ? (
            <Text style={{ ...TYPO.caption, color: "#FF8A8A" }}>
              {t("crash.export_failed", { error: exportError()! })}
            </Text>
          ) : null}
        </View>
      ) : null}
    </Dialog>
  );
}
