import { Canvas, Text, View, signal } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { CalloutBanner, ScrollArea } from "nsh-oreui";
import { effectiveInputMode, useFocusable } from "../../focus";
import { t } from "../../i18n";
import { TYPO } from "../../layout/typography";
import { logicalViewport, pxBorder, rem, scaled } from "../../layout/uiScale";
import { OreIcon, type OreIconName } from "../OreIcon";
import { VersionCoverArt } from "../VersionCoverArt";

export type CreateSourceKind = "custom" | "modpack" | "import";

export interface ChooseSourceStepProps {
  scopeId: string;
  latestGroupId: () => string;
  latestRelease: () => string;
  latestArtworkSrc: () => string | null;
  selectedSource: () => CreateSourceKind | null;
  uiScale: () => number;
  onSelectCustom: () => void;
  onSelectModpack: () => void;
  onSelectImport: () => void;
}

const LOADER_CHIPS: readonly { label: string; icon: OreIconName; color: string }[] = [
  {
    get label() {
      return t("loaders.vanilla_short");
    },
    icon: "vanilla",
    color: "#7EE05A",
  },
  { label: "NeoForge", icon: "neoforge", color: "#FFA94D" },
  { label: "Fabric", icon: "fabric", color: "#E8D5B7" },
  { label: "Forge", icon: "forge", color: "#74C0FC" },
  { label: "Quilt", icon: "quilt", color: "#C4B5FD" },
];

const MODPACK_CHIPS: readonly { label: string; icon: OreIconName; color: string }[] = [
  {
    get label() {
      return t("createInstance.choose.chip_optimization");
    },
    icon: "cat-optimization",
    color: "#74C0FC",
  },
  {
    get label() {
      return t("createInstance.choose.chip_adventure");
    },
    icon: "cat-adventure",
    color: "#7EE05A",
  },
  {
    get label() {
      return t("createInstance.choose.chip_tech_magic");
    },
    icon: "cat-magic",
    color: "#C4B5FD",
  },
  {
    get label() {
      return t("createInstance.choose.chip_lightweight");
    },
    icon: "cat-lightweight",
    color: "#FFE066",
  },
];

function PixelChip(props: { label: string; icon: OreIconName; color: string }) {
  return (
    <View
      style={{
        flexDirection: "row",
        alignItems: "center",
        gap: scaled(6),
        paddingHorizontal: scaled(8),
        paddingVertical: scaled(3),
        backgroundColor: "#242526",
        borderWidth: pxBorder(2),
        borderColor: "#1E1E1F",
      }}
    >
      <OreIcon name={props.icon} size={scaled(14)} color={props.color} />
      <Text
        style={{
          ...TYPO.caption,
          color: "#D0D1D4",
        }}
      >
        {props.label}
      </Text>
    </View>
  );
}

/**
 * Pure visual Bedrock beveled CTA strip rendered inside a single-pressable Hero Card
 * (avoids nested pressables while matching `nsh-oreui` `Button size="md"` `4.8rem` height
 * and proportional `uiScale` geometry).
 */
function CardActionStrip(props: {
  variant: "primary" | "secondary";
  icon: OreIconName;
  label: string;
}) {
  const isPrimary = props.variant === "primary";
  const bg = isPrimary ? "#3C8527" : "#D0D1D4";
  const topBevel = isPrimary ? "#52A535" : "#FFFFFF";
  const bottomBevel = isPrimary ? "#2A641C" : "#8C8D90";
  const fg = isPrimary ? "#FFFFFF" : "#1E1E1F";

  return (
    <View
      style={{
        width: "100%",
        height: rem(4.8),
        backgroundColor: bg,
        borderWidth: pxBorder(2),
        borderColor: "#1E1E1F",
        flexDirection: "column",
        justifyContent: "space-between",
        pointerEvents: "none",
      }}
    >
      <View style={{ width: "100%", height: pxBorder(2), backgroundColor: topBevel }} />
      <View
        style={{
          flex: 1,
          width: "100%",
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "center",
          gap: scaled(8),
          paddingHorizontal: rem(1.2),
        }}
      >
        <OreIcon name={props.icon} size={scaled(16)} color={fg} />
        <Text
          style={{
            ...TYPO.body,
            color: fg,
          }}
        >
          {props.label}
        </Text>
      </View>
      <View
        style={{
          width: "100%",
          height: Math.max(4, scaled(4)),
          backgroundColor: bottomBevel,
        }}
      />
    </View>
  );
}

