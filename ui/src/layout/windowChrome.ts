import { platform, safeArea, windowSize } from "nsh";
import { Menu, isAvailable as isDesktopAvailable, titleBar } from "nsh/desktop";
import { t } from "../i18n";
import { activeUiScale } from "./uiScale";

/**
 * Default hidden title bar height at `1.0x` UI scale (in points):
 * `12pt` top safe breathing margin + `46pt` Option B calibrated `<Tabs>`
 * + `6pt` constant bottom clearance = `64pt`.
 * At higher `uiScale` levels (`125%`, `150%`, ...), `resolveChromeInsets` scales
 * Row 1 proportionally so `<Tabs>` and top actions never overflow or clip.
 */
export const TITLE_BAR_HEIGHT_DESKTOP = 64;

/**
 * Minimum bottom safe clearance on mobile touch devices (in points) so bottom-aligned
 * controls never sit inside Android's gesture navigation bar / home indicator trigger zone
 * even when system bars are translucent or OEM insets report a narrow pill height.
 */
export const MOBILE_BOTTOM_GESTURE_FLOOR = 22;

/**
 * Minimum top clearance on mobile landscape viewports (in points) so top navigation tabs
 * stay comfortably clear of Android's top edge swipe-down notification shade trigger.
 */
export const MOBILE_TOP_GESTURE_FLOOR = 10;

/**
 * Compact vertical navigation rail width on mobile landscape viewports (in points at 1.0x scale).
 * Replaces the top 60pt tab bar on Android to recover ~54pt of vertical viewport height.
 */
export const MOBILE_NAV_RAIL_WIDTH = 60;

/** Horizontal outer breathing gutters around the mobile left navigation rail (`6pt` left + `6pt` right). */
export const MOBILE_NAV_RAIL_GUTTER = 12;

export interface ChromeInsets {
  barHeight: number;
  tabTopPadding: number;
  tabBottomPadding: number;
  /** Width of the mobile left vertical navigation rail (`0` on desktop). */
  railWidth: number;
  /** Total horizontal footprint of the mobile left rail incl. gutters (`0` on desktop). */
  railTotalWidth: number;
  top: number;
  bottom: number;
  left: number;
  right: number;
  isDesktop: boolean;
  isMac: boolean;
}

export interface SafeViewportMetrics {
  /** Total window width after subtracting mobile horizontal safe-area insets (cutouts). */
  width: number;
  /** Total window height after subtracting mobile top & bottom safe-area insets. */
  height: number;
  /** Content-area height beneath the persistent top tab bar and above bottom safe area. */
  contentHeight: number;
  insets: ChromeInsets;
}

function finiteOrZero(value: unknown): number {
  return typeof value === "number" && Number.isFinite(value) ? value : 0;
}

/**
 * Reads the reactive platform safe-area insets (`top`, `right`, `bottom`, `left`).
 * Uses NSH's `safeArea()` accessor directly (previously `safeAreaInsets()` returned a
 * nested accessor function, causing all edges to evaluate to `0` on Android/iOS).
 */
export function readSafeAreaEdges(): {
  top: number;
  right: number;
  bottom: number;
  left: number;
} {
  const safe = safeArea();
  return {
    top: Math.max(0, finiteOrZero(safe?.top)),
    right: Math.max(0, finiteOrZero(safe?.right)),
    bottom: Math.max(0, finiteOrZero(safe?.bottom)),
    left: Math.max(0, finiteOrZero(safe?.left)),
  };
}

/**
 * Configures native desktop window menus & standard OS shortcuts:
 * - macOS: installs the system menu bar (OreLauncher / Edit / Window roles for Cmd+Q, Cmd+W, Cmd+M, Fullscreen).
 * - Windows / Linux: keeps custom frameless chrome with native caption/snap hit-testing.
 * - Android / Mobile: safe no-op.
 */
export function setupDesktopMenuBar(): void {
  if (!isDesktopAvailable || platform.os !== "macos") {
    return;
  }

  Menu.setApplicationMenu([
    {
      label: "OreLauncher",
      submenu: [
        { role: "about" },
        { type: "separator" },
        { role: "hide" },
        { role: "hideOthers" },
        { role: "showAll" },
        { type: "separator" },
        { role: "quit" },
      ],
    },
    {
      label: t("menu.edit"),
      submenu: [
        { role: "undo" },
        { role: "redo" },
        { type: "separator" },
        { role: "cut" },
        { role: "copy" },
        { role: "paste" },
        { role: "selectAll" },
      ],
    },
    {
      label: t("menu.window"),
      submenu: [
        { role: "minimize" },
        { role: "zoom" },
        { type: "separator" },
        { role: "toggleFullScreen" },
        { type: "separator" },
        { role: "close" },
      ],
    },
  ]);
}

