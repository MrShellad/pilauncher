import { Text, View } from "nsh";
import { isAvailable as isDesktopAvailable } from "nsh/desktop";
import { TextView } from "nsh/base";
import { Button, Dialog, ScrollArea, SideMenu, SideMenuItem, Toast } from "nsh-oreui";
import type {
  AccountDto,
  BackdropStateDto,
  PlatformSummaryDto,
  SettingsDto,
} from "ore/launcher";
import {
  SideMenuIconBox,
  SideMenuSectionLabel,
} from "../components/BedrockTwoColumnLayout";
import { LegalDocumentViewer } from "../components/LegalDocumentViewer";
import {
  focusFirstMatchingNode,
  focusNodeById,
  getScopeFocusedId,
  useFocusScope,
  useFocusable,
} from "../focus";
import { t } from "../i18n";
import { uiThemePalette } from "../layout/themePalette";
import { TYPO } from "../layout/typography";
import { pxBorder, rem, scaled } from "../layout/uiScale";
import { resolveChromeInsets, safeViewportSize } from "../layout/windowChrome";
import { ConnectivityProbeDialog } from "./settings/ConnectivityProbeDialog";
import { GameDefaultsSection, JavaRuntimeSection } from "./settings/GameSections";
import { JavaPickerDialog } from "./settings/JavaPickerDialog";
import { LauncherLogsDialog } from "./settings/LauncherLogsDialog";
import { AppearanceSection, GeneralSection, InputSection } from "./settings/LauncherSections";
import { MusicConsentDialog } from "./settings/MusicConsentDialog";
import { PanoramaConsentDialog } from "./settings/PanoramaConsentDialog";
import { NetworkSection, StorageSection } from "./settings/NetworkStorageSections";
import { AccountSection, DiagnosticsSection } from "./settings/SystemSections";
import {
  SETTINGS_NAV_GROUPS,
  SETTINGS_NAV_ITEMS,
  type SettingsSectionId,
  createSettingsUiStore,
} from "./settings/settingsState";

/** Double Golden Ratio minor share: `1 / (1 + φ²) ≈ 0.276393` (`Left : Right ≈ 1 : 2.618`). */
const GOLDEN_SQUARED_MINOR = 1 / (1 + ((1 + Math.sqrt(5)) / 2) ** 2);

/**
 * Computes responsive centered Settings container & column widths:
 * - Avoids 100% full-bleed stretching on wide monitors (centers within ~78% of viewport up to
 *   `rem(152)`), while still letting the right content pane grow smoothly as the window widens;
 * - Keeps the left sidebar compact (`1 : φ²` ≈ `27.6% : 72.4%`, capped at `rem(30)`) so
 *   navigation labels never sit in an oversized empty column and the right sheet stays spacious.
 */
function computeSettingsLayout(): {
  containerMaxWidth: number | undefined;
  sidebarWidth: number;
  gap: number;
  isMobileFlush: boolean;
} {
  if (!isDesktopAvailable) {
    const safeW = safeViewportSize(true).width;
    const sidebarWidth = Math.max(152, Math.min(176, Math.round(safeW * 0.25)));
    return {
      containerMaxWidth: undefined,
      sidebarWidth,
      gap: 0,
      isMobileFlush: true,
    };
  }

  const vw = safeViewportSize().width;
  const gap = scaled(14);
  const available = Math.max(480, vw - 32);
  const wideTarget =
    vw <= 1280
      ? available
      : Math.min(available, Math.round(Math.max(1200, vw * 0.78)));
  const containerMaxWidth = Math.min(wideTarget, Math.max(1200, rem(152)));

  const inner = Math.max(420, containerMaxWidth - gap);
  const rawSidebar = Math.round(inner * GOLDEN_SQUARED_MINOR);
  const minSidebar = Math.min(Math.round(inner * 0.34), rem(22));
  const maxSidebar = Math.min(Math.round(inner * 0.32), rem(30));
  const sidebarWidth = Math.max(minSidebar, Math.min(maxSidebar, rawSidebar));

  return { containerMaxWidth, sidebarWidth, gap, isMobileFlush: false };
}

