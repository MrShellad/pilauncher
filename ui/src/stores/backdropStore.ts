import { cleanup, effect, signal } from "nsh";
import {
  backdropBridge,
  inputBridge,
  packTransferBridge,
  type BackdropStateDto,
  type InstanceDto,
  type ResolvedInstanceThemeDto,
  type SettingsDto,
} from "../bridge";
import {
  reportBackdropNormalizedTarget,
  syncBackdropParallaxConfig,
} from "../components/backdrop";
import type { NavSection, SubpageHeaderConfig } from "../layout/AppShell";

function backdropFingerprint(s: BackdropStateDto): string {
  return `${s.mode}|${s.panoramaSource}|${s.panoramaVersionId ?? ""}|${s.panoramaCustomPath ?? ""}|${s.panoramaUseResourcePack ? 1 : 0}|${s.panoramaRotationSpeed}|${s.panoramaBlur}|${s.parallaxEnabled ? 1 : 0}|${s.parallaxStrength}|${s.parallaxGyroEnabled ? 1 : 0}|${s.customWallpaperPath ?? ""}|${s.customWallpaperUri ?? ""}|${s.hasMicrosoftAccount ? 1 : 0}|${s.consentAccepted ? 1 : 0}|${s.blockReason ?? ""}|${s.activeLabel ?? ""}|${s.activeArchiveKind ?? ""}|${s.activeSourcePath ?? ""}|${s.activeEntryPrefix ?? ""}|${s.installedVersions.map((v) => v.id).join(",")}`;
}

function fallbackBackdropState(mode: string): BackdropStateDto {
  return {
    mode: mode || "scenic",
    panoramaSource: "follow_selected_instance",
    panoramaVersionId: undefined,
    panoramaCustomPath: undefined,
    panoramaUseResourcePack: true,
    panoramaRotationSpeed: 1.0,
    panoramaBlur: 0.2,
    parallaxEnabled: true,
    parallaxStrength: 0.5,
    parallaxGyroEnabled: true,
    customWallpaperPath: undefined,
    customWallpaperUri: undefined,
    hasMicrosoftAccount: false,
    consentAccepted: false,
    blockReason: "microsoft_account_required",
    installedVersions: [],
    activeLabel: undefined,
    activeArchiveKind: undefined,
    activeSourcePath: undefined,
    activeEntryPrefix: undefined,
  };
}

export interface BackdropStore {
  backdropState: ReturnType<typeof signal<BackdropStateDto>>;
  activeInstanceTheme: ReturnType<typeof signal<ResolvedInstanceThemeDto | null>>;
  commitBackdropState: (next: BackdropStateDto) => void;
  peekBackdropState: () => BackdropStateDto;
  refreshBackdrop: (instId?: string | null) => void;
  refreshInstanceTheme: (instId?: string | null) => void;
}

export interface BackdropStoreDeps {
  isMobile: boolean;
  initialSelectedInstanceId: string | null;
  initialBackdropMode: string;
  selectedInstanceId: () => string | null;
  activeSection: () => NavSection;
  subpageHeader: () => SubpageHeaderConfig | null;
  instances: () => InstanceDto[];
  settings: () => SettingsDto;
}

