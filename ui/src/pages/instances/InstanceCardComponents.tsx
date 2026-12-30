import { Text, View, cleanup } from "nsh";
import { Button, DetailedCard, IconButton, ProgressBar } from "nsh-oreui";
import type { InstanceDto, TaskDto, VersionGroupDto } from "../../bridge";
import { renderInstanceStatusBadge } from "../../components/InstanceListRow";
import { OreIcon } from "../../components/OreIcon";
import { VersionCoverArt } from "../../components/VersionCoverArt";
import { type FocusableRefLike, useFocusable } from "../../focus";
import { t } from "../../i18n";
import { TYPO } from "../../layout/typography";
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
} from "../../utils/instanceVisuals";
import { resolveInstanceCover } from "../../utils/versionCover";

export type InstancesViewMode = "cards" | "list";
export type InstancesSortMode = "created_at" | "last_played" | "play_time";

export const INSTANCE_SORT_MODES: readonly InstancesSortMode[] = [
  "created_at",
  "last_played",
  "play_time",
];

export function normalizeViewMode(raw: string | undefined): InstancesViewMode {
  return raw === "list" ? "list" : "cards";
}

export function normalizeSortMode(raw: string | undefined): InstancesSortMode {
  if (raw === "created_at" || raw === "play_time" || raw === "last_played") {
    return raw;
  }
  return "last_played";
}

export function sortModeToLabel(mode: InstancesSortMode): string {
  switch (mode) {
    case "created_at":
      return t("instances.sort.created_at");
    case "play_time":
      return t("instances.sort.play_time");
    default:
      return t("instances.sort.last_played");
  }
}

export function labelToSortMode(label: string): InstancesSortMode {
  return (
    INSTANCE_SORT_MODES.find((mode) => sortModeToLabel(mode) === label) ??
    "last_played"
  );
}

export function sortInstances(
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

export function InstanceCardInstallingOverlay(props: {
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
      accessibilityLabel={t("instances.overlay.mask_a11y", {
        name: props.instanceName,
      })}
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
          accessibilityLabel={t("instances.overlay.progress_a11y", {
            name: props.instanceName,
          })}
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
            {t("instances.overlay.view_progress")}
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
            {t("instances.overlay.cancel_deploy")}
          </Button>
        </View>
      </View>
    </View>
  );
}

/**
 * Reusable focus-aware primary action + ★ default-pin controls for both Card and List modes.
 */
export function InstanceActionControls(props: {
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
          {t("instances.actions.stop")}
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
          {t("instances.actions.repair_deploy")}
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
          {t("instances.actions.deploy")}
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
        {t("instances.actions.launch")}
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
              ? t("instances.actions.already_home_default_a11y", { name: inst.name })
              : t("instances.actions.pin_home_default_a11y", { name: inst.name })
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
export function InstanceCardItem(props: {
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
            : renderInstanceStatusBadge(inst, props.isSelected, false)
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

export function computeCardColumns(viewportWidth: number): number {
  if (viewportWidth >= 1520) return 4;
  if (viewportWidth >= 1040) return 3;
  return 2;
}

export function chunkIntoRows<T>(items: T[], columns: number): T[][] {
  const rows: T[][] = [];
  for (let i = 0; i < items.length; i += columns) {
    rows.push(items.slice(i, i + columns));
  }
  return rows;
}
