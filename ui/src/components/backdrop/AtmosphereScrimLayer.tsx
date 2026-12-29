import { Canvas, View } from "nsh";
import { uiThemePalette } from "../../layout/themePalette";

interface AtmosphereScrimLayerProps {
  /** Whether any visual backdrop (scenic or panorama) is active beneath this layer. */
  hasVisualBackdrop: () => boolean;
  /** `true` when viewing the top-level Home screen without a subpage header. */
  isHomeActive: () => boolean;
}

/**
 * Layer 4 (Fixed Atmosphere & Contrast Scrim):
 * Never translates with parallax. Guarantees crisp OreUI foreground legibility for the
 * frameless floating titlebar, HomePage bottom stats/buttons, and non-home pages (`shellScrim`)
 * where the live panorama remains subtly visible through the scrim.
 */
export function AtmosphereScrimLayer(props: AtmosphereScrimLayerProps) {
  const pal = () => uiThemePalette();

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
      {props.hasVisualBackdrop() ? (
        <Canvas
          style={{ width: "100%", height: "100%" }}
          draw={(ctx, { width, height }) => {
            const topShade = ctx.createLinearGradient(0, 0, 0, height * 0.22);
            topShade.addColorStop(0.0, "rgba(12, 13, 16, 0.62)");
            topShade.addColorStop(1.0, "rgba(12, 13, 16, 0.0)");
            ctx.fillStyle = topShade;
            ctx.fillRect(0, 0, width, height * 0.22);

            const bottomVignette = ctx.createLinearGradient(0, height * 0.38, 0, height);
            bottomVignette.addColorStop(0.0, "rgba(14, 15, 17, 0.0)");
            bottomVignette.addColorStop(0.55, "rgba(14, 15, 17, 0.56)");
            bottomVignette.addColorStop(1.0, "rgba(10, 11, 13, 0.88)");
            ctx.fillStyle = bottomVignette;
            ctx.fillRect(0, height * 0.38, width, height * 0.62);
          }}
        />
      ) : null}

      {!props.isHomeActive() ? (
        <View
          style={{
            position: "absolute",
            top: 0,
            left: 0,
            right: 0,
            bottom: 0,
            backgroundColor: pal().shellScrim,
            pointerEvents: "none",
          }}
        />
      ) : null}
    </View>
  );
}
