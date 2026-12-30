import { Image, Text, View, signal } from "nsh";
import { Button, Tag } from "nsh-oreui";
import type { MarketProjectSummaryDto } from "ore/launcher";
import { OreIcon, type OreIconName } from "../../components/OreIcon";
import { effectiveInputMode, useFocusable } from "../../focus";
import { t } from "../../i18n";
import { TYPO } from "../../layout/typography";
import {
  categoryIconName,
  formatLocalizedCount,
  formatRelativeTimeZh,
  localizeCategoryLabel,
} from "./marketplaceData";

function environmentBadgeMeta(env: string): {
  icon: OreIconName;
  label: string;
} {
  switch (env) {
    case "server":
      return { icon: "server", label: t("market.env.server") };
    case "both":
      return { icon: "globe", label: t("market.env.both") };
    case "client":
    default:
      return { icon: "monitor", label: t("market.env.client") };
  }
}

function MarketRowQuickInstallButton(props: {
  scopeId: string;
  focusId: string;
  title: string;
  isInstalling: boolean;
  onPress: () => void;
}) {
  const btnFocus = useFocusable(props.scopeId, props.focusId, {
    isDisabled: () => props.isInstalling,
    onActivate: props.onPress,
  });

  return (
    <Button
      {...btnFocus}
      variant="primary"
      size="sm"
      fullWidth={true}
      isLoading={props.isInstalling}
      accessibilityLabel={t("market.row.quick_install_a11y", {
        title: props.title,
      })}
      prefix={<OreIcon name="download" size={14} color="#FFFFFF" />}
      onPress={props.onPress}
    >
      {t("market.row.download")}
    </Button>
  );
}

/**
 * Horizontal Mod Marketplace List Row aligned on the 2px OreUI pixel grid:
 * - Left column: compact unified `2px` `#1E1E1F`-bordered frame fusing the square project icon
 *   (`72×72` inner at 1×) directly onto a shared-seam `#D6C285` loader icon strip underneath
 *   (all loader icons grouped in one shared border with zero gaps to save vertical/horizontal space);
 * - Right column: top block (Title + Author + Environment badge + 1-line summary) & bottom strip
 *   (`24px` category tags + stats) flush-aligned with the left fused frame.
 * - Full native NSH focus & 2D spatial navigation with flush `2px` `#FFFFFF` focus ring
 *   strictly visible in keyboard/gamepad modality (zero virtual highlight in pointer mode).
 */
