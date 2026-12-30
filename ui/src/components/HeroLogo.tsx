import { Image, Text, View } from "nsh";
import heroLogoAsset from "../../assets/herologo/minecraft_title.png";
import type { ResolvedInstanceHeroDto } from "../bridge";
import { TYPO } from "../layout/typography";
import { pxBorder, scaled } from "../layout/uiScale";
import { safeViewportSize } from "../layout/windowChrome";

interface HeroLogoProps {
  compact: () => boolean;
  align?: "center" | "left" | "right";
  maxWidthOverride?: () => number;
  flush?: boolean;
  /** Optional `.pipack` instance-scoped custom HeroLogo with probed pixel dimensions. */
  customHero?: () => ResolvedInstanceHeroDto | null;
  /** Optional compact Minecraft version + loader label rendered when `showVersionBadge` is enabled. */
  versionBadgeLabel?: () => string | null;
}

/** Intrinsic aspect ratio of `ui/assets/herologo/minecraft_title.png` (2100 x 351). */
const DEFAULT_HERO_ASPECT_RATIO = 2100 / 351;

/**
 * Floating Hero Logo over the scenic Home / Welcome backdrop (no box container).
 * Supports bundled default title art as well as `.pipack` instance-scoped custom PNG/WebP logos
 * with probed intrinsic aspect ratios for zero layout shift across desktop, Steam Deck, and
 * compact Android landscape viewports.
 */
export function HeroLogo(props: HeroLogoProps) {
  const custom = () => props.customHero?.() ?? null;

  const activeSource = () => {
    const c = custom();
    if (!c) {
      return {
        src: heroLogoAsset,
        ratio: DEFAULT_HERO_ASPECT_RATIO,
        maxWidth: props.compact() ? 360 : 620,
        leftTrimRatio: 0.0175,
      };
    }
    const useCompact = props.compact() && Boolean(c.compactLogoUri);
    const w = useCompact
      ? (c.compactIntrinsicWidth ?? c.intrinsicWidth)
      : c.intrinsicWidth;
    const h = useCompact
      ? (c.compactIntrinsicHeight ?? c.intrinsicHeight)
      : c.intrinsicHeight;
    const ratio = w > 0 && h > 0 ? w / h : DEFAULT_HERO_ASPECT_RATIO;
    return {
      src: useCompact ? (c.compactLogoUri ?? c.logoUri) : c.logoUri,
      ratio,
      maxWidth: props.compact() ? Math.min(360, c.maxWidth) : c.maxWidth,
      leftTrimRatio: c.opticalLeftTrimRatio,
    };
  };

  const logoWidth = () => {
    const meta = activeSource();
    const safeVp = safeViewportSize(props.compact());
    const availableW = Math.max(200, Math.round(safeVp.width - (props.compact() ? 64 : 96)));
    const maxWidth = props.maxWidthOverride ? props.maxWidthOverride() : meta.maxWidth;
    const maxHeightCap = props.compact()
      ? Math.max(36, Math.min(64, safeVp.contentHeight * 0.19))
      : Math.max(72, Math.min(180, safeVp.contentHeight * 0.28));
    const heightBoundedMaxW = Math.round(maxHeightCap * meta.ratio);
    return Math.min(maxWidth, availableW, heightBoundedMaxW);
  };

  const logoHeight = () =>
    Math.max(32, Math.round(logoWidth() / activeSource().ratio));
  const align = () => props.align ?? "center";
  const alignItems = () =>
    align() === "left" ? "flex-start" : align() === "right" ? "flex-end" : "center";
  const opticalLeftTrim = () =>
    align() === "left" ? -Math.round(logoWidth() * activeSource().leftTrimRatio) : 0;

  return (
    <View
      style={{
        flexDirection: "column",
        alignItems: alignItems(),
        justifyContent: "center",
        gap: scaled(6),
        paddingTop: props.flush ? 0 : props.compact() ? 2 : scaled(32),
        paddingBottom: props.flush ? 0 : props.compact() ? 2 : scaled(8),
      }}
    >
      <Image
        src={activeSource().src}
        fadeDuration={0}
        accessibilityLabel="Hero Logo"
        style={{
          width: logoWidth(),
          height: logoHeight(),
          marginLeft: opticalLeftTrim(),
          objectFit: "contain",
        }}
      />

      {custom()?.tagline || (custom()?.showVersionBadge && props.versionBadgeLabel?.()) ? (
        <View
          style={{
            flexDirection: "row",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: alignItems(),
            gap: scaled(8),
          }}
        >
          {custom()?.tagline ? (
            <Text
              style={{
                ...TYPO.caption,
                color: "#FFFFFF",
              }}
            >
              {custom()?.tagline ?? ""}
            </Text>
          ) : null}
          {custom()?.showVersionBadge && props.versionBadgeLabel?.() ? (
            <View
              style={{
                paddingHorizontal: scaled(8),
                paddingVertical: scaled(2),
                backgroundColor: "rgba(24, 25, 28, 0.82)",
                borderWidth: pxBorder(2),
                borderColor: "#1E1E1F",
              }}
            >
              <Text style={{ ...TYPO.caption, color: "#D0D1D4" }}>
                {props.versionBadgeLabel?.() ?? ""}
              </Text>
            </View>
          ) : null}
        </View>
      ) : null}
    </View>
  );
}
