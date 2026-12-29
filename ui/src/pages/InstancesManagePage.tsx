import { Text, View, cleanup, effect, signal } from "nsh";
import {
  Button,
  DetailedCard,
  EmptyState,
  IconButton,
  ProgressBar,
  ScrollArea,
  Toast,
} from "nsh-oreui";
import {
  LauncherSettings,
  type AccountDto,
  type BackdropStateDto,
  type InstanceDto,
  type LaunchResultDto,
  type ModpackInstallResultDto,
  type SettingsDto,
  type TaskDto,
  type UpdateInstanceInputDto,
} from "ore/launcher";
import {
  CoverHeroOverlay,
  createCoverHeroController,
} from "../components/CoverHeroTransition";
import {
  CreateInstanceFlow,
  type CreateInstanceDraft,
} from "../components/CreateInstanceFlow";
import {
  InstanceListRow,
  renderInstanceStatusBadge,
} from "../components/InstanceListRow";
import { OreIcon } from "../components/OreIcon";
import { VersionCoverArt } from "../components/VersionCoverArt";
import { safeViewportSize } from "../layout/windowChrome";
import {
  type FocusableRefLike,
  FocusableSelect,
  useFocusScope,
  useFocusable,
} from "../focus";
import type { SubpageHeaderConfig } from "../layout/AppShell";
import { TYPO } from "../layout/typography";
import {
  buildCoverTagLabel,
  buildDeploySummary,
  editionShortLabel,
  ensureVersionGroupArtwork,
  findActiveInstallTask,
  formatInstallingSubline,
  getCachedVersionGroups,
  resolveStatusVisual,
  sharedVersionArtworkUris,
} from "../utils/instanceVisuals";
import { resolveInstanceCover } from "../utils/versionCover";
import {
  InstanceDetailPage,
  type InstanceDetailSection,
} from "./InstanceDetailPage";

type InstancesViewMode = "cards" | "list";
type InstancesSortMode = "created_at" | "last_played" | "play_time";

const INSTANCE_SORT_OPTIONS: readonly { mode: InstancesSortMode; label: string }[] = [
  { mode: "created_at", label: "安装时间" },
  { mode: "last_played", label: "最近游玩" },
  { mode: "play_time", label: "游玩时长" },
];

function normalizeViewMode(raw: string | undefined): InstancesViewMode {
  return raw === "list" ? "list" : "cards";
}

function normalizeSortMode(raw: string | undefined): InstancesSortMode {
  if (raw === "created_at" || raw === "play_time" || raw === "last_played") {
    return raw;
  }
  return "last_played";
}

function sortModeToLabel(mode: InstancesSortMode): string {
  return (
    INSTANCE_SORT_OPTIONS.find((item) => item.mode === mode)?.label ?? "最近游玩"
  );
}

function labelToSortMode(label: string): InstancesSortMode {
  return (
    INSTANCE_SORT_OPTIONS.find((item) => item.label === label)?.mode ??
    "last_played"
  );
}

function sortInstances(
  list: readonly InstanceDto[],
  mode: InstancesSortMode,
): InstanceDto[] {
  const copy = [...list];
  copy.sort((a, b) => {
    if (mode === "created_at") {
      const diff = (b.createdAtMs || 0) - (a.createdAtMs || 0);
      return diff !== 0 ? diff : a.name.localeCompare(b.name);
    }
    if (mode === "play_time") {
      const playDiff = (b.totalPlaySecs || 0) - (a.totalPlaySecs || 0);
      if (playDiff !== 0) return playDiff;
      const playedDiff = (b.lastPlayedAtMs ?? 0) - (a.lastPlayedAtMs ?? 0);
      if (playedDiff !== 0) return playedDiff;
      const createdDiff = (b.createdAtMs || 0) - (a.createdAtMs || 0);
      return createdDiff !== 0 ? createdDiff : a.name.localeCompare(b.name);
    }
    // `last_played`: played instances first (newest played -> oldest), then newest installed.
    const aPlayed = a.lastPlayedAtMs != null;
    const bPlayed = b.lastPlayedAtMs != null;
    if (aPlayed && bPlayed) {
      const playedDiff = (b.lastPlayedAtMs ?? 0) - (a.lastPlayedAtMs ?? 0);
      if (playedDiff !== 0) return playedDiff;
    } else if (aPlayed !== bPlayed) {
      return bPlayed ? 1 : -1;
    }
    const createdDiff = (b.createdAtMs || 0) - (a.createdAtMs || 0);
    return createdDiff !== 0 ? createdDiff : a.name.localeCompare(b.name);
  });
  return copy;
}

