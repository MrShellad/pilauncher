import { Text, View } from "nsh";
import { isAvailable as isDesktopAvailable } from "nsh/desktop";
import { uiThemePalette } from "../layout/themePalette";
import { TYPO } from "../layout/typography";
import { pxBorder, rem } from "../layout/uiScale";

export type SettingsSurfaceLevel = 0 | 1 | 2;

/**
 * Unified Bedrock 1.27 settings sheet container shared by Global Settings
 * (`SettingsPage`) and Instance Detail (`EnvironmentSection`).
 * Adapts automatically to Dark, Light, High-Contrast, and `uiScale`.
 */
export function BedrockSettingsSheet(props: {
  children: unknown;
  fillHeight?: boolean;
}) {
  const pal = () => uiThemePalette();
  return (
    <View
      style={{
        width: "100%",
        ...(props.fillHeight ? { flex: 1, minHeight: 0 } : {}),
        backgroundColor: pal().sheetBg,
        borderWidth: pxBorder(2),
        borderColor: pal().border,
        flexDirection: "column",
      }}
    >
      {props.children}
    </View>
  );
}

/**
 * Official Bedrock 1.27 `hG` horizontal embossed divider adapting to active surface level,
 * theme, and `uiScale`.
 */
export function SettingsDivider(props: { level?: SettingsSurfaceLevel }) {
  const level = props.level ?? 0;
  const pal = () => uiThemePalette();
  const topColor = () =>
    level === 0 ? pal().dividerTop0 : level === 1 ? pal().dividerTop1 : pal().dividerTop2;
  const bottomColor = () =>
    level === 0
      ? pal().dividerBottom0
      : level === 1
        ? pal().dividerBottom1
        : pal().dividerBottom2;
  const lineH = pxBorder(2);
  return (
    <View style={{ width: "100%", flexDirection: "column" }}>
      <View style={{ width: "100%", height: lineH, backgroundColor: topColor() }} />
      <View style={{ width: "100%", height: lineH, backgroundColor: bottomColor() }} />
    </View>
  );
}

/**
 * Section landmark inside a settings sheet following proximity hierarchy:
 * - Generous whitespace above non-first sections (`2.6rem`) separates chapters cleanly
 *   without relying on noisy horizontal divider lines (`divider` defaults to `false`).
 * - Tight bottom padding (`0.2rem`) bonds the group label unmistakably to its first item.
 */
export function SettingsGroupHeader(props: {
  title: string;
  first?: boolean;
  divider?: boolean;
  trailing?: unknown;
}) {
  const showTopDivider = !props.first && props.divider === true;
  const pal = () => uiThemePalette();
  const isMobile = !isDesktopAvailable;
  return (
    <View style={{ width: "100%", flexDirection: "column" }}>
      {showTopDivider ? (
        <View style={{ width: "100%", paddingTop: isMobile ? rem(0.8) : rem(1.2) }}>
          <SettingsDivider level={0} />
        </View>
      ) : null}
      <View
        style={{
          width: "100%",
          paddingHorizontal: isMobile ? rem(1.4) : rem(2.2),
          paddingTop: isMobile
            ? props.first
              ? rem(1.0)
              : rem(1.6)
            : props.first
              ? rem(1.8)
              : showTopDivider
                ? rem(1.8)
                : rem(2.6),
          paddingBottom: rem(0.2),
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: rem(1.2),
        }}
      >
        <View style={{ flex: 1, minWidth: 0 }}>
          <Text style={{ ...TYPO.groupLabel, color: pal().textMuted }}>{props.title}</Text>
        </View>
        {props.trailing ? <View style={{ flexShrink: 0 }}>{props.trailing}</View> : null}
      </View>
    </View>
  );
}

/**
 * Bedrock 1.27 multi-tier recessed container for linked / dependent child settings.
 */
