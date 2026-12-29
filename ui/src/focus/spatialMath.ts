export type SpatialDirection = "up" | "down" | "left" | "right";

export interface SpatialRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface SpatialCandidate {
  id: string;
  rect: SpatialRect;
}

/**
 * Normalizes a native NSH 0.11 `ref.measure()` (`{ bounds: { origin, size }, pagePosition }`),
 * `onLayout` (`{ bounds: { origin, size } }`), or flat rect payload into a plain `SpatialRect`.
 * Prefers root/window coordinates (`pagePosition` / `pageX`/`pageY`) when present so
 * cross-container 2D spatial jumps compare rectangles in a single shared coordinate space.
 */
export function normalizeRect(raw: unknown): SpatialRect | null {
  if (!raw || typeof raw !== "object") return null;
  const obj = raw as Record<string, unknown>;

  const bounds =
    obj.bounds && typeof obj.bounds === "object"
      ? (obj.bounds as Record<string, unknown>)
      : obj;
  const size =
    bounds.size && typeof bounds.size === "object"
      ? (bounds.size as Record<string, unknown>)
      : bounds;
  const origin =
    bounds.origin && typeof bounds.origin === "object"
      ? (bounds.origin as Record<string, unknown>)
      : bounds;
  const pagePos =
    obj.pagePosition && typeof obj.pagePosition === "object"
      ? (obj.pagePosition as Record<string, unknown>)
      : null;

  const width = typeof size.width === "number" ? size.width : 0;
  const height = typeof size.height === "number" ? size.height : 0;
  if (width <= 0 || height <= 0) return null;

  const x =
    pagePos && typeof pagePos.x === "number"
      ? pagePos.x
      : typeof obj.pageX === "number"
        ? obj.pageX
        : typeof origin.x === "number"
          ? origin.x
          : null;
  const y =
    pagePos && typeof pagePos.y === "number"
      ? pagePos.y
      : typeof obj.pageY === "number"
        ? obj.pageY
        : typeof origin.y === "number"
          ? origin.y
          : null;
  if (x === null || y === null) return null;
  return { x, y, width, height };
}

function centerOf(rect: SpatialRect): { cx: number; cy: number } {
  return {
    cx: rect.x + rect.width * 0.5,
    cy: rect.y + rect.height * 0.5,
  };
}

function intervalOverlap(a0: number, a1: number, b0: number, b1: number): number {
  return Math.max(0, Math.min(a1, b1) - Math.max(a0, b0));
}

/**
 * Pure 2D spatial focus neighbor selector (console / 10-foot UI heuristic):
 * - Rejects candidates not strictly in the requested direction half-plane.
 * - Prefers elements overlapping along the orthogonal band (same row for Left/Right,
 *   same column for Up/Down), applying a 2.5x penalty to off-axis drift so vertical
 *   stacks and multi-column grids navigate predictably without diagonal surprise jumps.
 */
export function findSpatialNeighbor(
  origin: SpatialRect,
  candidates: readonly SpatialCandidate[],
  direction: SpatialDirection,
): string | null {
  const from = centerOf(origin);
  let bestId: string | null = null;
  let bestScore = Number.POSITIVE_INFINITY;

  for (const cand of candidates) {
    const to = centerOf(cand.rect);
    let primaryDelta = 0;
    let edgeGap = 0;
    let orthoDelta = 0;
    let overlap = 0;

    switch (direction) {
      case "up":
        primaryDelta = from.cy - to.cy;
        edgeGap = Math.max(0, origin.y - (cand.rect.y + cand.rect.height));
        orthoDelta = Math.abs(from.cx - to.cx);
        overlap = intervalOverlap(
          origin.x,
          origin.x + origin.width,
          cand.rect.x,
          cand.rect.x + cand.rect.width,
        );
        break;
      case "down":
        primaryDelta = to.cy - from.cy;
        edgeGap = Math.max(0, cand.rect.y - (origin.y + origin.height));
        orthoDelta = Math.abs(from.cx - to.cx);
        overlap = intervalOverlap(
          origin.x,
          origin.x + origin.width,
          cand.rect.x,
          cand.rect.x + cand.rect.width,
        );
        break;
      case "left":
        primaryDelta = from.cx - to.cx;
        edgeGap = Math.max(0, origin.x - (cand.rect.x + cand.rect.width));
        orthoDelta = Math.abs(from.cy - to.cy);
        overlap = intervalOverlap(
          origin.y,
          origin.y + origin.height,
          cand.rect.y,
          cand.rect.y + cand.rect.height,
        );
        break;
      case "right":
        primaryDelta = to.cx - from.cx;
        edgeGap = Math.max(0, cand.rect.x - (origin.x + origin.width));
        orthoDelta = Math.abs(from.cy - to.cy);
        overlap = intervalOverlap(
          origin.y,
          origin.y + origin.height,
          cand.rect.y,
          cand.rect.y + cand.rect.height,
        );
        break;
    }

    if (primaryDelta <= 2) {
      continue;
    }

    // Strongly favor the nearest overlapping band along the primary axis so wide multi-column
    // controls (e.g. a 2-option SegmentedControl beneath a 3-option SegmentedControl) are never
    // skipped in favor of a farther centered control, while preserving strict column affinity.
    const orthoWeight = overlap > 0 ? 0.15 : 2.5;
    const score = edgeGap + primaryDelta * 0.35 + orthoDelta * orthoWeight;
    if (score < bestScore) {
      bestScore = score;
      bestId = cand.id;
    }
  }

  return bestId;
}
