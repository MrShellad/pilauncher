import { PanResponder, Text, View, cleanup, keymap, signal } from "nsh";
import {
  Button,
  Keycap,
  ScrollArea,
  SegmentedControl,
  SegmentedControlItem,
  Tag,
} from "nsh-oreui";
import {
  accountsBridge,
  type AccountDto,
  type WardrobeCapeDto,
  type WardrobeSkinDto,
  type WardrobeSnapshotDto,
} from "../bridge";
import { Skin3DCanvas, cachedSkinAsset } from "../components/SkinShowcasePanel";
import {
  activeButtonLayout,
  activeGamepadGlyphStyle,
  effectiveInputMode,
  focusNodeById,
  formatActionKeycap,
  useFocusScope,
  useFocusable,
} from "../focus";
import { t } from "../i18n";
import type { SubpageHeaderConfig } from "../layout/AppShell";
import type { LayoutMetrics } from "../layout/breakpoints";
import { uiThemePalette } from "../layout/themePalette";
import { TYPO } from "../layout/typography";
import { pxBorder, scaled } from "../layout/uiScale";
import { safeViewportSize } from "../layout/windowChrome";
import {
  SectionDividerHeader,
  WARDROBE_SCOPE_ID,
  WardrobeCapeCard,
  WardrobeImportSkinCard,
  WardrobeSkinCard,
  type WardrobeTabId,
  capeDisplayName,
  chunkIntoRows,
  extractLayoutWidth,
  pushSnapshotToHomeCache,
  safeCachedWardrobeSync,
  skinDisplayName,
  snapshotSyncNote,
  wardrobeSessionCache,
} from "./wardrobe/WardrobeCards";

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
 * Dedicated Bedrock-style Wardrobe subpage (Plan A — Open Stage + Right Wardrobe Sheet):
 * - Instant frame-0 render reusing HomePage's already-cached skin/cape + synchronous
 *   `accountsBridge.cachedWardrobe()`, followed by silent background refresh for missing assets.
 * - Left column: Open borderless 3D Minecraft character preview stage standing directly over
 *   the launcher backdrop (drag-to-orbit) with a fixed-height zero-layout-shift bottom dock
 *   that switches in place between synced status and full-width Save / Cancel actions.
 * - Right column: Single-layer beveled wardrobe sheet with `SegmentedControl` ("皮肤" / "披风"),
 *   first-slot inline "+ 导入本地皮肤" card in "我的皮肤", and square layered `DetailedCard` grids;
 *   focusing or clicking any card previews immediately without mutating server state.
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
    if (surfaceSyncNote) {
      const note = snapshotSyncNote(snap);
      if (note) showTransientBanner(note, 3500);
    }
  };

  const refreshWardrobeInBackground = (forceRefresh: boolean) => {
    if (syncing()) return;
    syncing.set(true);
    if (forceRefresh) {
      errorMessage.set(null);
    }
    void accountsBridge.loadWardrobe(forceRefresh)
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
    title: t("wardrobe.header_title", {
      name: props.activeAccount()?.username ?? "Steve",
    }),
    backLabel: t("wardrobe.back_home"),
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
      const selectedSkin = selectedSkinEntry();
      const skinName = selectedSkin
        ? skinDisplayName(selectedSkin)
        : t("wardrobe.custom_skin_fallback");
      const modelTag = effectivePreviewSlim() ? "Slim 3px" : "Classic 4px";
      parts.push(
        t("wardrobe.pending_skin", { name: skinName, model: modelTag }),
      );
    }
    if (draftCapeId() !== snap.equippedCapeId) {
      const selectedCape = selectedCapeEntry();
      const capeName = selectedCape
        ? capeDisplayName(selectedCape)
        : t("wardrobe.no_cape_fallback");
      parts.push(t("wardrobe.pending_cape", { name: capeName }));
    }
    return parts.length > 0
      ? t("wardrobe.pending_summary", { parts: parts.join(" · ") })
      : t("wardrobe.pending_modified");
  };

  const switchTab = (next: WardrobeTabId) => {
    if (activeTab() === next) return;
    activeTab.set(next);
    autoRotate.set(false);
    yaw.set(next === "capes" ? 158 : -22);
    pitch.set(8);
    // Keep keyboard/gamepad focus strictly inside the lower card grid when switching tabs via triggers.
    const mode = effectiveInputMode();
    if (mode === "keyboard" || mode === "gamepad") {
      const targetId =
        next === "skins"
          ? "wardrobe.action.import"
          : `wardrobe.cape.${snapshot()?.capes[0]?.id ?? "none"}`;
      queueMicrotask(() => {
        focusNodeById(WARDROBE_SCOPE_ID, targetId);
      });
    }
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
    showTransientBanner(t("wardrobe.cancelled_banner"), 2500);
  };

  const handleSaveChanges = () => {
    if (saving() || !hasPendingChanges()) return;
    saving.set(true);
    errorMessage.set(null);
    void accountsBridge.saveWardrobe(draftSkinId(), draftCapeId())
      .then((updated) => {
        applySnapshot(updated, false, true);
        props.onAccountsChanged();
      })
      .catch((err) => {
        errorMessage.set(t("wardrobe.save_failed", { error: String(err) }));
      })
      .finally(() => {
        saving.set(false);
      });
  };

  const handleImportSkin = () => {
    if (importing()) return;
    importing.set(true);
    errorMessage.set(null);
    void accountsBridge.pickAndImportSkin()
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
            t("wardrobe.imported_banner", {
              name: imported.name,
              model: imported.slim ? "Slim 3px" : "Classic 4px",
            }),
            4500,
          );
        }
      })
      .catch((err) => {
        errorMessage.set(t("wardrobe.import_failed", { error: String(err) }));
      })
      .finally(() => {
        importing.set(false);
      });
  };

  const handleDeleteSelectedLocalSkin = () => {
    const selected = selectedSkinEntry();
    if (!selected || !selected.removable) return;
    errorMessage.set(null);
    void accountsBridge.deleteWardrobeSkin(selected.id)
      .then((updated) => {
        wardrobeSessionCache.set(updated.accountId ?? "guest", updated);
        snapshot.set(updated);
        draftSkinId.set(updated.equippedSkinId);
        showTransientBanner(
          t("wardrobe.deleted_banner", { name: selected.name }),
          2500,
        );
      })
      .catch((err) => {
        errorMessage.set(t("wardrobe.delete_failed", { error: String(err) }));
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

  // Scoped keyboard shortcuts matching trigger/action controls (never steals focus into the toolbar).
  keymap.bind(
    {
      r: () => refreshWardrobeInBackground(true),
      f5: () => refreshWardrobeInBackground(true),
    },
    { when: "notEditing" },
  );

  useFocusScope({
    id: WARDROBE_SCOPE_ID,
    defaultFocusId: "wardrobe.action.import",
    onBack: props.onBack,
    onPrimaryAction: () => {
      if (hasPendingChanges() && !saving()) {
        handleSaveChanges();
      }
    },
    onContextAction: () => {
      refreshWardrobeInBackground(true);
    },
    onScroll: (dir) => {
      switchTab(dir === "down" ? "capes" : "skins");
    },
    legend: () => {
      const hints = [
        {
          action: "confirm" as const,
          label: hasPendingChanges()
            ? t("wardrobe.legend_select_preview")
            : t("wardrobe.legend_preview"),
        },
        { action: "scroll_down" as const, label: t("wardrobe.legend_switch_tab") },
        { action: "context_action" as const, label: t("common.refresh") },
      ];
      if (hasPendingChanges()) {
        hints.push({ action: "primary_action" as const, label: t("common.save") });
      }
      hints.push({ action: "back" as const, label: t("wardrobe.back_home") });
      return hints;
    },
  });

  const cancelChangesFocus = useFocusable(WARDROBE_SCOPE_ID, "wardrobe.footer.cancel", {
    isDisabled: () => !hasPendingChanges() || saving(),
    onActivate: handleCancelChanges,
  });
  const saveChangesFocus = useFocusable(WARDROBE_SCOPE_ID, "wardrobe.footer.save", {
    isDisabled: () => !hasPendingChanges() || saving(),
    onActivate: handleSaveChanges,
  });

  const showShortcutKeycaps = () => {
    const mode = effectiveInputMode();
    return mode === "gamepad" || mode === "keyboard";
  };
  const triggerPrevKeycap = () =>
    formatActionKeycap(
      "scroll_up",
      effectiveInputMode(),
      activeGamepadGlyphStyle(),
      activeButtonLayout(),
    );
  const triggerNextKeycap = () =>
    formatActionKeycap(
      "scroll_down",
      effectiveInputMode(),
      activeGamepadGlyphStyle(),
      activeButtonLayout(),
    );
  const refreshKeycap = () =>
    effectiveInputMode() === "gamepad"
      ? formatActionKeycap(
          "context_action",
          "gamepad",
          activeGamepadGlyphStyle(),
          activeButtonLayout(),
        )
      : "R";

  const leftPanelWidth = () => {
    const w = safeViewportSize(compact(), false, false).width;
    if (compact()) return Math.round(Math.max(200, Math.min(264, w * 0.33)));
    return Math.round(Math.max(300, Math.min(380, w * 0.31)));
  };

  // Fixed left-column bottom dock height guarantees Zero Layout Shift when previewing changes.
  const leftDockHeight = () => (compact() ? scaled(74) : scaled(116));

  // Compute responsive column count & 1:1 square card side from real measured inner width.
  const gridGap = () => scaled(12);
  const gridInnerWidth = () => {
    const measured = measuredGridWidth();
    const fallback = Math.max(
      280,
      safeViewportSize(compact(), false, false).width - leftPanelWidth() - 44 - scaled(32),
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
  const skinMediaHeight = () => Math.max(scaled(78), squareCardSide() - scaled(68));
  const capeMediaHeight = () => Math.max(scaled(88), squareCardSide() - scaled(50));

  const mySkins = () => (snapshot()?.skins ?? []).filter((s) => s.source !== "builtin");
  const officialDefaultSkins = () =>
    (snapshot()?.skins ?? []).filter((s) => s.source === "builtin");
  const ownedCapes = () => (snapshot()?.capes ?? []).filter((c) => c.id !== "none");

  const selectedCapeSummaryName = (): string => {
    const cape = selectedCapeEntry();
    return cape ? capeDisplayName(cape) : t("wardrobe.no_cape_fallback");
  };

  type MySkinSlot = { kind: "import" } | { kind: "skin"; skin: WardrobeSkinDto };

  const renderMySkinRows = (items: readonly WardrobeSkinDto[]) => {
    const cols = gridColumns();
    const slots: MySkinSlot[] = [
      { kind: "import" },
      ...items.map((skin): MySkinSlot => ({ kind: "skin", skin })),
    ];
    const rows = chunkIntoRows(slots, cols);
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
            {row.map((slot) =>
              slot.kind === "import" ? (
                <WardrobeImportSkinCard
                  cardSide={squareCardSide}
                  mediaHeight={skinMediaHeight}
                  isLoading={importing}
                  autoFocus={true}
                  onImport={handleImportSkin}
                />
              ) : (
                <WardrobeSkinCard
                  skin={slot.skin}
                  cardSide={squareCardSide}
                  mediaHeight={skinMediaHeight}
                  isPreviewing={() => draftSkinId() === slot.skin.id}
                  isEquipped={() => snapshot()?.equippedSkinId === slot.skin.id}
                  onPreview={() => previewSkin(slot.skin)}
                />
              ),
            )}
            {Array.from({ length: Math.max(0, cols - row.length) }).map(() => (
              <View style={{ flex: 1, minWidth: 0 }} />
            ))}
          </View>
        ))}
      </View>
    );
  };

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
    <View
      class="flex-1 flex-row w-full min-h-0"
      style={{
        gap: scaled(12),
        paddingLeft: scaled(16),
        paddingRight: scaled(16),
        paddingTop: scaled(12),
        paddingBottom: scaled(14),
      }}
    >
      {/* Left Column: Open Borderless 3D Character Stage + Fixed-Height Zero-Layout-Shift Dock */}
      <View
        style={{
          width: leftPanelWidth(),
          height: "100%",
          flexShrink: 0,
          minHeight: 0,
          flexDirection: "column",
          justifyContent: "space-between",
          backgroundColor: "transparent",
          paddingTop: scaled(4),
          paddingRight: scaled(4),
          gap: scaled(10),
        }}
      >
        {/* Top Floating Identity Strip */}
        <View class="flex-row items-start justify-between gap-2 shrink-0">
          <View class="flex-col" style={{ flex: 1, minWidth: 0, gap: scaled(2) }}>
            <Text class="truncate" style={{ ...TYPO.body, color: pal().textPrimary }}>
              {(() => {
                const selected = selectedSkinEntry();
                return selected
                  ? skinDisplayName(selected)
                  : t("wardrobe.current_skin_fallback");
              })()}
            </Text>
            <Text class="truncate" style={{ ...TYPO.caption, color: pal().textMuted }}>
              {`${
                effectivePreviewSlim()
                  ? t("wardrobe.model_auto_slim")
                  : t("wardrobe.model_auto_classic")
              } · ${selectedCapeSummaryName()}`}
            </Text>
          </View>
          <Tag
            tone={hasPendingChanges() ? "primary" : "info"}
            label={
              hasPendingChanges()
                ? t("wardrobe.tag_preview_unsaved")
                : t("wardrobe.tag_equipped")
            }
          />
        </View>

        {/* Open 3D Preview Stage standing directly over BackdropStage */}
        <View
          {...stagePan.panHandlers}
          accessibilityLabel={t("wardrobe.stage_3d_a11y")}
          style={{
            flex: 1,
            minHeight: compact() ? 130 : 260,
            width: "100%",
            alignItems: "center",
            justifyContent: "center",
            backgroundColor: "transparent",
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

        {/* Bottom Fixed-Height Zero-Layout-Shift Dock (Status <-> Full-Width Save / Cancel) */}
        <View
          testID="wardrobe.left_dock"
          accessibilityLabel={t("wardrobe.pending_bar_a11y")}
          style={{
            width: "100%",
            height: leftDockHeight(),
            flexShrink: 0,
            flexDirection: "column",
            justifyContent: "flex-end",
          }}
        >
          {hasPendingChanges() ? (
            <View
              style={{
                width: "100%",
                flexDirection: "column",
                gap: scaled(6),
              }}
            >
              <Text
                class="truncate"
                style={{ ...TYPO.caption, color: pal().textSecondary }}
              >
                {pendingChangeSummary()}
              </Text>
              {compact() ? (
                <View class="flex-row items-center gap-2 w-full">
                  <View style={{ flex: 1, minWidth: 0 }}>
                    <Button
                      {...cancelChangesFocus}
                      variant="secondary"
                      size="sm"
                      fullWidth={true}
                      isDisabled={saving()}
                      onPress={handleCancelChanges}
                    >
                      {t("common.cancel")}
                    </Button>
                  </View>
                  <View style={{ flex: 1, minWidth: 0 }}>
                    <Button
                      {...saveChangesFocus}
                      variant="primary"
                      size="sm"
                      fullWidth={true}
                      isLoading={saving()}
                      onPress={handleSaveChanges}
                    >
                      {t("common.save")}
                    </Button>
                  </View>
                </View>
              ) : (
                <View style={{ width: "100%", flexDirection: "column", gap: scaled(6) }}>
                  <Button
                    {...saveChangesFocus}
                    variant="primary"
                    size="sm"
                    fullWidth={true}
                    isLoading={saving()}
                    onPress={handleSaveChanges}
                  >
                    {t("common.save")}
                  </Button>
                  <Button
                    {...cancelChangesFocus}
                    variant="secondary"
                    size="sm"
                    fullWidth={true}
                    isDisabled={saving()}
                    onPress={handleCancelChanges}
                  >
                    {t("common.cancel")}
                  </Button>
                </View>
              )}
            </View>
          ) : (
            <View
              style={{
                width: "100%",
                flex: 1,
                backgroundColor: pal().level2Bg,
                borderWidth: pxBorder(2),
                borderColor: pal().border,
                paddingHorizontal: scaled(14),
                paddingVertical: compact() ? scaled(8) : scaled(12),
                flexDirection: "column",
                justifyContent: "center",
                gap: scaled(4),
              }}
            >
              <View class="flex-row items-center justify-between gap-2 w-full">
                <Text
                  class="truncate"
                  style={{ ...TYPO.meta, color: pal().textSecondary, flex: 1, minWidth: 0 }}
                >
                  {snapshot()?.isMicrosoft
                    ? t("wardrobe.dock_synced_official")
                    : t("wardrobe.dock_synced_local")}
                </Text>
                <Text style={{ ...TYPO.caption, color: "#78C257", flexShrink: 0 }}>
                  {`● ${t("wardrobe.dock_status_active")}`}
                </Text>
              </View>
              {!compact() ? (
                <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
                  {t("wardrobe.dock_idle_hint")}
                </Text>
              ) : null}
            </View>
          )}
        </View>
      </View>

      {/* Right Column: Single-Layer Beveled Wardrobe Sheet (Zero Dynamic Bottom Footer) */}
      <View
        testID="wardrobe.right_sheet"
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
        {/* Top Toolbar: Trigger-driven SegmentedControl + Shortcut-driven Utility Actions (excluded from 2D focus) */}
        <View
          style={{
            flexShrink: 0,
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            flexWrap: "wrap",
            gap: scaled(10),
            paddingHorizontal: scaled(16),
            paddingVertical: scaled(10),
            borderBottomWidth: pxBorder(2),
            borderColor: pal().border,
            backgroundColor: pal().sheetBg,
          }}
        >
          <View
            style={{
              flexDirection: "row",
              alignItems: "center",
              gap: scaled(8),
              flexShrink: 0,
            }}
          >
            {showShortcutKeycaps() ? <Keycap label={triggerPrevKeycap()} /> : null}
            <View style={{ width: scaled(240), flexShrink: 0 }}>
              <SegmentedControl
                size="sm"
                value={activeTab()}
                accessibilityLabel={t("wardrobe.tabs_a11y")}
                onChange={({ value }) => {
                  if (value === "skins" || value === "capes") {
                    switchTab(value);
                  }
                }}
              >
                <SegmentedControlItem focusable={false} value="skins">
                  {t("wardrobe.tab_skins", { count: mySkins().length })}
                </SegmentedControlItem>
                <SegmentedControlItem focusable={false} value="capes">
                  {t("wardrobe.tab_capes", { count: ownedCapes().length })}
                </SegmentedControlItem>
              </SegmentedControl>
            </View>
            {showShortcutKeycaps() ? <Keycap label={triggerNextKeycap()} /> : null}
          </View>

          <View class="flex-row items-center gap-2 shrink-0 flex-wrap">
            {activeTab() === "skins" && selectedSkinEntry()?.removable ? (
              <Button
                focusable={false}
                variant="danger"
                size="sm"
                minWidth={92}
                onPress={handleDeleteSelectedLocalSkin}
              >
                {t("wardrobe.remove_skin")}
              </Button>
            ) : null}
            <Button
              focusable={false}
              variant="neutral"
              size="sm"
              minWidth={showShortcutKeycaps() ? 104 : 76}
              isLoading={syncing()}
              suffix={showShortcutKeycaps() ? <Keycap label={refreshKeycap()} /> : undefined}
              onPress={() => refreshWardrobeInBackground(true)}
            >
              {t("common.refresh")}
            </Button>
            {!snapshot()?.isMicrosoft ? (
              <Button
                focusable={false}
                variant="gold"
                size="sm"
                minWidth={112}
                onPress={props.onOpenAccounts}
              >
                {t("wardrobe.sign_in_official")}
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

        {/* Full-Height Scrollable Square Layered Card Grid */}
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
                <View style={{ width: "100%", flexDirection: "column", gap: scaled(10) }}>
                  <SectionDividerHeader
                    title={t("wardrobe.section_my_skins")}
                    count={mySkins().length}
                  />
                  {renderMySkinRows(mySkins())}
                </View>

                {officialDefaultSkins().length > 0 ? (
                  <View style={{ width: "100%", flexDirection: "column", gap: scaled(10) }}>
                    <SectionDividerHeader
                      title={t("wardrobe.section_default_skins")}
                      count={officialDefaultSkins().length}
                      withDivider={true}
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
                      ? t("wardrobe.no_capes_microsoft")
                      : t("wardrobe.no_capes_guest")}
                  </Text>
                ) : null}
              </View>
            )}
          </View>
        </ScrollArea>
      </View>
    </View>
  );
}
