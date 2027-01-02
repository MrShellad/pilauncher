import { Image, Text, View } from "nsh";
import { DetailedCard, Tag } from "nsh-oreui";
import {
  accountsBridge,
  type AccountDto,
  type WardrobeCapeDto,
  type WardrobeSkinDto,
  type WardrobeSnapshotDto,
} from "../../bridge";
import { OreIcon } from "../../components/OreIcon";
import { PixelHeadAvatar } from "../../components/PlayerHeadAvatar";
import { cachedSkinAsset, primeSkinAssetCache } from "../../components/SkinShowcasePanel";
import { useFocusable } from "../../focus";
import { resolveLocalizedText, t, type LocalizedTextLike } from "../../i18n";
import { uiThemePalette } from "../../layout/themePalette";
import { TYPO } from "../../layout/typography";
import { pxBorder, scaled } from "../../layout/uiScale";


export function skinDisplayName(skin: WardrobeSkinDto): string {
  const ext = skin as WardrobeSkinDto & { nameI18n?: LocalizedTextLike | null };
  return resolveLocalizedText(ext.nameI18n, skin.name);
}

export function capeDisplayName(cape: WardrobeCapeDto): string {
  const ext = cape as WardrobeCapeDto & { nameI18n?: LocalizedTextLike | null };
  return resolveLocalizedText(ext.nameI18n, cape.name);
}

export function snapshotSyncNote(snap: WardrobeSnapshotDto): string {
  const ext = snap as WardrobeSnapshotDto & { syncNoteI18n?: LocalizedTextLike | null };
  return resolveLocalizedText(ext.syncNoteI18n, snap.syncNote);
}

export type WardrobeTabId = "skins" | "capes";

export const WARDROBE_SCOPE_ID = "wardrobe";

// In-memory session cache keyed by active account ID so re-entering Wardrobe is 0ms instant.
export const wardrobeSessionCache = new Map<string, WardrobeSnapshotDto>();

export function chunkIntoRows<T>(items: readonly T[], cols: number): T[][] {
  const safeCols = Math.max(1, cols);
  const rows: T[][] = [];
  for (let i = 0; i < items.length; i += safeCols) {
    rows.push(items.slice(i, i + safeCols));
  }
  return rows;
}

export function extractLayoutWidth(ev: unknown): number | null {
  if (!ev || typeof ev !== "object") return null;
  const obj = ev as Record<string, unknown>;
  if (typeof obj.width === "number" && obj.width > 0) return obj.width;
  if (obj.size && typeof obj.size === "object") {
    const size = obj.size as Record<string, unknown>;
    if (typeof size.width === "number" && size.width > 0) return size.width;
  }
  if (obj.bounds && typeof obj.bounds === "object") {
    const bounds = obj.bounds as Record<string, unknown>;
    if (bounds.size && typeof bounds.size === "object") {
      const size = bounds.size as Record<string, unknown>;
      if (typeof size.width === "number" && size.width > 0) return size.width;
    }
  }
  return null;
}

export function safeCachedWardrobeSync(): WardrobeSnapshotDto | null {
  try {
    return accountsBridge.cachedWardrobe();
  } catch {
    return null;
  }
}

export function pushSnapshotToHomeCache(
  mcUuid: string | null | undefined,
  snap: WardrobeSnapshotDto,
): void {
  if (!mcUuid) return;
  const equippedSkin = snap.skins.find((s) => s.id === snap.equippedSkinId);
  const equippedCape =
    snap.equippedCapeId === "none"
      ? null
      : (snap.capes.find((c) => c.id === snap.equippedCapeId) ?? null);
  const prev = cachedSkinAsset(mcUuid);
  const skinPath = equippedSkin?.skinPath ?? prev?.skinPath ?? null;
  const capePath =
    snap.equippedCapeId === "none"
      ? null
      : (equippedCape?.capePath ?? prev?.capePath ?? null);
  if (skinPath || capePath || prev) {
    primeSkinAssetCache(mcUuid, {
      skinPath,
      capePath,
      slim: equippedSkin?.slim ?? snap.equippedSlim,
    });
  }
}

export interface WardrobeSkinCardProps {
  skin: WardrobeSkinDto;
  cardSide: () => number;
  mediaHeight: () => number;
  isPreviewing: () => boolean;
  isEquipped: () => boolean;
  onPreview: () => void;
}

/**
 * Square Bedrock 1.27 layered `DetailedCard` for a selectable skin entry:
 * - Upper recessed media layer with strictly centered crisp 64×64 head+hat preview;
 * - Lower separated info layer with single-line name & backend-detected Classic/Slim subtitle;
 * - Focus/click previews immediately without mutating server state.
 */
