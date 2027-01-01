import { Text, View } from "nsh";
import { Button, Checkbox, TextField } from "nsh-oreui";
import type { PipackParallaxLayerInputDto } from "../../../bridge";
import { useFocusable } from "../../../focus";
import { t } from "../../../i18n";
import { TYPO } from "../../../layout/typography";
import { pxBorder, rem, scaled } from "../../../layout/uiScale";
import { PipackLivePreviewStage } from "./PipackLivePreviewStage";
import {
  BACKDROP_MODE_CARDS,
  EXPORT_SCOPE_ID,
  LAYOUT_PRESET_CARDS,
  basenameOf,
} from "./exportConstants";

export interface ExportPipackThemeStepProps {
  packName: () => string;
  versionSummary: () => string;
  hasExistingTheme: () => boolean;
  backdropMode: () => string;
  onBackdropModeChange: (mode: string) => void;
  parallaxLayers: () => PipackParallaxLayerInputDto[];
  onAddParallaxLayer: () => void;
  onRemoveParallaxLayer: (idx: number) => void;
  panoramaFolder: () => string;
  onPickPanoramaFolder: () => void;
  staticImagePath: () => string;
  onPickStaticImage: () => void;
  heroLogoPath: () => string;
  onPickHeroLogo: () => void;
  onClearHeroLogo: () => void;
  heroTagline: () => string;
  onHeroTaglineChange: (v: string) => void;
  showVersionBadge: () => boolean;
  onShowVersionBadgeChange: (checked: boolean) => void;
  homeLayoutPreset: () => string;
  onHomeLayoutPresetChange: (preset: string) => void;
  hideSkin3d: () => boolean;
  onHideSkin3dChange: (checked: boolean) => void;
}

function BackdropModeButton(props: {
  id: string;
  labelKey: string;
  isSelected: () => boolean;
  onSelect: () => void;
}) {
  const focus = useFocusable(EXPORT_SCOPE_ID, `instance_detail.export.bd.${props.id}`, {
    onActivate: props.onSelect,
  });
  return (
    <View style={{ flex: 1, minWidth: scaled(190) }}>
      <Button
        {...focus}
        variant={props.isSelected() ? "primary" : "neutral"}
        size="sm"
        fullWidth={true}
        onPress={props.onSelect}
      >
        {t(props.labelKey)}
      </Button>
    </View>
  );
}

function LayoutPresetCard(props: {
  id: string;
  labelKey: string;
  descKey: string;
  isSelected: () => boolean;
  onSelect: () => void;
}) {
  const focus = useFocusable(EXPORT_SCOPE_ID, `instance_detail.export.layout.${props.id}`, {
    onActivate: props.onSelect,
  });
  return (
    <View
      style={{
        flex: 1,
        minWidth: scaled(200),
        padding: rem(0.9),
        backgroundColor: props.isSelected() ? "#233227" : "#262729",
        borderWidth: pxBorder(2),
        borderColor: props.isSelected() ? "#52C41A" : "#1E1E1F",
        flexDirection: "column",
        gap: scaled(6),
      }}
    >
      {/* Mini schematic wireframe of the HomePage layout */}
      <View
        style={{
          width: "100%",
          height: scaled(38),
          backgroundColor: "#1B1E24",
          borderWidth: pxBorder(2),
          borderColor: "#1E1E1F",
          padding: scaled(5),
          flexDirection: props.id === "editorial_left" || props.id === "showcase_right" ? "row" : "column",
          alignItems: "center",
          justifyContent:
            props.id === "classic_bedrock"
              ? "center"
              : "space-between",
          gap: scaled(4),
        }}
      >
        {props.id === "editorial_left" ? (
          <View style={{ flex: 1, flexDirection: "row", alignItems: "center", justifyContent: "space-between" }}>
            <View style={{ flexDirection: "column", gap: scaled(3) }}>
              <View style={{ width: scaled(36), height: scaled(5), backgroundColor: "#7EE05A" }} />
              <View style={{ width: scaled(28), height: scaled(7), backgroundColor: "#3C8527" }} />
            </View>
            <View style={{ width: scaled(44), height: scaled(20), backgroundColor: "#27496D" }} />
          </View>
        ) : props.id === "showcase_right" ? (
          <View style={{ flex: 1, flexDirection: "row", alignItems: "center", justifyContent: "space-between" }}>
            <View style={{ width: scaled(44), height: scaled(20), backgroundColor: "#27496D" }} />
            <View style={{ flexDirection: "column", alignItems: "flex-end", gap: scaled(3) }}>
              <View style={{ width: scaled(36), height: scaled(5), backgroundColor: "#7EE05A" }} />
              <View style={{ width: scaled(28), height: scaled(7), backgroundColor: "#3C8527" }} />
            </View>
          </View>
        ) : props.id === "cinematic_bottom" ? (
          <View style={{ flex: 1, width: "100%", flexDirection: "column", justifyContent: "space-between", alignItems: "center" }}>
            <View style={{ width: scaled(44), height: scaled(5), backgroundColor: "#7EE05A" }} />
            <View style={{ width: "100%", height: scaled(9), backgroundColor: "#3C8527" }} />
          </View>
        ) : (
          <View style={{ flexDirection: "column", alignItems: "center", gap: scaled(4) }}>
            <View style={{ width: scaled(46), height: scaled(5), backgroundColor: "#7EE05A" }} />
            <View style={{ width: scaled(34), height: scaled(8), backgroundColor: "#3C8527" }} />
          </View>
        )}
      </View>

      <Button
        {...focus}
        variant={props.isSelected() ? "primary" : "neutral"}
        size="sm"
        fullWidth={true}
        onPress={props.onSelect}
      >
        {t(props.labelKey)}
      </Button>
      <Text style={TYPO.caption}>{t(props.descKey)}</Text>
    </View>
  );
}

