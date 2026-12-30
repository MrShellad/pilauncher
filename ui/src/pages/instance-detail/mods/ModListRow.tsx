import { Image, Text, View, signal } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { IconButton, Switch, Tag } from "nsh-oreui";
import type { InstalledModDto, ModDependencyDto } from "ore/launcher";
import { OreIcon } from "../../../components/OreIcon";
import { effectiveInputMode, useFocusable, useSwitchFocus } from "../../../focus";
import { t } from "../../../i18n";
import { TYPO } from "../../../layout/typography";
import { formatModFileSize } from "./modsState";

export interface ModListRowProps {
  scopeId: string;
  mod: InstalledModDto;
  missingDeps: readonly ModDependencyDto[];
  busy: boolean;
  updating: boolean;
  onInspect: () => void;
  onToggle: (nextEnabled: boolean) => void;
  onUpdate: () => void;
}

function buildModSubtitle(mod: InstalledModDto): string {
  const parts: string[] = [];
  const ver = mod.version.trim();
  if (ver.length > 0) {
    if (ver.toLowerCase() === "unknown") {
      parts.push(t("instanceDetail.mods.unknown_version"));
    } else {
      parts.push(ver.startsWith("v") ? ver : `v${ver}`);
    }
  }
  if (mod.authors.length > 0) {
    const shown = mod.authors.slice(0, 2).join(", ");
    parts.push(
      mod.authors.length > 2
        ? t("instanceDetail.mods.authors_more", { authors: shown })
        : shown,
    );
  }
  parts.push(formatModFileSize(mod.sizeBytes));
  if (!mod.enabled) {
    parts.push(t("instanceDetail.mods.filter_disabled"));
  }
  return parts.join(" · ");
}

/**
 * Pixel-aligned flat `2px` `#1E1E1F` black-outlined Mod Management row:
 * - Fixed `68px` outer height (`2px` borders + `64px` inner height = `8px` pad + `48px` icon + `8px` pad);
 * - Overlaid `4px` left rail (`#FFB74D` missing deps / `#52A535` update available) so every row's
 *   `48×48` icon and far-right `92px` `Switch` column stay strictly pixel-aligned on X;
 * - Strictly non-nested sibling controls (`BaseButton` inspect area + optional `56px` update cell +
 *   fixed `92px` `Switch` cell); destructive deletion lives exclusively inside `ModDetailDrawer`.
 */