export interface RequestedInstanceDetailTarget {
  instanceId: string;
  section: InstanceDetailSection;
  seq: number;
}

interface InstancesManagePageProps {
  instances: () => InstanceDto[];
  selectedInstanceId: () => string | null;
  activeAccount: () => AccountDto | null;
  settings: () => SettingsDto;
  onSettingsChange?: (settings: SettingsDto) => void;
  onBackdropChange?: (next: BackdropStateDto) => void;
  effectiveLocale?: () => string;
  tasks: () => TaskDto[];
  requestedDetailTarget?: () => RequestedInstanceDetailTarget | null;
  onConsumeDetailTarget?: () => void;
  requestedCreateSeq?: () => number;
  onConsumeCreateRequest?: () => void;
  onSelect: (id: string) => void;
  onPinHomeDefault: (id: string) => void;
  onCreate: (draft: CreateInstanceDraft) => void;
  onUpdate: (input: UpdateInstanceInputDto) => InstanceDto;
  onDelete: (id: string) => void;
  onDeploy: (id: string) => void;
  onCancelDeploy: (id: string) => void;
  onLaunch: (id: string) => Promise<LaunchResultDto>;
  onStop: (id: string) => boolean;
  onRequireLogin: () => void;
  onRefreshInstances: () => void;
  onOpenTaskDrawer: () => void;
  onDownloadStarted?: () => void;
  onSubpageHeaderChange: (header: SubpageHeaderConfig | null) => void;
}

/**
 * Stably-mounted Card Mode installing overlay (`遮罩`).
 *
 * Isolates `props.tasks()` subscriptions strictly to leaf `<Text>` and `<ProgressBar>` bindings
 * so 300ms download speed / byte ticks NEVER remount the overlay or its `查看进度` / `取消部署`
 * buttons (preserving native hover and click state with zero flicker).
 */
function InstanceCardInstallingOverlay(props: {
  scopeId: string;
  instanceId: string;
  instanceName: string;
  edition: string;
  gameVersion: string;
  tasks: () => TaskDto[];
  onOpenTaskDrawer: () => void;
  onCancelDeploy: () => void;
}) {
  const info = () =>
    formatInstallingSubline(findActiveInstallTask(props.tasks(), props.instanceId));
  const viewFocus = useFocusable(props.scopeId, `inst.card.overlay.view.${props.instanceId}`, {
    onActivate: props.onOpenTaskDrawer,
  });
  const cancelFocus = useFocusable(props.scopeId, `inst.card.overlay.cancel.${props.instanceId}`, {
    onActivate: props.onCancelDeploy,
  });

  return (
    <View
      accessibilityLabel={`${props.instanceName} 正在下载遮罩`}
      style={{
        position: "absolute",
        top: 0,
        left: 0,
        right: 0,
        bottom: 0,
        backgroundColor: "rgba(18, 19, 21, 0.90)",
        borderWidth: 2,
        borderColor: "#3C8527",
        padding: 16,
        flexDirection: "column",
        justifyContent: "space-between",
        gap: 12,
      }}
    >
      <View class="flex-row items-center justify-between gap-2 w-full">
        <View class="flex-row items-center gap-2">
          <View
            style={{
              width: 28,
              height: 28,
              backgroundColor: "#1E4623",
              borderWidth: 2,
              borderColor: "#3C8527",
              alignItems: "center",
              justifyContent: "center",
            }}
          >
            <OreIcon name="download" size={14} color="#7EE05A" />
          </View>
          <Text style={{ ...TYPO.body, color: "#7EE05A" }}>
            {info().headline}
          </Text>
        </View>
        <Text style={TYPO.caption}>
          {`${editionShortLabel(props.edition)} ${props.gameVersion}`}
        </Text>
      </View>

      <View class="flex-col gap-2 w-full">
        <Text class="truncate" style={TYPO.heading}>
          {props.instanceName}
        </Text>
        <Text class="truncate" style={TYPO.meta}>
          {info().detail}
        </Text>
        <ProgressBar
          value={info().pct}
          max={100}
          showPercentage={false}
          accessibilityLabel={`${props.instanceName} 下载进度`}
        />
      </View>

      <View class="flex-row items-center gap-2 w-full">
        <View style={{ flex: 1 }}>
          <Button
            {...viewFocus}
            variant="primary"
            size="sm"
            fullWidth={true}
            onPress={props.onOpenTaskDrawer}
          >
            查看进度
          </Button>
        </View>
        <View style={{ flex: 1 }}>
          <Button
            {...cancelFocus}
            variant="danger"
            size="sm"
            fullWidth={true}
            onPress={props.onCancelDeploy}
          >
            取消部署
          </Button>
        </View>
      </View>
    </View>
  );
}

