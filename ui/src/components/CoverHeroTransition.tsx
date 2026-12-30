import {
  Animated,
  AnimatedValue,
  Overlay,
  View,
  cleanup,
  signal,
  type CompositeAnimation,
} from "nsh";
import { type FocusableRefLike, type SpatialRect, normalizeRect } from "../focus";
import { t } from "../i18n";
import { VersionCoverArt } from "./VersionCoverArt";

const HERO_FLIGHT_DURATION_MS = 280;
const DETAIL_FADE_DURATION_MS = 220;
const HERO_SAFETY_TIMEOUT_MS = 480;
const HERO_EASING: [number, number, number, number] = [0.22, 1, 0.36, 1];

export interface CoverHeroSnapshot {
  seq: number;
  groupId: string;
  artworkSrc: string | null;
  fromRect: SpatialRect;
  tx: AnimatedValue;
  ty: AnimatedValue;
  kx: AnimatedValue;
  ky: AnimatedValue;
  contentOpacity: AnimatedValue;
}

export interface CoverHeroController {
  /** Active shared-element transition state (or `null` when idle). */
  active: () => CoverHeroSnapshot | null;
  /** `true` while the floating Hero cover owns visual rendering (destination cover stays `opacity: 0`). */
  isHidingDestination: () => boolean;
  /** Native animated opacity for the incoming detail container while the cover glides into place. */
  detailContentOpacity: () => AnimatedValue | number;
  /** Registers or unregisters a source cover ref (card or list row thumbnail) by instance ID. */
  registerSourceRef: (instanceId: string, node: FocusableRefLike | null) => void;
  /**
   * Measures the source cover rect before unmounting the list, initializes the floating Hero
   * overlay at exact `fromRect`, and invokes `onCommitNavigation()` on the exact same turn
   * so there is zero blank frame between card unmount and Hero appearance.
   */
  beginFromInstance: (
    instanceId: string,
    cover: { groupId: string; artworkSrc: string | null },
    reducedMotion: boolean,
    onCommitNavigation: () => void,
  ) => void;
  /**
   * Attached to the destination `<VersionCoverArt>` inside `InstanceDetailPage`.
   * Measures the laid-out destination rect in root-surface coordinates and starts the
   * phase-locked UI-thread flight from `fromRect` -> `toRect`.
   */
  bindDestinationRef: (node: FocusableRefLike | null) => void;
  /** Immediately stops any running flight and clears the overlay cleanly. */
  cancel: () => void;
}

/**
 * Shared-element Hero cover transition controller (`Instance Card / Row` -> `Instance Detail`).
 *
 * Uses NSH's native root-coordinate `<Overlay>` + `ref.measure().pagePosition` + UI-thread
 * `Animated.parallel` (`transformOrigin: "left top"`, `[translateX, translateY, scaleX, scaleY]`)
 * so the cover glides pixel-accurately from its exact scrolled card bounds into the detail
 * sidebar cover regardless of window size, `uiScale`, scroll offset, or Row 2 header docking.
 */
