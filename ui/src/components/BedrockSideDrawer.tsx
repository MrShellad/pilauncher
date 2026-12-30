import { Text, View } from "nsh";
import { Drawer, ScrollArea } from "nsh-oreui";
import { useFocusScope } from "../focus";
import { t } from "../i18n";
import { TYPO } from "../layout/typography";
import { resolveChromeInsets } from "../layout/windowChrome";
import { SettingsDivider } from "./BedrockSettingsSheet";

export interface BedrockSideDrawerProps {
  /** Controlled open state. */
  open: boolean;
  /** Optional explicit focus scope id (defaults to derived accessibilityLabel scope). */
  scopeId?: string;
  /** Optional default focused node id inside the drawer. */
  defaultFocusId?: string;
  /** Drawer header title. */
  title: string;
  /** Accessible label for the drawer modal. */
  accessibilityLabel: string;
  /** Accessible label for the internal scrollable body. */
  scrollLabel?: string;
  /** Drawer width in points (default `420`). */
  width?: number;
  /** Optional pinned borderless status strip rendered above the scrollable body. */
  topStrip?: unknown;
  /** Optional footer slot pinned to the bottom of the drawer. */
  footer?: unknown;
  /** Callback emitted when the user dismisses the drawer. */
  onClose: () => void;
  /** Main scrollable body content. */
  children?: unknown;
}

/**
 * Shared right-docked Minecraft Bedrock 1.27 side drawer shell reused across
 * Resource Downloads (`MarketInstallDrawer`) and Instance Content Detail (`ModDetailDrawer`).
 *
 * Centralizes:
 * - Desktop titlebar docking (`topOffset = barHeight`) so native titlebar drag & caption buttons
 *   remain 100% unobstructed;
 * - Flush full-height column layout (`flex-1 min-h-0`) with optional pinned `topStrip`;
 * - Uniform `ScrollArea` body gutter (`padding: 16`, `gap: 10`) and optional pinned `footer`.
 */
export function BedrockSideDrawer(props: BedrockSideDrawerProps) {
  useFocusScope(
    {
      id: props.scopeId ?? `drawer.${props.accessibilityLabel}`,
      trap: true,
      get defaultFocusId() {
        return props.defaultFocusId;
      },
      onBack: props.onClose,
      legend: () => [
        { action: "confirm", label: t("common.confirm") },
        { action: "back", label: t("legend.close_drawer") },
      ],
    },
    () => props.open,
  );

  const drawerTopOffset = () => {
    const chrome = resolveChromeInsets(false);
    return chrome.isDesktop ? chrome.barHeight : 0;
  };

  return (
    <Drawer
      open={props.open}
      side="right"
      width={props.width ?? 420}
      topOffset={drawerTopOffset()}
      title={props.title}
      flushBody={true}
      accessibilityLabel={props.accessibilityLabel}
      footer={props.footer}
      onOpenChange={({ open }) => {
        if (!open) props.onClose();
      }}
    >
      <View class="flex-1 flex-col w-full min-h-0">
        {props.topStrip ? (
          <View style={{ width: "100%", flexShrink: 0, flexDirection: "column" }}>
            {props.topStrip}
          </View>
        ) : null}

        <ScrollArea accessibilityLabel={props.scrollLabel ?? props.accessibilityLabel}>
          <View
            style={{
              width: "100%",
              padding: 16,
              flexDirection: "column",
              gap: 10,
            }}
          >
            {props.children}
          </View>
        </ScrollArea>
      </View>
    </Drawer>
  );
}

/**
 * Lightweight borderless pinned top strip (`#313233` + `SettingsDivider level={1}`)
 * shared by `MarketInstallDrawer` (dependency status) and `ModDetailDrawer` (enable switch).
 */
export function DrawerStatusStrip(props: {
  label: string;
  sublabel?: string;
  trailing: unknown;
}) {
  return (
    <View style={{ width: "100%", flexDirection: "column" }}>
      <View
        style={{
          width: "100%",
          backgroundColor: "#313233",
          paddingHorizontal: 16,
          paddingVertical: 10,
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 12,
        }}
      >
        <View class="flex-col gap-0.5 flex-1 min-w-0">
          <Text style={TYPO.caption}>{props.label}</Text>
          {props.sublabel ? (
            <Text class="truncate" style={{ fontSize: 12, fontWeight: "400", color: "#8C8D90" }}>
              {props.sublabel}
            </Text>
          ) : null}
        </View>
        <View style={{ flexShrink: 0 }}>{props.trailing}</View>
      </View>
      <SettingsDivider level={1} />
    </View>
  );
}

/**
 * Flat `2px` `#1E1E1F` black-outlined section card inside a `BedrockSideDrawer`.
 */
export function DrawerSectionCard(props: {
  tone?: "surface" | "recessed";
  children: unknown;
}) {
  const bg = props.tone === "recessed" ? "#242526" : "#313233";
  return (
    <View
      style={{
        width: "100%",
        backgroundColor: bg,
        borderWidth: 2,
        borderColor: "#1E1E1F",
        padding: 12,
        flexDirection: "column",
        gap: 8,
      }}
    >
      {props.children}
    </View>
  );
}

/**
 * Clean metadata field inside a `DrawerSectionCard` (inline or stacked for long digests/paths).
 */
export function DrawerMetaField(props: {
  label: string;
  value: string;
  stacked?: boolean;
}) {
  if (props.stacked) {
    return (
      <View class="flex-col gap-0.5 w-full">
        <Text style={TYPO.caption}>{props.label}</Text>
        <Text style={{ fontSize: 12, lineHeight: 16, fontWeight: "400", color: "#D0D1D4" }}>
          {props.value}
        </Text>
      </View>
    );
  }
  return (
    <View class="flex-row items-center justify-between gap-3 w-full">
      <Text style={{ ...TYPO.caption, flexShrink: 0 }}>{props.label}</Text>
      <Text
        class="truncate"
        style={{ fontSize: 14, lineHeight: 18, fontWeight: "400", color: "#FFFFFF" }}
      >
        {props.value}
      </Text>
    </View>
  );
}