/**
 * Crisp HiDPI procedural sapphire voxel mosaic hero art for the Modpack card,
 * scaling tile grid, emblem frame, and overlay badge cleanly with `uiScale`.
 */
function ModpackMosaicBanner(props: { height: () => number }) {
  return (
    <View
      style={{
        position: "relative",
        width: "100%",
        height: props.height(),
        backgroundColor: "#152842",
        overflow: "hidden",
      }}
    >
      <Canvas
        style={{ width: "100%", height: "100%" }}
        draw={(ctx, { width, height }) => {
          ctx.fillStyle = "#142640";
          ctx.fillRect(0, 0, width, height);

          const tile = Math.max(16, scaled(28));
          const inset = Math.max(2, Math.round(tile * 0.08));
          const inner = Math.max(8, tile - inset * 2);
          const palette = [
            "#1A3557",
            "#21426B",
            "#172E4C",
            "#264E7D",
            "#1E3C61",
          ];
          const cols = Math.ceil(width / tile);
          const rows = Math.ceil(height / tile);
          for (let r = 0; r < rows; r++) {
            for (let c = 0; c < cols; c++) {
              ctx.fillStyle = palette[(c * 3 + r * 5) % palette.length]!;
              ctx.fillRect(c * tile + inset, r * tile + inset, inner, inner);
            }
          }

          // Scattered glowing voxel accent blocks
          const accents: readonly [number, number, string][] = [
            [0.12, 0.22, "#5CC8FF"],
            [0.24, 0.58, "#74C0FC"],
            [0.78, 0.2, "#A78BFA"],
            [0.86, 0.56, "#5CC8FF"],
            [0.68, 0.72, "#7EE05A"],
            [0.18, 0.74, "#FFE066"],
          ];
          const corePad = Math.max(4, Math.round(tile * 0.22));
          const coreSize = Math.max(4, tile - corePad * 2);
          for (const [rx, ry, col] of accents) {
            const x = Math.round((width * rx) / tile) * tile;
            const y = Math.round((height * ry) / tile) * tile;
            ctx.fillStyle = col;
            ctx.globalAlpha = 0.26;
            ctx.fillRect(x + inset, y + inset, inner, inner);
            ctx.globalAlpha = 0.9;
            ctx.fillRect(x + corePad, y + corePad, coreSize, coreSize);
          }
          ctx.globalAlpha = 1;

          // Subtle bottom scrim for tag legibility
          ctx.fillStyle = "rgba(14, 18, 26, 0.45)";
          ctx.fillRect(0, height * 0.62, width, height * 0.38);
        }}
      />

      {/* Centered framed voxel package emblem */}
      <View
        style={{
          position: "absolute",
          top: 0,
          left: 0,
          right: 0,
          bottom: 0,
          alignItems: "center",
          justifyContent: "center",
          pointerEvents: "none",
        }}
      >
        <View
          style={{
            width: rem(6.0),
            height: rem(6.0),
            backgroundColor: "rgba(18, 22, 30, 0.80)",
            borderWidth: pxBorder(2),
            borderColor: "#5DA9E9",
            alignItems: "center",
            justifyContent: "center",
          }}
        >
          <OreIcon name="package-open" size={scaled(28)} color="#74C0FC" />
        </View>
      </View>

      <View
        style={{
          position: "absolute",
          left: scaled(12),
          bottom: scaled(12),
          backgroundColor: "rgba(20, 21, 24, 0.88)",
          borderWidth: pxBorder(2),
          borderColor: "#1E1E1F",
          paddingHorizontal: scaled(10),
          paddingVertical: scaled(2),
          pointerEvents: "none",
        }}
      >
        <Text
          style={{
            ...TYPO.caption,
            color: "#74C0FC",
          }}
        >
          {t("createInstance.choose.modpack_banner_tag")}
        </Text>
      </View>
    </View>
  );
}