/**
 * Computes reactive horizontal/vertical insets combining desktop hidden title bar
 * controls (`titleBar().left` on macOS traffic lights; `titleBar().right` on Windows/Linux
 * minimize/maximize/close buttons) and mobile landscape cutouts / gesture bars (`safeArea()`).
 */
export function resolveChromeInsets(
  compactHeight: boolean,
  isGamescopeSession = false,
): ChromeInsets {
  const safe = readSafeAreaEdges();
  const safeTop = safe.top;
  const safeBottom = safe.bottom;
  const safeLeft = safe.left;
  const safeRight = safe.right;
  const isMac = platform.os === "macos";

  const scale = activeUiScale();
  const scaledTabHeight = Math.ceil((compactHeight ? 44 : 46) * scale);
  const tabBottomPadding = Math.max(4, Math.round(6 * scale));

  if (!isDesktopAvailable) {
    // On mobile landscape, primary navigation moves to a compact left vertical rail,
    // so top chrome only needs safe-area cutout/status-bar clearance (recovering ~54pt height).
    const railScale = Math.min(1.25, scale);
    const railWidth = Math.round(MOBILE_NAV_RAIL_WIDTH * railScale);
    const railTotalWidth = railWidth + Math.round(MOBILE_NAV_RAIL_GUTTER * railScale);
    const topClearance = Math.max(safeTop, Math.round(6 * scale));
    const effectiveBottom = Math.max(
      safeBottom,
      Math.round(MOBILE_BOTTOM_GESTURE_FLOOR * railScale),
    );
    return {
      barHeight: topClearance,
      tabTopPadding: topClearance,
      tabBottomPadding: 0,
      railWidth,
      railTotalWidth,
      top: safeTop,
      bottom: effectiveBottom,
      left: safeLeft,
      right: safeRight,
      isDesktop: false,
      isMac: false,
    };
  }

  const tb = titleBar();
  const tbHeight = finiteOrZero(tb?.height);
  const tbLeft = finiteOrZero(tb?.left);
  const tbRight = finiteOrZero(tb?.right);
  const fallbackLeft = isMac ? 76 : 0;
  // SteamOS Gaming Mode (Gamescope) owns the full single-window viewport without desktop caption controls.
  const fallbackRight = isMac || isGamescopeSession ? 0 : 138;
  const tabTopPadding = Math.max(safeTop, Math.round((compactHeight ? 8 : 12) * scale));
  const desiredHeight = scaledTabHeight + tabTopPadding + tabBottomPadding;

  return {
    barHeight: Math.max(tbHeight + safeTop, TITLE_BAR_HEIGHT_DESKTOP + safeTop, desiredHeight),
    tabTopPadding,
    tabBottomPadding,
    railWidth: 0,
    railTotalWidth: 0,
    top: safeTop,
    bottom: safeBottom,
    left: Math.max(tbLeft > 0 ? tbLeft : fallbackLeft, safeLeft),
    right: Math.max(tbRight > 0 && !isGamescopeSession ? tbRight : fallbackRight, safeRight),
    isDesktop: true,
    isMac,
  };
}

/**
 * Returns the usable viewport dimensions after subtracting mobile safe-area insets
 * (display cutouts on left/right, optional mobile left navigation rail, and bottom gesture bar),
 * so grids, sidebars, and hero layouts never overflow behind notches, rails, or gesture bars.
 */
export function safeViewportSize(
  compactHeight = false,
  isGamescopeSession = false,
  includeMobileRail = true,
): SafeViewportMetrics {
  const sz = windowSize();
  const insets = resolveChromeInsets(compactHeight, isGamescopeSession);
  const railReserve = !insets.isDesktop && includeMobileRail ? insets.railTotalWidth : 0;
  const horizInset = insets.isDesktop ? 0 : insets.left + insets.right + railReserve;
  const width = Math.max(320, sz.width - horizInset);
  const height = Math.max(240, sz.height - (insets.isDesktop ? 0 : insets.top) - insets.bottom);
  const contentHeight = Math.max(200, sz.height - insets.barHeight - insets.bottom);
  return {
    width,
    height,
    contentHeight,
    insets,
  };
}
