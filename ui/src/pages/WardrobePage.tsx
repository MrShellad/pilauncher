import { Image, PanResponder, Text, View, cleanup, signal } from "nsh";
import {
  Button,
  DetailedCard,
  ScrollArea,
  Tag,
} from "nsh-oreui";
import {
  LauncherAccounts,
  type AccountDto,
  type WardrobeCapeDto,
  type WardrobeSkinDto,
  type WardrobeSnapshotDto,
} from "ore/launcher";
import { OreIcon } from "../components/OreIcon";
import { PixelHeadAvatar } from "../components/PlayerHeadAvatar";
import {
  Skin3DCanvas,
  cachedSkinAsset,
  primeSkinAssetCache,
} from "../components/SkinShowcasePanel";
import { FocusableSegmentedControl, useFocusScope, useFocusable } from "../focus";
import type { SubpageHeaderConfig } from "../layout/AppShell";
import type { LayoutMetrics } from "../layout/breakpoints";
import { uiThemePalette } from "../layout/themePalette";
import { TYPO } from "../layout/typography";
import { pxBorder, rem, scaled } from "../layout/uiScale";
import { safeViewportSize } from "../layout/windowChrome";

type WardrobeTabId = "skins" | "capes";

const WARDROBE_SCOPE_ID = "wardrobe";

// In-memory session cache keyed by active account ID so re-entering Wardrobe is 0ms instant.
const wardrobeSessionCache = new Map<string, WardrobeSnapshotDto>();

function chunkIntoRows<T>(items: readonly T[], cols: number): T[][] {
  const safeCols = Math.max(1, cols);
  const rows: T[][] = [];
  for (let i = 0; i < items.length; i += safeCols) {
    rows.push(items.slice(i, i + safeCols));
  }
  return rows;
}

