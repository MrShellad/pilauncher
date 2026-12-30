import { Text, View, signal, untracked } from "nsh";
import {
  Button,
  Drawer,
  EmptyState,
  Keycap,
  ProgressBar,
  ScrollArea,
} from "nsh-oreui";
import {
  tasksBridge,
  type SettingsDto,
  type TaskDto,
  type TaskStepDto,
} from "../bridge";
import { SideMenuIconBox } from "./BedrockTwoColumnLayout";
import { useFocusScope, useFocusable } from "../focus";
import { t } from "../i18n";
import { TYPO } from "../layout/typography";
import { safeViewportSize } from "../layout/windowChrome";
import {
  formatSpeed,
  formatTaskMetrics,
  formatTaskSubtitle,
  mirrorLabel,
  stageLabel,
  summarizeTasks,
  taskKindMeta,
  taskPercent,
  taskStepDetail,
  taskStepLabel,
  taskTitle,
} from "../utils/tasks";

export interface TaskDrawerProps {
  open: () => boolean;
  onClose: () => void;
  tasks: () => TaskDto[];
  onRefreshTasks: () => void;
  settings: () => SettingsDto;
  showGamepadHints: () => boolean;
  onOpenNetworkSettings: () => void;
}

function stepBreadcrumbText(step: TaskStepDto): string {
  const label = taskStepLabel(step);
  switch (step.state) {
    case "completed":
      return `✓ ${label}`;
    case "failed":
      return `✕ ${label}`;
    case "skipped":
      return `– ${label}`;
    default:
      return label;
  }
}

function stepDetailText(step: TaskStepDto): string {
  const unitSuffix =
    step.totalUnits > 0
      ? ` (${step.completedUnits}/${step.totalUnits})`
      : step.completedUnits > 0
        ? ` (${step.completedUnits})`
        : "";
  return `${stepBreadcrumbText(step)}${unitSuffix}`;
}

/**
 * Bedrock 1.27 borderless text-hierarchy step indicator (zero boxed badge clutter).
 * Keeps step labels clean without repeating the numeric file counts already displayed
 * in the inline telemetry column on the right.
 */
function TaskStepBreadcrumb(props: { steps: () => TaskStepDto[] }) {
  return (
    <If when={props.steps().length > 0}>
      <View
        style={{
          flexDirection: "row",
          flexWrap: "wrap",
          alignItems: "center",
          gap: 8,
          flex: 1,
          minWidth: 0,
        }}
      >
        <Each of={props.steps()} key={(s) => s.id}>
          {(step, idx) => {
            const textColor = () => {
              const st = step().state;
              return st === "running"
                ? "#FFFFFF"
                : st === "completed"
                  ? "#7EE05A"
                  : st === "failed"
                    ? "#FF9C9C"
                    : "#8C8E92";
            };
            const underlineColor = () => {
              const st = step().state;
              return st === "running"
                ? "#3C8527"
                : st === "failed"
                  ? "#C94A4A"
                  : "transparent";
            };
            return (
              <View
                style={{
                  flexDirection: "row",
                  alignItems: "center",
                  gap: 8,
                  flexShrink: 0,
                }}
              >
                <If when={idx() > 0}>
                  <Text style={{ fontSize: 13, fontWeight: "400", color: "#6C6D70" }}>›</Text>
                </If>
                <View
                  style={{
                    paddingBottom: 2,
                    borderBottomWidth: 2,
                    borderColor: underlineColor(),
                  }}
                >
                  <Text style={{ fontSize: 13, fontWeight: "400", color: textColor() }}>
                    {stepBreadcrumbText(step())}
                  </Text>
                </View>
              </View>
            );
          }}
        </Each>
      </View>
    </If>
  );
}

/**
 * Plan A — Compact Bedrock 1.27 structured task card (~112pt height, zero wasted void):
 * - Row 1: Icon + clean Title & deduplicated Subtitle | fixed-width Percentage + stably mounted Actions.
 * - Row 2: Sleek 12pt Bedrock semantic ProgressBar (`primary` green / `danger` red on `#1E1E1F` trough).
 * - Row 3: Borderless Step Breadcrumb (left) + fixed-width single-line Telemetry (right, zero `0 B/s`).
 * - Expandable Level 2 (`#242526`) full-bleed recessed Error / Detail strip on demand.
 */