export function MarketListRow(props: {
  scopeId: string;
  focusId: string;
  autoFocus?: boolean;
  item: MarketProjectSummaryDto;
  scale: number;
  locale: string;
  compact?: boolean;
  isInstalled?: boolean;
  isInstalling?: boolean;
  onPress: () => void;
  onQuickInstall?: () => void;
  onFocusChange?: (focused: boolean) => void;
}) {
  const { item, scale } = props;
  const compact = props.compact === true;
  const isInstalled = props.isInstalled === true;
  const isInstalling = props.isInstalling === true;
  const unit = Math.max(2, Math.round(2 * scale));
  const tagHeight = compact ? unit * 10 : unit * 12; // 20px compact / 24px desktop at 1.0x
  const iconInnerSize = compact ? unit * 24 : unit * 36; // 48px compact / 72px desktop at 1.0x
  const frameWidth = iconInnerSize + unit * 2; // 52px compact / 76px desktop outer
  const loaderBarInnerHeight = compact ? unit * 8 : unit * 10; // 16px compact / 20px desktop
  const loaderSvgSize = compact ? unit * 5 : unit * 7; // 10px compact / 14px desktop
  const env = environmentBadgeMeta(item.environment);
  const visibleLoaders = item.loaders
    .filter(
      (l) =>
        l === "fabric" || l === "neoforge" || l === "forge" || l === "quilt",
    )
    .slice(0, 4);
  const loaderGap = compact
    ? unit
    : visibleLoaders.length >= 4
      ? unit * 2
      : unit * 3;
  const leftFrameHeight =
    visibleLoaders.length > 0
      ? iconInnerSize + loaderBarInnerHeight + unit * 3
      : frameWidth;
  const visibleCategories = item.categories.slice(0, compact ? 2 : 4);

  const rowFocused = signal(false);
  const rowFocus = useFocusable(props.scopeId, props.focusId, {
    autoFocus: props.autoFocus,
    onActivate: props.onPress,
    onFocusChange: (focused) => {
      rowFocused.set(focused);
      props.onFocusChange?.(focused);
    },
  });
  const showFocusRing = () =>
    rowFocused() &&
    (effectiveInputMode() === "keyboard" || effectiveInputMode() === "gamepad");

  return (
    <View
      style={{
        width: "100%",
        flexDirection: "row",
        alignItems: "stretch",
      }}
    >
      {/* Main focusable project card: `ref` & `focusable` live on the outer `2px` focus-ring
          shell itself so `measure()` and `reveal()` always include the full top/bottom white ring. */}
      <View
        {...rowFocus}
        focusable={true}
        accessibilityLabel={t("market.row.inspect_a11y", { title: item.title })}
        onPress={props.onPress}
        style={{
          flex: 1,
          minWidth: 0,
          borderWidth: 2,
          borderColor: showFocusRing() ? "#FFFFFF" : "transparent",
          flexDirection: "row",
          alignItems: "stretch",
        }}
      >
        <View
          style={{
            flex: 1,
            minWidth: 0,
            backgroundColor: showFocusRing() ? "#525356" : "#48494A",
            borderWidth: 2,
            borderColor: isInstalled ? "#3C8527" : "#1E1E1F",
            paddingHorizontal: compact ? unit * 5 : unit * 6,
            paddingVertical: compact ? unit * 4 : unit * 5,
            flexDirection: "row",
            alignItems: "stretch",
            gap: compact ? unit * 5 : unit * 6,
          }}
          hoverStyle={{
            backgroundColor: "#58585A",
          }}
          activeStyle={{
            backgroundColor: "#3D3E40",
          }}
        >
      {/* Left column: fused square icon + shared-border loader bar in one unified `#1E1E1F` frame */}
      <View
        style={{
          width: frameWidth,
          flexShrink: 0,
          flexDirection: "column",
          justifyContent: "center",
        }}
      >
        <View
          accessibilityLabel={t("market.row.icon_loader_a11y", {
            title: item.title,
          })}
          style={{
            width: frameWidth,
            borderWidth: unit,
            borderColor: "#1E1E1F",
            backgroundColor: "#2B2C2E",
            flexDirection: "column",
            overflow: "hidden",
          }}
        >
          <View
            style={{
              width: iconInnerSize,
              height: iconInnerSize,
              backgroundColor: "#2B2C2E",
              alignItems: "center",
              justifyContent: "center",
              overflow: "hidden",
              flexShrink: 0,
            }}
          >
            {item.iconUrl ? (
              <Image
                src={item.iconUrl}
                fadeDuration={120}
                accessibilityLabel={t("market.row.icon_a11y", {
                  title: item.title,
                })}
                style={{
                  width: "100%",
                  height: "100%",
                  objectFit: "cover",
                }}
              />
            ) : (
              <OreIcon
                name="package"
                size={Math.round(iconInnerSize * 0.44)}
                color="#8C8D90"
              />
            )}
          </View>

          {visibleLoaders.length > 0 ? (
            <View
              accessibilityLabel={t("market.row.loader_bar_a11y", {
                title: item.title,
              })}
              style={{
                width: "100%",
                height: loaderBarInnerHeight + unit,
                borderTopWidth: unit,
                borderColor: "#1E1E1F",
                backgroundColor: "#D6C285",
                flexDirection: "row",
                alignItems: "center",
                justifyContent: "center",
                gap: loaderGap,
                flexWrap: "nowrap",
              }}
            >
              {visibleLoaders.map((loader) => (
                <OreIcon
                  name={loader as OreIconName}
                  size={loaderSvgSize}
                  color="#1E1E1F"
                />
              ))}
            </View>
          ) : null}
        </View>
      </View>

      {/* Right column: top header + summary & bottom category/stats strip aligned with left frame */}
      <View
        style={{
          flex: 1,
          minWidth: 0,
          minHeight: leftFrameHeight,
          flexDirection: "column",
          justifyContent: "space-between",
          gap: compact ? unit * 2 : unit * 3,
        }}
      >
        <View
          style={{
            flexDirection: "column",
            gap: compact ? unit : unit * 2,
            width: "100%",
          }}
        >
          {/* Row 1: Title + Installed Tag + SVG Author | Environment Badge */}
          <View class="flex-row items-center justify-between gap-2 w-full">
            <View
              class={
                compact
                  ? "flex-row items-center gap-2 flex-1 min-w-0"
                  : "flex-row items-center gap-3 flex-1 min-w-0"
              }
            >
              <Text
                class="truncate"
                style={
                  compact
                    ? {
                        fontSize: Math.round(15 * scale),
                        lineHeight: Math.round(19 * scale),
                        fontWeight: "400",
                        color: "#FFFFFF",
                      }
                    : TYPO.header5
                }
              >
                {item.title}
              </Text>
              {isInstalled ? (
                <Tag tone="primary" label={t("market.row.installed")} />
              ) : null}
              {item.author ? (
                <View class="flex-row items-center gap-1 shrink-0">
                  <OreIcon
                    name="user"
                    size={compact ? 12 : 14}
                    color="#B1B2B5"
                  />
                  <Text
                    class="truncate"
                    style={
                      compact
                        ? {
                            fontSize: Math.round(12 * scale),
                            lineHeight: Math.round(16 * scale),
                            fontWeight: "400",
                            color: "#B1B2B5",
                          }
                        : TYPO.meta
                    }
                  >
                    {item.author}
                  </Text>
                </View>
              ) : null}
            </View>

            <View
              style={{
                height: compact ? unit * 10 : unit * 14,
                backgroundColor: "#2B2C2E",
                borderWidth: 2,
                borderColor: "#1E1E1F",
                paddingHorizontal: compact ? unit * 4 : unit * 5,
                flexDirection: "row",
                alignItems: "center",
                justifyContent: "center",
                gap: compact ? unit * 2 : unit * 3,
                flexShrink: 0,
              }}
            >
              <OreIcon
                name={env.icon}
                size={compact ? unit * 5 : unit * 7}
                color="#FFFFFF"
              />
              <Text
                style={{
                  fontSize: Math.round((compact ? 11 : 12) * scale),
                  lineHeight: compact ? unit * 7 : unit * 8,
                  fontWeight: "400",
                  color: "#FFFFFF",
                }}
              >
                {env.label}
              </Text>
            </View>
          </View>

          {/* Row 2: 1-line summary */}
          <Text
            class="truncate"
            style={
              compact
                ? {
                    fontSize: Math.round(12 * scale),
                    lineHeight: Math.round(16 * scale),
                    fontWeight: "400",
                    color: "#D0D1D4",
                  }
                : TYPO.bodyDimmer
            }
          >
            {item.description}
          </Text>
        </View>

        {/* Row 3: Category Badges & Localized Stats — exact `tagHeight` height */}
        <View
          style={{
            height: tagHeight,
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            gap: compact ? 8 : 12,
            width: "100%",
          }}
        >
          <View class="flex-row items-center gap-1.5 flex-1 min-w-0">
            {visibleCategories.map((cat) => (
              <View
                style={{
                  height: tagHeight,
                  backgroundColor: "#5B76A8",
                  borderWidth: 2,
                  borderColor: "#1E1E1F",
                  paddingHorizontal: compact ? unit * 3 : unit * 4,
                  flexDirection: "row",
                  alignItems: "center",
                  justifyContent: "center",
                  gap: unit * 2,
                  flexShrink: 0,
                }}
              >
                <OreIcon
                  name={categoryIconName(cat)}
                  size={compact ? unit * 5 : unit * 6}
                  color="#FFFFFF"
                />
                <Text
                  style={{
                    fontSize: Math.round((compact ? 11 : 12) * scale),
                    lineHeight: compact ? unit * 7 : unit * 8,
                    fontWeight: "400",
                    color: "#FFFFFF",
                  }}
                >
                  {localizeCategoryLabel(cat, undefined, props.locale)}
                </Text>
              </View>
            ))}
          </View>

          <View
            class={
              compact
                ? "flex-row items-center gap-3 shrink-0"
                : "flex-row items-center gap-4 shrink-0"
            }
          >
            <View class="flex-row items-center gap-1">
              <OreIcon
                name="download"
                size={compact ? 12 : 14}
                color="#D0D1D4"
              />
              <Text
                style={
                  compact
                    ? {
                        fontSize: Math.round(12 * scale),
                        lineHeight: Math.round(16 * scale),
                        fontWeight: "400",
                        color: "#D0D1D4",
                      }
                    : TYPO.meta
                }
              >
                {formatLocalizedCount(item.downloads, props.locale)}
              </Text>
            </View>
            {!compact ? (
              <View class="flex-row items-center gap-1.5">
                <OreIcon name="heart" size={14} color="#D0D1D4" />
                <Text style={TYPO.meta}>
                  {formatLocalizedCount(item.follows, props.locale)}
                </Text>
              </View>
            ) : null}
            <View class="flex-row items-center gap-1">
              <OreIcon
                name="clock"
                size={compact ? 12 : 14}
                color="#D0D1D4"
              />
              <Text
                style={
                  compact
                    ? {
                        fontSize: Math.round(12 * scale),
                        lineHeight: Math.round(16 * scale),
                        fontWeight: "400",
                        color: "#D0D1D4",
                      }
                    : TYPO.meta
                }
              >
                {formatRelativeTimeZh(item.dateModified)}
              </Text>
            </View>
          </View>
        </View>
      </View>
      </View>
      </View>

      {/* Non-nested direct-install column shown only in instance-scoped add mode */}
      {props.onQuickInstall ? (
        <View
          style={{
            width: compact ? unit * 48 : unit * 62,
            flexShrink: 0,
            marginVertical: 2,
            marginLeft: -2,
            backgroundColor: "#48494A",
            borderWidth: 2,
            borderColor: isInstalled ? "#3C8527" : "#1E1E1F",
            paddingHorizontal: compact ? unit * 4 : unit * 6,
            alignItems: "center",
            justifyContent: "center",
          }}
        >
          {isInstalled ? (
            <View
              style={{
                width: "100%",
                height: unit * 14,
                paddingHorizontal: unit * 4,
                backgroundColor: "#1E4623",
                borderWidth: 2,
                borderColor: "#3C8527",
                flexDirection: "row",
                alignItems: "center",
                justifyContent: "center",
                gap: unit * 3,
              }}
            >
              <OreIcon name="badge-check" size={unit * 7} color="#7EE05A" />
              <Text
                style={{
                  fontSize: Math.round(12 * scale),
                  lineHeight: unit * 8,
                  fontWeight: "400",
                  color: "#7EE05A",
                }}
              >
                {t("market.row.installed")}
              </Text>
            </View>
          ) : (
            <MarketRowQuickInstallButton
              scopeId={props.scopeId}
              focusId={`${props.focusId}.quick_install`}
              title={item.title}
              isInstalling={isInstalling}
              onPress={props.onQuickInstall}
            />
          )}
        </View>
      ) : null}
    </View>
  );
}