export interface SettingsPageProps {
  platformInfo: PlatformSummaryDto;
  settings: () => SettingsDto;
  accounts: () => AccountDto[];
  selectedInstanceId?: () => string | null;
  peekBackdropState?: () => BackdropStateDto;
  initialSection?: SettingsSectionId;
  section?: () => SettingsSectionId;
  onSelectSection?: (section: SettingsSectionId) => void;
  onSettingsChange?: (next: SettingsDto) => void;
  onBackdropChange?: (next: BackdropStateDto) => void;
  onChangeUiScale: (scale: number) => void;
  onChangeDefaultMemoryMaxMb: (memoryMaxMb: number) => void;
  onBuildDiagnostics: () => string;
  onOpenLogin: () => void;
  onSelectAccount: (id: string) => void;
  onLogoutAccount: (id: string) => void;
  onRestartOnboarding?: () => void;
}

/**
 * Global Launcher Settings page modeled after Minecraft Bedrock 1.27 `SettingsScreen`:
 * - Left column (`SideMenu`): 4 semantic groups (`启动器 / 游戏 / 网络与存储 / 系统`), 9 tabs.
 * - Right column: Unified `#48494A` bordered OreUI sheet with multi-tier linked backgrounds.
 * - Toast overlay is anchored cleanly at bottom-right (`position: "absolute"`) so it never
 *   stretches or pushes the two-column flex layout.
 */