export function createBackdropStore(deps: BackdropStoreDeps): BackdropStore {
  const safeLoadBackdrop = (
    instId: string | null,
    fallbackMode = deps.initialBackdropMode,
  ): BackdropStateDto => {
    try {
      return backdropBridge.state(instId);
    } catch {
      return fallbackBackdropState(fallbackMode);
    }
  };

  const initialBackdrop = safeLoadBackdrop(
    deps.initialSelectedInstanceId,
    deps.initialBackdropMode,
  );
  let lastBackdropFp = backdropFingerprint(initialBackdrop);
  let latestBackdropSnapshot = initialBackdrop;
  const backdropState = signal<BackdropStateDto>(initialBackdrop);
  const activeInstanceTheme = signal<ResolvedInstanceThemeDto | null>(null);
  let themeReqSeq = 0;

  const commitBackdropState = (next: BackdropStateDto) => {
    latestBackdropSnapshot = next;
    const fp = backdropFingerprint(next);
    if (fp !== lastBackdropFp) {
      lastBackdropFp = fp;
      backdropState.set(next);
    }
  };

  const peekBackdropState = () => latestBackdropSnapshot;
  const refreshBackdrop = (instId = deps.selectedInstanceId()) => {
    commitBackdropState(safeLoadBackdrop(instId));
  };

  const refreshInstanceTheme = (instId = deps.selectedInstanceId()) => {
    const seq = ++themeReqSeq;
    const s = deps.settings();
    if (!instId || !s.allowInstancePackTheme) {
      activeInstanceTheme.set(null);
      return;
    }
    const locale = s.locale && s.locale !== "system" ? s.locale : "zh-CN";
    void packTransferBridge
      .getInstanceTheme(instId, locale)
      .then((resolved) => {
        if (seq === themeReqSeq) {
          activeInstanceTheme.set(resolved ?? null);
        }
      })
      .catch(() => {
        if (seq === themeReqSeq) {
          activeInstanceTheme.set(null);
        }
      });
  };

  effect(() => {
    const instId = deps.selectedInstanceId();
    const _allow = deps.settings().allowInstancePackTheme;
    const _locale = deps.settings().locale;
    const _mode = deps.settings().backdropMode;
    void _allow;
    void _locale;
    void _mode;
    queueMicrotask(() => {
      refreshBackdrop(instId);
      refreshInstanceTheme(instId);
    });
  });

  let lastGyroActive = false;
  let gyroPollTimer: ReturnType<typeof setInterval> | null = null;

  const stopGyroPolling = () => {
    if (gyroPollTimer !== null) {
      clearInterval(gyroPollTimer);
      gyroPollTimer = null;
    }
    if (lastGyroActive) {
      lastGyroActive = false;
      try {
        inputBridge.setGyroParallaxActive(false);
      } catch {
        // Ignore transient bridge errors during teardown.
      }
    }
  };
  cleanup(stopGyroPolling);

  effect(() => {
    const bd = backdropState();
    const themeBd = activeInstanceTheme()?.backdrop ?? null;
    const isHome = deps.activeSection() === "home" && deps.subpageHeader() === null;
    const gameRunning = deps.instances().some((i) => i.status === "running");
    const reduced = deps.settings().reducedMotion;
    const hasThemePanorama =
      bd.mode !== "off" &&
      themeBd?.kind === "panorama" &&
      Boolean(themeBd.panoramaDirPath);
    const hasActivePanorama =
      hasThemePanorama ||
      (bd.mode === "panorama" && Boolean(bd.activeArchiveKind && bd.activeSourcePath));
    const isLayeredParallaxEligible =
      bd.mode !== "off" && !hasActivePanorama && bd.parallaxEnabled;
    const parallaxActive = isLayeredParallaxEligible && isHome && !gameRunning;
    syncBackdropParallaxConfig(parallaxActive, bd.parallaxStrength, reduced);

    const gyroActive =
      deps.isMobile && parallaxActive && bd.parallaxGyroEnabled && !reduced;
    if (gyroActive !== lastGyroActive) {
      lastGyroActive = gyroActive;
      try {
        inputBridge.setGyroParallaxActive(gyroActive);
      } catch {
        // Ignore transient bridge errors.
      }
    }
    if (gyroActive && gyroPollTimer === null) {
      gyroPollTimer = setInterval(() => {
        try {
          const sample = inputBridge.pollGyroParallax();
          if (sample) {
            reportBackdropNormalizedTarget(sample.x, sample.y);
          }
        } catch {
          // Ignore transient gyro poll errors.
        }
      }, 33);
    } else if (!gyroActive && gyroPollTimer !== null) {
      clearInterval(gyroPollTimer);
      gyroPollTimer = null;
    }
  });

  return {
    backdropState,
    activeInstanceTheme,
    commitBackdropState,
    peekBackdropState,
    refreshBackdrop,
    refreshInstanceTheme,
  };
}