export function ModListRow(props: ModListRowProps) {
  const { mod, missingDeps } = props;
  const rowKey = mod.fileName.replace(/\.disabled$/i, "");
  const hasMissingDeps = missingDeps.length > 0;
  const hasUpdate = Boolean(mod.updateVersionId);
  const rowBg = mod.enabled ? "#313233" : "#2B2C2E";
  const rowHoverClass = mod.enabled
    ? "bg-[#313233] hover:bg-[#3A3B3D] active:bg-[#242526]"
    : "bg-[#2B2C2E] hover:bg-[#333436] active:bg-[#222325]";

  const rowFocused = signal(false);
  const showInspectFocusRing = () =>
    rowFocused() &&
    (effectiveInputMode() === "keyboard" || effectiveInputMode() === "gamepad");

  const inspectFocus = useFocusable(
    props.scopeId,
    `instance_detail.mods.row.${rowKey}.inspect`,
    {
      onActivate: () => props.onInspect(),
      onFocusChange: (focused) => rowFocused.set(focused),
    },
  );
  const updateFocus = useFocusable(
    props.scopeId,
    `instance_detail.mods.row.${rowKey}.update`,
    {
      isDisabled: () => !Boolean(props.mod.updateVersionId) || props.busy || props.updating,
      onActivate: () => props.onUpdate(),
    },
  );
  const toggleFocus = useSwitchFocus(
    props.scopeId,
    `instance_detail.mods.row.${rowKey}.toggle`,
    {
      isDisabled: () => props.busy || props.updating,
      onToggle: () => props.onToggle(!props.mod.enabled),
    },
  );

  const missingSummary = hasMissingDeps
    ? missingDeps.length === 1
      ? t("instanceDetail.mods.missing_dep_one", { title: missingDeps[0]!.title })
      : t("instanceDetail.mods.missing_dep_many", {
          title: missingDeps[0]!.title,
          more: missingDeps.length - 1,
        })
    : "";

  const updateLabel = mod.updateVersionNumber
    ? t("instanceDetail.mods.update_available_ver", { version: mod.updateVersionNumber })
    : t("instanceDetail.mods.update_available");

  const leftRailColor = hasMissingDeps
    ? "#FFB74D"
    : hasUpdate
      ? "#52A535"
      : null;

  return (
    <View
      style={{
        position: "relative",
        width: "100%",
        height: 68,
        backgroundColor: rowBg,
        borderWidth: 2,
        borderColor: "#1E1E1F",
        flexDirection: "row",
        alignItems: "stretch",
      }}
    >
      {/* Main pressable row area (non-nested sibling of trailing action cells) */}
      <BaseButton
        {...inspectFocus}
        accessibilityLabel={t("instanceDetail.mods.inspect_a11y", { name: mod.name })}
        class={`cursor-pointer ${rowHoverClass}`}
        style={{
          flex: 1,
          minWidth: 0,
          height: "100%",
          flexDirection: "row",
          alignItems: "center",
          gap: 12,
          borderWidth: 2,
          borderColor: showInspectFocusRing() ? "#FFFFFF" : "transparent",
          paddingLeft: 10,
          paddingRight: 14,
          paddingTop: 6,
          paddingBottom: 6,
        }}
        onPress={props.onInspect}
      >
        {/* 48×48 framed mod icon tile (`2px` border + `44×44` exact inner viewport) */}
        <View
          style={{
            width: 48,
            height: 48,
            flexShrink: 0,
            backgroundColor: "#242526",
            borderWidth: 2,
            borderColor: "#1E1E1F",
            alignItems: "center",
            justifyContent: "center",
            overflow: "hidden",
            opacity: mod.enabled ? 1 : 0.55,
          }}
        >
          {mod.iconUri ? (
            <Image
              src={mod.iconUri}
              style={{ width: 44, height: 44, objectFit: "contain" }}
              accessibilityLabel={t("instanceDetail.mods.icon_a11y", { name: mod.name })}
            />
          ) : (
            <OreIcon
              name="package"
              size={24}
              color={mod.enabled ? "#FFA94D" : "#787A7E"}
            />
          )}
        </View>

        {/* Two pixel-aligned single-line rows (`20px + 4px + 16px = 40px`, centered in `64px`) */}
        <View
          style={{
            flex: 1,
            minWidth: 0,
            flexDirection: "column",
            justifyContent: "center",
            gap: 4,
          }}
        >
          <View
            style={{
              width: "100%",
              minWidth: 0,
              flexDirection: "row",
              alignItems: "center",
              gap: 8,
            }}
          >
            <Text
              class="truncate"
              style={{
                fontSize: 16,
                lineHeight: 20,
                fontWeight: "400",
                color: mod.enabled ? "#FFFFFF" : "#8C8D90",
              }}
            >
              {mod.name}
            </Text>

            {!mod.enabled ? <Tag tone="neutral" label={t("common.disabled")} /> : null}
            {hasMissingDeps ? <Tag tone="warning" label={missingSummary} /> : null}
            {hasUpdate ? <Tag tone="primary" label={updateLabel} /> : null}
          </View>

          <Text
            class="truncate"
            style={{
              ...TYPO.caption,
              lineHeight: 16,
              color: mod.enabled ? "#B1B2B5" : "#787A7E",
            }}
          >
            {buildModSubtitle(mod)}
          </Text>
        </View>
      </BaseButton>

      {/* Overlaid 4px left status rail so icons stay strictly X-aligned */}
      {leftRailColor ? (
        <View
          style={{
            position: "absolute",
            left: 0,
            top: 0,
            bottom: 0,
            width: 4,
            backgroundColor: leftRailColor,
          }}
        />
      ) : null}

      {/* Optional sibling one-click Update button cell when a newer compatible release exists */}
      {hasUpdate ? (
        <View
          style={{
            width: 60,
            height: "100%",
            flexShrink: 0,
            borderLeftWidth: 2,
            borderColor: "#1E1E1F",
            backgroundColor: rowBg,
            alignItems: "center",
            justifyContent: "center",
          }}
        >
          <IconButton
            {...updateFocus}
            variant="primary"
            size="sm"
            isDisabled={props.busy || props.updating}
            accessibilityLabel={t("instanceDetail.mods.update_a11y", { name: mod.name })}
            onPress={props.onUpdate}
          >
            <OreIcon name="download" size={16} color="#FFFFFF" />
          </IconButton>
        </View>
      ) : null}

      {/* Fixed-width pixel-aligned Switch cell (non-nested sibling pinned to far right) */}
      <View
        style={{
          width: 92,
          height: "100%",
          flexShrink: 0,
          borderLeftWidth: 2,
          borderColor: "#1E1E1F",
          backgroundColor: rowBg,
          alignItems: "center",
          justifyContent: "center",
        }}
      >
        <Switch
          {...toggleFocus}
          checked={mod.enabled}
          isDisabled={props.busy || props.updating}
          accessibilityLabel={t("instanceDetail.mods.toggle_a11y", { name: mod.name })}
          onChange={({ checked }) => props.onToggle(checked)}
        />
      </View>
    </View>
  );
}
