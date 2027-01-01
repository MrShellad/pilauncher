import { Text, View, cleanup, effect, signal, untracked } from "nsh";
import { isAvailable as isDesktopAvailable } from "nsh/desktop";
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
import { OreIcon } from "./OreIcon";
import { effectiveInputMode, useFocusScope, useFocusable } from "../focus";
import { t } from "../i18n";
import { TYPO } from "../layout/typography";
import { resolveChromeInsets, safeViewportSize } from "../layout/windowChrome";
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

const TASK_SCOPE_ID = "drawer.tasks";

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

function resolveActiveStepIndex(steps: readonly TaskStepDto[]): number {
  if (steps.length === 0) return 0;
  const activeIdx = steps.findIndex(
    (s) => s.state === "running" || s.state === "failed",
  );
  if (activeIdx >= 0) return activeIdx;
  const lastCompleted = [...steps]
    .reverse()
    .findIndex((s) => s.state === "completed");
  if (lastCompleted >= 0) return steps.length - 1 - lastCompleted;
  return 0;
}

/**
 * Unified single-line Bedrock pixel step-dot strip (`8×5px` semantic blocks +
 * `步骤 X/Y · 当前阶段`) shared across desktop and mobile so multi-step tasks
 * never wrap an orphan `›` onto a second line; full step breakdown lives in the
 * expandable `详情` panel.
 */
function CompactTaskStepStrip(props: {
  steps: () => TaskStepDto[];
  isFailed: () => boolean;
}) {
  const activeIndex = () => resolveActiveStepIndex(props.steps());
  const currentLabel = () => {
    const list = props.steps();
    if (list.length === 0) return "";
    const step = list[activeIndex()] ?? list[list.length - 1];
    return step ? taskStepLabel(step) : "";
  };

  return (
    <If when={props.steps().length > 0}>
      <View
        style={{
          flexDirection: "row",
          alignItems: "center",
          gap: 8,
          minWidth: 0,
          flexShrink: 1,
        }}
      >
        <View
          style={{
            flexDirection: "row",
            alignItems: "center",
            gap: 4,
            flexShrink: 0,
          }}
        >
          <Each of={props.steps()} key={(s) => s.id}>
            {(step) => {
              const dotColor = () => {
                const st = step().state;
                return st === "completed"
                  ? "#7EE05A"
                  : st === "running"
                    ? "#FFFFFF"
                    : st === "failed"
                      ? "#FF9C9C"
                      : "#58585A";
              };
              return (
                <View
                  style={{
                    width: 8,
                    height: 5,
                    backgroundColor: dotColor(),
                    flexShrink: 0,
                  }}
                />
              );
            }}
          </Each>
        </View>

        <Text
          class="truncate"
          style={{
            fontSize: 12,
            lineHeight: 16,
            fontWeight: "400",
            color: props.isFailed() ? "#FF9C9C" : "#E6E8EB",
          }}
        >
          {t("tasks.drawer.step_compact", {
            current: activeIndex() + 1,
            total: props.steps().length,
            label: currentLabel(),
          })}
        </Text>
      </View>
    </If>
  );
}

/**
 * Unified Scheme A Bedrock 1.27 structured task card aligned across desktop & mobile:
 * - Row 1: Icon + truncate-protected Title & Subtitle | Percentage + focusable Actions.
 * - Row 2: Sleek Bedrock semantic ProgressBar (`primary` green / `danger` red).
 * - Row 3: Strictly single-line pixel Step-Dot indicator (left) + single-line Telemetry (right).
 * - Expandable Level 2 (`#242526`) full-bleed Error / Detail strip on demand.
 */