export function createCoverHeroController(): CoverHeroController {
  const sourceRefs = new Map<string, FocusableRefLike>();
  const activeState = signal<CoverHeroSnapshot | null>(null);

  let seqCounter = 0;
  let runningComposite: CompositeAnimation | null = null;
  let safetyTimer: ReturnType<typeof setTimeout> | null = null;
  let flightStartedSeq = -1;

  const clearTimersAndAnimation = () => {
    if (safetyTimer !== null) {
      clearTimeout(safetyTimer);
      safetyTimer = null;
    }
    if (runningComposite !== null) {
      try {
        runningComposite.stop();
      } catch {
        // Ignore stop errors if the runtime already finalized the composite.
      }
      runningComposite = null;
    }
  };

  const finishIfCurrent = (seq: number) => {
    if (seq !== seqCounter) return;
    clearTimersAndAnimation();
    activeState.set(null);
  };

  const cancel = () => {
    seqCounter += 1;
    flightStartedSeq = -1;
    clearTimersAndAnimation();
    if (activeState() !== null) {
      activeState.set(null);
    }
  };

  cleanup(() => {
    cancel();
    sourceRefs.clear();
  });

  const registerSourceRef = (instanceId: string, node: FocusableRefLike | null) => {
    if (node) {
      sourceRefs.set(instanceId, node);
    } else {
      sourceRefs.delete(instanceId);
    }
  };

  const beginFromInstance = (
    instanceId: string,
    cover: { groupId: string; artworkSrc: string | null },
    reducedMotion: boolean,
    onCommitNavigation: () => void,
  ) => {
    cancel();
    const seq = seqCounter;
    const sourceRef = sourceRefs.get(instanceId);

    if (reducedMotion || !sourceRef?.measure) {
      onCommitNavigation();
      return;
    }

    void sourceRef
      .measure()
      .then((raw) => {
        if (seq !== seqCounter) return;
        const fromRect = normalizeRect(raw);
        if (!fromRect || fromRect.width < 8 || fromRect.height < 8) {
          onCommitNavigation();
          return;
        }

        const snapshot: CoverHeroSnapshot = {
          seq,
          groupId: cover.groupId,
          artworkSrc: cover.artworkSrc,
          fromRect,
          tx: new AnimatedValue(0),
          ty: new AnimatedValue(0),
          kx: new AnimatedValue(1),
          ky: new AnimatedValue(1),
          contentOpacity: new AnimatedValue(0),
        };
        activeState.set(snapshot);
        onCommitNavigation();

        safetyTimer = setTimeout(() => {
          finishIfCurrent(seq);
        }, HERO_SAFETY_TIMEOUT_MS);
      })
      .catch(() => {
        if (seq !== seqCounter) return;
        onCommitNavigation();
      });
  };

  const bindDestinationRef = (node: FocusableRefLike | null) => {
    if (!node?.measure) return;
    const snap = activeState();
    if (!snap || snap.seq !== seqCounter || flightStartedSeq === snap.seq) return;
    flightStartedSeq = snap.seq;

    const seq = snap.seq;
    queueMicrotask(() => {
      if (seq !== seqCounter) return;
      void node
        .measure!()
        .then((raw) => {
          if (seq !== seqCounter) return;
          const toRect = normalizeRect(raw);
          if (!toRect || toRect.width < 8 || toRect.height < 8) {
            finishIfCurrent(seq);
            return;
          }

          const dx = toRect.x - snap.fromRect.x;
          const dy = toRect.y - snap.fromRect.y;
          const sx = toRect.width / snap.fromRect.width;
          const sy = toRect.height / snap.fromRect.height;

          const alreadyAligned =
            Math.abs(dx) < 0.5 &&
            Math.abs(dy) < 0.5 &&
            Math.abs(sx - 1) < 0.005 &&
            Math.abs(sy - 1) < 0.005;
          if (alreadyAligned) {
            finishIfCurrent(seq);
            return;
          }

          const composite = Animated.parallel([
            Animated.timing(snap.tx, {
              toValue: dx,
              duration: HERO_FLIGHT_DURATION_MS,
              easing: HERO_EASING,
            }),
            Animated.timing(snap.ty, {
              toValue: dy,
              duration: HERO_FLIGHT_DURATION_MS,
              easing: HERO_EASING,
            }),
            Animated.timing(snap.kx, {
              toValue: sx,
              duration: HERO_FLIGHT_DURATION_MS,
              easing: HERO_EASING,
            }),
            Animated.timing(snap.ky, {
              toValue: sy,
              duration: HERO_FLIGHT_DURATION_MS,
              easing: HERO_EASING,
            }),
            Animated.timing(snap.contentOpacity, {
              toValue: 1,
              duration: DETAIL_FADE_DURATION_MS,
              easing: "easeOut",
            }),
          ]);
          runningComposite = composite;
          void composite.start().then(() => {
            finishIfCurrent(seq);
          });
        })
        .catch(() => {
          finishIfCurrent(seq);
        });
    });
  };

  return {
    active: () => activeState(),
    isHidingDestination: () => activeState() !== null,
    detailContentOpacity: () => activeState()?.contentOpacity ?? 1,
    registerSourceRef,
    beginFromInstance,
    bindDestinationRef,
    cancel,
  };
}

/**
 * Non-interactive root `<Overlay>` rendering the flying `<VersionCoverArt>` clone during
 * an active Card -> Detail shared-element Hero transition.
 */
export function CoverHeroOverlay(props: { snapshot: CoverHeroSnapshot }) {
  const snap = props.snapshot;
  return (
    <Overlay
      accessibilityLabel={t("instances.cover_transition_a11y")}
      style={{
        position: "fixed",
        top: 0,
        left: 0,
        right: 0,
        bottom: 0,
        pointerEvents: "none",
      }}
    >
      <View
        style={{
          position: "absolute",
          left: snap.fromRect.x,
          top: snap.fromRect.y,
          width: snap.fromRect.width,
          height: snap.fromRect.height,
          pointerEvents: "none",
          transformOrigin: "left top",
          transform: [
            { translateX: snap.tx },
            { translateY: snap.ty },
            { scaleX: snap.kx },
            { scaleY: snap.ky },
          ],
        }}
      >
        <VersionCoverArt
          groupId={() => snap.groupId}
          artworkSrc={() => snap.artworkSrc}
          height={snap.fromRect.height}
          instant={true}
        />
      </View>
    </Overlay>
  );
}