/**
 * Reusable focus-aware primary action + ★ default-pin controls for both Card and List modes.
 */
function InstanceActionControls(props: {
  scopeId: string;
  instance: InstanceDto;
  isSelected: boolean;
  isInstalling: boolean;
  launchingId: () => string | null;
  actionWidth?: number;
  onPrimaryAction: (inst: InstanceDto) => void;
  onPinHomeDefault: (inst: InstanceDto) => void;
}) {
  const inst = props.instance;
  const isLaunching = () => props.launchingId() === inst.id;
  const isOtherLaunching = () => props.launchingId() !== null && !isLaunching();

  const primaryActionFocus = useFocusable(props.scopeId, `instances.action.${inst.id}`, {
    isDisabled: () => props.isInstalling || (inst.status === "ready" && isOtherLaunching()),
    onActivate: () => props.onPrimaryAction(inst),
  });
  const pinFocus = useFocusable(props.scopeId, `instances.pin.${inst.id}`, {
    isDisabled: () => props.isInstalling,
    onActivate: () => props.onPinHomeDefault(inst),
  });

  const renderPrimaryButton = () => {
    if (inst.status === "running") {
      return (
        <Button
          {...primaryActionFocus}
          variant="danger"
          size="md"
          fullWidth={true}
          isDisabled={props.isInstalling}
          prefix={<OreIcon name="square" size={14} color="#FFFFFF" />}
          onPress={() => props.onPrimaryAction(inst)}
        >
          停止
        </Button>
      );
    }
    if (inst.status === "broken") {
      return (
        <Button
          {...primaryActionFocus}
          variant="secondary"
          size="md"
          fullWidth={true}
          isDisabled={props.isInstalling}
          prefix={<OreIcon name="download" size={14} color="#1E1E1F" />}
          onPress={() => props.onPrimaryAction(inst)}
        >
          修复部署
        </Button>
      );
    }
    if (inst.status === "draft") {
      return (
        <Button
          {...primaryActionFocus}
          variant="secondary"
          size="md"
          fullWidth={true}
          isDisabled={props.isInstalling}
          prefix={<OreIcon name="download" size={14} color="#1E1E1F" />}
          onPress={() => props.onPrimaryAction(inst)}
        >
          部署实例
        </Button>
      );
    }
    return (
      <Button
        {...primaryActionFocus}
        variant="primary"
        size="md"
        fullWidth={true}
        isDisabled={props.isInstalling || isOtherLaunching()}
        isLoading={isLaunching()}
        prefix={<OreIcon name="play" size={14} color="#FFFFFF" />}
        onPress={() => props.onPrimaryAction(inst)}
      >
        启动
      </Button>
    );
  };

  return (
    <View
      class={
        props.actionWidth
          ? "flex-row items-center gap-2 shrink-0"
          : "flex-row items-center gap-2 w-full"
      }
    >
      <View
        style={
          props.actionWidth ? { width: props.actionWidth } : { flex: 1, minWidth: 0 }
        }
      >
        {renderPrimaryButton()}
      </View>
      <View class="shrink-0">
        <IconButton
          {...pinFocus}
          variant={props.isSelected ? "primary" : "neutral"}
          size="md"
          isSelected={props.isSelected}
          isDisabled={props.isInstalling}
          accessibilityLabel={
            props.isSelected
              ? `${inst.name} 已是首页默认`
              : `将 ${inst.name} 设为首页默认`
          }
          onPress={() => props.onPinHomeDefault(inst)}
        >
          <OreIcon
            name={props.isSelected ? "star-filled" : "star"}
            size={18}
            color={props.isSelected ? "#FFE066" : "#FFFFFF"}
          />
        </IconButton>
      </View>
    </View>
  );
}

/**
 * Focus-wired Bedrock 1.27 Card Mode item (`DetailedCard` + installing overlay).
 * Clicking or confirming opens Instance Detail directly with a shared-element cover transition.
 */
