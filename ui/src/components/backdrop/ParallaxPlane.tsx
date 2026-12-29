import { View } from "nsh";
import { backdropParallaxAnimX, backdropParallaxAnimY } from "./parallaxDriver";

interface ParallaxPlaneProps {
  /** Depth weight (`0.0` = static, `0.08` = distant sky, `0.50` = mid, `1.0` = foreground). */
  depth: number;
  /** Maximum horizontal GPU translation at `depth = 1.0` and `|offset| = 1.0` (default `24pt`). */
  maxShiftPx?: number;
  /** Vertical travel ratio relative to horizontal shift (default `0.45`) to keep sky/ground calm. */
  verticalRatio?: number;
  /** Optional explicit horizontal overscan margin in points preventing exposed edges during motion. */
  overscanPx?: number;
  /** Optional explicit vertical overscan margin in points preventing exposed edges during motion. */
  overscanYPx?: number;
  /** Optional static or computed enable flag (`syncBackdropParallaxConfig` springs offset to `0` when inactive). */
  active?: () => boolean;
  children: unknown;
}

/**
 * Native GPU-composited depth-aware parallax plane wrapper.
 *
 * Keeps a fixed layout box (`top/left/right/bottom` never change during pointer movement) and drives
 * translation exclusively through NSH's native `AnimatedNode` graph (`transform: translateX/Y`),
 * hitting the platform's `PureTranslation` motion-cache fast path at full display VSync with
 * sub-pixel precision and zero Taffy re-layout or ±1px rounding jitter.
 */
export function ParallaxPlane(props: ParallaxPlaneProps) {
  const maxShiftX = props.maxShiftPx ?? 24;
  const verticalRatio = props.verticalRatio ?? 0.45;
  const maxShiftY = maxShiftX * verticalRatio;
  const depth = Math.max(0, props.depth);
  const overscanX = props.overscanPx ?? Math.ceil(maxShiftX * depth) + 4;
  const overscanY =
    props.overscanYPx ?? props.overscanPx ?? Math.ceil(maxShiftY * depth) + 4;

  const translateX = backdropParallaxAnimX().mul(-maxShiftX * depth);
  const translateY = backdropParallaxAnimY().mul(-maxShiftY * depth);

  const isEnabled = () => depth > 0.001 && (!props.active || props.active());

  return (
    <View
      style={{
        position: "absolute",
        top: isEnabled() ? -overscanY : 0,
        left: isEnabled() ? -overscanX : 0,
        right: isEnabled() ? -overscanX : 0,
        bottom: isEnabled() ? -overscanY : 0,
        transform: depth > 0.001 ? [{ translateX }, { translateY }] : undefined,
        pointerEvents: "none",
      }}
    >
      {props.children}
    </View>
  );
}
