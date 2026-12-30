import { Text, View, signal } from "nsh";
import { Button, ListItem, ProgressBar, Tag } from "nsh-oreui";
import type { InstanceDto, TaskDto, VersionGroupDto } from "ore/launcher";
import { type FocusableRefLike, useFocusable } from "../focus";
import { t } from "../i18n";
import { TYPO } from "../layout/typography";
import {
  buildCoverTagLabel,
  ensureVersionGroupArtwork,
  findActiveInstallTask,
  formatInstallingSubline,
  getCachedVersionGroups,
  resolveStatusVisual,
  sharedVersionArtworkUris,
} from "../utils/instanceVisuals";
import { resolveInstanceCover } from "../utils/versionCover";
import { OreIcon } from "./OreIcon";
import { VersionCoverArt } from "./VersionCoverArt";

export function renderInstanceStatusBadge(
  inst: InstanceDto,
  isSelected: boolean,
  isInstalling: boolean,
  selectedLabel?: string,
) {
  if (isInstalling) {
    return <Tag tone="info" outlined={true} label={t("instances.badge.downloading")} />;
  }
  if (inst.status === "running") {
    return <Tag tone="success" outlined={true} label={t("instances.badge.running")} />;
  }
  if (inst.status === "broken") {
    return <Tag tone="warning" outlined={true} label={t("instances.badge.broken")} />;
  }
  if (inst.status === "draft") {
    return <Tag tone="warning" outlined={true} label={t("instances.badge.draft")} />;
  }
  if (isSelected) {
    return (
      <Tag
        tone="primary"
        outlined={true}
        label={selectedLabel ?? t("instances.badge.default")}
      />
    );
  }
  return null;
}

/**
 * Stably-mounted List Mode installing overlay (`遮罩`) with leaf-only reactive telemetry
 * so 300ms progress ticks never remount the overlay or its buttons.
 */
export function InstanceRowInstallingOverlay(props: {
  scopeId?: string;
  instanceId: string;
  instanceName: string;
  tasks: () => TaskDto[];
  onOpenTaskDrawer: () => void;
  onCancelDeploy: () => void;
}) {
  const info = () =>
    formatInstallingSubline(findActiveInstallTask(props.tasks(), props.instanceId));

  const viewFocus = props.scopeId
    ? useFocusable(props.scopeId, `inst.overlay.view.${props.instanceId}`, {
        onActivate: props.onOpenTaskDrawer,
      })
    : {};
  const cancelFocus = props.scopeId
    ? useFocusable(props.scopeId, `inst.overlay.cancel.${props.instanceId}`, {
        onActivate: props.onCancelDeploy,
      })
    : {};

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
        paddingHorizontal: 16,
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 16,
      }}
    >
      <View class="flex-row items-center gap-3 flex-1 min-w-0">
        <View
          style={{
            width: 32,
            height: 32,
            backgroundColor: "#1E4623",
            borderWidth: 2,
            borderColor: "#3C8527",
            alignItems: "center",
            justifyContent: "center",
            flexShrink: 0,
          }}
        >
          <OreIcon name="download" size={16} color="#7EE05A" />
        </View>
        <View class="flex-col flex-1 min-w-0 gap-1">
          <View class="flex-row items-center gap-2">
            <Text style={{ ...TYPO.body, color: "#7EE05A" }}>
              {info().headline}
            </Text>
            <Text class="truncate" style={TYPO.body}>
              {props.instanceName}
            </Text>
          </View>
          <Text class="truncate" style={TYPO.caption}>
            {info().detail}
          </Text>
        </View>
      </View>

      <View style={{ width: 180, flexShrink: 0 }}>
        <ProgressBar
          value={info().pct}
          max={100}
          showPercentage={false}
          accessibilityLabel={t("instances.overlay.progress_a11y", {
            name: props.instanceName,
          })}
        />
      </View>

      <View class="flex-row items-center gap-2 shrink-0">
        <View style={{ width: 96 }}>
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
        <View style={{ width: 96 }}>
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

