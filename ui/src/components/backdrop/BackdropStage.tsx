import { Image, View, computed } from "nsh";
import { uiThemePalette } from "../../layout/themePalette";
import { AtmosphereScrimLayer } from "./AtmosphereScrimLayer";
import { PanoramaLayer } from "./PanoramaLayer";
import { ParallaxPlane } from "./ParallaxPlane";
import { ScenicParallaxWallpaper } from "./ScenicLayers";
import type { BackdropStageProps } from "./types";

/**
 * Unified layered launcher background stage supporting:
 * - Default 5-plane interactive parallax wallpaper (`scenic`, `冬日雪屋`)
 * - Hardware-accelerated 3D Minecraft cubemap panoramas (`panorama`, falling back cleanly to 5-plane parallax)
 * - Custom local static image wallpapers (`custom_image`, with optional single-plane parallax)
 * - Fixed atmosphere vignette + non-home `shellScrim` contrast layer.
 */
export function BackdropStage(props: BackdropStageProps) {
  const pal = () => uiThemePalette();

  const hasVisualBackdrop = computed(
    () => (props.backdropState().mode || "scenic") !== "off",
  );
  const hasCustomWallpaper = computed(() => {
    const s = props.backdropState();
    return (
      s.mode === "custom_image" &&
      Boolean(s.customWallpaperUri && s.customWallpaperUri.length > 0)
    );
  });
  const hasResolvedPanorama = computed(() => {
    const s = props.backdropState();
    return (
      (s.mode || "scenic") === "panorama" &&
      Boolean(s.activeArchiveKind && s.activeSourcePath)
    );
  });
  const showScenicLayers = computed(() => {
    const m = props.backdropState().mode || "scenic";
    return (
      m === "scenic" ||
      (m === "panorama" && !hasResolvedPanorama()) ||
      (m === "custom_image" && !hasCustomWallpaper())
    );
  });
  // Keep overscan inset stable across tab switches (Home <-> Settings) so the wallpaper never
  // zooms/pops when leaving Home; `syncBackdropParallaxConfig` smoothly springs offset to 0.
  const parallaxActive = computed(
    () =>
      (showScenicLayers() || hasCustomWallpaper()) &&
      props.backdropState().parallaxEnabled &&
      !props.reducedMotion(),
  );

  // Pause 3D panorama rotation on non-home pages (keeps faintly visible through shellScrim
  // while saving GPU power) and whenever any Minecraft instance is running.
  const panoramaPaused = computed(
    () => !props.isHomeActive() || props.isGameRunning() || props.reducedMotion(),
  );

  return (
    <View
      style={{
        position: "absolute",
        top: 0,
        left: 0,
        right: 0,
        bottom: 0,
        overflow: "hidden",
        backgroundColor: pal().solidBackdrop,
        pointerEvents: "none",
      }}
    >
      {/* Primary Background: Custom Image, 5-Layer Parallax Wallpaper, or MC 3D Panorama */}
      {hasCustomWallpaper() ? (
        <ParallaxPlane depth={0.45} maxShiftPx={28} verticalRatio={0.6} active={parallaxActive}>
          <Image
            src={props.backdropState().customWallpaperUri ?? ""}
            fadeDuration={150}
            style={{
              width: "100%",
              height: "100%",
              objectFit: "cover",
            }}
            accessibilityLabel="启动器自定义壁纸"
          />
        </ParallaxPlane>
      ) : showScenicLayers() ? (
        <ScenicParallaxWallpaper active={parallaxActive} />
      ) : null}

      {hasResolvedPanorama() ? (
        <PanoramaLayer
          archiveKind={() => props.backdropState().activeArchiveKind ?? ""}
          sourcePath={() => props.backdropState().activeSourcePath ?? ""}
          entryPrefix={() => props.backdropState().activeEntryPrefix ?? ""}
          rotationSpeed={() => props.backdropState().panoramaRotationSpeed}
          blur={() => props.backdropState().panoramaBlur}
          paused={panoramaPaused}
          reducedMotion={props.reducedMotion}
        />
      ) : null}

      {hasVisualBackdrop() && props.extraMidLayers
        ? props.extraMidLayers().map((layer) => (
            <ParallaxPlane
              depth={layer.depth}
              overscanPx={layer.overscanPx}
              active={parallaxActive}
            >
              {layer.render()}
            </ParallaxPlane>
          ))
        : null}

      {hasVisualBackdrop() && props.extraNearLayers
        ? props.extraNearLayers().map((layer) => (
            <ParallaxPlane
              depth={layer.depth}
              overscanPx={layer.overscanPx}
              active={parallaxActive}
            >
              {layer.render()}
            </ParallaxPlane>
          ))
        : null}

      {/* Fixed Atmosphere Vignette & Non-Home Contrast Scrim */}
      <AtmosphereScrimLayer
        hasVisualBackdrop={hasVisualBackdrop}
        isHomeActive={props.isHomeActive}
      />
    </View>
  );
}
