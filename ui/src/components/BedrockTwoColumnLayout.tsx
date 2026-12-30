import { Text, View } from "nsh";
import { isAvailable as isDesktopAvailable } from "nsh/desktop";
import { SideMenu } from "nsh-oreui";
import type { FocusableRefLike } from "../focus";
import { uiThemePalette } from "../layout/themePalette";
import { TYPO } from "../layout/typography";
import { activeUiScale, pxBorder, rem, scaled } from "../layout/uiScale";
import { safeViewportSize } from "../layout/windowChrome";
import { OreIcon, type OreIconName } from "./OreIcon";
import { VersionCoverArt } from "./VersionCoverArt";

/**
 * Two-column split sidebar width evaluated in rem-normalized logical viewport coordinates,
 * refined slightly narrower (~28% on wide viewports, ~345pt @ 1280px/100%) so the 16:9 cover art
 * stays crisp while giving the right content pane more breathing room.
 */
export function computeBedrockSideWidth(): number {
  const width = safeViewportSize(false, false, false).width;
  const logicalW = width / activeUiScale();
  const usable = Math.max(480, width - 48);
  const maxSafe = Math.round(usable * 0.36);
  if (logicalW < 960) {
    return Math.round(Math.min(maxSafe, Math.max(Math.min(rem(22), maxSafe), usable * 0.31)));
  }
  return Math.round(Math.min(maxSafe, Math.min(rem(36), Math.max(rem(27), usable * 0.28))));
}

/**
 * Official Bedrock 1.27 `WorldImage` (`the`) 16:9 cover height aligned flush inside `SideMenu`
 * (`4pt` outer border + `32pt` horizontal padding).
 */
export function computeBedrockCoverHeight(): number {
  const innerWidth = Math.max(180, computeBedrockSideWidth() - 4 - 32);
  return Math.round((innerWidth * 9) / 16);
}

/**
 * Sidebar section group landmark following proximity typography (generous breathing space
 * above non-first groups, tight coupling to the items below, and no hard line detaching
 * the group label from its own items).
 */
export function SideMenuSectionLabel(props: {
  label: string;
  first?: boolean;
  divider?: boolean;
}) {
  const pal = () => uiThemePalette();
  const lineH = pxBorder(2);
  const isMobile = !isDesktopAvailable;
  return (
    <View style={{ width: "100%", flexDirection: "column" }}>
      {props.divider && !props.first ? (
        <View style={{ width: "100%", paddingTop: isMobile ? rem(0.8) : rem(1.2), flexDirection: "column" }}>
          <View style={{ width: "100%", height: lineH, backgroundColor: pal().dividerTop1 }} />
          <View style={{ width: "100%", height: lineH, backgroundColor: pal().dividerBottom1 }} />
        </View>
      ) : null}
      <View
        style={{
          width: "100%",
          paddingHorizontal: isMobile ? rem(1.0) : rem(1.6),
          paddingTop: isMobile
            ? props.first
              ? rem(0.2)
              : rem(1.1)
            : props.first
              ? rem(0.4)
              : rem(2.2),
          paddingBottom: isMobile ? rem(0.2) : rem(0.4),
        }}
      >
        <Text
          style={{
            ...TYPO.groupLabel,
            color: pal().textMuted,
          }}
        >
          {props.label}
        </Text>
      </View>
    </View>
  );
}

/**
 * Crisp `2.4rem × 2.4rem` pixel-bordered icon box matching Bedrock `QA` (`24px @ 100%`)
 * sidebar icon geometry, scaled proportionally with `uiScale`.
 */
export function SideMenuIconBox(props: {
  icon: OreIconName;
  accentBg: string;
  accentBorder: string;
  iconColor: string;
}) {
  const box = rem(2.4);
  return (
    <View
      style={{
        width: box,
        height: box,
        flexShrink: 0,
        backgroundColor: props.accentBg,
        borderWidth: pxBorder(2),
        borderColor: props.accentBorder,
        alignItems: "center",
        justifyContent: "center",
      }}
    >
      <OreIcon name={props.icon} size={scaled(14)} color={props.iconColor} />
    </View>
  );
}