export function SettingsLinkedGroup(props: {
  level?: 1 | 2;
  children: unknown;
}) {
  const level = props.level ?? 1;
  const pal = () => uiThemePalette();
  const seam = pxBorder(2);

  return (
    <View
      style={{
        width: "100%",
        backgroundColor: level === 1 ? pal().level1Bg : pal().level2Bg,
        borderTopWidth: seam,
        borderBottomWidth: seam,
        borderColor: pal().border,
        flexDirection: "column",
      }}
    >
      <View
        style={{
          width: "100%",
          height: seam,
          backgroundColor: level === 1 ? pal().level1Highlight : pal().level2Highlight,
        }}
      />
      {props.children}
    </View>
  );
}

/**
 * Standard padded setting row with tight internal proximity (`0.7rem` label-to-control)
 * vs generous inter-item rhythm (`2.2rem` between adjacent rows) and distinct primary/value
 * hierarchy (`TYPO.body` vs calmer `TYPO.value`).
 */
export function SettingsRow(props: {
  title?: string;
  valueLabel?: string;
  trailing?: unknown;
  children?: unknown;
}) {
  const pal = () => uiThemePalette();
  const isMobile = !isDesktopAvailable;
  return (
    <View
      style={{
        width: "100%",
        paddingHorizontal: isMobile ? rem(1.4) : rem(2.2),
        paddingTop: isMobile ? rem(0.6) : rem(0.9),
        paddingBottom: isMobile ? rem(0.9) : rem(1.3),
        flexDirection: "column",
        gap: isMobile ? rem(0.5) : rem(0.7),
      }}
    >
      {props.title ? (
        <View class="flex-row items-center justify-between gap-4 w-full">
          <View class="flex-1 min-w-0">
            <Text style={{ ...TYPO.body, color: pal().textPrimary }}>{props.title}</Text>
          </View>
          {props.valueLabel ? (
            <Text style={{ ...TYPO.value, color: pal().textSecondary, flexShrink: 0 }}>
              {props.valueLabel}
            </Text>
          ) : null}
          {props.trailing ? <View style={{ flexShrink: 0 }}>{props.trailing}</View> : null}
        </View>
      ) : null}
      {props.children ?? null}
    </View>
  );
}

/**
 * Recessed inline notice box (`qfe`) with comfortable wide-column measure (`maxWidth: 64rem`)
 * and airy `1.57×` line height so explanatory prose never strains eye tracking.
 */
export function SettingsNoticeBox(props: { text: string; level?: 0 | 1 }) {
  const pal = () => uiThemePalette();
  const bg = () => ((props.level ?? 0) === 0 ? pal().level1Bg : pal().level2Bg);
  const isMobile = !isDesktopAvailable;
  return (
    <View
      style={{
        width: "100%",
        paddingHorizontal: isMobile ? rem(1.4) : rem(2.2),
        paddingVertical: isMobile ? rem(0.6) : rem(1.0),
      }}
    >
      <View
        style={{
          width: "100%",
          backgroundColor: bg(),
          borderWidth: pxBorder(2),
          borderColor: pal().border,
          paddingHorizontal: isMobile ? rem(1.2) : rem(1.6),
          paddingVertical: isMobile ? rem(0.9) : rem(1.2),
        }}
      >
        <View style={{ width: "100%", maxWidth: rem(64) }}>
          <Text style={{ ...TYPO.bodyDimmer, color: pal().textSecondary }}>{props.text}</Text>
        </View>
      </View>
    </View>
  );
}

/**
 * Recessed sub-card for structured items like Java slots inside a setting row.
 */
export function SettingsSubPanel(props: { children: unknown }) {
  const pal = () => uiThemePalette();
  const isMobile = !isDesktopAvailable;
  return (
    <View
      style={{
        width: "100%",
        backgroundColor: pal().level1Bg,
        borderWidth: pxBorder(2),
        borderColor: pal().border,
        padding: isMobile ? rem(1.0) : rem(1.4),
        flexDirection: "column",
        gap: isMobile ? rem(0.7) : rem(1.0),
      }}
    >
      {props.children}
    </View>
  );
}
