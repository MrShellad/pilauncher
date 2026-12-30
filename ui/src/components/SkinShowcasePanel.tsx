import { gpuView, PanResponder, View, signal } from "nsh";
import { Button } from "nsh-oreui";
import { accountsBridge, type AccountSkinAssetDto } from "../bridge";
import { useFocusable } from "../focus";
import { t } from "../i18n";
import { scaled } from "../layout/uiScale";
import { safeViewportSize } from "../layout/windowChrome";

export type SkinPoseId = "idle" | "walk" | "wave";

/**
 * Hardware-accelerated 3D Minecraft character renderer registered in `ore-nsh-bridge`
 * as `"ore.skin3d"` (transparent clear color, 4× MSAA, second-layer overlay, and Mojang cape).
 */
export const Skin3DCanvas = gpuView<{
  yaw: number;
  pitch: number;
  slim: boolean;
  autoRotate: boolean;
  animate: boolean;
  showOverlay: boolean;
  showCape: boolean;
  pose: SkinPoseId;
  skinPath: string | null;
  capePath: string | null;
}>("ore.skin3d", {
  props: [
    "yaw",
    "pitch",
    "slim",
    "autoRotate",
    "animate",
    "showOverlay",
    "showCape",
    "pose",
    "skinPath",
    "capePath",
  ],
});

const skinAssetCache = signal<Record<string, AccountSkinAssetDto>>({});
const requestedSkinKeys = new Set<string>();

/**
 * Directly updates the shared Home + Wardrobe skin/cape cache (e.g., after Wardrobe loads
 * or saves cosmetics) so returning to HomePage renders the new skin/cape on frame 0.
 */
export function primeSkinAssetCache(
  mcUuid: string | null | undefined,
  asset: AccountSkinAssetDto,
): void {
  const normalized = mcUuid?.trim();
  if (!normalized) return;
  skinAssetCache.set({ ...skinAssetCache(), [normalized]: asset });
}

/**
 * Clears cached skin/cape paths after saving changes in the Wardrobe subpage so HomePage
 * immediately picks up the newly equipped skin, arm model, and cape.
 */
export function invalidateSkinAssetCache(mcUuid?: string | null): void {
  const normalized = mcUuid?.trim();
  if (!normalized) {
    requestedSkinKeys.clear();
    skinAssetCache.set({});
    return;
  }
  for (const key of Array.from(requestedSkinKeys)) {
    if (key.startsWith(`${normalized}|`)) {
      requestedSkinKeys.delete(key);
    }
  }
  const next = { ...skinAssetCache() };
  delete next[normalized];
  skinAssetCache.set(next);
}

function ensureSkinAsset(
  mcUuid: string | null | undefined,
  fallbackSkinUrl: string | null | undefined,
): void {
  const normalized = mcUuid?.trim();
  if (!normalized) return;
  const fallback = fallbackSkinUrl?.trim() || "";
  const requestKey = `${normalized}|${fallback}`;
  if (requestedSkinKeys.has(requestKey)) return;
  requestedSkinKeys.add(requestKey);

  void accountsBridge.skinAsset(normalized, fallback || null)
    .then((asset) => {
      skinAssetCache.set({ ...skinAssetCache(), [normalized]: asset });
    })
    .catch(() => {
      // Built-in Steve/Alex fallback remains active when offline or skin fetch fails.
    });
}

export function cachedSkinAsset(
  mcUuid: string | null | undefined,
): AccountSkinAssetDto | null {
  const normalized = mcUuid?.trim();
  if (!normalized) return null;
  return skinAssetCache()[normalized] ?? null;
}

interface SkinShowcasePanelProps {
  username: () => string;
  mcUuid?: () => string | null | undefined;
  fallbackSkinUrl?: () => string | null | undefined;
  compact: () => boolean;
  reducedMotion?: () => boolean;
  onOpenWardrobe: () => void;
}

/**
 * Bottom-right floating 3D Minecraft character showcase + standard-height "更衣室" button
 * (matching the clean Bedrock / PiLauncher reference layout). Supports direct pointer/touch
 * drag rotation on the 3D viewport and opens the dedicated two-column Wardrobe subpage.
 */
export function SkinShowcasePanel(props: SkinShowcasePanelProps) {
  const yaw = signal(-22);
  const pitch = signal(8);
  const autoRotate = signal(true);

  const resolvedAsset = (): AccountSkinAssetDto | null => {
    const uuid = props.mcUuid?.();
    const fallback = props.fallbackSkinUrl?.();
    ensureSkinAsset(uuid, fallback);
    return cachedSkinAsset(uuid);
  };

  let startYaw = -22;
  let startPitch = 8;
  const homePan = PanResponder.create({
    onStartShouldSetPanResponder: () => true,
    onMoveShouldSetPanResponder: (_e, g) => Math.abs(g.dx) > 2 || Math.abs(g.dy) > 2,
    onPanResponderGrant: () => {
      startYaw = yaw();
      startPitch = pitch();
      autoRotate.set(false);
    },
    onPanResponderMove: (_e, g) => {
      yaw.set(startYaw + g.dx * 0.75);
      pitch.set(Math.max(-40, Math.min(40, startPitch + g.dy * 0.45)));
    },
  });

  const wardrobeTriggerFocus = useFocusable("home", "home.wardrobe", {
    onActivate: () => props.onOpenWardrobe(),
  });

  const compactCanvasHeight = () => {
    const availH = safeViewportSize(true).contentHeight;
    return Math.round(Math.min(184, Math.max(124, availH * 0.54)));
  };
  const compactCanvasWidth = () =>
    Math.round((compactCanvasHeight() * 148) / 184);

  return (
    <View
      style={{
        width: props.compact() ? 164 : scaled(240),
        flexShrink: 0,
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "flex-end",
        // Keep drag-to-rotate clear of Android's right-edge system back gesture zone.
        paddingRight: props.compact() ? 8 : 0,
      }}
    >
      <View
        style={{
          flexDirection: "column",
          alignItems: "center",
          gap: props.compact() ? 6 : scaled(12),
        }}
      >
        <View
          {...homePan.panHandlers}
          accessibilityLabel={t("wardrobe.skin_preview_3d_a11y")}
          style={{
            width: props.compact() ? compactCanvasWidth() : scaled(216),
            height: props.compact() ? compactCanvasHeight() : scaled(296),
            alignItems: "center",
            justifyContent: "center",
            cursor: "grab",
          }}
        >
          {(() => {
            const asset = resolvedAsset();
            const reduced = Boolean(props.reducedMotion?.());
            return (
              <Skin3DCanvas
                yaw={yaw()}
                pitch={pitch()}
                slim={asset?.slim ?? false}
                autoRotate={autoRotate() && !reduced}
                animate={!reduced}
                showOverlay={true}
                showCape={true}
                pose="idle"
                skinPath={asset?.skinPath ?? null}
                capePath={asset?.capePath ?? null}
                style={{ width: "100%", height: "100%" }}
              />
            );
          })()}
        </View>

        <Button
          {...wardrobeTriggerFocus}
          variant="secondary"
          size={props.compact() ? "sm" : "md"}
          minWidth={props.compact() ? 104 : 140}
          onPress={props.onOpenWardrobe}
        >
          {t("wardrobe.open_button")}
        </Button>
      </View>
    </View>
  );
}