function TaskCardRow(props: {
  task: () => TaskDto;
  expanded: () => boolean;
  onToggleExpand: () => void;
  onCancel: () => void;
  onRetry: () => void;
}) {
  const meta = () => {
    const t = props.task();
    return taskKindMeta(t.taskKind, t.resourceKind);
  };
  const pct = () => taskPercent(props.task());
  const metrics = () => formatTaskMetrics(props.task());
  const subtitle = () => formatTaskSubtitle(props.task());
  const isFailed = () => props.task().state === "failed";
  const canRetry = () => isFailed() && props.task().failedItems > 0;

  // Icon identity is read untracked once so TaskCardRow NEVER subscribes its own body
  // to 300ms task progress ticks (preserving exact Button NodeIds across updates).
  const initialMeta = untracked(() => meta());

  return (
    <View
      style={{
        width: "100%",
        backgroundColor: "#313233",
        borderWidth: 2,
        borderColor: isFailed() ? "#8E2B2B" : "#1E1E1F",
        flexDirection: "column",
      }}
    >
      {/* Subtle 2px top interior bevel matching Bedrock Level 1 panels */}
      <View
        style={{
          width: "100%",
          height: 2,
          backgroundColor: isFailed() ? "#5C2828" : "#3D3E40",
        }}
      />

      {/* Compact Main Body: Header+Actions -> Semantic ProgressBar -> Breadcrumb+Telemetry */}
      <View
        style={{
          width: "100%",
          paddingHorizontal: 16,
          paddingVertical: 11,
          flexDirection: "column",
          gap: 9,
        }}
      >
        {/* Row 1: Identity on left, prominent headline + stably mounted actions on right */}
        <View class="flex-row items-center justify-between gap-4 w-full">
          <View class="flex-row items-center gap-3 flex-1 min-w-0">
            <SideMenuIconBox
              icon={initialMeta.icon}
              accentBg={initialMeta.accentBg}
              accentBorder={initialMeta.accentBorder}
              iconColor={initialMeta.iconColor}
            />
            <View class="flex-col flex-1 min-w-0 gap-1">
              <Text style={TYPO.body}>{taskTitle(props.task())}</Text>
              <Text style={TYPO.meta}>{subtitle()}</Text>
            </View>
          </View>

          <View class="flex-row items-center gap-2 shrink-0">
            <View style={{ minWidth: 52, alignItems: "flex-end", paddingRight: 6 }}>
              <Text
                style={{
                  ...TYPO.body,
                  color: isFailed() ? "#FF9C9C" : "#FFFFFF",
                }}
              >
                {metrics().headline}
              </Text>
            </View>
            <Button
              variant="neutral"
              size="sm"
              minWidth={84}
              onPress={props.onToggleExpand}
            >
              {props.expanded()
                ? t("tasks.drawer.collapse_details")
                : t("tasks.drawer.details")}
            </Button>
            <If when={props.task().cancellable}>
              <Button
                variant="danger"
                size="sm"
                minWidth={84}
                onPress={props.onCancel}
              >
                {t("common.cancel")}
              </Button>
            </If>
            <If when={canRetry()}>
              <Button
                variant="primary"
                size="sm"
                minWidth={108}
                onPress={props.onRetry}
              >
                {t("tasks.drawer.retry_failed")}
              </Button>
            </If>
          </View>
        </View>

        {/* Row 2: Sleek Bedrock green/danger semantic progress track */}
        <ProgressBar
          value={pct()}
          max={100}
          tone={isFailed() ? "danger" : "primary"}
          compact={true}
          showPercentage={false}
          accessibilityLabel={t("tasks.drawer.progress_a11y", {
            title: taskTitle(props.task()),
          })}
        />

        {/* Row 3: Borderless Step Breadcrumb (left) + Fixed-Width Phase-Aware Telemetry (right) */}
        <View class="flex-row items-center justify-between gap-4 w-full">
          <TaskStepBreadcrumb steps={() => props.task().steps} />
          <View style={{ minWidth: 180, alignItems: "flex-end", flexShrink: 0 }}>
            <Text style={TYPO.caption}>{metrics().footerSummary}</Text>
          </View>
        </View>
      </View>

      {/* Level 2 recessed surface: Error Strip */}
      <If when={Boolean(props.task().errorMessage)}>
        <View
          style={{
            width: "100%",
            backgroundColor: "#242526",
            borderTopWidth: 2,
            borderColor: "#8E2B2B",
            paddingHorizontal: 16,
            paddingVertical: 8,
          }}
        >
          <Text style={{ ...TYPO.caption, color: "#FF9C9C" }}>
            {props.task().errorMessage ?? ""}
          </Text>
        </View>
      </If>

      {/* Level 2 recessed surface: Expandable Full Step & File Details */}
      <If when={props.expanded()}>
        <View
          style={{
            width: "100%",
            backgroundColor: "#242526",
            borderTopWidth: 2,
            borderColor: "#1E1E1F",
            paddingHorizontal: 16,
            paddingVertical: 10,
            flexDirection: "column",
            gap: 4,
          }}
        >
          <Text style={TYPO.caption}>
            {t("tasks.drawer.detail_task_id", { id: props.task().taskId })}
          </Text>
          <Text style={TYPO.caption}>
            {t("tasks.drawer.detail_kind_stage", {
              label: meta().label,
              kind: props.task().taskKind,
              stage: stageLabel(props.task().stage),
            })}
          </Text>
          <If when={Boolean(props.task().activeFile)}>
            <Text style={TYPO.caption}>
              {t("tasks.drawer.detail_active_file", {
                file: props.task().activeFile ?? "",
              })}
            </Text>
          </If>
          <Each of={props.task().steps} key={(s) => s.id}>
            {(step, idx) => {
              const detailText = () => taskStepDetail(step());
              return (
                <Text style={TYPO.caption}>
                  {t("tasks.drawer.detail_step_row", {
                    index: idx() + 1,
                    text: stepDetailText(step()),
                    detail: detailText() ? ` — ${detailText()}` : "",
                  })}
                </Text>
              );
            }}
          </Each>
        </View>
      </If>
    </View>
  );
}

