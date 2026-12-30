import { View } from "nsh";
import { ScrollArea } from "nsh-oreui";
import { t } from "../../i18n";
import { uiThemePalette } from "../../layout/themePalette";
import { pxBorder, rem, scaled } from "../../layout/uiScale";
import { safeViewportSize } from "../../layout/windowChrome";

export interface OnboardingStepLayoutProps {
  /** Compact height breakpoint (Android landscape / short windows / high UI scale). */
  compact: () => boolean;
  /** Left pane percentage width on compact viewports (default `"35%"`). */
  leftWidthCompact?: string;
  /** Left pane percentage width on regular desktop/handheld viewports (default `"38%"`). */
  leftWidthRegular?: string;
  /** Minimum left pane width on regular viewports (default `260`). */
  leftMinWidth?: number;
  /** Optional pinned header rendered above the scrollable left column body. */
  leftHeader?: unknown;
  /** Scrollable left column body content (never overflows or bleeds behind bottom bar). */
  leftBody: unknown;
  /** Optional pinned footer rendered below the scrollable left column body. */
  leftFooter?: unknown;
  /** Accessible label for the left column `ScrollArea`. */
  leftScrollLabel?: string;
  /** Right column primary content. */
  rightContent: unknown;
  /** When true, wraps `rightContent` in a bounded `ScrollArea` with uniform right gutter. */
  rightScrollable?: boolean;
  /** Accessible label for the right column `ScrollArea` when `rightScrollable` is true. */
  rightScrollLabel?: string;
  /** Bottom step action bar contents (`flex-row items-center justify-between`). */
  footer: unknown;
}

/**
 * Shared two-column Bedrock OreUI OOBE step shell used across Steps 1–6:
 * - Hard-clamps both left & right panes (`minHeight: 0`, `overflow: "hidden"`) so tall cards,
 *   probe readouts, or high `uiScale` NEVER bleed behind the bottom action bar;
 * - Wraps the left summary pane in an independent native `ScrollArea` with optional pinned
 *   header/footer slots;
 * - Tightens outer/inner spacing on `compactHeight` viewports (Android landscape) to maximize
 *   reading and interactive room above the gesture safe zone.
 */
export function OnboardingStepLayout(props: OnboardingStepLayoutProps) {
  const pal = () => uiThemePalette();
  const compact = () => props.compact();

  const resolvedLeftMinWidth = () => {
    if (!compact()) return props.leftMinWidth ?? 260;
    const safeW = safeViewportSize(true).width;
    return Math.max(180, Math.min(230, Math.round(safeW * 0.32)));
  };

  return (
    <View
      style={{
        flex: 1,
        minHeight: 0,
        width: "100%",
        flexDirection: "column",
        gap: compact() ? scaled(8) : scaled(14),
        overflow: "hidden",
      }}
    >
      {/* Bounded two-column stage */}
      <View
        style={{
          flex: 1,
          minHeight: 0,
          width: "100%",
          flexDirection: "row",
          gap: compact() ? scaled(8) : scaled(16),
          overflow: "hidden",
        }}
      >
        {/* Left pane: pinned header + bounded ScrollArea + optional pinned footer */}
        <View
          style={{
            width: compact()
              ? (props.leftWidthCompact ?? "35%")
              : (props.leftWidthRegular ?? "38%"),
            minWidth: resolvedLeftMinWidth(),
            height: "100%",
            minHeight: 0,
            flexShrink: 0,
            overflow: "hidden",
            backgroundColor: pal().sheetBg,
            borderWidth: pxBorder(2),
            borderColor: pal().border,
            padding: compact() ? rem(1.0) : rem(1.6),
            flexDirection: "column",
            gap: compact() ? rem(0.7) : rem(1.0),
          }}
        >
          {props.leftHeader ? (
            <View style={{ width: "100%", flexShrink: 0 }}>{props.leftHeader}</View>
          ) : null}

          <View
            style={{
              flex: 1,
              minHeight: 0,
              width: "100%",
              overflow: "hidden",
              flexDirection: "column",
            }}
          >
            <ScrollArea
              accessibilityLabel={
                props.leftScrollLabel ?? t("onboarding.layout_left_scroll_a11y")
              }
            >
              <View
                style={{
                  flexDirection: "column",
                  gap: compact() ? rem(0.65) : rem(1.0),
                  width: "100%",
                  paddingRight: rem(0.2),
                  paddingBottom: rem(0.2),
                }}
              >
                {props.leftBody}
              </View>
            </ScrollArea>
          </View>

          {props.leftFooter ? (
            <View style={{ width: "100%", flexShrink: 0 }}>{props.leftFooter}</View>
          ) : null}
        </View>

        {/* Right pane: bounded content or ScrollArea */}
        <View
          style={{
            flex: 1,
            minWidth: 0,
            height: "100%",
            minHeight: 0,
            overflow: "hidden",
            backgroundColor: pal().sheetBg,
            borderWidth: pxBorder(2),
            borderColor: pal().border,
            padding: compact() ? rem(1.0) : rem(1.6),
            flexDirection: "column",
          }}
        >
          {props.rightScrollable ? (
            <ScrollArea
              accessibilityLabel={
                props.rightScrollLabel ?? t("onboarding.layout_right_scroll_a11y")
              }
            >
              <View
                style={{
                  flexDirection: "column",
                  gap: compact() ? rem(1.0) : rem(1.4),
                  width: "100%",
                  paddingRight: rem(0.4),
                  paddingBottom: rem(0.2),
                }}
              >
                {props.rightContent}
              </View>
            </ScrollArea>
          ) : (
            props.rightContent
          )}
        </View>
      </View>

      {/* Pinned bottom step action bar */}
      <View
        accessibilityLabel={t("onboarding.layout_footer_a11y")}
        style={{
          flexShrink: 0,
          width: "100%",
          overflow: "hidden",
          backgroundColor: pal().sheetBg,
          borderWidth: pxBorder(2),
          borderColor: pal().border,
          paddingHorizontal: compact() ? rem(1.0) : rem(1.6),
          paddingVertical: compact() ? rem(0.6) : rem(1.2),
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: compact() ? scaled(8) : scaled(10),
        }}
      >
        {props.footer}
      </View>
    </View>
  );
}
