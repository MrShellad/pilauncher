import { View, windowSize } from "nsh";
import { isAvailable as isDesktopAvailable } from "nsh/desktop";
import { Button } from "nsh-oreui";

/**
 * Returns `true` on mobile landscape / short-height viewports (`height < 560pt`) where
 * vertically stacked `md` dialog footers would consume > 45% of screen height and crush
 * the dialog body. Desktop and Steam Deck (`1280×800`) always evaluate to `false`.
 */
export function isCompactLandscapeDialog(): boolean {
  return !isDesktopAvailable && windowSize().height < 560;
}

/**
 * Selects `"inline"` footer layout on mobile landscape and preserves Bedrock 1.27
 * `"stacked"` full-width gamepad buttons on Desktop / Steam Deck.
 */
export function adaptiveDialogFooterLayout(): "inline" | "stacked" {
  return isCompactLandscapeDialog() ? "inline" : "stacked";
}

/**
 * Expands dialog max-width on mobile landscape so 2–3 horizontal `sm` footer buttons
 * sit cleanly on a single row without wrapping or truncation (bounded by safe-area stage).
 */
export function adaptiveDialogMaxWidth(
  desktopMaxWidth: number,
  mobileMaxWidth = 680,
): number {
  return isCompactLandscapeDialog() ? mobileMaxWidth : desktopMaxWidth;
}

export interface AdaptiveDialogAction {
  focusProps?: Record<string, unknown>;
  variant: "primary" | "secondary" | "neutral" | "danger";
  label: string;
  isLoading?: boolean;
  isDisabled?: boolean;
  /** Relative horizontal flex weight when rendered inline on mobile landscape (default `1`). */
  mobileFlex?: number;
  /** Optional minimum width (in pt) on mobile landscape. */
  mobileMinWidth?: number;
  onPress: () => void;
}

/**
 * Shared Bedrock 1.27 adaptive dialog action bar:
 * - Desktop / Steam Deck: vertical `flex-col` stack of full-width `size="md"` buttons
 *   in caller order (`[Primary, Secondary, Neutral]`).
 * - Mobile Landscape (`< 560pt` height): single horizontal row of `size="sm"` buttons
 *   in reversed order (`[Neutral/Close, Secondary, Primary]`) so the primary CTA sits
 *   naturally under the right thumb and the body reclaims ~128pt of vertical room.
 */
export function AdaptiveDialogActions(props: {
  actions: () => AdaptiveDialogAction[];
}) {
  return (
    <View style={{ width: "100%", flexDirection: "column" }}>
      {isCompactLandscapeDialog() ? (
        <View
          style={{
            width: "100%",
            flexDirection: "row",
            alignItems: "center",
            gap: 8,
          }}
        >
          {[...props.actions()].reverse().map((action) => (
            <View
              style={{
                flex: action.mobileFlex ?? 1,
                minWidth: action.mobileMinWidth ?? 0,
              }}
            >
              <Button
                {...(action.focusProps ?? {})}
                variant={action.variant}
                size="sm"
                fullWidth={true}
                isLoading={action.isLoading}
                isDisabled={action.isDisabled}
                onPress={action.onPress}
              >
                {action.label}
              </Button>
            </View>
          ))}
        </View>
      ) : (
        <View class="flex-col gap-2 w-full">
          {props.actions().map((action) => (
            <Button
              {...(action.focusProps ?? {})}
              variant={action.variant}
              size="md"
              fullWidth={true}
              isLoading={action.isLoading}
              isDisabled={action.isDisabled}
              onPress={action.onPress}
            >
              {action.label}
            </Button>
          ))}
        </View>
      )}
    </View>
  );
}