export interface InstanceListRowProps {
  instance: InstanceDto;
  index: number;
  isSelected: boolean;
  /** FocusScope ID this row belongs to (enables full 2D keyboard/gamepad focus navigation). */
  scopeId: string;
  /** Stable focus node ID inside `scopeId`. */
  focusId: string;
  autoFocus?: boolean;
  /** Compact 16:9 cover thumbnail (`96×54pt`) for modal dialogs; default `120×68pt` for full page. */
  compact?: boolean;
  selectedBadgeLabel?: string;
  /** Optional version groups override (defaults to shared cached catalog). */
  versionGroups?: VersionGroupDto[];
  /** Optional reactive artwork map override (defaults to shared cache). */
  artworkUris?: () => Record<string, string>;
  onEnsureArtwork?: (groupId: string) => void;
  onPress: () => void;
  /** Optional ref bound to the thumbnail cover for shared-element Hero measurement. */
  coverRef?: (node: FocusableRefLike | null) => void;
  /** Optional separated right-hand action slot (used on InstancesManagePage for Launch/Pin). */
  additionalAction?: JSX.Element;
  /** Optional installing overlay props (used on InstancesManagePage). */
  installingTasks?: () => TaskDto[];
  onOpenTaskDrawer?: () => void;
  onCancelDeploy?: () => void;
}

/**
 * Shared Bedrock 1.27 `AllWorldsTab` List Mode instance row reused across both
 * `InstancesManagePage` (List Mode) and `InstanceSelectorDialog` (Home quick-switcher).
 *
 * Includes 16:9 `VersionCoverArt` thumbnail, unified version/loader/playtime metadata,
 * status/default badge, seamless `-2px` overlapping row borders, and native 2D focus navigation.
 */
export function InstanceListRow(props: InstanceListRowProps) {
  const inst = props.instance;
  const isInstalling = inst.status === "installing";
  const statusVis = resolveStatusVisual(inst);
  const groups = props.versionGroups ?? getCachedVersionGroups();
  const readArtworks = props.artworkUris ?? sharedVersionArtworkUris;
  const ensureArtwork = props.onEnsureArtwork ?? ensureVersionGroupArtwork;

  const cover = () => resolveInstanceCover(inst.gameVersion, groups, readArtworks());
  ensureArtwork(cover().groupId);

  const thumbW = props.compact ? 96 : 120;
  const thumbH = props.compact ? 54 : 68;

  const rowFocused = signal(false);
  const rowFocus = useFocusable(props.scopeId, props.focusId, {
    autoFocus: props.autoFocus,
    isDisabled: () => isInstalling && Boolean(props.installingTasks),
    onActivate: props.onPress,
    onFocusChange: (focused) => rowFocused.set(focused),
  });

  const showOverlay =
    isInstalling &&
    Boolean(props.installingTasks) &&
    Boolean(props.onOpenTaskDrawer) &&
    Boolean(props.onCancelDeploy);

  return (
    <View
      style={{
        width: "100%",
        marginTop: props.index > 0 ? -2 : 0,
        position: "relative",
        zIndex: rowFocused() ? 10 : 0,
      }}
    >
      <ListItem
        {...rowFocus}
        title={inst.name}
        description={`${buildCoverTagLabel(inst)} · ${statusVis.text}`}
        isSelected={props.isSelected}
        onPress={props.onPress}
        leading={
          <View
            ref={props.coverRef}
            style={{
              width: thumbW,
              height: thumbH,
              flexShrink: 0,
              borderWidth: 2,
              borderColor: "#1E1E1F",
              overflow: "hidden",
            }}
          >
            <VersionCoverArt
              groupId={() => cover().groupId}
              artworkSrc={() => cover().artworkSrc}
              height={thumbH - 4}
            />
          </View>
        }
        trailing={
          showOverlay
            ? null
            : renderInstanceStatusBadge(
                inst,
                props.isSelected,
                isInstalling,
                props.selectedBadgeLabel,
              )
        }
        additionalAction={props.additionalAction}
      />

      {showOverlay ? (
        <InstanceRowInstallingOverlay
          scopeId={props.scopeId}
          instanceId={inst.id}
          instanceName={inst.name}
          tasks={props.installingTasks!}
          onOpenTaskDrawer={props.onOpenTaskDrawer!}
          onCancelDeploy={props.onCancelDeploy!}
        />
      ) : null}
    </View>
  );
}