function InstanceCardItem(props: {
  scopeId: string;
  instance: InstanceDto;
  isSelected: boolean;
  coverHeight: () => number;
  tasks: () => TaskDto[];
  onCoverRef: (id: string, node: FocusableRefLike | null) => void;
  onOpenDetail: (id: string) => void;
  onOpenTaskDrawer: () => void;
  onCancelDeploy: (id: string) => void;
}) {
  const inst = props.instance;
  const isInstalling = inst.status === "installing";
  const statusVis = resolveStatusVisual(inst);
  const versionGroups = getCachedVersionGroups();
  const cover = () =>
    resolveInstanceCover(inst.gameVersion, versionGroups, sharedVersionArtworkUris());
  ensureVersionGroupArtwork(cover().groupId);

  const cardFocus = useFocusable(props.scopeId, `instances.card.${inst.id}`, {
    isDisabled: () => isInstalling,
    onActivate: () => props.onOpenDetail(inst.id),
  });

  cleanup(() => {
    props.onCoverRef(inst.id, null);
  });

  return (
    <View
      style={{
        flex: 1,
        minWidth: 0,
        position: "relative",
        flexDirection: "column",
      }}
    >
      <DetailedCard
        {...cardFocus}
        title={inst.name}
        isSelected={props.isSelected}
        onPress={() => props.onOpenDetail(inst.id)}
        media={
          <VersionCoverArt
            groupId={() => cover().groupId}
            artworkSrc={() => cover().artworkSrc}
            height={props.coverHeight()}
            coverRef={(node) => props.onCoverRef(inst.id, node)}
          />
        }
        mediaTag={
          <View
            style={{
              backgroundColor: "rgba(20, 21, 24, 0.88)",
              borderWidth: 2,
              borderColor: "#1E1E1F",
              paddingHorizontal: 8,
              paddingVertical: 2,
            }}
          >
            <Text
              style={{
                fontSize: 14,
                fontWeight: "400",
                color: "#FFFFFF",
              }}
            >
              {buildCoverTagLabel(inst)}
            </Text>
          </View>
        }
        badge={
          isInstalling
            ? null
            : renderInstanceStatusBadge(inst, props.isSelected, false, "★ 默认")
        }
      >
        <View class="flex-row items-center gap-1.5 w-full min-w-0">
          <OreIcon name={statusVis.icon} size={14} color={statusVis.color} />
          <Text
            class="truncate"
            style={{
              fontSize: 14,
              fontWeight: "400",
              color: statusVis.color,
            }}
          >
            {statusVis.text}
          </Text>
        </View>
      </DetailedCard>

      {/* Protective Bedrock Installing Overlay (遮罩) — stably mounted */}
      {isInstalling ? (
        <InstanceCardInstallingOverlay
          scopeId={props.scopeId}
          instanceId={inst.id}
          instanceName={inst.name}
          edition={inst.edition}
          gameVersion={inst.gameVersion}
          tasks={props.tasks}
          onOpenTaskDrawer={props.onOpenTaskDrawer}
          onCancelDeploy={() => props.onCancelDeploy(inst.id)}
        />
      ) : null}
    </View>
  );
}

function computeCardColumns(viewportWidth: number): number {
  if (viewportWidth >= 1520) return 4;
  if (viewportWidth >= 1040) return 3;
  return 2;
}

function chunkIntoRows<T>(items: T[], columns: number): T[][] {
  const rows: T[][] = [];
  for (let i = 0; i < items.length; i += columns) {
    rows.push(items.slice(i, i + columns));
  }
  return rows;
}

/**
 * Dedicated Instances Management tab (`实例`) synchronized with HomePage and SQLite.
 *
 * Follows Minecraft Bedrock 1.27 `PlayScreen / AllWorldsTab` conventions:
 * - Top-left layout toggle button (`48pt × 48pt` neutral bevel) switching between
 *   Card Grid mode (`卡片模式`, default) and Horizontal List mode (`列表模式`).
 * - Top-right `256pt × 48pt` (`25.6rem`) primary CTA (`新建实例`).
 * - Each card separates its primary pressable body (opens Instance Detail) from a clean
 *   2-slot footer (`启动/停止/部署实例/修复部署` + `★ 设为默认`), keeping management and
 *   destructive deletion cleanly inside Instance Detail.
 * - Any instance currently downloading/deploying (`status === "installing"`) is covered by a
 *   protective Bedrock dark overlay showing live progress + `查看进度` / `取消部署` controls.
 */
