import { Image, View, computed } from "nsh";
import { t } from "../../i18n";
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
  const customPackBackdrop = computed(() =>
    hasVisualBackdrop() ? (props.instanceBackdrop?.() ?? null) : null,
  );
  const hasPackParallax = computed(() => {
    const bd = customPackBackdrop();
    return bd?.kind === "layered_parallax" && bd.parallaxLayers.length >= 2;
  });
  const hasPackPanorama = computed(() => {
    const bd = customPackBackdrop();
    return bd?.kind === "panorama" && Boolean(bd.panoramaDirPath);
  });
  const hasPackStaticImage = computed(() => {
    const bd = customPackBackdrop();
    return bd?.kind === "static_image" && Boolean(bd.staticImageUri);
  });
  const hasPackOverride = computed(
    () => hasPackParallax() || hasPackPanorama() || hasPackStaticImage(),
  );
  const hasCustomWallpaper = computed(() => {
    if (hasPackOverride()) return false;
    const s = props.backdropState();
    return (
      s.mode === "custom_image" &&
      Boolean(s.customWallpaperUri && s.customWallpaperUri.length > 0)
    );
  });
  const hasResolvedPanorama = computed(() => {
    if (hasPackOverride()) return false;
    const s = props.backdropState();
    return (
      (s.mode || "scenic") === "panorama" &&
      Boolean(s.activeArchiveKind && s.activeSourcePath)
    );
  });
  const showScenicLayers = computed(() => {
    if (hasPackOverride()) return false;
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
      (hasPackParallax() || hasPackStaticImage() || showScenicLayers() || hasCustomWallpaper()) &&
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
        backgroundColor: customPackBackdrop()?.fallbackColor || pal().solidBackdrop,
        pointerEvents: "none",
      }}
    >
      {/* Primary Background: `.pipack` Theme Override -> Custom Image -> 5-Layer Parallax -> MC 3D Panorama */}
      {hasPackParallax() ? (
        <View
          style={{
            position: "absolute",
            top: 0,
            left: 0,
            right: 0,
            bottom: 0,
            pointerEvents: "none",
          }}
        >
          {(customPackBackdrop()?.parallaxLayers ?? []).map((layer) => (
            <ParallaxPlane
              depth={layer.depth}
              maxShiftPx={customPackBackdrop()?.maxShiftPx ?? 26}
              verticalRatio={customPackBackdrop()?.verticalRatio ?? 0.45}
              overscanPx={customPackBackdrop()?.overscanPx ?? 30}
              overscanYPx={customPackBackdrop()?.overscanYPx ?? 16}
              active={parallaxActive}
            >
              <Image
                src={layer.fileUri}
                fadeDuration={120}
                accessibilityLabel={layer.id}
                style={{
                  width: "100%",
                  height: "100%",
                  opacity: layer.opacity,
                  objectFit: "cover",
                }}
              />
            </ParallaxPlane>
          ))}
        </View>
      ) : hasPackPanorama() ? (
        <PanoramaLayer
          archiveKind={() => "dir"}
          sourcePath={() => customPackBackdrop()?.panoramaDirPath ?? ""}
          entryPrefix={() => ""}
          rotationSpeed={() => customPackBackdrop()?.panoramaRotationSpeed ?? 1.0}
          blur={() => customPackBackdrop()?.panoramaBlur ?? 0.2}
          paused={panoramaPaused}
          reducedMotion={props.reducedMotion}
        />
      ) : hasPackStaticImage() ? (
        <ParallaxPlane
          depth={customPackBackdrop()?.staticParallaxDepth ?? 0.35}
          maxShiftPx={26}
          verticalRatio={0.5}
          overscanPx={30}
          overscanYPx={16}
          active={parallaxActive}
        >
          <Image
            src={customPackBackdrop()?.staticImageUri ?? ""}
            fadeDuration={150}
            style={{
              width: "100%",
              height: "100%",
              objectFit: "cover",
            }}
            accessibilityLabel={t("backdrop.custom_wallpaper_a11y")}
          />
        </ParallaxPlane>
      ) : hasCustomWallpaper() ? (
        <ParallaxPlane depth={0.45} maxShiftPx={28} verticalRatio={0.6} active={parallaxActive}>
          <Image
            src={props.backdropState().customWallpaperUri ?? ""}
            fadeDuration={150}
            style={{
              width: "100%",
              height: "100%",
              objectFit: "cover",
            }}
            accessibilityLabel={t("backdrop.custom_wallpaper_a11y")}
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