function extractLayoutWidth(ev: unknown): number | null {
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

function safeCachedWardrobeSync(): WardrobeSnapshotDto | null {
  try {
    return LauncherAccounts.cachedWardrobe();
  } catch {
    return null;
  }
}

function pushSnapshotToHomeCache(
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

interface WardrobeSkinCardProps {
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
function WardrobeSkinCard(props: WardrobeSkinCardProps) {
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
    Math.min(scaled(72), Math.max(scaled(44), Math.round(props.mediaHeight() * 0.68)));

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
        title={props.skin.name}
        subtitle={props.skin.slim ? "Slim 3px" : "Classic 4px"}
        isSelected={isSelected()}
        accessibilityLabel={`皮肤卡片：${props.skin.name}${isSelected() ? "（预览中）" : ""}${isEquipped() ? "（当前穿戴）" : ""}`}
        onPress={props.onPreview}
        badge={
          isEquipped() ? (
            <Tag tone="info" label="穿戴中" />
          ) : isSelected() ? (
            <Tag tone="primary" label="预览中" />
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
                  accessibilityLabel={`${props.skin.name} 预览头像`}
                />
              ) : (
                <PixelHeadAvatar
                  name={props.skin.name || (props.skin.slim ? "Alex" : "Steve")}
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

interface WardrobeCapeCardProps {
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
function WardrobeCapeCard(props: WardrobeCapeCardProps) {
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
    Math.min(scaled(96), Math.max(scaled(56), Math.round(props.mediaHeight() * 0.78)));
  const capeW = () => Math.max(scaled(34), Math.round((capeH() * 10) / 16));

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
        title={props.cape.name}
        isSelected={isSelected()}
        accessibilityLabel={`披风卡片：${props.cape.name}${isSelected() ? "（预览中）" : ""}${isEquipped() ? "（当前穿戴）" : ""}`}
        onPress={props.onPreview}
        badge={
          isEquipped() ? (
            <Tag tone="info" label="穿戴中" />
          ) : isSelected() ? (
            <Tag tone="primary" label="预览中" />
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
                  accessibilityLabel={`${props.cape.name} 披风纹理`}
                />
              ) : (
                <OreIcon
                  name={props.cape.id === "none" ? "x" : "sparkles"}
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

function SectionDividerHeader(props: { title: string; count: number; withDivider?: boolean }) {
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

export interface WardrobePageProps {
  activeAccount: () => AccountDto | null;
  metrics: () => LayoutMetrics;
  reducedMotion: () => boolean;
  onBack: () => void;
  onOpenAccounts: () => void;
  onAccountsChanged: () => void;
  onSubpageHeaderChange: (header: SubpageHeaderConfig | null) => void;
}

/**
 * Dedicated Bedrock-style Wardrobe subpage:
 * - Instant frame-0 render reusing HomePage's already-cached skin/cape + synchronous
 *   `LauncherAccounts.cachedWardrobe()`, followed by silent background refresh for missing assets.
 * - Left column: Interactive 3D Minecraft character preview stage (drag-to-orbit);
 *   Classic vs Slim arm geometry is determined automatically by the backend from each
 *   skin's PNG pixels.
 * - Right column: `SegmentedControl` switching between Skin Wardrobe ("皮肤") and Capes ("披风")
 *   square layered `DetailedCard` grids tiled seamlessly with centered media; focusing or clicking
 *   any card previews it immediately without pushing to Mojang.
 * - Dynamic bottom action bar: Appears only when preview differs from saved state, exposing
 *   explicit "取消" (revert preview) and "保存" (commit to Mojang / local wardrobe).
 */
export function WardrobePage(props: WardrobePageProps) {
  const pal = () => uiThemePalette();
  const compact = () => props.metrics().compactHeight;

  const accountCacheKey = props.activeAccount()?.id ?? "guest";
  const homeAsset = cachedSkinAsset(props.activeAccount()?.mcUuid);
  const initialSnap =
    wardrobeSessionCache.get(accountCacheKey) ?? safeCachedWardrobeSync();

  const activeTab = signal<WardrobeTabId>("skins");
  const syncing = signal(false);
  const saving = signal(false);
  const importing = signal(false);
  const errorMessage = signal<string | null>(null);
  const statusBanner = signal<string | null>(null);
  const measuredGridWidth = signal<number | null>(null);

  const snapshot = signal<WardrobeSnapshotDto | null>(initialSnap);

  // Draft preview state seeded immediately from cached snapshot (arm variant comes from backend pixels).
  const draftSkinId = signal<string>(
    initialSnap?.equippedSkinId ?? "builtin:steve",
  );
  const draftCapeId = signal<string>(
    initialSnap?.equippedCapeId ?? "none",
  );

  // 3D stage camera state (drag-to-orbit + automatic front/back turn on tab switch).
  const yaw = signal(-22);
  const pitch = signal(8);
  const autoRotate = signal(true);

  let bannerTimer: ReturnType<typeof setTimeout> | null = null;
  const clearBannerTimer = () => {
    if (bannerTimer !== null) {
      clearTimeout(bannerTimer);
      bannerTimer = null;
    }
  };
  const showTransientBanner = (msg: string, autoHideMs = 3500) => {
    clearBannerTimer();
    statusBanner.set(msg);
    if (autoHideMs > 0) {
      bannerTimer = setTimeout(() => {
        statusBanner.set(null);
        bannerTimer = null;
      }, autoHideMs);
    }
  };
  cleanup(clearBannerTimer);

  const hasPendingChanges = (): boolean => {
    const snap = snapshot();
    if (!snap) return false;
    return (
      draftSkinId() !== snap.equippedSkinId ||
      draftCapeId() !== snap.equippedCapeId
    );
  };

  const syncDraftFromSnapshot = (snap: WardrobeSnapshotDto) => {
    draftSkinId.set(snap.equippedSkinId);
    draftCapeId.set(snap.equippedCapeId);
  };

  const applySnapshot = (
    snap: WardrobeSnapshotDto,
    preserveUserDraft: boolean,
    surfaceSyncNote: boolean,
  ) => {
    const hadUserEdits = preserveUserDraft && hasPendingChanges();
    wardrobeSessionCache.set(snap.accountId ?? "guest", snap);
    snapshot.set(snap);
    if (!hadUserEdits) {
      syncDraftFromSnapshot(snap);
    } else if (!snap.skins.some((s) => s.id === draftSkinId())) {
      draftSkinId.set(snap.equippedSkinId);
    }
    pushSnapshotToHomeCache(props.activeAccount()?.mcUuid, snap);
    if (surfaceSyncNote && snap.syncNote) {
      showTransientBanner(snap.syncNote, 3500);
    }
  };

  const refreshWardrobeInBackground = (forceRefresh: boolean) => {
    if (syncing()) return;
    syncing.set(true);
    if (forceRefresh) {
      errorMessage.set(null);
    }
    void LauncherAccounts.loadWardrobe(forceRefresh)
      .then((fresh) => {
        applySnapshot(fresh, !forceRefresh, forceRefresh);
      })
      .catch((err) => {
        if (forceRefresh) {
          errorMessage.set(String(err));
        }
      })
      .finally(() => {
        syncing.set(false);
      });
  };

  // Register unified Bedrock subpage header in AppShell.
  props.onSubpageHeaderChange({
    title: `更衣室 · ${props.activeAccount()?.username ?? "Steve"}`,
    backLabel: "返回首页",
    onBack: props.onBack,
    action: null,
  });
  cleanup(() => {
    props.onSubpageHeaderChange(null);
  });

  // Silently warm missing official default skin PNGs / full Mojang cape list in the background.
  const needsBackgroundWarmup =
    !initialSnap ||
    initialSnap.skins.some((s) => !s.skinPath) ||
    initialSnap.capes.some((c) => c.id === "cached_active_cape");
  if (needsBackgroundWarmup) {
    refreshWardrobeInBackground(false);
  }

  const selectedSkinEntry = (): WardrobeSkinDto | null => {
    const snap = snapshot();
    if (!snap) return null;
    return snap.skins.find((s) => s.id === draftSkinId()) ?? snap.skins[0] ?? null;
  };

  const selectedCapeEntry = (): WardrobeCapeDto | null => {
    const snap = snapshot();
    if (!snap) return null;
    return snap.capes.find((c) => c.id === draftCapeId()) ?? snap.capes[0] ?? null;
  };

  // Backend pixel-detected arm geometry for the currently previewed skin.
  const effectivePreviewSlim = (): boolean => {
    const skin = selectedSkinEntry();
    if (skin) return skin.slim;
    return snapshot()?.equippedSlim ?? homeAsset?.slim ?? false;
  };

  // Reuses HomePage's already-loaded skin/cape paths on frame 0 so the 3D character never flashes.
  const effectivePreviewSkinPath = (): string | null => {
    const skin = selectedSkinEntry();
    if (skin?.skinPath) return skin.skinPath;
    const snap = snapshot();
    if (!snap || draftSkinId() === snap.equippedSkinId) {
      return cachedSkinAsset(props.activeAccount()?.mcUuid)?.skinPath ?? null;
    }
    return null;
  };

  const effectivePreviewCapePath = (): string | null => {
    if (draftCapeId() === "none") return null;
    const cape = selectedCapeEntry();
    if (cape?.capePath) return cape.capePath;
    const snap = snapshot();
    if (!snap || draftCapeId() === snap.equippedCapeId) {
      return cachedSkinAsset(props.activeAccount()?.mcUuid)?.capePath ?? null;
    }
    return null;
  };

  const pendingChangeSummary = (): string => {
    const snap = snapshot();
    if (!snap) return "";
    const parts: string[] = [];
    if (draftSkinId() !== snap.equippedSkinId) {
      const skinName = selectedSkinEntry()?.name ?? "自定义皮肤";
      const modelTag = effectivePreviewSlim() ? "Slim 3px" : "Classic 4px";
      parts.push(`皮肤「${skinName} · ${modelTag}」`);
    }
    if (draftCapeId() !== snap.equippedCapeId) {
      const capeName = selectedCapeEntry()?.name ?? "无披风";
      parts.push(`披风「${capeName}」`);
    }
    return parts.length > 0 ? `待保存变更：${parts.join(" · ")}` : "外观已修改";
  };

  const switchTab = (next: WardrobeTabId) => {
    if (activeTab() === next) return;
    activeTab.set(next);
    autoRotate.set(false);
    yaw.set(next === "capes" ? 158 : -22);
    pitch.set(8);
  };

  const previewSkin = (skin: WardrobeSkinDto) => {
    if (draftSkinId() !== skin.id) {
      clearBannerTimer();
      statusBanner.set(null);
      draftSkinId.set(skin.id);
    }
  };

  const previewCape = (cape: WardrobeCapeDto) => {
    if (draftCapeId() !== cape.id) {
      clearBannerTimer();
      statusBanner.set(null);
      draftCapeId.set(cape.id);
    }
  };

  const handleCancelChanges = () => {
    const snap = snapshot();
    if (!snap) return;
    syncDraftFromSnapshot(snap);
    errorMessage.set(null);
    showTransientBanner("已取消未保存的外观预览，已还原为当前穿戴状态。", 2500);
  };

  const handleSaveChanges = () => {
    if (saving() || !hasPendingChanges()) return;
    saving.set(true);
    errorMessage.set(null);
    void LauncherAccounts.saveWardrobe(draftSkinId(), draftCapeId())
      .then((updated) => {
        applySnapshot(updated, false, true);
        props.onAccountsChanged();
      })
      .catch((err) => {
        errorMessage.set(`保存外观失败：${String(err)}`);
      })
      .finally(() => {
        saving.set(false);
      });
  };

  const handleImportSkin = () => {
    if (importing()) return;
    importing.set(true);
    errorMessage.set(null);
    void LauncherAccounts.pickAndImportSkin()
      .then((maybeSnap) => {
        if (!maybeSnap) return;
        const prevIds = new Set((snapshot()?.skins ?? []).map((s) => s.id));
        wardrobeSessionCache.set(maybeSnap.accountId ?? "guest", maybeSnap);
        snapshot.set(maybeSnap);
        const imported = maybeSnap.skins.find(
          (s) => s.source === "local" && !prevIds.has(s.id),
        );
        if (imported) {
          draftSkinId.set(imported.id);
          showTransientBanner(
            `已导入「${imported.name}」（自动识别为 ${imported.slim ? "Slim 3px" : "Classic 4px"}），点击底部「保存」即可应用。`,
            4500,
          );
        }
      })
      .catch((err) => {
        errorMessage.set(`导入皮肤失败：${String(err)}`);
      })
      .finally(() => {
        importing.set(false);
      });
  };

  const handleDeleteSelectedLocalSkin = () => {
    const selected = selectedSkinEntry();
    if (!selected || !selected.removable) return;
    errorMessage.set(null);
    void LauncherAccounts.deleteWardrobeSkin(selected.id)
      .then((updated) => {
        wardrobeSessionCache.set(updated.accountId ?? "guest", updated);
        snapshot.set(updated);
        draftSkinId.set(updated.equippedSkinId);
        showTransientBanner(`已从本地衣柜移除「${selected.name}」。`, 2500);
      })
      .catch((err) => {
        errorMessage.set(`删除本地皮肤失败：${String(err)}`);
      });
  };

  let startYaw = -22;
  let startPitch = 8;
  const stagePan = PanResponder.create({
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

  useFocusScope({
    id: WARDROBE_SCOPE_ID,
    defaultFocusId: "wardrobe.tab.skins",
    onBack: props.onBack,
    legend: () =>
      hasPendingChanges()
        ? [
            { action: "confirm", label: "选择/预览" },
            { action: "back", label: "返回首页" },
          ]
        : [
            { action: "confirm", label: "预览" },
            { action: "back", label: "返回首页" },
          ],
  });

  const importSkinFocus = useFocusable(WARDROBE_SCOPE_ID, "wardrobe.action.import", {
    onActivate: handleImportSkin,
  });
  const deleteSkinFocus = useFocusable(WARDROBE_SCOPE_ID, "wardrobe.action.delete_local", {
    isDisabled: () => !(activeTab() === "skins" && Boolean(selectedSkinEntry()?.removable)),
    onActivate: handleDeleteSelectedLocalSkin,
  });
  const refreshFocus = useFocusable(WARDROBE_SCOPE_ID, "wardrobe.action.refresh", {
    onActivate: () => refreshWardrobeInBackground(true),
  });
  const manageAccountFocus = useFocusable(WARDROBE_SCOPE_ID, "wardrobe.action.accounts", {
    onActivate: props.onOpenAccounts,
  });
  const cancelChangesFocus = useFocusable(WARDROBE_SCOPE_ID, "wardrobe.footer.cancel", {
    isDisabled: () => !hasPendingChanges() || saving(),
    onActivate: handleCancelChanges,
  });
  const saveChangesFocus = useFocusable(WARDROBE_SCOPE_ID, "wardrobe.footer.save", {
    isDisabled: () => !hasPendingChanges() || saving(),
    onActivate: handleSaveChanges,
  });

  const leftPanelWidth = () => {
    const w = safeViewportSize(compact(), false, false).width;
    if (compact()) return Math.round(Math.max(200, Math.min(280, w * 0.34)));
    return Math.round(Math.max(300, Math.min(400, w * 0.33)));
  };

  // Compute responsive column count & 1:1 square card side from real measured inner width.
  const gridGap = () => scaled(12);
  const gridInnerWidth = () => {
    const measured = measuredGridWidth();
    const fallback = Math.max(
      280,
      safeViewportSize(compact(), false, false).width - leftPanelWidth() - 48 - scaled(32),
    );
    return Math.max(240, (measured ?? fallback) - scaled(32) - 10);
  };
  const gridColumns = () => {
    const w = gridInnerWidth();
    const targetSide = scaled(172);
    const cols = Math.round((w + gridGap()) / (targetSide + gridGap()));
    return Math.max(2, Math.min(5, cols));
  };
  const squareCardSide = () => {
    const cols = gridColumns();
    const gap = gridGap();
    const exact = Math.floor((gridInnerWidth() - gap * (cols - 1)) / cols);
    return Math.max(scaled(136), Math.min(scaled(220), exact));
  };
  // Reserve exact DetailedCard info-strip heights so total rendered card stays 1:1 square.
  const skinMediaHeight = () => Math.max(scaled(78), squareCardSide() - scaled(74));
  const capeMediaHeight = () => Math.max(scaled(88), squareCardSide() - scaled(52));

  const mySkins = () => (snapshot()?.skins ?? []).filter((s) => s.source !== "builtin");
  const officialDefaultSkins = () =>
    (snapshot()?.skins ?? []).filter((s) => s.source === "builtin");
  const ownedCapes = () => (snapshot()?.capes ?? []).filter((c) => c.id !== "none");

  const renderSkinRows = (items: readonly WardrobeSkinDto[]) => {
    const cols = gridColumns();
    const rows = chunkIntoRows(items, cols);
    return (
      <View style={{ width: "100%", flexDirection: "column", gap: gridGap() }}>
        {rows.map((row) => (
          <View
            style={{
              width: "100%",
              flexDirection: "row",
              alignItems: "center",
              gap: gridGap(),
            }}
          >
            {row.map((skin) => (
              <WardrobeSkinCard
                skin={skin}
                cardSide={squareCardSide}
                mediaHeight={skinMediaHeight}
                isPreviewing={() => draftSkinId() === skin.id}
                isEquipped={() => snapshot()?.equippedSkinId === skin.id}
                onPreview={() => previewSkin(skin)}
              />
            ))}
            {Array.from({ length: Math.max(0, cols - row.length) }).map(() => (
              <View style={{ flex: 1, minWidth: 0 }} />
            ))}
          </View>
        ))}
      </View>
    );
  };

  const renderCapeRows = (items: readonly WardrobeCapeDto[]) => {
    const cols = gridColumns();
    const rows = chunkIntoRows(items, cols);
    return (
      <View style={{ width: "100%", flexDirection: "column", gap: gridGap() }}>
        {rows.map((row) => (
          <View
            style={{
              width: "100%",
              flexDirection: "row",
              alignItems: "center",
              gap: gridGap(),
            }}
          >
            {row.map((cape) => (
              <WardrobeCapeCard
                cape={cape}
                cardSide={squareCardSide}
                mediaHeight={capeMediaHeight}
                isPreviewing={() => draftCapeId() === cape.id}
                isEquipped={() => snapshot()?.equippedCapeId === cape.id}
                onPreview={() => previewCape(cape)}
              />
            ))}
            {Array.from({ length: Math.max(0, cols - row.length) }).map(() => (
              <View style={{ flex: 1, minWidth: 0 }} />
            ))}
          </View>
        ))}
      </View>
    );
  };

  return (
    <View class="flex-1 flex-row gap-4 px-4 pt-3 pb-4 w-full min-h-0">
      {/* Left Column: 3D Character Preview Stage */}
      <View
        style={{
          width: leftPanelWidth(),
          height: "100%",
          flexShrink: 0,
          minHeight: 0,
          flexDirection: "column",
          backgroundColor: pal().level1Bg,
          borderWidth: pxBorder(2),
          borderColor: pal().border,
          padding: scaled(14),
          gap: scaled(10),
        }}
      >
        <View class="flex-row items-center justify-between gap-2 shrink-0">
          <View class="flex-col" style={{ flex: 1, minWidth: 0 }}>
            <Text style={{ ...TYPO.body, color: pal().textPrimary }}>
              {selectedSkinEntry()?.name ?? "当前皮肤"}
            </Text>
            <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
              {effectivePreviewSlim() ? "Slim 3px（自动识别）" : "Classic 4px（自动识别）"}
            </Text>
          </View>
          <Tag
            tone={hasPendingChanges() ? "primary" : "info"}
            label={hasPendingChanges() ? "预览中 · 未保存" : "当前穿戴"}
          />
        </View>

        <View
          {...stagePan.panHandlers}
          accessibilityLabel="更衣室 3D 玩家预览模型（拖拽旋转）"
          style={{
            flex: 1,
            minHeight: compact() ? 150 : 300,
            width: "100%",
            alignItems: "center",
            justifyContent: "center",
            backgroundColor: pal().level2Bg,
            borderWidth: pxBorder(2),
            borderColor: pal().border,
            cursor: "grab",
          }}
        >
          {(() => {
            const reduced = props.reducedMotion();
            return (
              <Skin3DCanvas
                yaw={yaw()}
                pitch={pitch()}
                slim={effectivePreviewSlim()}
                autoRotate={autoRotate() && !reduced}
                animate={!reduced}
                showOverlay={true}
                showCape={draftCapeId() !== "none"}
                pose="idle"
                skinPath={effectivePreviewSkinPath()}
                capePath={effectivePreviewCapePath()}
                style={{ width: "100%", height: "100%" }}
              />
            );
          })()}
        </View>
      </View>

      {/* Right Column: Segmented Switch (皮肤 / 披风) + Square Layered Card Grid + Dynamic Save/Cancel Footer */}
      <View
        onLayout={(ev) => {
          const w = extractLayoutWidth(ev);
          if (w !== null && Math.abs((measuredGridWidth() ?? 0) - w) >= 2) {
            measuredGridWidth.set(w);
          }
        }}
        style={{
          flex: 1,
          minWidth: 0,
          height: "100%",
          minHeight: 0,
          flexDirection: "column",
          backgroundColor: pal().level1Bg,
          borderWidth: pxBorder(2),
          borderColor: pal().border,
        }}
      >
        {/* Top Toolbar: SegmentedControl between 皮肤 and 披风 + Utility Actions */}
        <View
          style={{
            flexShrink: 0,
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            flexWrap: "wrap",
            gap: scaled(10),
            paddingHorizontal: scaled(16),
            paddingVertical: scaled(12),
            borderBottomWidth: pxBorder(2),
            borderColor: pal().border,
            backgroundColor: pal().sheetBg,
          }}
        >
          <View style={{ width: scaled(240), flexShrink: 0 }}>
            <FocusableSegmentedControl
              scopeId={WARDROBE_SCOPE_ID}
              groupId="wardrobe.tab"
              size="sm"
              value={activeTab}
              accessibilityLabel="在皮肤衣柜与披风之间切换"
              options={() => [
                { value: "skins", label: `皮肤 (${mySkins().length})`, autoFocus: true },
                { value: "capes", label: `披风 (${ownedCapes().length})` },
              ]}
              onChange={(value) => {
                if (value === "skins" || value === "capes") {
                  switchTab(value);
                }
              }}
            />
          </View>

          <View class="flex-row items-center gap-2 shrink-0 flex-wrap">
            {activeTab() === "skins" && selectedSkinEntry()?.removable ? (
              <Button
                {...deleteSkinFocus}
                variant="danger"
                size="sm"
                minWidth={92}
                onPress={handleDeleteSelectedLocalSkin}
              >
                移除皮肤
              </Button>
            ) : null}
            {activeTab() === "skins" ? (
              <Button
                {...importSkinFocus}
                variant="secondary"
                size="sm"
                minWidth={104}
                isLoading={importing()}
                onPress={handleImportSkin}
              >
                导入皮肤
              </Button>
            ) : null}
            <Button
              {...refreshFocus}
              variant="neutral"
              size="sm"
              minWidth={76}
              isLoading={syncing()}
              onPress={() => refreshWardrobeInBackground(true)}
            >
              刷新
            </Button>
            {!snapshot()?.isMicrosoft ? (
              <Button
                {...manageAccountFocus}
                variant="gold"
                size="sm"
                minWidth={112}
                onPress={props.onOpenAccounts}
              >
                登录正版账号
              </Button>
            ) : null}
          </View>
        </View>

        {/* Transient Error / Sync Banner (auto-clears on new preview or timeout) */}
        {errorMessage() ? (
          <View
            style={{
              flexShrink: 0,
              paddingHorizontal: scaled(16),
              paddingVertical: scaled(8),
              backgroundColor: "#4A1D1F",
              borderBottomWidth: pxBorder(2),
              borderColor: pal().border,
            }}
          >
            <Text style={{ ...TYPO.caption, color: "#FFFFFF" }}>{errorMessage()}</Text>
          </View>
        ) : statusBanner() ? (
          <View
            style={{
              flexShrink: 0,
              paddingHorizontal: scaled(16),
              paddingVertical: scaled(8),
              backgroundColor: pal().level2Bg,
              borderBottomWidth: pxBorder(2),
              borderColor: pal().border,
            }}
          >
            <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
              {statusBanner()}
            </Text>
          </View>
        ) : null}

        {/* Middle Scrollable Square Layered Card Grid */}
        <ScrollArea style={{ flex: 1, minHeight: 0, width: "100%" }}>
          <View
            style={{
              width: "100%",
              padding: scaled(16),
              flexDirection: "column",
              gap: scaled(14),
            }}
          >
            {activeTab() === "skins" ? (
              <View style={{ width: "100%", flexDirection: "column", gap: scaled(14) }}>
                {mySkins().length > 0 ? (
                  <View style={{ width: "100%", flexDirection: "column", gap: scaled(10) }}>
                    <SectionDividerHeader title="我的皮肤" count={mySkins().length} />
                    {renderSkinRows(mySkins())}
                  </View>
                ) : null}

                {officialDefaultSkins().length > 0 ? (
                  <View style={{ width: "100%", flexDirection: "column", gap: scaled(10) }}>
                    <SectionDividerHeader
                      title="官方通用皮肤"
                      count={officialDefaultSkins().length}
                      withDivider={mySkins().length > 0}
                    />
                    {renderSkinRows(officialDefaultSkins())}
                  </View>
                ) : null}
              </View>
            ) : (
              <View style={{ width: "100%", flexDirection: "column", gap: scaled(12) }}>
                {renderCapeRows(snapshot()?.capes ?? [])}

                {ownedCapes().length === 0 ? (
                  <Text
                    style={{
                      ...TYPO.caption,
                      color: pal().textMuted,
                      paddingTop: scaled(4),
                    }}
                  >
                    {snapshot()?.isMicrosoft
                      ? "当前账号在 Minecraft 官方服务器上暂未拥有可用披风。"
                      : "登录微软正版账号后，这里会自动展示你拥有的全部官方披风。"}
                  </Text>
                ) : null}
              </View>
            )}
          </View>
        </ScrollArea>

        {/* Dynamic Bottom Save / Cancel Action Bar (shown ONLY while preview differs from saved state) */}
        {hasPendingChanges() ? (
          <View
            accessibilityLabel="更衣室待保存更改操作栏"
            style={{
              flexShrink: 0,
              width: "100%",
              flexDirection: "row",
              alignItems: "center",
              justifyContent: "space-between",
              flexWrap: "wrap",
              gap: scaled(12),
              paddingHorizontal: scaled(16),
              paddingVertical: scaled(12),
              backgroundColor: pal().sheetBg,
              borderTopWidth: pxBorder(2),
              borderColor: pal().border,
            }}
          >
            <Text
              style={{
                ...TYPO.body,
                color: pal().textPrimary,
                flex: 1,
                minWidth: 160,
                fontSize: rem(1.4),
              }}
            >
              {pendingChangeSummary()}
            </Text>

            <View class="flex-row items-center gap-2 shrink-0">
              <Button
                {...cancelChangesFocus}
                variant="secondary"
                size="md"
                minWidth={104}
                isDisabled={saving()}
                onPress={handleCancelChanges}
              >
                取消
              </Button>
              <Button
                {...saveChangesFocus}
                variant="primary"
                size="md"
                minWidth={120}
                isLoading={saving()}
                onPress={handleSaveChanges}
              >
                保存
              </Button>
            </View>
          </View>
        ) : null}
      </View>
    </View>
  );
}
