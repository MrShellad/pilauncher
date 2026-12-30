import { View } from "nsh";
import { Skeleton } from "nsh-oreui";
import { t } from "../../i18n";

const SKELETON_TITLE_WIDTHS: readonly number[] = [184, 224, 156, 204, 172];
const SKELETON_TAG_WIDTHS: readonly [number, number][] = [
  [76, 84],
  [84, 72],
  [68, 92],
  [80, 76],
  [72, 84],
];

/**
 * Pixel-aligned OreUI loading skeleton matching `MarketListRow`'s fused 2-column
 * geometry (unified `76×98` bordered icon + shared-seam loader bar, title + author + env badge,
 * 1-line summary, category pills + stats) for zero layout shift when live rows arrive.
 *
 * Built directly on `nsh-oreui` `<Skeleton>` (GPU/UI-thread 4-step pixel pulse,
 * auto-static under `reducedMotion`, logical 1.0× sizes scaled automatically by `ui_scale`).
 */
export function MarketListSkeleton(props: {
  count?: number;
  scale: number;
  compact?: boolean;
  showQuickInstall?: boolean;
}) {
  const compact = props.compact === true;
  const count = Math.max(1, Math.min(8, props.count ?? 5));
  const unit = Math.max(2, Math.round(2 * props.scale));
  const tagHeight = compact ? unit * 10 : unit * 12; // 20px compact / 24px desktop
  const iconInnerSize = compact ? unit * 24 : unit * 36; // 48px compact / 72px desktop
  const frameWidth = iconInnerSize + unit * 2; // 52px compact / 76px desktop
  const loaderBarInnerHeight = compact ? unit * 8 : unit * 10; // 16px compact / 20px desktop
  const leftFrameHeight = iconInnerSize + loaderBarInnerHeight + unit * 3; // 70px compact / 98px desktop

  return (
    <View
      accessibilityLabel={t("market.skeleton.list_a11y")}
      style={{
        width: "100%",
        flexDirection: "column",
        gap: compact ? Math.round(6 * props.scale) : Math.round(10 * props.scale),
      }}
    >
      {Array.from({ length: count }).map((_, idx) => {
        const titleW = SKELETON_TITLE_WIDTHS[idx % SKELETON_TITLE_WIDTHS.length]!;
        const [tagA, tagB] = SKELETON_TAG_WIDTHS[idx % SKELETON_TAG_WIDTHS.length]!;
        return (
          <View
            style={{
              width: "100%",
              flexDirection: "row",
              alignItems: "stretch",
            }}
          >
            {/* Matches MarketListRow's outer 2px transparent focus-ring shell */}
            <View
              style={{
                flex: 1,
                minWidth: 0,
                borderWidth: 2,
                borderColor: "transparent",
                flexDirection: "row",
                alignItems: "stretch",
              }}
            >
              <View
                style={{
                  flex: 1,
                  minWidth: 0,
                  backgroundColor: "#48494A",
                  borderWidth: 2,
                  borderColor: "#1E1E1F",
                  paddingHorizontal: compact ? unit * 5 : unit * 6,
                  paddingVertical: compact ? unit * 4 : unit * 5,
                  flexDirection: "row",
                  alignItems: "stretch",
                  gap: compact ? unit * 5 : unit * 6,
                }}
              >
                {/* Left column: fused square icon + shared-seam loader bar */}
                <View
                  style={{
                    width: frameWidth,
                    flexShrink: 0,
                    flexDirection: "column",
                    justifyContent: "center",
                  }}
                >
                  <View
                    style={{
                      width: frameWidth,
                      borderWidth: unit,
                      borderColor: "#1E1E1F",
                      backgroundColor: "#2B2C2E",
                      flexDirection: "column",
                      overflow: "hidden",
                    }}
                  >
                    <Skeleton
                      variant="rect"
                      height={iconInnerSize / props.scale}
                      bordered={false}
                      accessibilityLabel={t("market.skeleton.icon_a11y")}
                    />
                    <View
                      style={{
                        width: "100%",
                        height: loaderBarInnerHeight + unit,
                        borderTopWidth: unit,
                        borderColor: "#1E1E1F",
                      }}
                    >
                      <Skeleton
                        variant="rect"
                        height={loaderBarInnerHeight / props.scale}
                        bordered={false}
                      />
                    </View>
                  </View>
                </View>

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
                      <View class="flex-row items-center justify-between gap-2 w-full">
                        <View class="flex-row items-center gap-2 flex-1 min-w-0">
                          <Skeleton
                            variant="rect"
                            width={compact ? Math.round(titleW * 0.78) : titleW}
                            height={compact ? 18 : 22}
                          />
                          <Skeleton
                            variant="rect"
                            width={compact ? 60 : 76}
                            height={compact ? 14 : 16}
                          />
                        </View>
                        <Skeleton
                          variant="rect"
                          width={compact ? 60 : 78}
                          height={compact ? 20 : 28}
                        />
                      </View>

                      <Skeleton variant="text" lines={1} height={compact ? 14 : 18} />
                    </View>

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
                        <Skeleton
                          variant="rect"
                          width={compact ? Math.round(tagA * 0.8) : tagA}
                          height={compact ? 20 : 24}
                        />
                        <Skeleton
                          variant="rect"
                          width={compact ? Math.round(tagB * 0.8) : tagB}
                          height={compact ? 20 : 24}
                        />
                      </View>
                      <Skeleton
                        variant="rect"
                        width={compact ? 104 : 156}
                        height={compact ? 14 : 16}
                      />
                    </View>
                  </View>
              </View>
            </View>

            {props.showQuickInstall ? (
              <View
                style={{
                  width: compact ? unit * 48 : unit * 62,
                  flexShrink: 0,
                  marginVertical: 2,
                  marginLeft: -2,
                  backgroundColor: "#48494A",
                  borderWidth: 2,
                  borderColor: "#1E1E1F",
                  paddingHorizontal: compact ? unit * 4 : unit * 6,
                  alignItems: "center",
                  justifyContent: "center",
                }}
              >
                <Skeleton variant="rect" height={compact ? 32 : 36} />
              </View>
            ) : null}
          </View>
        );
      })}
    </View>
  );
}