/**
 * Step 0 of Create Instance (`选择创建方式` — Plan B):
 * - Strictly `rem` / `scaled` / `pxBorder` / `logicalViewport`-driven across `uiScale` (`0.75..=2.0`);
 * - Centered `maxWidth: rem(102)` OreUI stage optically lifted slightly upward;
 * - Top 2 equal-width Hero Cards (`自定义实例` with live MC key-art cover & loader SVG chips,
 *   `浏览整合包` with procedural sapphire voxel mosaic & category SVG chips), stacking vertically
 *   only when logical viewport width drops below `720pt` (e.g. `200%` scale on 1280px);
 * - Bottom compact full-width `从外部导入实例` bar with explicit `即将推出` status tag;
 * - Full 2D keyboard/gamepad focus topology (default focus on `自定义实例`).
 */
export function ChooseSourceStep(props: ChooseSourceStepProps) {
  const customFocused = signal(false);
  const modpackFocused = signal(false);
  const importFocused = signal(false);

  const customFocus = useFocusable(props.scopeId, "create_instance.source.custom", {
    autoFocus: true,
    onActivate: props.onSelectCustom,
    onFocusChange: (next) => customFocused.set(next),
  });
  const modpackFocus = useFocusable(props.scopeId, "create_instance.source.modpack", {
    onActivate: props.onSelectModpack,
    onFocusChange: (next) => modpackFocused.set(next),
  });
  const importFocus = useFocusable(props.scopeId, "create_instance.source.import", {
    onActivate: props.onSelectImport,
    onFocusChange: (next) => importFocused.set(next),
  });

  const isNavMode = () =>
    effectiveInputMode() === "keyboard" || effectiveInputMode() === "gamepad";

  // Evaluate layout ergonomics strictly in rem-normalized logical viewport coordinates
  // so 75%..200% uiScale and high-res monitors maintain identical optical proportions.
  const logical = () => logicalViewport();
  const stackCards = () => logical().width < 720;
  const useScrollFallback = () =>
    stackCards() || logical().height < 680 || props.selectedSource() === "import";
  const coverHeight = () => rem(logical().height < 720 ? 14.4 : 16.8);
  const border = () => pxBorder(2);

  const renderStageBody = () => (
    <View
      style={{
        width: "100%",
        maxWidth: rem(102),
        flexDirection: "column",
        gap: rem(1.8),
      }}
    >
      {/* Top Row: Two Equal-Width Hero Cards (stacks cleanly on narrow logical viewports) */}
      <View
        style={{
          width: "100%",
          flexDirection: stackCards() ? "column" : "row",
          alignItems: "stretch",
          gap: rem(2.0),
        }}
      >
        {/* Card 1: Custom Instance */}
        <BaseButton
          {...customFocus}
          class="cursor-pointer bg-[#313233] hover:bg-[#38393B] active:bg-[#262729]"
          accessibilityLabel={t("createInstance.choose.custom_title")}
          onPress={props.onSelectCustom}
          style={{
            flex: stackCards() ? undefined : 1,
            width: stackCards() ? "100%" : undefined,
            minWidth: 0,
            flexDirection: "column",
            borderWidth: border(),
            borderColor:
              customFocused() && isNavMode() ? "#FFFFFF" : "#1E1E1F",
          }}
        >
          {/* Hero Cover Banner */}
          <View
            style={{
              position: "relative",
              width: "100%",
              height: coverHeight(),
              borderBottomWidth: border(),
              borderColor: "#1E1E1F",
              overflow: "hidden",
              backgroundColor: "#15283B",
            }}
          >
            <VersionCoverArt
              groupId={props.latestGroupId}
              artworkSrc={props.latestArtworkSrc}
              height={coverHeight()}
            />
            <View
              style={{
                position: "absolute",
                left: 0,
                right: 0,
                bottom: 0,
                height: rem(5.4),
                backgroundColor: "rgba(18, 20, 23, 0.42)",
                pointerEvents: "none",
              }}
            />
            <View
              style={{
                position: "absolute",
                top: scaled(12),
                right: scaled(12),
                backgroundColor: "#3C8527",
                borderWidth: border(),
                borderColor: "#1E1E1F",
                paddingHorizontal: scaled(10),
                paddingVertical: scaled(2),
                pointerEvents: "none",
              }}
            >
              <Text
                style={{
                  ...TYPO.caption,
                  color: "#FFFFFF",
                }}
              >
                {t("createInstance.choose.recommended_tag")}
              </Text>
            </View>
            <View
              style={{
                position: "absolute",
                left: scaled(12),
                bottom: scaled(12),
                backgroundColor: "rgba(20, 21, 24, 0.88)",
                borderWidth: border(),
                borderColor: "#1E1E1F",
                paddingHorizontal: scaled(10),
                paddingVertical: scaled(2),
                pointerEvents: "none",
              }}
            >
              <Text
                style={{
                  ...TYPO.caption,
                  color: "#FFFFFF",
                }}
              >
                {t("createInstance.choose.latest_release_tag", {
                  version: props.latestRelease(),
                })}
              </Text>
            </View>
          </View>

          {/* Card Body + Footer CTA */}
          <View
            style={{
              flex: 1,
              width: "100%",
              padding: rem(2.0),
              flexDirection: "column",
              justifyContent: "space-between",
              gap: rem(1.8),
            }}
          >
            <View
              style={{
                width: "100%",
                flexDirection: "column",
                gap: rem(1.2),
              }}
            >
              <View
                style={{
                  width: "100%",
                  flexDirection: "column",
                  gap: rem(0.4),
                }}
              >
                <Text style={TYPO.header5}>
                  {t("createInstance.choose.custom_title")}
                </Text>
                <Text style={TYPO.meta}>
                  {t("createInstance.choose.custom_desc")}
                </Text>
              </View>
              <View
                style={{
                  width: "100%",
                  flexDirection: "row",
                  flexWrap: "wrap",
                  gap: scaled(6),
                }}
              >
                {LOADER_CHIPS.map((chip) => (
                  <PixelChip
                    label={chip.label}
                    icon={chip.icon}
                    color={chip.color}
                  />
                ))}
              </View>
            </View>

            <CardActionStrip
              variant="primary"
              icon="sliders"
              label={t("createInstance.choose.custom_cta")}
            />
          </View>
        </BaseButton>

        {/* Card 2: Modpack Browser */}
        <BaseButton
          {...modpackFocus}
          class="cursor-pointer bg-[#313233] hover:bg-[#38393B] active:bg-[#262729]"
          accessibilityLabel={t("createInstance.choose.modpack_title")}
          onPress={props.onSelectModpack}
          style={{
            flex: stackCards() ? undefined : 1,
            width: stackCards() ? "100%" : undefined,
            minWidth: 0,
            flexDirection: "column",
            borderWidth: border(),
            borderColor:
              modpackFocused() && isNavMode() ? "#FFFFFF" : "#1E1E1F",
          }}
        >
          {/* Hero Cover Banner */}
          <View
            style={{
              width: "100%",
              height: coverHeight(),
              borderBottomWidth: border(),
              borderColor: "#1E1E1F",
              overflow: "hidden",
            }}
          >
            <ModpackMosaicBanner height={coverHeight} />
          </View>

          {/* Card Body + Footer CTA */}
          <View
            style={{
              flex: 1,
              width: "100%",
              padding: rem(2.0),
              flexDirection: "column",
              justifyContent: "space-between",
              gap: rem(1.8),
            }}
          >
            <View
              style={{
                width: "100%",
                flexDirection: "column",
                gap: rem(1.2),
              }}
            >
              <View
                style={{
                  width: "100%",
                  flexDirection: "column",
                  gap: rem(0.4),
                }}
              >
                <Text style={TYPO.header5}>
                  {t("createInstance.choose.modpack_title")}
                </Text>
                <Text style={TYPO.meta}>
                  {t("createInstance.choose.modpack_desc")}
                </Text>
              </View>
              <View
                style={{
                  width: "100%",
                  flexDirection: "row",
                  flexWrap: "wrap",
                  gap: scaled(6),
                }}
              >
                {MODPACK_CHIPS.map((chip) => (
                  <PixelChip
                    label={chip.label}
                    icon={chip.icon}
                    color={chip.color}
                  />
                ))}
              </View>
            </View>

            <CardActionStrip
              variant="secondary"
              icon="search"
              label={t("createInstance.choose.modpack_cta")}
            />
          </View>
        </BaseButton>
      </View>

      {/* Bottom Compact Secondary Bar: External Import */}
      <BaseButton
        {...importFocus}
        class="cursor-pointer bg-[#2B2C2E] hover:bg-[#343537] active:bg-[#242526]"
        accessibilityLabel={t("createInstance.choose.import_title")}
        onPress={props.onSelectImport}
        style={{
          width: "100%",
          paddingHorizontal: rem(2.0),
          paddingVertical: rem(1.6),
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: rem(1.6),
          borderWidth: border(),
          borderColor:
            importFocused() && isNavMode() ? "#FFFFFF" : "#1E1E1F",
        }}
      >
        <View
          style={{
            flex: 1,
            minWidth: 0,
            flexDirection: "row",
            alignItems: "center",
            gap: rem(1.6),
          }}
        >
          <View
            style={{
              width: rem(4.6),
              height: rem(4.6),
              flexShrink: 0,
              backgroundColor: "#3A2D1C",
              borderWidth: border(),
              borderColor: "#8F672D",
              alignItems: "center",
              justifyContent: "center",
            }}
          >
            <OreIcon name="box-import" size={scaled(22)} color="#F5C056" />
          </View>
          <View
            style={{
              flex: 1,
              minWidth: 0,
              flexDirection: "column",
              gap: rem(0.2),
            }}
          >
            <Text style={TYPO.bodyActive}>
              {t("createInstance.choose.import_title")}
            </Text>
            <Text class="truncate" style={TYPO.meta}>
              {t("createInstance.choose.import_desc")}
            </Text>
          </View>
        </View>

        <View
          style={{
            flexShrink: 0,
            paddingHorizontal: rem(1.2),
            paddingVertical: rem(0.6),
            backgroundColor: "#3C8527",
            borderWidth: border(),
            borderColor: "#1E1E1F",
          }}
        >
          <Text style={{ ...TYPO.meta, color: "#FFFFFF" }}>
            {t("createInstance.choose.import_cta")}
          </Text>
        </View>
      </BaseButton>
    </View>
  );

  return (
    <View class="flex-1 min-h-0 w-full">
      {useScrollFallback() ? (
        <ScrollArea accessibilityLabel={t("createInstance.choose.scroll_a11y")}>
          <View
            style={{
              width: "100%",
              alignItems: "center",
              paddingHorizontal: rem(1.6),
              paddingTop: rem(1.6),
              paddingBottom: rem(3.2),
            }}
          >
            {renderStageBody()}
          </View>
        </ScrollArea>
      ) : (
        <View
          style={{
            flex: 1,
            width: "100%",
            alignItems: "center",
            justifyContent: "center",
            paddingHorizontal: rem(1.6),
            paddingTop: rem(1.2),
            paddingBottom: rem(logical().height < 720 ? 2.4 : 6.4),
          }}
        >
          {renderStageBody()}
        </View>
      )}
    </View>
  );
}