function TaskCardRow(props: {
  task: () => TaskDto;
  expanded: () => boolean;
  onToggleExpand: () => void;
  onCancel: () => void;
  onRetry: () => void;
}) {
  const isCompact = !isDesktopAvailable;
  const meta = () => {
    const item = props.task();
    return taskKindMeta(item.taskKind, item.resourceKind);
  };
  const pct = () => taskPercent(props.task());
  const metrics = () => formatTaskMetrics(props.task());
  const subtitle = () => formatTaskSubtitle(props.task());
  const isFailed = () => props.task().state === "failed";
  const canRetry = () => isFailed() && props.task().failedItems > 0;

  // Read stable identity once untracked so TaskCardRow NEVER subscribes its own body
  // to 300ms task progress ticks (preserving exact Button NodeIds across updates).
  const initialMeta = untracked(() => meta());
  const stableTaskId = untracked(() => props.task().taskId);

  const detailFocus = useFocusable(TASK_SCOPE_ID, `tasks.row.${stableTaskId}.detail`, {
    onActivate: props.onToggleExpand,
  });
  const cancelFocus = useFocusable(TASK_SCOPE_ID, `tasks.row.${stableTaskId}.cancel`, {
    isDisabled: () => !props.task().cancellable,
    onActivate: props.onCancel,
  });
  const retryFocus = useFocusable(TASK_SCOPE_ID, `tasks.row.${stableTaskId}.retry`, {
    isDisabled: () => !canRetry(),
    onActivate: props.onRetry,
  });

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

      {/* Compact Main Body: Header+Actions -> Semantic ProgressBar -> StepDots+Telemetry */}
      <View
        style={{
          width: "100%",
          paddingHorizontal: isCompact ? 12 : 14,
          paddingVertical: isCompact ? 8 : 10,
          flexDirection: "column",
          gap: isCompact ? 7 : 8,
        }}
      >
        {/* Row 1: Identity (truncate-safe) on left, percentage + focusable actions on right */}
        <View class="flex-row items-center justify-between gap-3 w-full">
          <View class="flex-row items-center gap-2.5 flex-1 min-w-0">
            <SideMenuIconBox
              icon={initialMeta.icon}
              accentBg={initialMeta.accentBg}
              accentBorder={initialMeta.accentBorder}
              iconColor={initialMeta.iconColor}
            />
            <View class="flex-col flex-1 min-w-0 gap-0.5">
              <Text class="truncate" style={TYPO.body}>
                {taskTitle(props.task())}
              </Text>
              <Text class="truncate" style={TYPO.meta}>
                {subtitle()}
              </Text>
            </View>
          </View>

          <View class="flex-row items-center gap-2 shrink-0">
            <View style={{ minWidth: 48, alignItems: "flex-end", paddingRight: 4 }}>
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
              {...detailFocus}
              variant="neutral"
              size="sm"
              minWidth={isCompact ? 68 : 76}
              onPress={props.onToggleExpand}
            >
              {props.expanded()
                ? t("tasks.drawer.collapse_details")
                : t("tasks.drawer.details")}
            </Button>
            <If when={props.task().cancellable}>
              <Button
                {...cancelFocus}
                variant="danger"
                size="sm"
                minWidth={isCompact ? 64 : 72}
                onPress={props.onCancel}
              >
                {t("common.cancel")}
              </Button>
            </If>
            <If when={canRetry()}>
              <Button
                {...retryFocus}
                variant="primary"
                size="sm"
                minWidth={isCompact ? 84 : 100}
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

        {/* Row 3: Strictly single-line pixel Step-Dot indicator (left) + Telemetry (right) */}
        <View
          style={{
            width: "100%",
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 12,
          }}
        >
          <CompactTaskStepStrip steps={() => props.task().steps} isFailed={isFailed} />
          <View
            style={{
              flexShrink: 1,
              minWidth: 0,
              alignItems: "flex-end",
            }}
          >
            <Text class="truncate" style={TYPO.caption}>
              {metrics().footerSummary}
            </Text>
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
            paddingHorizontal: isCompact ? 12 : 14,
            paddingVertical: 7,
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
            paddingHorizontal: isCompact ? 12 : 14,
            paddingVertical: 9,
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
            <Text class="truncate" style={TYPO.caption}>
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
 * Unified Scheme A across Desktop & Mobile:
 * - Clean header (`任务管理 | 运行状态或实时网速`) with inline `清理已完成` & `下载与网络设置`
 *   actions beside native `✕` (no redundant bottom `关闭` button and no header count clutter);
 * - Seamless `#242425` recessed scrollable task stream absorbing safe-area insets internally;
 * - Auto-dismissing floating action feedback (0pt permanent height);
 * - Ultra-slim bottom status strip showing active mirror & concurrency settings;
 * - Full keyboard/gamepad focus loop including every task row's `详情` / `取消` / `重试` buttons,
 *   while keyed `<Each>` preserves exact button `NodeId`s across 300ms progress ticks.
 */
export function TaskDrawer(props: TaskDrawerProps) {
  const expandedTaskId = signal<string | null>(null);
  const actionMessage = signal<string | null>(null);
  const actionTone = signal<"info" | "danger">("info");
  let noticeSeq = 0;
  let noticeTimer: ReturnType<typeof setTimeout> | null = null;

  const clearActionMessage = () => {
    noticeSeq += 1;
    if (noticeTimer !== null) {
      clearTimeout(noticeTimer);
      noticeTimer = null;
    }
    actionMessage.set(null);
  };

  const showActionMessage = (msg: string, tone: "info" | "danger" = "info") => {
    const seq = ++noticeSeq;
    if (noticeTimer !== null) {
      clearTimeout(noticeTimer);
      noticeTimer = null;
    }
    actionTone.set(tone);
    actionMessage.set(msg);
    noticeTimer = setTimeout(() => {
      if (noticeSeq === seq) {
        actionMessage.set(null);
        noticeTimer = null;
      }
    }, 2600);
  };

  effect(() => {
    if (!props.open() && untracked(actionMessage) !== null) {
      queueMicrotask(clearActionMessage);
    }
  });
  cleanup(() => clearActionMessage());

  const summary = () => summarizeTasks(props.tasks());
  const chrome = () => resolveChromeInsets(true);

  const listMaxHeight = () => {
    const safeH = safeViewportSize(true).height;
    if (!isDesktopAvailable) {
      return Math.round(Math.max(180, safeH - 116));
    }
    return Math.round(Math.min(480, Math.max(200, safeH * 0.56)));
  };

  const listHorizontalPadding = () => {
    if (isDesktopAvailable) return { left: 16, right: 16 };
    const insets = chrome();
    return {
      left: Math.max(16, insets.left + 12),
      right: Math.max(16, insets.right + 12),
    };
  };

  const handleCancel = (taskId: string) => {
    try {
      tasksBridge.cancel(taskId);
      showActionMessage(t("tasks.drawer.cancel_requested"));
      props.onRefreshTasks();
    } catch (err) {
      showActionMessage(t("tasks.drawer.cancel_failed", { error: String(err) }), "danger");
    }
  };

  const handleRetry = (taskId: string) => {
    try {
      tasksBridge.retry(taskId);
      showActionMessage(t("tasks.drawer.retry_requested"));
      props.onRefreshTasks();
    } catch (err) {
      showActionMessage(
        t("tasks.drawer.retry_failed_err", { error: String(err) }),
        "danger",
      );
    }
  };

  const handleClearFinished = () => {
    try {
      const removed = tasksBridge.clearFinished();
      showActionMessage(
        removed > 0
          ? t("tasks.drawer.cleared_count", { count: removed })
          : t("tasks.drawer.cleared_none"),
      );
      props.onRefreshTasks();
    } catch (err) {
      showActionMessage(t("tasks.drawer.clear_failed", { error: String(err) }), "danger");
    }
  };

  const hasFinished = () =>
    props.tasks().some(
      (item) =>
        item.state === "completed" ||
        item.state === "cancelled" ||
        item.state === "failed",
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

  useFocusScope(
    {
      id: TASK_SCOPE_ID,
      trap: true,
      get defaultFocusId() {
        const first = props.tasks()[0];
        if (first) return `tasks.row.${first.taskId}.detail`;
        return "tasks.network_settings";
      },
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

  const showControllerHints = () => {
    if (!props.showGamepadHints()) return false;
    if (isDesktopAvailable) return true;
    const mode = effectiveInputMode();
    return mode === "gamepad" || mode === "keyboard";
  };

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
            gap: 12,
          }}
        >
          <View class="flex-row items-center gap-3 flex-1 min-w-0">
            <View style={{ width: 2, height: 14, backgroundColor: "#58585A", flexShrink: 0 }} />
            <Text
              class="truncate"
              style={{ fontSize: 14, fontWeight: "400", color: headerStatusColor() }}
            >
              {headerStatusText()}
            </Text>
          </View>

          <View class="flex-row items-center gap-2 shrink-0">
            <If when={hasFinished()}>
              <Button
                {...clearFinishedFocus}
                variant="neutral"
                size="sm"
                minWidth={90}
                onPress={handleClearFinished}
              >
                {t("tasks.drawer.clear_finished")}
              </Button>
            </If>
            <Button
              {...networkSettingsFocus}
              variant="neutral"
              size="sm"
              prefix={<OreIcon name="settings" size={14} color="#D0D1D4" />}
              onPress={() => {
                props.onClose();
                props.onOpenNetworkSettings();
              }}
            >
              {t("tasks.drawer.network_settings")}
            </Button>
          </View>
        </View>
      }
      footer={
        <View
          style={{
            width: "100%",
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 12,
          }}
        >
          <View class="flex-row items-center flex-1 min-w-0">
            <Text class="truncate" style={TYPO.caption}>
              {t("tasks.drawer.footer_concurrency", {
                mirror: mirrorLabel(props.settings().mirrorMode),
                concurrency: props.settings().maxConcurrency,
                writes: props.settings().maxConcurrentWrites,
              })}
            </Text>
          </View>

          <If when={showControllerHints()}>
            <View class="flex-row items-center gap-3 shrink-0">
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
      }
    >
      <View
        style={{
          position: "relative",
          flexDirection: "column",
          width: "100%",
          backgroundColor: "#242425",
        }}
      >
        {/* Flush Edge-to-Edge Bounded Scrollable Keyed Task Stream */}
        <View
          style={{
            width: "100%",
            maxHeight: listMaxHeight(),
            flexDirection: "column",
          }}
        >
          <ScrollArea accessibilityLabel={t("tasks.drawer.list_a11y")}>
            <If
              when={props.tasks().length === 0}
              else={
                <View
                  style={{
                    flexDirection: "column",
                    gap: isDesktopAvailable ? 10 : 8,
                    width: "100%",
                    paddingLeft: listHorizontalPadding().left,
                    paddingRight: listHorizontalPadding().right,
                    paddingVertical: isDesktopAvailable ? 12 : 10,
                  }}
                >
                  <Each of={props.tasks()} key={(item) => item.taskId}>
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
              <View
                style={{
                  paddingLeft: listHorizontalPadding().left,
                  paddingRight: listHorizontalPadding().right,
                  paddingVertical: isDesktopAvailable ? 18 : 12,
                  width: "100%",
                }}
              >
                <EmptyState
                  title={t("tasks.drawer.empty_title")}
                  description={t("tasks.drawer.empty_desc")}
                />
              </View>
            </If>
          </ScrollArea>
        </View>

        {/* Floating auto-dismiss action feedback (0pt layout height, never pushes task list down) */}
        <If when={Boolean(actionMessage())}>
          <View
            style={{
              position: "absolute",
              top: 8,
              left: listHorizontalPadding().left,
              right: listHorizontalPadding().right,
              alignItems: "center",
              pointerEvents: "none",
              zIndex: 20,
            }}
          >
            <View
              accessibilityLabel="任务操作反馈提示"
              style={{
                backgroundColor: actionTone() === "danger" ? "#4A1E1E" : "#1E4623",
                borderWidth: 2,
                borderColor: actionTone() === "danger" ? "#C94A4A" : "#3C8527",
                paddingHorizontal: 12,
                paddingVertical: 4,
              }}
            >
              <Text
                style={{
                  ...TYPO.caption,
                  color: actionTone() === "danger" ? "#FFD2D2" : "#E6F9DD",
                }}
              >
                {actionMessage() ?? ""}
              </Text>
            </View>
          </View>
        </If>
      </View>
    </Drawer>
  );
}