export function WardrobeSkinCard(props: WardrobeSkinCardProps) {
  const pal = () => uiThemePalette();

  const cardFocus = useFocusable(WARDROBE_SCOPE_ID, `wardrobe.skin.${props.skin.id}`, {
    onActivate: props.onPreview,
    onFocusChange: (isFocused) => {
      if (isFocused) {
        props.onPreview();
      }
    },
  });

  const isSelected = () => props.isPreviewing();
  const isEquipped = () => props.isEquipped();
  const thumbSize = () =>
    Math.min(scaled(96), Math.max(scaled(54), Math.round(props.mediaHeight() * 0.78)));

  return (
    <View
      style={{
        flex: 1,
        minWidth: 0,
        height: props.cardSide(),
        flexDirection: "column",
      }}
    >
      <DetailedCard
        {...cardFocus}
        title={skinDisplayName(props.skin)}
        subtitle={props.skin.slim ? "Slim 3px" : "Classic 4px"}
        isSelected={isSelected()}
        accessibilityLabel={t("wardrobe.skin_card_a11y", {
          name: skinDisplayName(props.skin),
          previewing: isSelected() ? t("wardrobe.a11y_previewing") : "",
          equipped: isEquipped() ? t("wardrobe.a11y_equipped") : "",
        })}
        onPress={props.onPreview}
        badge={
          isEquipped() ? (
            <Tag tone="info" label={t("wardrobe.badge_equipped")} />
          ) : isSelected() ? (
            <Tag tone="primary" label={t("wardrobe.badge_previewing")} />
          ) : null
        }
        media={
          <View
            style={{
              width: "100%",
              height: props.mediaHeight(),
              backgroundColor: pal().level2Bg,
              alignItems: "center",
              justifyContent: "center",
            }}
          >
            <View
              style={{
                width: thumbSize() + 4,
                height: thumbSize() + 4,
                borderWidth: pxBorder(2),
                borderColor: pal().border,
                backgroundColor: pal().level1Bg,
                alignItems: "center",
                justifyContent: "center",
                overflow: "hidden",
              }}
            >
              {props.skin.previewUri ? (
                <Image
                  src={props.skin.previewUri}
                  style={{ width: thumbSize(), height: thumbSize() }}
                  accessibilityLabel={t("wardrobe.skin_preview_avatar_a11y", {
                    name: skinDisplayName(props.skin),
                  })}
                />
              ) : (
                <PixelHeadAvatar
                  name={skinDisplayName(props.skin) || (props.skin.slim ? "Alex" : "Steve")}
                  size={thumbSize()}
                />
              )}
            </View>
          </View>
        }
      />
    </View>
  );
}

export interface WardrobeImportSkinCardProps {
  cardSide: () => number;
  mediaHeight: () => number;
  isLoading: () => boolean;
  autoFocus?: boolean;
  onImport: () => void;
}

/**
 * First-slot Bedrock 1.27 `DetailedCard` inside "我的皮肤" for importing a local `.png` skin:
 * - Shares exact square card geometry and vertical alignment with adjacent skin cards;
 * - Keeps 2D gamepad spatial navigation right at the start of the skin grid.
 */
export function WardrobeImportSkinCard(props: WardrobeImportSkinCardProps) {
  const pal = () => uiThemePalette();

  const importFocus = useFocusable(WARDROBE_SCOPE_ID, "wardrobe.action.import", {
    autoFocus: props.autoFocus,
    isDisabled: props.isLoading,
    onActivate: props.onImport,
  });

  const tileSize = () =>
    Math.min(scaled(88), Math.max(scaled(52), Math.round(props.mediaHeight() * 0.72)));

  return (
    <View
      style={{
        flex: 1,
        minWidth: 0,
        height: props.cardSide(),
        flexDirection: "column",
      }}
    >
      <DetailedCard
        {...importFocus}
        title={
          props.isLoading()
            ? t("wardrobe.import_skin_card_loading")
            : t("wardrobe.import_skin_card_title")
        }
        subtitle={t("wardrobe.import_skin_card_subtitle")}
        isDisabled={props.isLoading()}
        accessibilityLabel={t("wardrobe.import_skin_card_a11y")}
        onPress={props.onImport}
        media={
          <View
            style={{
              width: "100%",
              height: props.mediaHeight(),
              backgroundColor: pal().level2Bg,
              alignItems: "center",
              justifyContent: "center",
            }}
          >
            <View
              style={{
                width: tileSize(),
                height: tileSize(),
                borderWidth: pxBorder(2),
                borderColor: pal().level1Highlight,
                backgroundColor: pal().level1Bg,
                alignItems: "center",
                justifyContent: "center",
              }}
            >
              <OreIcon
                name="plus"
                size={scaled(28)}
                color={pal().textSecondary}
              />
            </View>
          </View>
        }
      />
    </View>
  );
}