/**
 * Global bottom-anchored Bedrock 1.27 OreUI Task Manager Drawer (`side="bottom"`).
 *
 * - Compact Plan A card layout with semantic Bedrock green/danger progress tracks,
 *   deduplicated subtitles (raw SHA-1 hashes tucked into Details), and calm neutral footer actions.
 * - Uses keyed `<Each>` and `<If>` control flow so live 300ms progress updates NEVER
 *   unmount or swallow pointer clicks on `详情` / `取消` / `清理已完成` buttons.
 */
export function TaskDrawer(props: TaskDrawerProps) {
  const expandedTaskId = signal<string | null>(null);
  const actionMessage = signal<string | null>(null);

  const summary = () => summarizeTasks(props.tasks());

  const listMaxHeight = () => {
    const safeH = safeViewportSize(true).height;
    return Math.round(Math.min(432, Math.max(120, safeH * 0.48)));
  };

  const handleCancel = (taskId: string) => {
    try {
      tasksBridge.cancel(taskId);
      actionMessage.set(t("tasks.drawer.cancel_requested"));
      props.onRefreshTasks();
    } catch (err) {
      actionMessage.set(t("tasks.drawer.cancel_failed", { error: String(err) }));
    }
  };

  const handleRetry = (taskId: string) => {
    try {
      tasksBridge.retry(taskId);
      actionMessage.set(t("tasks.drawer.retry_requested"));
      props.onRefreshTasks();
    } catch (err) {
      actionMessage.set(
        t("tasks.drawer.retry_failed_err", { error: String(err) }),
      );
    }
  };

  const handleClearFinished = () => {
    try {
      const removed = tasksBridge.clearFinished();
      actionMessage.set(
        removed > 0
          ? t("tasks.drawer.cleared_count", { count: removed })
          : t("tasks.drawer.cleared_none"),
      );
      props.onRefreshTasks();
    } catch (err) {
      actionMessage.set(t("tasks.drawer.clear_failed", { error: String(err) }));
    }
  };

  const hasFinished = () =>
    props.tasks().some(
      (t) => t.state === "completed" || t.state === "cancelled" || t.state === "failed",
    );

  const headerStatusText = () => {
    const s = summary();
    if (s.failedCount > 0) {
      return t("tasks.drawer.header_failed", { count: s.failedCount });
    }
    if (s.activeCount > 0) {
      if (s.hasDownloading && s.totalSpeedBps > 0) {
        return t("tasks.drawer.header_running_speed", {
          count: s.activeCount,
          speed: formatSpeed(s.totalSpeedBps),
        });
      }
      return t("tasks.drawer.header_running_phase", {
        count: s.activeCount,
        phase: s.primaryPhaseLabel,
      });
    }
    return t("tasks.idle");
  };

  const headerStatusColor = () => {
    const s = summary();
    if (s.failedCount > 0) return "#FF9C9C";
    if (s.activeCount > 0) return "#7EE05A";
    return "#B1B2B5";
  };

  const TASK_SCOPE_ID = "drawer.tasks";
  useFocusScope(
    {
      id: TASK_SCOPE_ID,
      trap: true,
      defaultFocusId: "tasks.close",
      onBack: props.onClose,
      legend: () => [
        { action: "confirm", label: t("legend.confirm") },
        { action: "back", label: t("tasks.drawer.legend_close") },
      ],
    },
    props.open,
  );

  const clearFinishedFocus = useFocusable(TASK_SCOPE_ID, "tasks.clear_finished", {
    isDisabled: () => !hasFinished(),
    onActivate: handleClearFinished,
  });
  const networkSettingsFocus = useFocusable(TASK_SCOPE_ID, "tasks.network_settings", {
    onActivate: () => {
      props.onClose();
      props.onOpenNetworkSettings();
    },
  });
  const closeTaskDrawerFocus = useFocusable(TASK_SCOPE_ID, "tasks.close", {
    autoFocus: true,
    onActivate: props.onClose,
  });

  return (
    <Drawer
      open={props.open()}
      side="bottom"
      title={t("tasks.drawer.title")}
      flushBody={true}
      accessibilityLabel={t("tasks.drawer.drawer_a11y")}
      onOpenChange={({ open }) => {
        if (!open) props.onClose();
      }}
      headerExtra={
        <View
          style={{
            flex: 1,
            minWidth: 0,
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 16,
          }}
        >
          <View class="flex-row items-center gap-3 flex-1 min-w-0">
            <View style={{ width: 2, height: 14, backgroundColor: "#58585A" }} />
            <Text style={{ fontSize: 14, fontWeight: "400", color: headerStatusColor() }}>
              {headerStatusText()}
            </Text>
            <Text style={TYPO.caption}>
              {t("tasks.drawer.header_counts", {
                total: summary().totalCount,
                completed: summary().completedCount,
                failed: summary().failedCount,
              })}
            </Text>
          </View>

          <If when={hasFinished()}>
            <View style={{ flexShrink: 0 }}>
              <Button
                {...clearFinishedFocus}
                variant="neutral"
                size="sm"
                minWidth={96}
                onPress={handleClearFinished}
              >
                {t("tasks.drawer.clear_finished")}
              </Button>
            </View>
          </If>
        </View>
      }
      footer={
        <View
          style={{
            width: "100%",
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 16,
          }}
        >
          <View class="flex-row items-center gap-4 flex-1 min-w-0">
            <Text style={TYPO.caption}>
              {t("tasks.drawer.footer_concurrency", {
                mirror: mirrorLabel(props.settings().mirrorMode),
                concurrency: props.settings().maxConcurrency,
                writes: props.settings().maxConcurrentWrites,
              })}
            </Text>
            <If when={props.showGamepadHints()}>
              <View class="flex-row items-center gap-3 shrink-0">
                <View style={{ width: 2, height: 14, backgroundColor: "#58585A" }} />
                <View class="flex-row items-center gap-1">
                  <Keycap label="B" />
                  <Text style={TYPO.caption}>{t("common.close")}</Text>
                </View>
                <View class="flex-row items-center gap-1">
                  <Keycap label="A" />
                  <Text style={TYPO.caption}>{t("tasks.drawer.hint_action")}</Text>
                </View>
              </View>
            </If>
          </View>

          <View class="flex-row items-center gap-2 shrink-0">
            <Button
              {...networkSettingsFocus}
              variant="neutral"
              size="sm"
              minWidth={128}
              onPress={() => {
                props.onClose();
                props.onOpenNetworkSettings();
              }}
            >
              {t("tasks.drawer.network_settings")}
            </Button>
            <Button
              {...closeTaskDrawerFocus}
              variant="neutral"
              size="sm"
              minWidth={84}
              accessibilityLabel={t("tasks.drawer.close_a11y")}
              onPress={props.onClose}
            >
              {t("common.close")}
            </Button>
          </View>
        </View>
      }
    >
      <View style={{ flexDirection: "column", width: "100%" }}>
        <If when={Boolean(actionMessage())}>
          <View
            style={{
              width: "100%",
              backgroundColor: "#313233",
              borderBottomWidth: 2,
              borderColor: "#1E1E1F",
              paddingHorizontal: 16,
              paddingVertical: 8,
            }}
          >
            <Text style={TYPO.caption}>{actionMessage() ?? ""}</Text>
          </View>
        </If>

        {/* Flush Edge-to-Edge Bounded Scrollable Keyed Task Stream */}
        <View style={{ width: "100%", maxHeight: listMaxHeight(), flexDirection: "column" }}>
          <ScrollArea accessibilityLabel={t("tasks.drawer.list_a11y")}>
            <If
              when={props.tasks().length === 0}
              else={
                <View
                  style={{
                    flexDirection: "column",
                    gap: 10,
                    width: "100%",
                    paddingHorizontal: 16,
                    paddingVertical: 14,
                  }}
                >
                  <Each of={props.tasks()} key={(t) => t.taskId}>
                    {(task) => (
                      <TaskCardRow
                        task={task}
                        expanded={() => expandedTaskId() === task().taskId}
                        onToggleExpand={() => {
                          const id = task().taskId;
                          expandedTaskId.set(expandedTaskId() === id ? null : id);
                        }}
                        onCancel={() => handleCancel(task().taskId)}
                        onRetry={() => handleRetry(task().taskId)}
                      />
                    )}
                  </Each>
                </View>
              }
            >
              <View style={{ paddingHorizontal: 16, paddingVertical: 20, width: "100%" }}>
                <EmptyState
                  title={t("tasks.drawer.empty_title")}
                  description={t("tasks.drawer.empty_desc")}
                />
              </View>
            </If>
          </ScrollArea>
        </View>
      </View>
    </Drawer>
  );
}
