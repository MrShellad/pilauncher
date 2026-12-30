import type { BackdropStateDto, ResolvedInstanceBackdropDto } from "../../bridge";

export type BackdropMode = "off" | "scenic" | "panorama" | "custom_image";

export type PanoramaSourceKind =
  | "follow_selected_instance"
  | "installed_version"
  | "custom_path";

/** Normalized parallax displacement vector in `[-1, 1]` on both axes. */
export interface ParallaxVector {
  x: number;
  y: number;
}

/**
 * Declarative plug-in layer descriptor for future multi-plane parallax themes
 * (e.g., layered biome silhouettes, clouds, or floating foreground particles).
 */
export interface ParallaxLayerSpec {
  id: string;
  /** Depth multiplier (`0.0` = locked to viewport, `0.25` = far, `0.55` = mid, `1.0` = near). */
  depth: number;
  /** Optional explicit overscan margin in points to guarantee zero edge exposure during motion. */
  overscanPx?: number;
  render: () => unknown;
}

export interface BackdropStageProps {
  backdropState: () => BackdropStateDto;
  reducedMotion: () => boolean;
  /** `true` only on the top-level Home screen (with no subpage header open). */
  isHomeActive: () => boolean;
  /** `true` whenever any Minecraft instance is running (freezes GPU panorama animation). */
  isGameRunning: () => boolean;
  /** Optional `.pipack` instance-scoped backdrop override (layered parallax, 3D panorama, or static image). */
  instanceBackdrop?: () => ResolvedInstanceBackdropDto | null;
  /** Optional plug-in mid-ground parallax layers (Layer 2 slot). */
  extraMidLayers?: () => readonly ParallaxLayerSpec[];
  /** Optional plug-in near-ground parallax layers (Layer 3 slot). */
  extraNearLayers?: () => readonly ParallaxLayerSpec[];
}
