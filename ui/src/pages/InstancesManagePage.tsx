import { Text, View, cleanup, effect, signal } from "nsh";
import {
  Button,
  EmptyState,
  IconButton,
  ScrollArea,
  Toast,
} from "nsh-oreui";
import {
  settingsBridge,
  type AccountDto,
  type BackdropStateDto,
  type InstanceDto,
  type LaunchResultDto,
  type ModpackInstallResultDto,
  type SettingsDto,
  type TaskDto,
  type UpdateInstanceInputDto,
} from "../bridge";
import {
  CoverHeroOverlay,
  createCoverHeroController,
} from "../components/CoverHeroTransition";
import {
  CreateInstanceFlow,
  type CreateInstanceDraft,
} from "../components/CreateInstanceFlow";
import { InstanceListRow } from "../components/InstanceListRow";
import { OreIcon } from "../components/OreIcon";
import {
  type FocusableRefLike,
  FocusableSelect,
  useFocusScope,
  useFocusable,
} from "../focus";
import { t } from "../i18n";
import type { SubpageHeaderConfig } from "../layout/AppShell";
import { TYPO } from "../layout/typography";
import { safeViewportSize } from "../layout/windowChrome";
import {
  ensureVersionGroupArtwork,
  getCachedVersionGroups,
  sharedVersionArtworkUris,
} from "../utils/instanceVisuals";
import { resolveInstanceCover } from "../utils/versionCover";
import {
  InstanceActionControls,
  InstanceCardItem,
  INSTANCE_SORT_MODES,
  type InstancesSortMode,
  type InstancesViewMode,
  chunkIntoRows,
  computeCardColumns,
  labelToSortMode,
  normalizeSortMode,
  normalizeViewMode,
  sortInstances,
  sortModeToLabel,
} from "./instances/InstanceCardComponents";
import {
  InstanceDetailPage,
  type InstanceDetailSection,
} from "./InstanceDetailPage";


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
      const updated = settingsBridge.updateGeneral(patch);
      props.onSettingsChange?.(updated);
    } catch (err) {
      showToast(
        "danger",
        t("instances.list.toast.save_pref_failed"),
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
          { action: "confirm", label: t("common.confirm") },
          { action: "back", label: t("instances.list.back_to_list") },
        ];
      }
      return [
        { action: "confirm", label: t("common.confirm") },
        { action: "primary_action", label: t("instances.list.legend_quick_create") },
        { action: "context_action", label: t("instances.list.legend_toggle_view") },
        { action: "tab_next", label: t("legend.switch_page") },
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
      title: t("instances.actions.new_instance"),
      backLabel: t("instances.list.back_to_list"),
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
        backLabel: t("instances.list.back_to_list"),
        onBack: closeDetail,
        steps: null,
        action: {
          label: selected
            ? t("instances.list.header_launch_from_home")
            : t("instances.list.header_pin_home"),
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
      t("instances.list.toast.modpack_install_title", {
        name: result.instance.name,
      }),
      t("instances.list.toast.modpack_install_desc", {
        project: result.projectTitle,
        version: result.versionNumber,
        count: result.totalFiles,
      }),
    );
  };

  const handleImportCreated = (result: import("../bridge").ImportInstanceResultDto) => {
    props.onRefreshInstances();
    props.onPinHomeDefault(result.instance.id);
    props.onDownloadStarted?.();
    exitCreateFlow();
    props.onOpenTaskDrawer();
    showToast(
      result.restrictedFiles.length > 0 ? "warning" : "success",
      t("import.toast.started_title", { name: result.instance.name }),
      result.restrictedFiles.length > 0
        ? t("import.toast.started_restricted_desc", {
            count: result.restrictedFiles.length,
          })
        : t("import.toast.started_desc", { count: result.totalFiles }),
    );
  };

  const handleDeleteFromDetail = (id: string) => {
    props.onDelete(id);
    closeDetail();
  };

  const handlePinHomeDefault = (inst: InstanceDto) => {
    if (props.selectedInstanceId() === inst.id) {
      showToast(
        "info",
        t("instances.list.toast.already_default_title"),
        t("instances.list.toast.already_default_desc", { name: inst.name }),
      );
      return;
    }
    props.onPinHomeDefault(inst.id);
    showToast(
      "success",
      t("instances.list.toast.pinned_default_title"),
      t("instances.list.toast.pinned_default_desc", { name: inst.name }),
    );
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
        t("home.toast.stopping_title", { name: inst.name }),
        t("home.toast.stopping_desc"),
      );
      return;
    }
    if (inst.status === "draft" || inst.status === "broken") {
      props.onDeploy(inst.id);
      showToast(
        "info",
        inst.status === "broken"
          ? t("instances.list.toast.repair_start_title", { name: inst.name })
          : t("home.toast.deploying_title", { name: inst.name }),
        t("instances.list.toast.deploy_start_desc", {
          summary: buildDeploySummary(inst),
        }),
      );
      return;
    }
    if (props.activeAccount() === null) {
      props.onRequireLogin();
      showToast(
        "info",
        t("home.toast.login_required_title"),
        t("instances.list.toast.login_required_desc"),
      );
      return;
    }
    if (launchingId() !== null) return;
    launchingId.set(inst.id);
    void props
      .onLaunch(inst.id)
      .then((res) => {
        const pidLabel =
          res.pid != null ? t("home.toast.launched_desc_pid", { pid: res.pid }) : "";
        showToast(
          "success",
          t("home.toast.launched_title", { name: inst.name }),
          t("home.toast.launched_desc", {
            username: res.username,
            java: res.javaVersion,
            pid: pidLabel,
          }),
        );
      })
      .catch((err) => {
        showToast(
          "danger",
          t("home.toast.launch_failed_title", { name: inst.name }),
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
          onImportCreated={handleImportCreated}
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
                  viewMode() === "cards"
                    ? t("instances.actions.switch_to_list_a11y")
                    : t("instances.actions.switch_to_cards_a11y")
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
                    INSTANCE_SORT_MODES.map((mode) => ({
                      value: sortModeToLabel(mode),
                    }))
                  }
                  accessibilityLabel={t("instances.sort.a11y")}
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
                  {t("instances.actions.new_instance")}
                </Button>
              </View>
            </View>
          </View>

          <ScrollArea accessibilityLabel={t("instances.list.scroll_a11y")}>
            {sortedInstances().length === 0 ? (
              <View class="flex-col pb-4 w-full">
                <EmptyState
                  title={t("instances.list.empty_title")}
                  description={t("instances.list.empty_desc")}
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
                        {t("instances.actions.create_now")}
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