export function SettingsPage(props: SettingsPageProps) {
  const store = createSettingsUiStore(props);

  const SETTINGS_SCOPE_ID = "settings";
  useFocusScope({
    id: SETTINGS_SCOPE_ID,
    navigationMode: "vertical_rows",
    get defaultFocusId() {
      return `settings.nav.${store.activeSection()}`;
    },
    verticalGroup: (nodeId) =>
      nodeId.startsWith("settings.nav.") ? "sidebar" : "content",
    onDirectionOverride: (direction, currentId) => {
      // Pressing Right from the left sidebar — or immediately on first entry into Settings —
      // jumps directly to the topmost enabled setting in the right pane on the very first press.
      if (
        direction === "right" &&
        (currentId === null || currentId.startsWith("settings.nav."))
      ) {
        return focusFirstMatchingNode(
          SETTINGS_SCOPE_ID,
          (id) => !id.startsWith("settings.nav."),
        );
      }
      return false;
    },
    onPaneBoundary: (direction, currentId) => {
      if (direction === "left" && !currentId.startsWith("settings.nav.")) {
        return focusNodeById(SETTINGS_SCOPE_ID, `settings.nav.${store.activeSection()}`);
      }
      return false;
    },
    onBack: () => {
      const currentFocus = getScopeFocusedId(SETTINGS_SCOPE_ID);
      if (currentFocus && !currentFocus.startsWith("settings.nav.")) {
        focusNodeById(SETTINGS_SCOPE_ID, `settings.nav.${store.activeSection()}`);
        return true;
      }
      return false;
    },
    legend: () => {
      const currentFocus = getScopeFocusedId(SETTINGS_SCOPE_ID);
      const inRightPane = Boolean(currentFocus && !currentFocus.startsWith("settings.nav."));
      return inRightPane
        ? [
            { action: "confirm", label: t("settings.page.legend_toggle_adjust") },
            { action: "tab_next", label: t("legend.switch_page") },
            { action: "back", label: t("settings.page.legend_back_sidebar") },
          ]
        : [
            { action: "confirm", label: t("settings.page.legend_confirm_category") },
            { action: "right", label: t("settings.page.legend_enter_settings") },
            { action: "tab_next", label: t("legend.switch_page") },
            { action: "back", label: t("legend.back") },
          ];
    },
  });

  // Destructive & info modal traps inside SettingsPage (default focus on safe Cancel/Close).
  const CACHE_SCOPE_ID = "dialog.settings.clear_cache";
  useFocusScope(
    {
      id: CACHE_SCOPE_ID,
      trap: true,
      defaultFocusId: "clear_cache.cancel",
      onBack: () => store.clearCacheDialogOpen.set(false),
      legend: () => [
        { action: "confirm", label: t("legend.confirm") },
        { action: "back", label: t("common.cancel") },
      ],
    },
    () => store.clearCacheDialogOpen(),
  );
  const confirmClearCacheFocus = useFocusable(CACHE_SCOPE_ID, "clear_cache.confirm", {
    isDisabled: () => store.isClearingCache(),
    onActivate: () => void store.clearDownloadTempCache(),
  });
  const cancelClearCacheFocus = useFocusable(CACHE_SCOPE_ID, "clear_cache.cancel", {
    autoFocus: true,
    onActivate: () => store.clearCacheDialogOpen.set(false),
  });

  const TOKENS_SCOPE_ID = "dialog.settings.clear_tokens";
  useFocusScope(
    {
      id: TOKENS_SCOPE_ID,
      trap: true,
      defaultFocusId: "clear_tokens.cancel",
      onBack: () => store.clearTokensDialogOpen.set(false),
      legend: () => [
        { action: "confirm", label: t("legend.confirm") },
        { action: "back", label: t("common.cancel") },
      ],
    },
    () => store.clearTokensDialogOpen(),
  );
  const confirmClearTokens = () => {
    for (const acc of store.accounts()) {
      store.onLogoutAccount(acc.id);
    }
    store.clearTokensDialogOpen.set(false);
    store.showToast(
      t("settings.page.tokens_cleared_title"),
      t("settings.page.tokens_cleared_desc"),
      "success",
    );
  };
  const confirmClearTokensFocus = useFocusable(TOKENS_SCOPE_ID, "clear_tokens.confirm", {
    onActivate: confirmClearTokens,
  });
  const cancelClearTokensFocus = useFocusable(TOKENS_SCOPE_ID, "clear_tokens.cancel", {
    autoFocus: true,
    onActivate: () => store.clearTokensDialogOpen.set(false),
  });

  const NOTICES_SCOPE_ID = "dialog.settings.notices";
  useFocusScope(
    {
      id: NOTICES_SCOPE_ID,
      trap: true,
      defaultFocusId: "notices.close",
      onBack: () => store.noticesDialogOpen.set(false),
      legend: () => [
        { action: "confirm", label: t("common.close") },
        { action: "back", label: t("legend.back") },
      ],
    },
    () => store.noticesDialogOpen(),
  );
  const closeNoticesFocus = useFocusable(NOTICES_SCOPE_ID, "notices.close", {
    autoFocus: true,
    onActivate: () => store.noticesDialogOpen.set(false),
  });

  const LEGAL_DIALOG_SCOPE_ID = "dialog.settings.legal";
  useFocusScope(
    {
      id: LEGAL_DIALOG_SCOPE_ID,
      trap: true,
      defaultFocusId: "settings_legal.close",
      onBack: () => store.legalDialogOpen.set(false),
      legend: () => [
        { action: "confirm", label: t("common.close") },
        { action: "back", label: t("legend.back") },
      ],
    },
    () => store.legalDialogOpen(),
  );
  const closeLegalFocus = useFocusable(LEGAL_DIALOG_SCOPE_ID, "settings_legal.close", {
    autoFocus: true,
    onActivate: () => store.legalDialogOpen.set(false),
  });

  const RESET_ALL_SCOPE_ID = "dialog.settings.reset_all";
  useFocusScope(
    {
      id: RESET_ALL_SCOPE_ID,
      trap: true,
      defaultFocusId: "reset_all.cancel",
      onBack: () => store.resetAllDialogOpen.set(false),
      legend: () => [
        { action: "confirm", label: t("legend.confirm") },
        { action: "back", label: t("common.cancel") },
      ],
    },
    () => store.resetAllDialogOpen(),
  );
  const confirmResetAllFocus = useFocusable(RESET_ALL_SCOPE_ID, "reset_all.confirm", {
    isDisabled: () => store.isResettingAll(),
    onActivate: store.resetAllSettings,
  });
  const cancelResetAllFocus = useFocusable(RESET_ALL_SCOPE_ID, "reset_all.cancel", {
    autoFocus: true,
    onActivate: () => store.resetAllDialogOpen.set(false),
  });

  return (
    <View
      style={{
        flex: 1,
        width: "100%",
        maxWidth: computeSettingsLayout().containerMaxWidth,
        alignSelf: "center",
        position: "relative",
        minHeight: 0,
      }}
    >
      <View
        style={{
          flex: 1,
          width: "100%",
          height: "100%",
          flexDirection: "row",
          gap: computeSettingsLayout().gap,
          minHeight: 0,
        }}
      >
        {/* Left Column: Bedrock `LX` SideMenu with 4 grouped sections */}
        <View
          style={{
            width: computeSettingsLayout().sidebarWidth,
            height: "100%",
            flexShrink: 0,
            minHeight: 0,
          }}
        >
          <SideMenu
            flush={computeSettingsLayout().isMobileFlush}
            accessibilityLabel={t("settings.nav.sidebar_a11y")}
          >
            <View
              style={{
                flexDirection: "column",
                width: "100%",
                paddingTop: computeSettingsLayout().isMobileFlush
                  ? resolveChromeInsets(true).top
                  : 0,
                paddingBottom: computeSettingsLayout().isMobileFlush
                  ? resolveChromeInsets(true).bottom + 8
                  : 0,
              }}
            >
              {SETTINGS_NAV_GROUPS.map((group, groupIdx) => {
                const items = SETTINGS_NAV_ITEMS.filter((item) => item.group === group.id);
                return (
                  <View style={{ flexDirection: "column", width: "100%" }}>
                    <SideMenuSectionLabel
                      label={group.label}
                      first={groupIdx === 0}
                    />
                    {items.map((item) => {
                      const navFocus = useFocusable(
                        SETTINGS_SCOPE_ID,
                        `settings.nav.${item.id}`,
                        {
                          autoFocus: item.id === "general",
                          onActivate: () => store.selectSection(item.id),
                        },
                      );
                      return (
                        <SideMenuItem
                          {...navFocus}
                          label={item.label}
                          isSelected={store.activeSection() === item.id}
                          leading={
                            <SideMenuIconBox
                              icon={item.icon}
                              accentBg={item.accentBg}
                              accentBorder={item.accentBorder}
                              iconColor={item.iconColor}
                            />
                          }
                          onPress={() => store.selectSection(item.id)}
                        />
                      );
                    })}
                  </View>
                );
              })}
            </View>
          </SideMenu>
        </View>

        {/* Right Column: Unified Bedrock Settings Sheet (edge-to-edge full-bleed on mobile,
            framed Bedrock sheet card on desktop / Steam Deck) */}
        <View
          class="flex-1 min-w-0 h-full flex-col"
          style={{
            backgroundColor: computeSettingsLayout().isMobileFlush
              ? uiThemePalette().sheetBg
              : "transparent",
          }}
        >
          <ScrollArea accessibilityLabel={t("settings.nav.content_a11y")}>
            <View
              style={{
                width: "100%",
                paddingTop: computeSettingsLayout().isMobileFlush
                  ? resolveChromeInsets(true).top
                  : pxBorder(2),
                paddingRight: computeSettingsLayout().isMobileFlush
                  ? resolveChromeInsets(true).right
                  : 0,
                paddingBottom: computeSettingsLayout().isMobileFlush
                  ? resolveChromeInsets(true).bottom + 12
                  : 0,
                flexDirection: "column",
              }}
            >
              <View
                style={{
                  width: "100%",
                  backgroundColor: uiThemePalette().sheetBg,
                  borderWidth: computeSettingsLayout().isMobileFlush ? 0 : pxBorder(2),
                  borderColor: uiThemePalette().border,
                  flexDirection: "column",
                  marginBottom: computeSettingsLayout().isMobileFlush ? 0 : rem(1.6),
                }}
              >
                {store.activeSection() === "general" ? <GeneralSection store={store} /> : null}
                {store.activeSection() === "appearance" ? <AppearanceSection store={store} /> : null}
                {store.activeSection() === "input" ? <InputSection store={store} /> : null}
                {store.activeSection() === "java_runtime" ? <JavaRuntimeSection store={store} /> : null}
                {store.activeSection() === "game_defaults" ? <GameDefaultsSection store={store} /> : null}
                {store.activeSection() === "network" ? <NetworkSection store={store} /> : null}
                {store.activeSection() === "storage" ? <StorageSection store={store} /> : null}
                {store.activeSection() === "account" ? <AccountSection store={store} /> : null}
                {store.activeSection() === "diagnostics" ? <DiagnosticsSection store={store} /> : null}
              </View>
            </View>
          </ScrollArea>
        </View>
      </View>

      {/* Modal Dialog: Select System or Launcher-Managed Java */}
      <JavaPickerDialog store={store} />

      {/* Interactive Modal Dialog: DNS / Source / CDN / Proxy Connectivity Diagnostics */}
      <ConnectivityProbeDialog store={store} />

      {/* Modal Dialog: Live Redacted Launcher Log Viewer */}
      <LauncherLogsDialog store={store} />

      {/* Explicit Informed-Consent Modal for Read-Only Local Official Menu Music */}
      <MusicConsentDialog store={store} />

      {/* Explicit Informed-Consent Modal for Read-Only Local Official Minecraft Panorama */}
      <PanoramaConsentDialog store={store} />

      {/* Confirm Dialog: Purge Cache */}
      <Dialog
        open={store.clearCacheDialogOpen()}
        title={t("settings.page.clear_cache_title")}
        footerLayout="stacked"
        onOpenChange={({ open }) => store.clearCacheDialogOpen.set(open)}
        footer={
          <View class="flex-col gap-2 w-full">
            <Button
              {...confirmClearCacheFocus}
              variant="danger"
              size="md"
              fullWidth={true}
              isLoading={store.isClearingCache()}
              onPress={() => void store.clearDownloadTempCache()}
            >
              {t("settings.page.clear_cache_confirm")}
            </Button>
            <Button
              {...cancelClearCacheFocus}
              variant="secondary"
              size="md"
              fullWidth={true}
              onPress={() => store.clearCacheDialogOpen.set(false)}
            >
              {t("common.cancel")}
            </Button>
          </View>
        }
      >
        <Text style={TYPO.bodyDimmer}>
          {t("settings.page.clear_cache_desc")}
        </Text>
      </Dialog>

      {/* Confirm Dialog: Clear Cached Auth Tokens */}
      <Dialog
        open={store.clearTokensDialogOpen()}
        title={t("settings.page.clear_tokens_title")}
        footerLayout="stacked"
        onOpenChange={({ open }) => store.clearTokensDialogOpen.set(open)}
        footer={
          <View class="flex-col gap-2 w-full">
            <Button
              {...confirmClearTokensFocus}
              variant="danger"
              size="md"
              fullWidth={true}
              onPress={confirmClearTokens}
            >
              {t("settings.page.clear_tokens_confirm")}
            </Button>
            <Button
              {...cancelClearTokensFocus}
              variant="secondary"
              size="md"
              fullWidth={true}
              onPress={() => store.clearTokensDialogOpen.set(false)}
            >
              {t("common.cancel")}
            </Button>
          </View>
        }
      >
        <Text style={TYPO.bodyDimmer}>
          {t("settings.page.clear_tokens_desc")}
        </Text>
      </Dialog>

      {/* Confirm Dialog: Reset All Settings (Alpha Developer Tool — default focus on safe Cancel) */}
      <Dialog
        open={store.resetAllDialogOpen()}
        title={t("settings.page.reset_all_title")}
        footerLayout="stacked"
        onOpenChange={({ open }) => store.resetAllDialogOpen.set(open)}
        footer={
          <View class="flex-col gap-2 w-full">
            <Button
              {...confirmResetAllFocus}
              variant="danger"
              size="md"
              fullWidth={true}
              isLoading={store.isResettingAll()}
              onPress={store.resetAllSettings}
            >
              {t("settings.page.reset_all_confirm")}
            </Button>
            <Button
              {...cancelResetAllFocus}
              variant="secondary"
              size="md"
              fullWidth={true}
              onPress={() => store.resetAllDialogOpen.set(false)}
            >
              {t("common.cancel")}
            </Button>
          </View>
        }
      >
        <Text style={TYPO.bodyDimmer}>
          {t("settings.page.reset_all_desc")}
        </Text>
      </Dialog>

      {/* Dialog: Third-Party Open Source Notices (live SSOT from THIRD_PARTY_NOTICES.md) */}
      <Dialog
        open={store.noticesDialogOpen()}
        title={t("settings.page.notices_title")}
        footerLayout="stacked"
        maxWidth={640}
        onOpenChange={({ open }) => store.noticesDialogOpen.set(open)}
        footer={
          <Button
            {...closeNoticesFocus}
            variant="secondary"
            size="md"
            fullWidth={true}
            onPress={() => store.noticesDialogOpen.set(false)}
          >
            {t("common.close")}
          </Button>
        }
      >
        <View
          style={{
            width: "100%",
            height: 380,
            flexDirection: "column",
            backgroundColor: "#242425",
            borderWidth: 2,
            borderColor: "#1E1E1F",
            paddingHorizontal: 14,
            paddingVertical: 12,
          }}
        >
          <ScrollArea accessibilityLabel={t("settings.page.notices_scroll_a11y")}>
            <TextView
              markdown={store.thirdPartyNoticesText()}
              selectable={true}
              links="open"
              codeBlockScrollbar={false}
              styles={{
                root: {
                  gap: 10,
                  fontSize: 14,
                  lineHeight: 20,
                  color: "#D0D1D4",
                },
                heading1: {
                  fontSize: 18,
                  lineHeight: 24,
                  fontWeight: "400",
                  color: "#FFFFFF",
                },
                heading2: {
                  fontSize: 16,
                  lineHeight: 22,
                  fontWeight: "400",
                  color: "#FFFFFF",
                  marginTop: 4,
                },
                heading3: {
                  fontSize: 14,
                  lineHeight: 20,
                  fontWeight: "400",
                  color: "#E6E8EB",
                },
                strong: {
                  fontWeight: "400",
                  color: "#FFFFFF",
                },
                code: {
                  color: "#FFD953",
                  backgroundColor: "#141517",
                  paddingHorizontal: 4,
                },
                link: {
                  color: "#7CC6FF",
                },
                list: {
                  gap: 4,
                },
                listMarker: {
                  color: "#6CC349",
                },
              }}
            />
          </ScrollArea>
        </View>
      </Dialog>

      {/* Dialog: User Agreement & Privacy Policy (shared SSOT with OOBE legal gate) */}
      <Dialog
        open={store.legalDialogOpen()}
        title={t("settings.page.legal_title")}
        footerLayout="stacked"
        maxWidth={680}
        onOpenChange={({ open }) => store.legalDialogOpen.set(open)}
        footer={
          <Button
            {...closeLegalFocus}
            variant="secondary"
            size="md"
            fullWidth={true}
            onPress={() => store.legalDialogOpen.set(false)}
          >
            {t("common.close")}
          </Button>
        }
      >
        <View
          style={{
            width: "100%",
            height: Math.min(390, Math.max(180, safeViewportSize(true).height - 160)),
            flexDirection: "column",
          }}
        >
          <LegalDocumentViewer
            scopeId={LEGAL_DIALOG_SCOPE_ID}
            groupId="settings_legal.tabs"
            locale={() => store.settings().locale || "system"}
          />
        </View>
      </Dialog>

      {/* Floating Bottom-Right Toast Overlay (never pushes or covers the two-column layout) */}
      {store.toastOpen() ? (
        <View
          style={{
            position: "absolute",
            right: rem(1.6),
            bottom: rem(1.6),
            width: Math.min(rem(42), Math.max(240, safeViewportSize().width - 32)),
            maxWidth: Math.min(rem(42), Math.max(240, safeViewportSize().width - 32)),
            zIndex: 50,
          }}
        >
          <Toast
            open={true}
            title={store.toastTitle()}
            description={store.toastDesc()}
            tone={store.toastTone()}
            onDismiss={store.dismissToast}
          />
        </View>
      ) : null}
    </View>
  );
}
