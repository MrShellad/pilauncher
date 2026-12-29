import { windowSize } from "nsh";

let scaleReader: () => number = () => 1.0;

/**
 * Connects the global `rem` / `uiScale` helpers to the app's reactive settings accessor
 * without writing any signal during render/mount (zero reactive re-run warnings).
 */
export function bindUiScaleSource(reader: () => number): void {
  scaleReader = () => {
    const raw = reader();
    if (!Number.isFinite(raw)) return 1.0;
    return Math.min(4.0, Math.max(0.5, raw));
  };
}

/** Discrete UI scale percentage stops exposed in Settings and Onboarding. */
export const UI_SCALE_PRESETS_PCT = [80, 100, 110, 125, 175] as const;

export const UI_SCALE_MIN_PCT = UI_SCALE_PRESETS_PCT[0];
export const UI_SCALE_MAX_PCT = UI_SCALE_PRESETS_PCT[UI_SCALE_PRESETS_PCT.length - 1];

/** Maps a UI scale percentage (e.g. `110`) to the nearest discrete preset index (`0..=4`). */
export function uiScalePctToPresetIndex(pct: number): number {
  let bestIdx = 0;
  let bestDiff = Number.POSITIVE_INFINITY;
  for (let i = 0; i < UI_SCALE_PRESETS_PCT.length; i += 1) {
    const diff = Math.abs(UI_SCALE_PRESETS_PCT[i] - pct);
    if (diff < bestDiff) {
      bestDiff = diff;
      bestIdx = i;
    }
  }
  return bestIdx;
}

/** Maps a discrete preset index (`0..=4`) back to its UI scale percentage. */
export function presetIndexToUiScalePct(index: number): number {
  const clamped = Math.max(
    0,
    Math.min(UI_SCALE_PRESETS_PCT.length - 1, Math.round(index)),
  );
  return UI_SCALE_PRESETS_PCT[clamped];
}

/** Steps a UI scale percentage by `delta` discrete preset stops (`-1` or `+1`). */
export function stepUiScalePct(currentPct: number, delta: number): number {
  return presetIndexToUiScalePct(uiScalePctToPresetIndex(currentPct) + delta);
}

/** Reactive active Bedrock OreUI scale factor (`0.8..=1.75` presets, default `1.0`). */
export function activeUiScale(): number {
  return scaleReader();
}

/**
 * Official Minecraft Bedrock 1.27 OreUI `rem` unit (`1rem = 10pt × uiScale`).
 *
 * Mirrors Bedrock 1.27's `ms()` root scaling (`baseFontSize = 5 * guiScale`, where
 * `guiScale = 2` is `100%` → `1rem = 10px`). All typography, control heights,
 * paddings, icon boxes, and headers derive from this single unit.
 */
export function rem(units: number): number {
  return Math.round(units * 10 * activeUiScale());
}

/** Scales an arbitrary `1.0x` logical pixel dimension proportionally to `uiScale`. */
export function scaled(pxAt1x: number): number {
  return Math.round(pxAt1x * activeUiScale());
}

/**
 * Official Bedrock 1.27 `--minBorderWidth` pixel-grid protection:
 * scales integer borders proportionally while keeping single-layer borders `>= 2px`.
 */
export function pxBorder(base = 2): number {
  return Math.max(2, Math.round(base * activeUiScale()));
}

/**
 * Returns the effective logical viewport dimensions (`windowSize / uiScale`),
 * matching Bedrock 1.27's `hs()` rem-based breakpoint evaluation (`70rem` / `128rem`).
 */
export function logicalViewport(): { width: number; height: number } {
  const size = windowSize();
  const scale = activeUiScale();
  return {
    width: size.width / scale,
    height: size.height / scale,
  };
}