export interface WardrobeCapeCardProps {
  cape: WardrobeCapeDto;
  cardSide: () => number;
  mediaHeight: () => number;
  isPreviewing: () => boolean;
  isEquipped: () => boolean;
  onPreview: () => void;
}

/**
 * Square Bedrock 1.27 layered `DetailedCard` for a selectable cape entry:
 * - Upper recessed media layer with strictly centered 10:16 crisp front cape artwork;
 * - Lower separated info layer with localized cape name;
 * - Focus/click previews immediately without mutating server state.
 */
export function WardrobeCapeCard(props: WardrobeCapeCardProps) {
  const pal = () => uiThemePalette();

  const cardFocus = useFocusable(WARDROBE_SCOPE_ID, `wardrobe.cape.${props.cape.id}`, {
    onActivate: props.onPreview,
    onFocusChange: (isFocused) => {
      if (isFocused) {
        props.onPreview();
      }
    },
  });

  const isSelected = () => props.isPreviewing();
  const isEquipped = () => props.isEquipped();
  const capeH = () =>
    Math.min(scaled(104), Math.max(scaled(60), Math.round(props.mediaHeight() * 0.82)));
  const capeW = () => Math.max(scaled(38), Math.round((capeH() * 10) / 16));

  return (
    <View
      style={{
        flex: 1,
        minWidth: 0,
        height: props.cardSide(),
        flexDirection: "column",
      }}
    >
      <DetailedCard
        {...cardFocus}
        title={capeDisplayName(props.cape)}
        isSelected={isSelected()}
        accessibilityLabel={t("wardrobe.cape_card_a11y", {
          name: capeDisplayName(props.cape),
          previewing: isSelected() ? t("wardrobe.a11y_previewing") : "",
          equipped: isEquipped() ? t("wardrobe.a11y_equipped") : "",
        })}
        onPress={props.onPreview}
        badge={
          isEquipped() ? (
            <Tag tone="info" label={t("wardrobe.badge_equipped")} />
          ) : isSelected() ? (
            <Tag tone="primary" label={t("wardrobe.badge_previewing")} />
          ) : null
        }
        media={
          <View
            style={{
              width: "100%",
              height: props.mediaHeight(),
              backgroundColor: pal().level2Bg,
              alignItems: "center",
              justifyContent: "center",
            }}
          >
            <View
              style={{
                width: capeW() + 4,
                height: capeH() + 4,
                borderWidth: pxBorder(2),
                borderColor: pal().border,
                backgroundColor: pal().level1Bg,
                alignItems: "center",
                justifyContent: "center",
                overflow: "hidden",
              }}
            >
              {props.cape.previewUri ? (
                <Image
                  src={props.cape.previewUri}
                  style={{ width: capeW(), height: capeH() }}
                  accessibilityLabel={t("wardrobe.cape_texture_a11y", {
                    name: capeDisplayName(props.cape),
                  })}
                />
              ) : props.cape.id === "none" ? (
                <View
                  style={{
                    flexDirection: "column",
                    alignItems: "center",
                    justifyContent: "center",
                    gap: scaled(4),
                  }}
                >
                  <OreIcon name="x" size={scaled(22)} color={pal().textMuted} />
                  <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
                    {t("wardrobe.cape_unequip_hint")}
                  </Text>
                </View>
              ) : (
                <OreIcon
                  name="sparkles"
                  size={scaled(22)}
                  color={pal().textMuted}
                />
              )}
            </View>
          </View>
        }
      />
    </View>
  );
}

export function SectionDividerHeader(props: { title: string; count: number; withDivider?: boolean }) {
  const pal = () => uiThemePalette();
  return (
    <View style={{ width: "100%", flexDirection: "column", gap: scaled(8) }}>
      {props.withDivider ? (
        <View style={{ width: "100%", flexDirection: "column", paddingTop: scaled(4) }}>
          <View style={{ width: "100%", height: pxBorder(2), backgroundColor: pal().dividerTop1 }} />
          <View
            style={{ width: "100%", height: pxBorder(2), backgroundColor: pal().dividerBottom1 }}
          />
        </View>
      ) : null}
      <View class="flex-row items-center justify-between w-full">
        <Text style={{ ...TYPO.groupLabel, color: pal().textSecondary }}>
          {`${props.title} (${props.count})`}
        </Text>
      </View>
    </View>
  );
}
