import { Image, View } from "nsh";
import layer1Sky from "../../../assets/wallpaper/winter-parallax/layer_1_sky.webp";
import layer2Hills from "../../../assets/wallpaper/winter-parallax/layer_2_hills.webp";
import layer3Cabin from "../../../assets/wallpaper/winter-parallax/layer_3_cabin.webp";
import layer4Camp from "../../../assets/wallpaper/winter-parallax/layer_4_camp.webp";
import layer5Frame from "../../../assets/wallpaper/winter-parallax/layer_5_frame.webp";
import { t } from "../../i18n";
import { ParallaxPlane } from "./ParallaxPlane";

/**
 * 5-layer depth-sorted aurora winter voxel parallax wallpaper definition.
 * All 5 planes share a uniform overscan inset so resting composition stays pixel-aligned
 * (campfire & characters anchored squarely on the snow clearing), while depth weights
 * progress smoothly from aurora night sky (`0.10`) to foreground spruce framing (`1.00`).
 */
export const DEFAULT_PARALLAX_WALLPAPER_LAYERS = [
  {
    id: "layer_1_sky",
    src: layer1Sky,
    depth: 0.08,
    get label() {
      return t("backdrop.layer_sky_a11y");
    },
  },
  {
    id: "layer_2_hills",
    src: layer2Hills,
    depth: 0.24,
    get label() {
      return t("backdrop.layer_hills_a11y");
    },
  },
  {
    id: "layer_3_cabin",
    src: layer3Cabin,
    depth: 0.5,
    get label() {
      return t("backdrop.layer_cabin_a11y");
    },
  },
  {
    id: "layer_4_camp",
    src: layer4Camp,
    depth: 0.58,
    get label() {
      return t("backdrop.layer_camp_a11y");
    },
  },
  {
    id: "layer_5_frame",
    src: layer5Frame,
    depth: 1.0,
    get label() {
      return t("backdrop.layer_frame_a11y");
    },
  },
] as const;

interface ScenicParallaxWallpaperProps {
  /** Whether smooth pointer/focus parallax displacement is currently active. */
  active: () => boolean;
}

/**
 * Default 5-layer interactive parallax wallpaper (`极光雪夜`).
 * Composites 5 aligned 16:9 WebP planes from back (`layer_1_sky`) to front (`layer_5_frame`),
 * adapting seamlessly across 16:9 desktops, 1280×800 Steam Deck, and compact mobile viewports.
 */
export function ScenicParallaxWallpaper(props: ScenicParallaxWallpaperProps) {
  return (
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
      {DEFAULT_PARALLAX_WALLPAPER_LAYERS.map((layer) => (
        <ParallaxPlane
          depth={layer.depth}
          maxShiftPx={26}
          verticalRatio={0.45}
          overscanPx={30}
          overscanYPx={16}
          active={props.active}
        >
          <Image
            src={layer.src}
            fadeDuration={0}
            accessibilityLabel={layer.label}
            style={{
              width: "100%",
              height: "100%",
              objectFit: "cover",
            }}
          />
        </ParallaxPlane>
      ))}
    </View>
  );
}
