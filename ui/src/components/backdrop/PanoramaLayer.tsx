import { View, gpuView } from "nsh";

/**
 * Hardware-accelerated 3D Minecraft cubemap panorama renderer registered in
 * `ore-nsh-bridge` as `"ore.panorama"` (`wgpu` fullscreen-triangle cubemap raycast,
 * real-time mipmap bokeh blur, and power-saving pause).
 */
export const PanoramaCanvas = gpuView<{
  sourceKind: string | null;
  sourcePath: string | null;
  entryPrefix: string;
  rotationSpeed: number;
  blur: number;
  fov: number;
  paused: boolean;
  reducedMotion: boolean;
  parallaxX: number;
  parallaxY: number;
}>("ore.panorama", {
  props: [
    "sourceKind",
    "sourcePath",
    "entryPrefix",
    "rotationSpeed",
    "blur",
    "fov",
    "paused",
    "reducedMotion",
    "parallaxX",
    "parallaxY",
  ],
});

interface PanoramaLayerProps {
  archiveKind: () => string;
  sourcePath: () => string;
  entryPrefix: () => string;
  rotationSpeed: () => number;
  blur: () => number;
  paused: () => boolean;
  reducedMotion: () => boolean;
}

/**
 * Full-bleed Layer 1 hardware-accelerated Minecraft panorama surface.
 */
export function PanoramaLayer(props: PanoramaLayerProps) {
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
      <PanoramaCanvas
        sourceKind={props.archiveKind()}
        sourcePath={props.sourcePath()}
        entryPrefix={props.entryPrefix()}
        rotationSpeed={props.rotationSpeed()}
        blur={props.blur()}
        fov={85}
        paused={props.paused()}
        reducedMotion={props.reducedMotion()}
        parallaxX={0}
        parallaxY={0}
        style={{ width: "100%", height: "100%" }}
      />
    </View>
  );
}