export function InstancesManagePage(props: InstancesManagePageProps) {
  const creating = signal(false);
  const detailInstanceId = signal<string | null>(null);
  const detailInitialSection = signal<InstanceDetailSection>("overview");
  const detailSectionRequest = signal<{
    section: InstanceDetailSection;
    seq: number;
  } | null>(null);
  let detailSectionSeq = 0;
  const launchingId = signal<string | null>(null);
  let lastConsumedDetailSeq = -1;

  const viewMode = (): InstancesViewMode =>
    normalizeViewMode(props.settings().instancesViewMode);
  const sortMode = (): InstancesSortMode =>
    normalizeSortMode(props.settings().instancesSortMode);
  const uiScale = () => {
    const raw = props.settings().uiScale;
    return Number.isFinite(raw) && raw > 0 ? Math.max(0.75, Math.min(2.0, raw)) : 1;
  };
  const sortedInstances = () => sortInstances(props.instances(), sortMode());

  const toastOpen = signal(false);
  const toastTone = signal<"info" | "success" | "warning" | "danger">("info");
  const toastTitle = signal("");
  const toastDesc = signal("");
  let toastSeq = 0;
  let toastTimer: ReturnType<typeof setTimeout> | null = null;

  cleanup(() => {
    if (toastTimer !== null) {
      clearTimeout(toastTimer);
      toastTimer = null;
    }
  });

  const versionGroups = getCachedVersionGroups();
  const coverHero = createCoverHeroController();

  const dismissToast = () => {
    toastSeq += 1;
    if (toastTimer !== null) {
      clearTimeout(toastTimer);
      toastTimer = null;
    }
    toastOpen.set(false);
  };

  const showToast = (
    tone: "info" | "success" | "warning" | "danger",
    title: string,
    desc: string,
    autoDismissMs = 4500,
  ) => {
    const seq = ++toastSeq;
    if (toastTimer !== null) {
      clearTimeout(toastTimer);
      toastTimer = null;
    }
    toastTone.set(tone);
    toastTitle.set(title);
    toastDesc.set(desc);
    toastOpen.set(true);
    if (autoDismissMs > 0) {
      toastTimer = setTimeout(() => {
        if (toastSeq === seq) {
          toastOpen.set(false);
          toastTimer = null;
        }
      }, autoDismissMs);
    }
  };

  const persistInstancesPreference = (patch: {
    instancesViewMode?: InstancesViewMode;
    instancesSortMode?: InstancesSortMode;
  }) => {
    try {
      const updated = LauncherSettings.updateGeneral(patch);
      props.onSettingsChange?.(updated);
    } catch (err) {
      showToast(
        "danger",
        "保存实例列表偏好失败",
        err instanceof Error ? err.message : String(err),
      );
    }
  };

  const toggleViewMode = () => {
    const next: InstancesViewMode = viewMode() === "cards" ? "list" : "cards";
    persistInstancesPreference({ instancesViewMode: next });
  };

  const setSortMode = (next: InstancesSortMode) => {
    if (next === sortMode()) return;
    persistInstancesPreference({ instancesSortMode: next });
  };

  const INSTANCES_SCOPE_ID = "instances";
  useFocusScope({
    id: INSTANCES_SCOPE_ID,
    defaultFocusId: "instances.create",
    onBack: () => {
      if (creating()) {
        exitCreateFlow();
      } else if (detailInstanceId() !== null) {
        closeDetail();
      }
    },
    onPrimaryAction: () => {
      if (!creating() && detailInstanceId() === null) {
        enterCreateFlow();
      }
    },
    onContextAction: () => {
      if (!creating() && detailInstanceId() === null) {
        toggleViewMode();
      }
    },
    legend: () => {
      if (creating() || detailInstanceId() !== null) {
        return [
          { action: "confirm", label: "确认" },
          { action: "back", label: "返回实例列表" },
        ];
      }
      return [
        { action: "confirm", label: "确认" },
        { action: "primary_action", label: "快速新建" },
        { action: "context_action", label: "切换视图" },
        { action: "tab_next", label: "切换页面" },
      ];
    },
  });

  const viewToggleFocus = useFocusable(INSTANCES_SCOPE_ID, "instances.view_toggle", {
    onActivate: () => toggleViewMode(),
  });
  const createInstanceFocus = useFocusable(INSTANCES_SCOPE_ID, "instances.create", {
    autoFocus: true,
    onActivate: () => enterCreateFlow(),
  });

  const emptyCreateFocus = useFocusable(INSTANCES_SCOPE_ID, "instances.empty_create", {
    onActivate: () => enterCreateFlow(),
  });

  const exitCreateFlow = () => {
    creating.set(false);
    props.onSubpageHeaderChange(null);
  };

  const enterCreateFlow = () => {
    coverHero.cancel();
    detailInstanceId.set(null);
    creating.set(true);
    props.onSubpageHeaderChange({
      title: "新建实例",
      backLabel: "返回实例列表",
      onBack: exitCreateFlow,
      action: null,
    });
  };

  const openDetail = (
    id: string,
    section: InstanceDetailSection = "overview",
    animateCover = true,
  ) => {
    const target = props.instances().find((inst) => inst.id === id);
    if (!target) return;
    if (target.status === "installing") {
      props.onOpenTaskDrawer();
      return;
    }

    const commitOpen = () => {
      const selected = props.selectedInstanceId() === target.id;
      creating.set(false);
      detailInitialSection.set(section);
      detailSectionSeq += 1;
      detailSectionRequest.set({ section, seq: detailSectionSeq });
      props.onSubpageHeaderChange({
        title: target.name,
        backLabel: "返回实例列表",
        onBack: closeDetail,
        steps: null,
        action: {
          label: selected ? "返回首页启动" : "设为首页实例",
          accent: true,
          onPress: () => {
            closeDetail();
            props.onSelect(target.id);
          },
        },
      });
      detailInstanceId.set(id);
    };

    if (!animateCover) {
      coverHero.cancel();
      commitOpen();
      return;
    }

    const cover = resolveInstanceCover(
      target.gameVersion,
      versionGroups,
      sharedVersionArtworkUris(),
    );
    ensureVersionGroupArtwork(cover.groupId);
    coverHero.beginFromInstance(
      id,
      { groupId: cover.groupId, artworkSrc: cover.artworkSrc },
      Boolean(props.settings().reducedMotion),
      commitOpen,
    );
  };

  let lastConsumedCreateSeq = 0;
  effect(() => {
    const target = props.requestedDetailTarget?.();
    if (!target || target.seq === lastConsumedDetailSeq) return;
    lastConsumedDetailSeq = target.seq;
    openDetail(target.instanceId, target.section, false);
    props.onConsumeDetailTarget?.();
  });
  effect(() => {
    const reqSeq = props.requestedCreateSeq?.() ?? 0;
    if (reqSeq <= 0 || reqSeq === lastConsumedCreateSeq) return;
    lastConsumedCreateSeq = reqSeq;
    queueMicrotask(() => {
      enterCreateFlow();
      props.onConsumeCreateRequest?.();
    });
  });

  const closeDetail = () => {
    coverHero.cancel();
    detailInstanceId.set(null);
    props.onSubpageHeaderChange(null);
  };

  const handleCreated = (draft: CreateInstanceDraft) => {
    props.onCreate(draft);
    exitCreateFlow();
  };

  const handleModpackCreated = (result: ModpackInstallResultDto) => {
    props.onRefreshInstances();
    props.onPinHomeDefault(result.instance.id);
    props.onDownloadStarted?.();
    exitCreateFlow();
    props.onOpenTaskDrawer();
    showToast(
      "success",
      `开始安装整合包：${result.instance.name}`,
      `${result.projectTitle} ${result.versionNumber}（共 ${result.totalFiles} 个客户端文件），正在后台解压并部署核心。`,
    );
  };

  const handleDeleteFromDetail = (id: string) => {
    props.onDelete(id);
    closeDetail();
  };

  const handlePinHomeDefault = (inst: InstanceDto) => {
    if (props.selectedInstanceId() === inst.id) {
      showToast("info", "已是首页默认实例", `「${inst.name}」当前已设为首页启动实例。`);
      return;
    }
    props.onPinHomeDefault(inst.id);
    showToast("success", "已设为首页默认实例", `「${inst.name}」已切换为首页默认启动目标。`);
  };

  const handlePrimaryAction = (inst: InstanceDto) => {
    if (inst.status === "installing") {
      props.onOpenTaskDrawer();
      return;
    }
    if (inst.status === "running") {
      props.onStop(inst.id);
      showToast(
        "warning",
        `正在停止游戏：${inst.name}`,
        "已向运行中的 Minecraft 进程发送终止信号。",
      );
      return;
    }
    if (inst.status === "draft" || inst.status === "broken") {
      props.onDeploy(inst.id);
      showToast(
        "info",
        inst.status === "broken" ? `开始修复部署：${inst.name}` : `开始部署：${inst.name}`,
        `正在后台下载并部署 ${buildDeploySummary(inst)} 核心与共享资源池。`,
      );
      return;
    }
    if (props.activeAccount() === null) {
      props.onRequireLogin();
      showToast(
        "info",
        "请先登录微软正版账号",
        "启动游戏前需要先登录已拥有 Minecraft 的微软账号。",
      );
      return;
    }
    if (launchingId() !== null) return;
    launchingId.set(inst.id);
    void props
      .onLaunch(inst.id)
      .then((res) => {
        const pidLabel = res.pid != null ? ` · PID ${res.pid}` : "";
        showToast(
          "success",
          `已启动游戏：${inst.name}`,
          `账号 ${res.username} · Java ${res.javaVersion}${pidLabel}`,
        );
      })
      .catch((err) => {
        showToast(
          "danger",
          `启动失败：${inst.name}`,
          err instanceof Error ? err.message : String(err),
        );
      })
      .finally(() => {
        launchingId.set(null);
      });
  };

  const detailInstance = (): InstanceDto | null => {
    const id = detailInstanceId();
    if (!id) return null;
    return props.instances().find((inst) => inst.id === id) ?? null;
  };

  const columns = () => computeCardColumns(safeViewportSize().width);
  const cardCoverHeight = () => {
    const cols = columns();
    const usableWidth = Math.max(480, safeViewportSize().width - 32 - (cols - 1) * 16);
    return Math.round(Math.max(118, Math.min(224, (usableWidth / cols) * (9 / 16))));
  };

  return (
    <View class="flex-1 flex-col w-full min-h-0">
      {creating() ? (
        <CreateInstanceFlow
          defaultMemoryMaxMb={() => props.settings().defaultMemoryMaxMb}
          uiScale={() => props.settings().uiScale || 1}
          locale={() => props.effectiveLocale?.() ?? props.settings().locale ?? "zh-CN"}
          showSnapshots={() => props.settings().showSnapshots}
          showOldVersions={() => props.settings().showOldVersions}
          onCancel={exitCreateFlow}
          onCreate={handleCreated}
          onModpackCreated={handleModpackCreated}
          onHeaderChange={props.onSubpageHeaderChange}
        />
      ) : detailInstanceId() !== null ? (
        <InstanceDetailPage
          instance={() => detailInstance() ?? props.instances()[0]!}
          isSelectedForHome={() => props.selectedInstanceId() === detailInstanceId()}
          activeAccount={props.activeAccount}
          settings={props.settings}
          initialSection={detailInitialSection()}
          requestedSection={() => detailSectionRequest()}
          versionGroups={versionGroups}
          artworkUris={sharedVersionArtworkUris}
          onEnsureArtwork={ensureVersionGroupArtwork}
          onBack={closeDetail}
          onSelectForHome={(id) => {
            closeDetail();
            props.onSelect(id);
          }}
          onUpdate={props.onUpdate}
          onDelete={handleDeleteFromDetail}
          onDeploy={props.onDeploy}
          onLaunch={props.onLaunch}
          onStop={props.onStop}
          onRequireLogin={props.onRequireLogin}
          onRefreshInstances={props.onRefreshInstances}
          onOpenTaskDrawer={props.onOpenTaskDrawer}
          onDownloadStarted={props.onDownloadStarted}
          onBackdropChange={props.onBackdropChange}
          onHeaderChange={props.onSubpageHeaderChange}
          onCoverRef={coverHero.bindDestinationRef}
          hideCover={coverHero.isHidingDestination}
          contentOpacity={coverHero.detailContentOpacity}
        />
      ) : (
        <View class="flex-1 flex-col gap-4 w-full min-h-0">
          {/* Bedrock 1.27 PlayScreen.AllWorldsTab.ButtonHeader (`Tse` / `Yse` / `Pse`):
              top-left 48×48pt layout toggle + persisted sort selector, right-aligned 256pt primary CTA. */}
          <View class="flex-row items-center justify-between gap-4 shrink-0 w-full">
            <View class="flex-row items-center gap-3 shrink-0">
              <IconButton
                {...viewToggleFocus}
                variant="neutral"
                size="md"
                accessibilityLabel={
                  viewMode() === "cards" ? "切换到列表模式" : "切换到卡片模式"
                }
                onPress={toggleViewMode}
              >
                <OreIcon
                  name={viewMode() === "cards" ? "layout-grid" : "list"}
                  size={20}
                  color="#FFFFFF"
                />
              </IconButton>
              <View style={{ width: Math.round(160 * uiScale()) }}>
                <FocusableSelect
                  scopeId={INSTANCES_SCOPE_ID}
                  focusId="instances.sort"
                  size="md"
                  value={() => sortModeToLabel(sortMode())}
                  options={() =>
                    INSTANCE_SORT_OPTIONS.map((opt) => ({ value: opt.label }))
                  }
                  accessibilityLabel="实例排序方式"
                  onChange={(label) => setSortMode(labelToSortMode(label))}
                />
              </View>
            </View>
            <View class="flex-1 flex-row items-center justify-end gap-4">
              <View style={{ flex: 1, maxWidth: 256 }}>
                <Button
                  {...createInstanceFocus}
                  variant="primary"
                  size="md"
                  fullWidth={true}
                  prefix={<OreIcon name="plus" size={16} color="#FFFFFF" />}
                  onPress={enterCreateFlow}
                >
                  新建实例
                </Button>
              </View>
            </View>
          </View>

          <ScrollArea accessibilityLabel="实例列表内容">
            {sortedInstances().length === 0 ? (
              <View class="flex-col pb-4 w-full">
                <EmptyState
                  title="还没有已部署的实例"
                  description="点击右上角「新建实例」进入创建向导，或返回首页通过实例选择弹窗快速创建。"
                  bordered={true}
                  action={
                    /* Bedrock 1.27 EmptyStateMessage.ButtonsWrapper (`fP`):
                       single CTA spans 70% up to `32rem` (320pt). */
                    <View style={{ width: "70%", maxWidth: 320 }}>
                      <Button
                        {...emptyCreateFocus}
                        variant="primary"
                        size="md"
                        fullWidth={true}
                        onPress={enterCreateFlow}
                      >
                        立即创建
                      </Button>
                    </View>
                  }
                />
              </View>
            ) : viewMode() === "cards" ? (
              /* Bedrock 1.27 AllWorldsTab Card Grid (`Cde`): 2 / 3 / 4 responsive columns */
              <View class="flex-col gap-4 pt-0.5 pb-4 w-full">
                {chunkIntoRows(sortedInstances(), columns()).map((row) => {
                  const colCount = columns();
                  const spacers = Math.max(0, colCount - row.length);
                  return (
                    <View class="flex-row items-stretch gap-4 w-full">
                      {row.map((inst) => (
                        <InstanceCardItem
                          scopeId={INSTANCES_SCOPE_ID}
                          instance={inst}
                          isSelected={props.selectedInstanceId() === inst.id}
                          coverHeight={cardCoverHeight}
                          tasks={props.tasks}
                          onCoverRef={coverHero.registerSourceRef}
                          onOpenDetail={(id) => openDetail(id)}
                          onOpenTaskDrawer={props.onOpenTaskDrawer}
                          onCancelDeploy={props.onCancelDeploy}
                        />
                      ))}
                      {Array.from({ length: spacers }).map(() => (
                        <View style={{ flex: 1, minWidth: 0 }} />
                      ))}
                    </View>
                  );
                })}
              </View>
            ) : (
              /* Bedrock 1.27 AllWorldsTab List Mode (`ide` / `G5` WorldListItem):
                 shared `InstanceListRow` with 120×68pt cover thumbnail, focus nav & trailing actions. */
              <View class="flex-col pt-0.5 pb-4 w-full">
                {sortedInstances().map((inst, idx) => {
                  const isSelected = props.selectedInstanceId() === inst.id;
                  const isInstalling = inst.status === "installing";
                  return (
                    <InstanceListRow
                      instance={inst}
                      index={idx}
                      isSelected={isSelected}
                      scopeId={INSTANCES_SCOPE_ID}
                      focusId={`instances.row.${inst.id}`}
                      versionGroups={versionGroups}
                      artworkUris={sharedVersionArtworkUris}
                      onEnsureArtwork={ensureVersionGroupArtwork}
                      coverRef={(node) => coverHero.registerSourceRef(inst.id, node)}
                      onPress={() => openDetail(inst.id)}
                      additionalAction={
                        <InstanceActionControls
                          scopeId={INSTANCES_SCOPE_ID}
                          instance={inst}
                          isSelected={isSelected}
                          isInstalling={isInstalling}
                          launchingId={launchingId}
                          actionWidth={120}
                          onPrimaryAction={handlePrimaryAction}
                          onPinHomeDefault={handlePinHomeDefault}
                        />
                      }
                      installingTasks={props.tasks}
                      onOpenTaskDrawer={props.onOpenTaskDrawer}
                      onCancelDeploy={() => props.onCancelDeploy(inst.id)}
                    />
                  );
                })}
              </View>
            )}
          </ScrollArea>
        </View>
      )}

      {coverHero.active() ? (
        <CoverHeroOverlay snapshot={coverHero.active()!} />
      ) : null}

      {/* Bottom-floating Toast overlay (never pushes layout or spans full window width) */}
      {toastOpen() ? (
        <View
          style={{
            position: "absolute",
            left: 16,
            right: 16,
            bottom: 16,
            alignItems: "center",
            pointerEvents: "none",
            zIndex: 60,
          }}
        >
          <View
            style={{
              width: "100%",
              maxWidth: 640,
              pointerEvents: "auto",
            }}
          >
            <Toast
              open={true}
              tone={toastTone()}
              title={toastTitle()}
              description={toastDesc()}
              onDismiss={dismissToast}
            />
          </View>
        </View>
      ) : null}
    </View>
  );
}
