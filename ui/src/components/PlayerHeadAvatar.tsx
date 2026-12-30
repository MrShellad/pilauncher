import { Canvas, Image, View, signal } from "nsh";
import { accountsBridge } from "../bridge";
import { t } from "../i18n";

const avatarUriCache = signal<Record<string, string>>({});
const requestedAvatarUuids = new Set<string>();

/**
 * Triggers asynchronous resolution and caching of a player's real Minecraft skin head PNG
 * via `accountsBridge.avatarUri(mcUuid)`. Safe to call repeatedly across HomePage and
 * AccountsDrawer; deduplicates requests and shares one reactive URI cache app-wide.
 */
export function ensurePlayerAvatar(mcUuid: string | null | undefined): void {
  const normalized = mcUuid?.trim();
  if (!normalized || requestedAvatarUuids.has(normalized)) return;
  requestedAvatarUuids.add(normalized);
  void accountsBridge.avatarUri(normalized)
    .then((uri) => {
      if (uri) {
        avatarUriCache.set({ ...avatarUriCache(), [normalized]: uri });
      }
    })
    .catch(() => {
      // Fallback pixel head remains visible when offline or skin is unavailable.
    });
}

/** Reactive lookup of a cached local `file://` real player head avatar URI. */
export function cachedPlayerAvatarUri(
  mcUuid: string | null | undefined,
): string | null {
  const normalized = mcUuid?.trim();
  if (!normalized) return null;
  return avatarUriCache()[normalized] ?? null;
}

/**
 * Crisp 8×8 Minecraft pixel head fallback (supports monochrome muted palette for offline friends,
 * matching Minecraft Bedrock 1.27 SocialDrawer offline avatars).
 */
export function PixelHeadAvatar(props: {
  name: string;
  size: number;
  monochrome?: boolean;
}) {
  const hash = (() => {
    let h = 0;
    for (let i = 0; i < props.name.length; i++) {
      h = (h * 31 + props.name.charCodeAt(i)) | 0;
    }
    return Math.abs(h);
  })();
  const isAlex = hash % 2 === 1;
  const skin = props.monochrome ? "#8C8D90" : isAlex ? "#E2B592" : "#C69672";
  const hair = props.monochrome ? "#3B3C3E" : isAlex ? "#C26D2E" : "#302014";
  const eye = props.monochrome ? "#242425" : isAlex ? "#4E8B3D" : "#453F94";
  const sclera = props.monochrome ? "#D0D1D4" : "#FFFFFF";
  const nose = props.monochrome ? "#727376" : "#A77456";
  const mouth = props.monochrome ? "#48494A" : isAlex ? "#B97D5B" : "#5C3D29";

  return (
    <Canvas
      style={{ width: props.size, height: props.size }}
      draw={(ctx, { width, height }) => {
        const px = width / 8;
        const py = height / 8;
        ctx.fillStyle = skin;
        ctx.fillRect(0, 0, width, height);
        ctx.fillStyle = hair;
        ctx.fillRect(0, 0, width, py * 2);
        ctx.fillRect(0, py * 2, px, py);
        ctx.fillRect(px * 7, py * 2, px, py);
        if (isAlex) {
          ctx.fillRect(0, py * 3, px, py);
        }
        ctx.fillStyle = sclera;
        ctx.fillRect(px * 1, py * 4, px, py);
        ctx.fillRect(px * 6, py * 4, px, py);
        ctx.fillStyle = eye;
        ctx.fillRect(px * 2, py * 4, px, py);
        ctx.fillRect(px * 5, py * 4, px, py);
        ctx.fillStyle = nose;
        ctx.fillRect(px * 3, py * 5, px * 2, py);
        ctx.fillStyle = mouth;
        ctx.fillRect(px * 2, py * 6, px * 4, py);
        if (!isAlex) {
          ctx.fillRect(px * 2, py * 7, px, py);
          ctx.fillRect(px * 5, py * 7, px, py);
        }
      }}
    />
  );
}

interface PlayerHeadAvatarProps {
  /** Reactive accessor or static Minecraft UUID used to resolve the real skin head PNG. */
  mcUuid: string | null | undefined | (() => string | null | undefined);
  /** Reactive accessor or static username used for alt text and deterministic fallback head. */
  name: string | (() => string);
  /** Outer framed square size in points (includes `borderWidth` on both sides). */
  size: number | (() => number);
  /** Sharp OreUI pixel frame thickness (defaults to `2`). */
  borderWidth?: number;
  monochrome?: boolean;
  accessibilityLabel?: string;
}

/**
 * Shared Minecraft Bedrock-framed player head avatar:
 * - Resolves and displays the player's real skin head PNG via `accountsBridge.avatarUri`.
 * - Falls back cleanly to `PixelHeadAvatar` while loading, offline, or unsigned.
 * - Accepts reactive accessors so it updates live even when mounted inside a `Button` `prefix` slot.
 */
export function PlayerHeadAvatar(props: PlayerHeadAvatarProps) {
  const resolveUuid = (): string | null | undefined =>
    typeof props.mcUuid === "function" ? props.mcUuid() : props.mcUuid;
  const resolveName = (): string =>
    typeof props.name === "function" ? props.name() : props.name;
  const resolveSize = (): number =>
    typeof props.size === "function" ? props.size() : props.size;
  const border = props.borderWidth ?? 2;

  return (
    <View
      accessibilityLabel={
        props.accessibilityLabel ??
        t("accounts.avatar_a11y", { name: resolveName() })
      }
      style={{
        width: resolveSize(),
        height: resolveSize(),
        borderWidth: border,
        borderColor: "#1E1E1F",
        backgroundColor: "#1E1E1F",
        alignItems: "center",
        justifyContent: "center",
        overflow: "hidden",
        flexShrink: 0,
      }}
    >
      {(() => {
        const uuid = resolveUuid();
        const playerName = resolveName();
        const innerSize = Math.max(8, resolveSize() - border * 2);
        ensurePlayerAvatar(uuid);
        const uri = cachedPlayerAvatarUri(uuid);
        if (uri) {
          return (
            <Image
              src={uri}
              style={{ width: innerSize, height: innerSize }}
              accessibilityLabel={t("accounts.head_portrait_a11y", {
                name: playerName,
              })}
            />
          );
        }
        return (
          <PixelHeadAvatar
            name={playerName}
            size={innerSize}
            monochrome={props.monochrome}
          />
        );
      })()}
    </View>
  );
}
