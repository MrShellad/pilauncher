import { Image, Text, View } from "nsh";
import type { PipackParallaxLayerInputDto } from "../../../bridge";
import { t } from "../../../i18n";
import { TYPO } from "../../../layout/typography";
import { pxBorder, rem, scaled } from "../../../layout/uiScale";
import { localPathToFileUri } from "./exportConstants";

export interface PipackLivePreviewStageProps {
  packName: () => string;
  versionSummary: () => string;
  backdropMode: () => string;
  parallaxLayers: () => PipackParallaxLayerInputDto[];
  staticImagePath: () => string;
  heroLogoPath: () => string;
  heroTagline: () => string;
  showVersionBadge: () => boolean;
  homeLayoutPreset: () => string;
  hideSkin3d: () => boolean;
}

/**
 * Interactive approximate 16:9 HomePage preview canvas inside `.pipack` Step 3.
 *
 * Dynamically reflects:
 * - Picked local static wallpaper or stacked parallax layer `<Image>` planes (with schematic
 *   layered backdrop fallback when no images are picked yet);
 * - Picked custom HeroLogo `<Image>` (or pack title wordmark), tagline, and version badge;
 * - Spatial placement of Logo, Action Stack (`启动游戏` / `切换实例`), and 3D Skin corner across
 *   all 4 declarative presets (`classic_bedrock`, `editorial_left`, `showcase_right`, `cinematic_bottom`).
 */
