import { Image, View } from "nsh";
import heroLogoAsset from "../../assets/herologo/minecraft_title.png";
import { scaled } from "../layout/uiScale";
import { safeViewportSize } from "../layout/windowChrome";

interface HeroLogoProps {
  compact: () => boolean;
  align?: "center" | "left";
  maxWidthOverride?: () => number;
  flush?: boolean;
}

/** Intrinsic aspect ratio of `ui/assets/herologo/minecraft_title.png` (2100 x 351). */
const HERO_LOGO_ASPECT_RATIO = 2100 / 351;

/**
 * Floating Hero Logo over the scenic Home / Welcome backdrop (no box container).
 * Uses the bundled official PNG asset with responsive sizing for desktop,
 * Steam Deck (1280x800), and compact Android landscape viewports.
 */
export function HeroLogo(props: HeroLogoProps) {
  const logoWidth = () => {
    const safeVp = safeViewportSize(props.compact());
    const availableW = Math.max(200, Math.round(safeVp.width - (props.compact() ? 64 : 96)));
    const maxWidth = props.maxWidthOverride
      ? props.maxWidthOverride()
      : props.compact()
        ? 360
        : 620;
    const heightBoundedMaxW = props.compact()
      ? Math.round(
          Math.max(36, Math.min(58, safeVp.contentHeight * 0.175)) *
            HERO_LOGO_ASPECT_RATIO,
        )
      : maxWidth;
    return Math.min(maxWidth, availableW, heightBoundedMaxW);
  };

  const logoHeight = () => Math.max(32, Math.round(logoWidth() / HERO_LOGO_ASPECT_RATIO));
  const isLeft = props.align === "left";
  // `minecraft_title.png` has 36px/2100px (1.71%) transparent horizontal padding on the left;
  // optically trim it in left-aligned hero compositions so the drawn emblem aligns flush with text below.
  const opticalLeftTrim = () => (isLeft ? -Math.round(logoWidth() * 0.0175) : 0);

  return (
    <View
      style={{
        flexDirection: "column",
        alignItems: isLeft ? "flex-start" : "center",
        justifyContent: "center",
        paddingTop: props.flush ? 0 : props.compact() ? 2 : scaled(38),
        paddingBottom: props.flush ? 0 : props.compact() ? 2 : scaled(8),
      }}
    >
      <Image
        src={heroLogoAsset}
        fadeDuration={0}
        accessibilityLabel="Hero Logo"
        style={{
          width: logoWidth(),
          height: logoHeight(),
          marginLeft: opticalLeftTrim(),
          objectFit: "contain",
        }}
      />
    </View>
  );
}
