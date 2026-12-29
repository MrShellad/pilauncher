import { platform } from "nsh";
import { logicalViewport } from "./uiScale";

export type ViewportProfile = "mobile_landscape" | "handheld" | "desktop" | "big_screen";

export interface LayoutMetrics {
  profile: ViewportProfile;
  compactHeight: boolean;
  skinPanelWidth: number;
  showInputLegend: boolean;
}

export type BigScreenPreference = "auto" | "always_on" | "off";

/**
 * Classifies the active viewport into OreLauncher's four landscape-first breakpoints
 * using Bedrock 1.27's rem-normalized logical viewport (`windowSize / uiScale`), so
 * high UI scales gracefully switch into compact ergonomics instead of overflowing:
 * - Android phones or compressed logical heights (`< 520pt`) use `mobile_landscape` (`compactHeight`).
 * - `bigScreenMode === "always_on"` forces 10-foot big-screen spacing and showcase sizing.
 * - `bigScreenMode === "off"` keeps standard desktop density even on large / handheld screens.
 * - `bigScreenMode === "auto"` detects Steam Deck (1280x800) and wide TV/2K+ monitors automatically.
 */
export function resolveLayoutMetrics(
  isSteamDeck: boolean,
  userShowLegend: boolean,
  bigScreenMode: BigScreenPreference = "auto",
): LayoutMetrics {
  const size = logicalViewport();
  const os = platform.os;

  if (os === "android" || size.height < 520) {
    return {
      profile: "mobile_landscape",
      compactHeight: true,
      skinPanelWidth: 230,
      // DynamicInputLegend hides automatically on pure touch input while remaining active
      // for Android handhelds and external Bluetooth/USB controllers.
      showInputLegend: userShowLegend,
    };
  }

  if (bigScreenMode === "always_on") {
    return {
      profile: "big_screen",
      compactHeight: false,
      skinPanelWidth: 390,
      showInputLegend: userShowLegend,
    };
  }

  if (bigScreenMode === "off") {
    return {
      profile: "desktop",
      compactHeight: false,
      skinPanelWidth: 340,
      showInputLegend: userShowLegend,
    };
  }

  if (isSteamDeck || (size.width <= 1320 && size.height <= 840)) {
    return {
      profile: "handheld",
      compactHeight: false,
      skinPanelWidth: 320,
      showInputLegend: userShowLegend,
    };
  }

  if (size.width >= 1800) {
    return {
      profile: "big_screen",
      compactHeight: false,
      skinPanelWidth: 390,
      showInputLegend: userShowLegend,
    };
  }

  return {
    profile: "desktop",
    compactHeight: false,
    skinPanelWidth: 340,
    showInputLegend: userShowLegend,
  };
}