export interface BedrockSplitLayoutProps {
  /** Active major version group id driving the shared 16:9 Key Art cover in the left `SideMenu`. */
  coverGroupId: () => string;
  /** Optional resolved Key Artwork URI (`file://` bundled asset or cached wiki image). */
  artworkSrc?: () => string | null;
  /** Optional ref bound to the left `SideMenu` cover for shared-element Hero measurement. */
  onCoverRef?: (node: FocusableRefLike | null) => void;
  /** When true, keeps the cover's exact layout box at `opacity: 0` while a Hero clone glides in. */
  hideCover?: () => boolean;
  /** When true, omits the 16:9 Key Art cover header completely (for coverless utility subflows). */
  omitCover?: boolean;
  /** Skip cover `<Image>` fade-in so Hero handoff lands seamlessly without flashing. */
  instantCover?: boolean;
  /** Optional caption/title node rendered directly below the 16:9 cover inside the left `SideMenu`. */
  sidebarHeaderExtra?: unknown;
  /** Accessibility label for the left `SideMenu`. */
  sidebarLabel: string;
  /** Content inside the left `SideMenu` (e.g. `SideMenuItem` list or instance summary). */
  sidebarContent: unknown;
  /** Optional right-pane header title bar (keeps Step 1 / Step 2 / Step 3 top headers identical). */
  paneTitle?: () => string;
  /** Optional right-pane header trailing content (metadata / refresh button). */
  paneHeaderRight?: unknown;
  /** Right-pane body content. */
  children: unknown;
}

/**
 * Shared Bedrock 1.27 two-column split layout (`4:8` wide / `3:5` narrow) used across
 * Version Picker, Loader Picker, and Instance Overview so the left `SideMenu`, 16:9 Key Art
 * cover, border geometry, and auto-hiding scrollbar remain 100% consistent across every step.
 */
export function BedrockSplitLayout(props: BedrockSplitLayoutProps) {
  return (
    <View class="flex-1 flex-row gap-4 w-full min-h-0">
      {/* Shared Left SideMenu Column (identical geometry & auto-hiding scrollbar across all pages) */}
      <View
        style={{
          width: computeBedrockSideWidth(),
          height: "100%",
          flexShrink: 0,
          minHeight: 0,
        }}
      >
        <SideMenu
          accessibilityLabel={props.sidebarLabel}
          header={
            props.omitCover ? (
              props.sidebarHeaderExtra ?? undefined
            ) : (
              <View style={{ flexDirection: "column", gap: 10, width: "100%" }}>
                <VersionCoverArt
                  groupId={props.coverGroupId}
                  artworkSrc={props.artworkSrc}
                  height={computeBedrockCoverHeight}
                  coverRef={props.onCoverRef}
                  instant={props.instantCover}
                  opacity={props.hideCover ? () => (props.hideCover!() ? 0 : 1) : undefined}
                />
                {props.sidebarHeaderExtra ?? null}
              </View>
            )
          }
        >
          {props.sidebarContent}
        </SideMenu>
      </View>

      {/* Right Pane Column */}
      <View class="flex-1 min-w-0 h-full min-h-0 flex-col gap-3">
        {props.paneTitle ? (
          <View
            style={{
              flexShrink: 0,
              backgroundColor: "rgba(30, 30, 31, 0.82)",
              borderWidth: 2,
              borderColor: "#1E1E1F",
              paddingHorizontal: 16,
              paddingVertical: 12,
              flexDirection: "row",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 12,
            }}
          >
            <Text style={TYPO.heading}>{props.paneTitle()}</Text>
            {props.paneHeaderRight ?? null}
          </View>
        ) : null}

        {props.children}
      </View>
    </View>
  );
}