/**
 * Step 3 (`.pipack` Exclusive): Live 16:9 HomePage rough preview canvas + structured backdrop,
 * HeroLogo, and 4-preset layout authoring cards.
 */
export function ExportPipackThemeStep(props: ExportPipackThemeStepProps) {
  const addParallaxFocus = useFocusable(EXPORT_SCOPE_ID, "instance_detail.export.add_parallax", {
    isDisabled: () => props.parallaxLayers().length >= 8,
    onActivate: props.onAddParallaxLayer,
  });
  const pickPanoramaFocus = useFocusable(EXPORT_SCOPE_ID, "instance_detail.export.pick_panorama", {
    onActivate: props.onPickPanoramaFolder,
  });
  const pickStaticFocus = useFocusable(EXPORT_SCOPE_ID, "instance_detail.export.pick_static", {
    onActivate: props.onPickStaticImage,
  });
  const pickLogoFocus = useFocusable(EXPORT_SCOPE_ID, "instance_detail.export.pick_hero_logo", {
    onActivate: props.onPickHeroLogo,
  });
  const clearLogoFocus = useFocusable(EXPORT_SCOPE_ID, "instance_detail.export.clear_hero_logo", {
    onActivate: props.onClearHeroLogo,
  });
  const taglineFocus = useFocusable(EXPORT_SCOPE_ID, "instance_detail.export.hero_tagline", {
    isTextInput: true,
  });
  const showBadgeFocus = useFocusable(EXPORT_SCOPE_ID, "instance_detail.export.show_badge", {
    onActivate: () => props.onShowVersionBadgeChange(!props.showVersionBadge()),
  });
  const hideSkinFocus = useFocusable(EXPORT_SCOPE_ID, "instance_detail.export.hide_skin", {
    onActivate: () => props.onHideSkin3dChange(!props.hideSkin3d()),
  });

  const visibleBackdropCards = () =>
    BACKDROP_MODE_CARDS.filter((c) => c.id !== "keep_existing" || props.hasExistingTheme());

  return (
    <View class="flex-col gap-3 w-full">
      {/* 1. Prominent Live 16:9 HomePage Preview Stage */}
      <PipackLivePreviewStage
        packName={props.packName}
        versionSummary={props.versionSummary}
        backdropMode={props.backdropMode}
        parallaxLayers={props.parallaxLayers}
        staticImagePath={props.staticImagePath}
        heroLogoPath={props.heroLogoPath}
        heroTagline={props.heroTagline}
        showVersionBadge={props.showVersionBadge}
        homeLayoutPreset={props.homeLayoutPreset}
        hideSkin3d={props.hideSkin3d}
      />

      {/* 2. Backdrop Mode & Assets Card */}
      <View
        style={{
          width: "100%",
          padding: rem(1.4),
          backgroundColor: "#313233",
          borderWidth: pxBorder(2),
          borderColor: "#1E1E1F",
          flexDirection: "column",
          gap: rem(0.9),
        }}
      >
        <Text style={TYPO.bodyActive}>{t("export.pipack.backdrop_label")}</Text>

        <View
          style={{
            width: "100%",
            flexDirection: "row",
            flexWrap: "wrap",
            gap: scaled(8),
          }}
        >
          {visibleBackdropCards().map((card) => (
            <BackdropModeButton
              id={card.id}
              labelKey={card.labelKey}
              isSelected={() => props.backdropMode() === card.id}
              onSelect={() => props.onBackdropModeChange(card.id)}
            />
          ))}
        </View>

        {props.backdropMode() === "layered_parallax" ? (
          <View class="flex-col gap-2 w-full">
            {props.parallaxLayers().map((layer, idx) => (
              <View
                style={{
                  width: "100%",
                  paddingHorizontal: rem(1.0),
                  paddingVertical: rem(0.6),
                  backgroundColor: "#262729",
                  borderWidth: pxBorder(2),
                  borderColor: "#1E1E1F",
                  flexDirection: "row",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: scaled(8),
                }}
              >
                <View class="flex-1 min-w-0 flex-col">
                  <Text class="truncate" style={TYPO.body}>
                    {`L${idx + 1} · ${basenameOf(layer.sourcePath)} (depth ${layer.depth})`}
                  </Text>
                  <Text class="truncate" style={TYPO.caption}>
                    {layer.sourcePath}
                  </Text>
                </View>
                <Button
                  variant="danger"
                  size="sm"
                  onPress={() => props.onRemoveParallaxLayer(idx)}
                >
                  {t("common.remove")}
                </Button>
              </View>
            ))}
            <Button
              {...addParallaxFocus}
              variant="secondary"
              size="sm"
              fullWidth={true}
              isDisabled={props.parallaxLayers().length >= 8}
              onPress={props.onAddParallaxLayer}
            >
              {t("export.pipack.add_parallax_layer", { count: props.parallaxLayers().length })}
            </Button>
          </View>
        ) : null}

        {props.backdropMode() === "panorama" ? (
          <View class="flex-col gap-2 w-full">
            {props.panoramaFolder() ? (
              <Text class="truncate" style={TYPO.caption}>
                {props.panoramaFolder()}
              </Text>
            ) : null}
            <Button
              {...pickPanoramaFocus}
              variant="secondary"
              size="sm"
              fullWidth={true}
              onPress={props.onPickPanoramaFolder}
            >
              {t("export.pipack.pick_panorama_dir")}
            </Button>
          </View>
        ) : null}

        {props.backdropMode() === "static_image" ? (
          <View class="flex-col gap-2 w-full">
            {props.staticImagePath() ? (
              <Text class="truncate" style={TYPO.caption}>
                {props.staticImagePath()}
              </Text>
            ) : null}
            <Button
              {...pickStaticFocus}
              variant="secondary"
              size="sm"
              fullWidth={true}
              onPress={props.onPickStaticImage}
            >
              {t("export.pipack.pick_static_image")}
            </Button>
          </View>
        ) : null}
      </View>

      {/* 3. HeroLogo & Display Toggles Card */}
      <View
        style={{
          width: "100%",
          padding: rem(1.4),
          backgroundColor: "#313233",
          borderWidth: pxBorder(2),
          borderColor: "#1E1E1F",
          flexDirection: "column",
          gap: rem(0.9),
        }}
      >
        <View
          style={{
            width: "100%",
            flexDirection: "row",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: scaled(8),
          }}
        >
          <Text style={TYPO.bodyActive}>{t("export.pipack.hero_logo_label")}</Text>
          <View style={{ flexDirection: "row", alignItems: "center", gap: scaled(6) }}>
            <Button {...pickLogoFocus} variant="secondary" size="sm" onPress={props.onPickHeroLogo}>
              {t("export.pipack.pick_hero_logo")}
            </Button>
            {props.heroLogoPath() ? (
              <Button
                {...clearLogoFocus}
                variant="neutral"
                size="sm"
                onPress={props.onClearHeroLogo}
              >
                {t("export.pipack.clear_hero_logo")}
              </Button>
            ) : null}
          </View>
        </View>

        {props.heroLogoPath() ? (
          <Text class="truncate" style={TYPO.caption}>
            {props.heroLogoPath()}
          </Text>
        ) : null}

        <TextField
          {...taglineFocus}
          value={props.heroTagline()}
          placeholder={t("export.pipack.hero_tagline_placeholder")}
          onChange={({ value }) => props.onHeroTaglineChange(value)}
        />

        <View
          style={{
            width: "100%",
            flexDirection: "row",
            flexWrap: "wrap",
            gap: scaled(16),
          }}
        >
          <Checkbox
            {...showBadgeFocus}
            checked={props.showVersionBadge()}
            onChange={({ checked }) => props.onShowVersionBadgeChange(checked)}
          >
            {t("export.pipack.show_version_badge")}
          </Checkbox>

          <Checkbox
            {...hideSkinFocus}
            checked={props.hideSkin3d()}
            onChange={({ checked }) => props.onHideSkin3dChange(checked)}
          >
            {t("export.pipack.hide_skin_3d")}
          </Checkbox>
        </View>
      </View>

      {/* 4. Visual 4-Preset HomePage Layout Selector */}
      <View
        style={{
          width: "100%",
          padding: rem(1.4),
          backgroundColor: "#313233",
          borderWidth: pxBorder(2),
          borderColor: "#1E1E1F",
          flexDirection: "column",
          gap: rem(0.9),
        }}
      >
        <Text style={TYPO.bodyActive}>{t("export.pipack.layout_label")}</Text>
        <View
          style={{
            width: "100%",
            flexDirection: "row",
            flexWrap: "wrap",
            gap: scaled(8),
          }}
        >
          {LAYOUT_PRESET_CARDS.map((card) => (
            <LayoutPresetCard
              id={card.id}
              labelKey={card.labelKey}
              descKey={card.descKey}
              isSelected={() => props.homeLayoutPreset() === card.id}
              onSelect={() => props.onHomeLayoutPresetChange(card.id)}
            />
          ))}
        </View>
      </View>
    </View>
  );
}
