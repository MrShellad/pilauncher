import { Image, Text, View, signal } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { Switch, Tag } from "nsh-oreui";
import type { InstalledPackDto } from "ore/launcher";
import { OreIcon } from "../../../components/OreIcon";
import { effectiveInputMode, useFocusable, useSwitchFocus } from "../../../focus";
import { t } from "../../../i18n";
import { TYPO } from "../../../layout/typography";
import {
  formatPackFileSize,
  type ContentPackKind,
  type PackKindCopy,
} from "./packsState";

export interface PackListRowProps {
  scopeId: string;
  kind: ContentPackKind;
  pack: InstalledPackDto;
  copy: PackKindCopy;
  busy: boolean;
  onInspect: () => void;
  onToggle: (nextEnabled: boolean) => void;
}

function buildPackSubtitle(pack: InstalledPackDto): string {
  const parts: string[] = [];
  const ver = pack.version?.trim();
  if (ver && ver.length > 0) {
    parts.push(ver.startsWith("v") ? ver : `v${ver}`);
  } else if (pack.packFormat != null) {
    parts.push(
      t("instanceDetail.packs.pack_format_short", { format: pack.packFormat }),
    );
  }
  if (pack.description && pack.description.trim().length > 0) {
    parts.push(pack.description.trim());
  }
  parts.push(formatPackFileSize(pack.sizeBytes));
  if (pack.isDirectory) {
    parts.push(t("instanceDetail.packs.folder_label"));
  }
  if (!pack.enabled) {
    parts.push(".disabled");
  }
  return parts.join(" · ");
}

/**
 * Pixel-aligned flat `2px` `#1E1E1F` black-outlined Resource Pack / Shader Pack row
 * matching `ModListRow` 1:1 (`68px` fixed height, `48×48` framed icon, even `16pt/12pt`
 * typography, fixed `92px` non-nested sibling `Switch` cell, no inline delete button).
 */
export function PackListRow(props: PackListRowProps) {
  const { pack, copy } = props;
  const rowKey = pack.fileName.replace(/\.disabled$/i, "");
  const rowBg = pack.enabled ? "#313233" : "#2B2C2E";
  const rowHoverClass = pack.enabled
    ? "bg-[#313233] hover:bg-[#3A3B3D] active:bg-[#242526]"
    : "bg-[#2B2C2E] hover:bg-[#333436] active:bg-[#222325]";

  const rowFocused = signal(false);
  const showInspectFocusRing = () =>
    rowFocused() &&
    (effectiveInputMode() === "keyboard" || effectiveInputMode() === "gamepad");

  const inspectFocus = useFocusable(
    props.scopeId,
    `instance_detail.packs.${props.kind}.row.${rowKey}.inspect`,
    {
      onActivate: () => props.onInspect(),
      onFocusChange: (focused) => rowFocused.set(focused),
    },
  );
  const toggleFocus = useSwitchFocus(
    props.scopeId,
    `instance_detail.packs.${props.kind}.row.${rowKey}.toggle`,
    {
      isDisabled: () => props.busy,
      onToggle: () => props.onToggle(!props.pack.enabled),
    },
  );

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
      {/* Main pressable inspect area (non-nested sibling of trailing Switch cell) */}
      <BaseButton
        {...inspectFocus}
        accessibilityLabel={copy.inspectA11y(pack.name)}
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
        {/* 48×48 framed pack icon tile (`2px` border + `44×44` inner viewport) */}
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
            opacity: pack.enabled ? 1 : 0.55,
          }}
        >
          {pack.iconUri ? (
            <Image
              src={pack.iconUri}
              style={{ width: 44, height: 44, objectFit: "contain" }}
              accessibilityLabel={t("instanceDetail.packs.icon_a11y", { name: pack.name })}
            />
          ) : (
            <OreIcon
              name={copy.fallbackIcon}
              size={24}
              color={pack.enabled ? copy.fallbackIconColor : "#787A7E"}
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
                color: pack.enabled ? "#FFFFFF" : "#8C8D90",
              }}
            >
              {pack.name}
            </Text>

            {!pack.enabled ? <Tag tone="neutral" label={t("common.disabled")} /> : null}
          </View>

          <Text
            class="truncate"
            style={{
              ...TYPO.caption,
              lineHeight: 16,
              color: pack.enabled ? "#B1B2B5" : "#787A7E",
            }}
          >
            {buildPackSubtitle(pack)}
          </Text>
        </View>
      </BaseButton>

      {/* Fixed-width pixel-aligned Switch cell (non-nested sibling) */}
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
          checked={pack.enabled}
          isDisabled={props.busy}
          accessibilityLabel={copy.toggleA11y(pack.name)}
          onChange={({ checked }) => props.onToggle(checked)}
        />
      </View>
    </View>
  );
}