export function PipackLivePreviewStage(props: PipackLivePreviewStageProps) {
  const modeBadgeLabel = () => {
    switch (props.backdropMode()) {
      case "layered_parallax":
        return t("export.pipack.preview_badge_layers", { count: props.parallaxLayers().length });
      case "panorama":
        return t("export.pipack.preview_badge_panorama");
      case "static_image":
        return t("export.pipack.preview_badge_static");
      case "keep_existing":
        return t("export.pipack.preview_badge_keep");
      default:
        return t("export.pipack.preview_badge_default");
    }
  };

  const stageBgColor = () => {
    switch (props.backdropMode()) {
      case "layered_parallax":
        return "#1A2B42";
      case "panorama":
        return "#1C352D";
      case "static_image":
        return "#2F2224";
      case "keep_existing":
        return "#232B34";
      default:
        return "#222428";
    }
  };

  const renderLogoBlock = (align: "flex-start" | "center" | "flex-end") => {
    const logoUri = localPathToFileUri(props.heroLogoPath());
    return (
      <View
        style={{
          flexDirection: "column",
          alignItems: align,
          gap: scaled(4),
          maxWidth: scaled(240),
        }}
      >
        {logoUri ? (
          <Image
            src={logoUri}
            alt={props.packName()}
            style={{
              width: scaled(156),
              height: scaled(44),
              objectFit: "contain",
            }}
          />
        ) : (
          <View
            style={{
              paddingHorizontal: scaled(10),
              paddingVertical: scaled(4),
              backgroundColor: "rgba(20, 22, 26, 0.72)",
              borderWidth: pxBorder(2),
              borderColor: "#3C8527",
            }}
          >
            <Text class="truncate" style={{ ...TYPO.bodyActive, color: "#8CE370" }}>
              {props.packName().trim() || "OreLauncher"}
            </Text>
          </View>
        )}

        {props.heroTagline().trim() ? (
          <Text class="truncate" style={{ ...TYPO.caption, color: "#E6E8EB" }}>
            {props.heroTagline().trim()}
          </Text>
        ) : null}

        {props.showVersionBadge() ? (
          <View
            style={{
              paddingHorizontal: scaled(6),
              paddingVertical: scaled(2),
              backgroundColor: "rgba(20, 22, 26, 0.76)",
              borderWidth: pxBorder(2),
              borderColor: "#1E1E1F",
            }}
          >
            <Text style={{ ...TYPO.caption, color: "#C5C7CA" }}>{props.versionSummary()}</Text>
          </View>
        ) : null}
      </View>
    );
  };

  const renderActionStack = () => (
    <View
      style={{
        width: scaled(128),
        flexDirection: "column",
        gap: scaled(5),
      }}
    >
      <View
        style={{
          width: "100%",
          paddingVertical: scaled(5),
          backgroundColor: "#3C8527",
          borderWidth: pxBorder(2),
          borderColor: "#1E1E1F",
          alignItems: "center",
        }}
      >
        <Text style={{ ...TYPO.caption, color: "#FFFFFF" }}>
          {t("export.pipack.preview_play_btn")}
        </Text>
      </View>
      <View
        style={{
          width: "100%",
          paddingVertical: scaled(4),
          backgroundColor: "#D0D1D4",
          borderWidth: pxBorder(2),
          borderColor: "#1E1E1F",
          alignItems: "center",
        }}
      >
        <Text style={{ ...TYPO.caption, color: "#1E1E1F" }}>
          {t("export.pipack.preview_switch_btn")}
        </Text>
      </View>
    </View>
  );

  const renderSkinBox = () =>
    props.hideSkin3d() ? null : (
      <View
        style={{
          width: scaled(54),
          height: scaled(64),
          backgroundColor: "rgba(20, 22, 26, 0.62)",
          borderWidth: pxBorder(2),
          borderColor: "#48494A",
          alignItems: "center",
          justifyContent: "center",
          flexShrink: 0,
        }}
      >
        <Text style={{ ...TYPO.caption, color: "#C5C7CA" }}>
          {t("export.pipack.preview_skin_tag")}
        </Text>
      </View>
    );

  const preset = () => props.homeLayoutPreset();

  return (
    <View
      style={{
        width: "100%",
        padding: rem(1.2),
        backgroundColor: "#262729",
        borderWidth: pxBorder(2),
        borderColor: "#1E1E1F",
        flexDirection: "column",
        gap: rem(0.8),
      }}
    >
      <View
        style={{
          width: "100%",
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: scaled(8),
        }}
      >
        <Text style={TYPO.bodyActive}>{t("export.pipack.preview_title")}</Text>
        <View
          style={{
            paddingHorizontal: scaled(8),
            paddingVertical: scaled(2),
            backgroundColor: "#1C2C3D",
            borderWidth: pxBorder(2),
            borderColor: "#3D7AB8",
          }}
        >
          <Text style={{ ...TYPO.caption, color: "#74C0FC" }}>{modeBadgeLabel()}</Text>
        </View>
      </View>

      {/* 16:9 Live Preview Canvas */}
      <View
        style={{
          width: "100%",
          height: scaled(204),
          position: "relative",
          overflow: "hidden",
          backgroundColor: stageBgColor(),
          borderWidth: pxBorder(2),
          borderColor: "#1E1E1F",
        }}
      >
        {/* Background Media Layer(s) */}
        {props.backdropMode() === "static_image" && localPathToFileUri(props.staticImagePath()) ? (
          <Image
            src={localPathToFileUri(props.staticImagePath())!}
            alt=""
            style={{
              position: "absolute",
              top: 0,
              left: 0,
              right: 0,
              bottom: 0,
              width: "100%",
              height: "100%",
              objectFit: "cover",
            }}
          />
        ) : props.backdropMode() === "layered_parallax" && props.parallaxLayers().length > 0 ? (
          <View
            style={{
              position: "absolute",
              top: 0,
              left: 0,
              right: 0,
              bottom: 0,
            }}
          >
            {props.parallaxLayers().map((layer) => {
              const uri = localPathToFileUri(layer.sourcePath);
              if (!uri) return null;
              return (
                <Image
                  src={uri}
                  alt=""
                  style={{
                    position: "absolute",
                    top: 0,
                    left: 0,
                    right: 0,
                    bottom: 0,
                    width: "100%",
                    height: "100%",
                    objectFit: "cover",
                    opacity: layer.opacity,
                  }}
                />
              );
            })}
          </View>
        ) : (
          /* Crisp schematic layered horizon silhouette when no local image is chosen yet */
          <View
            style={{
              position: "absolute",
              top: 0,
              left: 0,
              right: 0,
              bottom: 0,
            }}
          >
            <View
              style={{
                position: "absolute",
                left: 0,
                right: 0,
                bottom: 0,
                height: "44%",
                backgroundColor: "rgba(18, 28, 38, 0.58)",
              }}
            />
            <View
              style={{
                position: "absolute",
                left: 0,
                right: 0,
                bottom: 0,
                height: "22%",
                backgroundColor: "rgba(22, 42, 32, 0.72)",
              }}
            />
          </View>
        )}

        {/* Readability Scrim */}
        <View
          style={{
            position: "absolute",
            top: 0,
            left: 0,
            right: 0,
            bottom: 0,
            backgroundColor: "rgba(14, 15, 18, 0.34)",
          }}
        />

        {/* Foreground Declarative HomePage Layout Overlay */}
        {preset() === "editorial_left" ? (
          <View
            style={{
              position: "relative",
              flex: 1,
              width: "100%",
              height: "100%",
              padding: rem(1.2),
              flexDirection: "row",
              alignItems: "stretch",
              justifyContent: "space-between",
            }}
          >
            <View
              style={{
                flexDirection: "column",
                justifyContent: "space-between",
                alignItems: "flex-start",
              }}
            >
              {renderLogoBlock("flex-start")}
              {renderActionStack()}
            </View>
            <View style={{ justifyContent: "flex-end", alignItems: "flex-end" }}>
              {renderSkinBox()}
            </View>
          </View>
        ) : preset() === "showcase_right" ? (
          <View
            style={{
              position: "relative",
              flex: 1,
              width: "100%",
              height: "100%",
              padding: rem(1.2),
              flexDirection: "row",
              alignItems: "stretch",
              justifyContent: "space-between",
            }}
          >
            <View style={{ justifyContent: "flex-end", alignItems: "flex-start" }}>
              {renderSkinBox()}
            </View>
            <View
              style={{
                flexDirection: "column",
                justifyContent: "space-between",
                alignItems: "flex-end",
              }}
            >
              {renderLogoBlock("flex-end")}
              {renderActionStack()}
            </View>
          </View>
        ) : preset() === "cinematic_bottom" ? (
          <View
            style={{
              position: "relative",
              flex: 1,
              width: "100%",
              height: "100%",
              padding: rem(1.0),
              flexDirection: "column",
              justifyContent: "space-between",
              alignItems: "center",
            }}
          >
            <View style={{ paddingTop: scaled(4) }}>{renderLogoBlock("center")}</View>
            <View
              style={{
                width: "100%",
                paddingHorizontal: scaled(10),
                paddingVertical: scaled(6),
                backgroundColor: "rgba(22, 23, 25, 0.78)",
                borderWidth: pxBorder(2),
                borderColor: "#1E1E1F",
                flexDirection: "row",
                alignItems: "center",
                justifyContent: "space-between",
                gap: scaled(10),
              }}
            >
              <Text style={{ ...TYPO.caption, color: "#D0D1D4" }}>{props.versionSummary()}</Text>
              <View style={{ flexDirection: "row", alignItems: "center", gap: scaled(6) }}>
                <View
                  style={{
                    paddingHorizontal: scaled(14),
                    paddingVertical: scaled(4),
                    backgroundColor: "#3C8527",
                    borderWidth: pxBorder(2),
                    borderColor: "#1E1E1F",
                  }}
                >
                  <Text style={{ ...TYPO.caption, color: "#FFFFFF" }}>
                    {t("export.pipack.preview_play_btn")}
                  </Text>
                </View>
                <View
                  style={{
                    paddingHorizontal: scaled(10),
                    paddingVertical: scaled(4),
                    backgroundColor: "#48494A",
                    borderWidth: pxBorder(2),
                    borderColor: "#1E1E1F",
                  }}
                >
                  <Text style={{ ...TYPO.caption, color: "#FFFFFF" }}>
                    {t("export.pipack.preview_switch_btn")}
                  </Text>
                </View>
              </View>
              {props.hideSkin3d() ? null : (
                <Text style={{ ...TYPO.caption, color: "#C5C7CA" }}>
                  {t("export.pipack.preview_skin_tag")}
                </Text>
              )}
            </View>
          </View>
        ) : (
          /* classic_bedrock */
          <View
            style={{
              position: "relative",
              flex: 1,
              width: "100%",
              height: "100%",
              padding: rem(1.0),
              flexDirection: "column",
              justifyContent: "space-between",
              alignItems: "center",
            }}
          >
            {renderLogoBlock("center")}
            <View
              style={{
                width: "100%",
                flexDirection: "row",
                alignItems: "flex-end",
                justifyContent: "space-between",
              }}
            >
              <View style={{ width: scaled(54) }} />
              {renderActionStack()}
              <View style={{ width: scaled(54), alignItems: "flex-end" }}>{renderSkinBox()}</View>
            </View>
          </View>
        )}
      </View>
    </View>
  );
}
