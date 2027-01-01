import { Text, View, signal } from "nsh";
import { Button, Dialog, IconButton, ScrollArea, Toast } from "nsh-oreui";
import {
  packTransferBridge,
  type AccountDto,
  type InstanceDto,
  type LaunchResultDto,
  type ResolvedInstanceThemeDto,
  type SettingsDto,
} from "../bridge";
import { HeroLogo } from "../components/HeroLogo";
import { InstanceSelectorDialog } from "../components/InstanceSelectorDialog";
import { OreIcon, type OreIconName } from "../components/OreIcon";
import { PlayerHeadAvatar } from "../components/PlayerHeadAvatar";
import { SkinShowcasePanel } from "../components/SkinShowcasePanel";
import { formatLoaderLabel } from "../data/gameVersions";
import { useFocusScope, useFocusable } from "../focus";
import { t } from "../i18n";
import type { LayoutMetrics } from "../layout/breakpoints";
import { uiThemePalette } from "../layout/themePalette";
import { TYPO } from "../layout/typography";
import { pxBorder, rem, scaled } from "../layout/uiScale";
import { safeViewportSize } from "../layout/windowChrome";
import { triggerHapticImpact, triggerHapticNotification } from "../utils/haptics";
import { resolveInstanceLaunchCta } from "../utils/instanceVisuals";

interface HomePageProps {
  instances: () => InstanceDto[];
  selectedInstanceId: () => string | null;
  activeAccount: () => AccountDto | null;
  settings: () => SettingsDto;
  /** Optional resolved `.pipack` visual theme (HeroLogo + HomePage layout preset & slots). */
  instanceTheme?: () => ResolvedInstanceThemeDto | null;
  metrics: () => LayoutMetrics;
  isSteamDeck: boolean;
  onSelectInstance: (id: string) => void;
  onDeployInstance: (id: string) => void;
  onLaunchInstance: (id: string) => Promise<LaunchResultDto>;
  onStopInstance: (id: string) => boolean;
  onRequireLogin: () => void;
  onOpenTaskDrawer: () => void;
  onOpenAccounts: () => void;
  onOpenWardrobe: () => void;
  onOpenInstanceDetail: (instanceId: string) => void;
  onOpenCreateInstance?: () => void;
}

function instanceStatusLabel(status: string): string {
  switch (status) {
    case "ready":
      return t("home.status.ready");
    case "installing":
      return t("home.status.installing");
    case "broken":
      return t("home.status.broken");
    case "running":
      return t("home.status.running");
    default:
      return t("home.status.draft");
  }
}

function formatPlayHours(totalSecs: number): string {
  if (!Number.isFinite(totalSecs) || totalSecs <= 0) {
    return t("home.playtime_hours_zero");
  }
  const hours = totalSecs / 3600;
  if (hours < 0.1) {
    return t("home.playtime_minutes", {
      count: Math.max(1, Math.round(totalSecs / 60)),
    });
  }
  return t("home.playtime_hours", { count: hours.toFixed(1) });
}

function safeOreIcon(name: string): OreIconName {
  if (name === "info" || name === "globe" || name === "package-open") {
    return name;
  }
  return "globe";
}

/**
 * Bedrock / PiLauncher-inspired Home Page supporting 4 verified `.pipack` declarative presets:
 * - `classic_bedrock` (default): centered HeroLogo + centered 3-tier stack + corner stats & 3D skin
 * - `editorial_left`: left vertical column leaving ~60% right scenic showcase
 * - `showcase_right`: mirrored right vertical column leaving ~60% left scenic showcase
 * - `cinematic_bottom`: elevated HeroLogo + compact single-row bottom action dock (falls back to
 *   `classic_bedrock` automatically on compact Android landscape viewports).
 */
export function HomePage(props: HomePageProps) {
  const selectorOpen = signal(false);
  const notesOpen = signal(false);
  const launching = signal(false);
  const toastOpen = signal(false);
  const toastTone = signal<"info" | "success" | "warning" | "danger">("info");
  const toastTitle = signal("");
  const toastDesc = signal("");

  const selectedInstance = (): InstanceDto | null => {
    const list = props.instances();
    if (list.length === 0) return null;
    const id = props.selectedInstanceId();
    return list.find((item) => item.id === id) ?? list[0];
  };

  const activeTheme = () => props.instanceTheme?.() ?? null;
  const homeLayout = () => activeTheme()?.homeLayout ?? null;

  const effectivePreset = () => {
    const raw = homeLayout()?.preset ?? "classic_bedrock";
    const safeVp = safeViewportSize(props.metrics().compactHeight);
    if (raw === "cinematic_bottom" && (props.metrics().compactHeight || safeVp.width < 760)) {
      return "classic_bedrock";
    }
    if ((raw === "editorial_left" || raw === "showcase_right") && safeVp.width < 640) {
      return "classic_bedrock";
    }
    return raw;
  };

  const effectiveHeroAlign = (): "center" | "left" | "right" => {
    const preset = effectivePreset();
    if (preset === "editorial_left") return "left";
    if (preset === "showcase_right") return "right";
    const declared = homeLayout()?.heroAlign;
    if (declared === "left" || declared === "right" || declared === "center") {
      return declared;
    }
    return "center";
  };

  const statsVisibility = () => homeLayout()?.statsVisibility ?? "full";
  const showSkin3d = () =>
    props.settings().showHomeSkin3d && homeLayout()?.skin3dVisibility !== "hidden";

  const showToast = (
    tone: "info" | "success" | "warning" | "danger",
    title: string,
    desc: string,
  ) => {
    toastTone.set(tone);
    toastTitle.set(title);
    toastDesc.set(desc);
    toastOpen.set(true);
  };

  const handleLaunchPress = () => {
    triggerHapticImpact("medium");
    const target = selectedInstance();
    if (target === null) {
      if (props.settings().onboardingCompleted && props.onOpenCreateInstance) {
        props.onOpenCreateInstance();
      } else {
        selectorOpen.set(true);
      }
      return;
    }
    if (target.status === "installing") {
      props.onOpenTaskDrawer();
      return;
    }
    if (target.status === "running") {
      props.onStopInstance(target.id);
      showToast(
        "warning",
        t("home.toast.stopping_title", { name: target.name }),
        t("home.toast.stopping_desc"),
      );
      return;
    }
    if (target.status === "broken") {
      props.onDeployInstance(target.id);
      showToast(
        "info",
        t("instanceDetail.state.repair_title", { name: target.name }),
        t("instanceDetail.state.repair_desc", { version: target.gameVersion }),
      );
      return;
    }
    if (target.status === "draft") {
      props.onDeployInstance(target.id);
      showToast(
        "info",
        t("home.toast.deploying_title", { name: target.name }),
        t("home.toast.deploying_desc", {
          version: target.gameVersion,
          loader: formatLoaderLabel(target.loaderKind, target.loaderVersion),
        }),
      );
      return;
    }
    if (props.activeAccount() === null) {
      props.onRequireLogin();
      showToast(
        "info",
        t("home.toast.login_required_title"),
        t("home.toast.login_required_desc"),
      );
      return;
    }
    if (launching()) return;
    launching.set(true);
    void props
      .onLaunchInstance(target.id)
      .then((res) => {
        triggerHapticNotification("success");
        const pidLabel =
          res.pid != null ? t("home.toast.launched_desc_pid", { pid: res.pid }) : "";
        showToast(
          "success",
          t("home.toast.launched_title", { name: target.name }),
          t("home.toast.launched_desc", {
            username: res.username,
            java: res.javaVersion,
            pid: pidLabel,
          }),
        );
      })
      .catch((err) => {
        triggerHapticNotification("error");
        showToast(
          "danger",
          t("home.toast.launch_failed_title", { name: target.name }),
          err instanceof Error ? err.message : String(err),
        );
      })
      .finally(() => {
        launching.set(false);
      });
  };

  const HOME_SCOPE_ID = "home";
  const NOTES_SCOPE_ID = "dialog.pipack_notes";

  const launchCta = () =>
    resolveInstanceLaunchCta({
      surface: "home",
      instance: selectedInstance(),
      launching: launching(),
      onboardingCompleted: props.settings().onboardingCompleted,
    });

  useFocusScope({
    id: HOME_SCOPE_ID,
    defaultFocusId: "home.launch",
    onPrimaryAction: handleLaunchPress,
    onContextAction: props.onOpenAccounts,
    legend: () => [
      { action: "confirm", label: t("legend.confirm") },
      { action: "primary_action", label: launchCta().legendLabel },
      { action: "context_action", label: t("home.legend_accounts") },
      { action: "tab_next", label: t("legend.switch_page") },
    ],
  });

  useFocusScope(
    {
      id: NOTES_SCOPE_ID,
      trap: true,
      defaultFocusId: "pipack_notes.close",
      onBack: () => notesOpen.set(false),
      legend: () => [{ action: "back", label: t("common.close") }],
    },
    () => notesOpen(),
  );

  const notesCloseFocus = useFocusable(NOTES_SCOPE_ID, "pipack_notes.close", {
    autoFocus: true,
    onActivate: () => notesOpen.set(false),
  });

  const quickSwitchFocus = useFocusable(HOME_SCOPE_ID, "home.quick_switch", {
    onActivate: () => selectorOpen.set(true),
  });
  const profileFocus = useFocusable(HOME_SCOPE_ID, "home.profile", {
    onActivate: props.onOpenAccounts,
  });
  const launchFocus = useFocusable(HOME_SCOPE_ID, "home.launch", {
    autoFocus: true,
    onActivate: handleLaunchPress,
  });
  const handleOpenInstanceDetail = () => {
    const target = selectedInstance();
    if (target === null) {
      selectorOpen.set(true);
      return;
    }
    props.onOpenInstanceDetail(target.id);
  };
  const selectInstanceFocus = useFocusable(HOME_SCOPE_ID, "home.select_instance", {
    onActivate: () => selectorOpen.set(true),
  });
  const instanceDetailFocus = useFocusable(HOME_SCOPE_ID, "home.instance_detail", {
    onActivate: handleOpenInstanceDetail,
  });
  const notesBtnFocus = useFocusable(HOME_SCOPE_ID, "home.pack_notes", {
    onActivate: () => notesOpen.set(true),
  });

  const versionBadgeLabel = () => {
    const inst = selectedInstance();
    if (!inst) return null;
    return `MC ${inst.gameVersion} · ${formatLoaderLabel(inst.loaderKind, inst.loaderVersion)}`;
  };

  const renderStatsBlock = (compactOnly = false) => {
    if (statsVisibility() === "hidden") return null;
    const compact = compactOnly || props.metrics().compactHeight || statsVisibility() === "compact";
    const isLightSolid = props.settings().backdropMode === "off" && uiThemePalette().isLight;
    return (
      <View style={{ flexDirection: "column", gap: compact ? 4 : scaled(10) }}>
        <View style={{ flexDirection: "column", gap: 2 }}>
          <Text
            style={{
              fontSize: rem(1.2),
              fontWeight: "400",
              color: isLightSolid ? uiThemePalette().textCaption : "rgba(220, 222, 226, 0.78)",
            }}
          >
            {t("home.playtime_label")}
          </Text>
          <Text
            style={{
              fontSize: compact ? rem(1.6) : rem(2.0),
              fontWeight: "400",
              color: isLightSolid ? uiThemePalette().textPrimary : "#FFFFFF",
            }}
          >
            {formatPlayHours(selectedInstance()?.totalPlaySecs ?? 0)}
          </Text>
        </View>
        {!compact ? (
          <View style={{ flexDirection: "column", gap: 2 }}>
            <Text
              style={{
                fontSize: rem(1.2),
                fontWeight: "400",
                color: isLightSolid ? uiThemePalette().textCaption : "rgba(220, 222, 226, 0.78)",
              }}
            >
              {t("home.last_played_label")}
            </Text>
            <Text
              style={{
                fontSize: rem(1.6),
                fontWeight: "400",
                color: isLightSolid ? uiThemePalette().textPrimary : "#FFFFFF",
              }}
            >
              {selectedInstance()
                ? `${instanceStatusLabel(selectedInstance()?.status ?? "draft")} · ${selectedInstance()?.gameVersion}`
                : t("home.never_played")}
            </Text>
          </View>
        ) : null}
      </View>
    );
  };

  const renderProfileButtons = () => (
    <View style={{ flexDirection: "row", alignItems: "center", gap: scaled(8) }}>
      <IconButton
        {...quickSwitchFocus}
        variant="secondary"
        size={props.metrics().compactHeight ? "sm" : "md"}
        accessibilityLabel={t("home.quick_switch_a11y")}
        onPress={() => selectorOpen.set(true)}
      >
        <OreIcon
          name="grid"
          size={props.metrics().compactHeight ? 16 : scaled(18)}
          color="#1E1E1F"
        />
      </IconButton>
      <Button
        {...profileFocus}
        variant="secondary"
        size={props.metrics().compactHeight ? "sm" : "md"}
        minWidth={props.metrics().compactHeight ? 104 : 140}
        prefix={
          <PlayerHeadAvatar
            mcUuid={() => props.activeAccount()?.mcUuid ?? null}
            name={() => props.activeAccount()?.username ?? "Steve"}
            size={() => (props.metrics().compactHeight ? 20 : scaled(24))}
          />
        }
        onPress={props.onOpenAccounts}
      >
        {props.activeAccount()?.username ?? t("home.profile_button")}
      </Button>
    </View>
  );

  const renderPackExtrasRow = () => {
    const layout = homeLayout();
    const hasNotes = Boolean(layout?.notesMarkdown);
    const links = layout?.links ?? [];
    if (!hasNotes && links.length === 0) return null;
    return (
      <View
        style={{
          width: "100%",
          flexDirection: "row",
          flexWrap: "wrap",
          gap: scaled(8),
        }}
      >
        {hasNotes ? (
          <Button
            {...notesBtnFocus}
            variant="neutral"
            size="sm"
            prefix={<OreIcon name="info" size={14} color="#FFFFFF" />}
            onPress={() => notesOpen.set(true)}
          >
            {t("home.pipack_notes_btn")}
          </Button>
        ) : null}
        {links.map((lnk, idx) => {
          const linkFocus = useFocusable(HOME_SCOPE_ID, `home.pack_link.${idx}`, {
            onActivate: () => void packTransferBridge.openHttpsUrl(lnk.url),
          });
          return (
            <Button
              {...linkFocus}
              variant="neutral"
              size="sm"
              prefix={<OreIcon name={safeOreIcon(lnk.icon)} size={14} color="#FFFFFF" />}
              onPress={() => void packTransferBridge.openHttpsUrl(lnk.url)}
            >
              {lnk.label}
            </Button>
          );
        })}
      </View>
    );
  };

  const renderActionStack = (widthPx: number) => (
    <View
      style={{
        width: widthPx,
        flexDirection: "column",
        gap: props.metrics().compactHeight ? scaled(8) : scaled(10),
      }}
    >
      <Button
        {...launchFocus}
        variant={launchCta().variant}
        size={props.metrics().compactHeight ? "md" : "lg"}
        fullWidth={true}
        isLoading={launchCta().isLoading}
        prefix={
          <OreIcon
            name={launchCta().icon}
            size={props.metrics().compactHeight ? 16 : scaled(18)}
            color={launchCta().iconColor}
          />
        }
        onPress={handleLaunchPress}
      >
        {launchCta().label}
      </Button>

      <Button
        {...selectInstanceFocus}
        variant="secondary"
        size={props.metrics().compactHeight ? "sm" : "md"}
        fullWidth={true}
        onPress={() => selectorOpen.set(true)}
      >
        {selectedInstance()
          ? t("home.select_instance_named", { name: selectedInstance()?.name ?? "" })
          : t("home.select_instance")}
      </Button>

      <Button
        {...instanceDetailFocus}
        variant="neutral"
        size="sm"
        fullWidth={true}
        onPress={handleOpenInstanceDetail}
      >
        {t("home.instance_detail")}
      </Button>

      {renderPackExtrasRow()}
    </View>
  );

  const renderSkinCorner = () =>
    showSkin3d() ? (
      <SkinShowcasePanel
        username={() => props.activeAccount()?.username ?? "Steve"}
        mcUuid={() => props.activeAccount()?.mcUuid ?? null}
        fallbackSkinUrl={() => props.activeAccount()?.avatarUrl ?? null}
        compact={() => props.metrics().compactHeight}
        reducedMotion={() => props.settings().reducedMotion}
        onOpenWardrobe={props.onOpenWardrobe}
      />
    ) : (
      <View
        style={{
          width: props.metrics().compactHeight ? 164 : scaled(240),
          flexShrink: 0,
        }}
      />
    );

  const sideColumnWidth = () =>
    Math.min(
      scaled(340),
      Math.max(240, Math.round(safeViewportSize(props.metrics().compactHeight).width * 0.36)),
    );

  return (
    <View
      style={{
        position: "relative",
        flex: 1,
        flexDirection: "column",
        justifyContent: "space-between",
        width: "100%",
        height: "100%",
        paddingLeft: props.metrics().compactHeight ? 10 : scaled(32),
        paddingRight: props.metrics().compactHeight ? 16 : scaled(32),
        paddingTop: props.metrics().compactHeight ? 8 : scaled(14),
        paddingBottom: props.metrics().compactHeight ? 8 : scaled(28),
      }}
    >
      {effectivePreset() === "editorial_left" || effectivePreset() === "showcase_right" ? (
        <View
          style={{
            flex: 1,
            width: "100%",
            flexDirection: effectivePreset() === "showcase_right" ? "row-reverse" : "row",
            alignItems: "stretch",
            justifyContent: "space-between",
            gap: scaled(24),
          }}
        >
          {/* Editorial / Showcase vertical side column leaving ~60% open scenic stage */}
          <View
            style={{
              width: sideColumnWidth(),
              flexShrink: 0,
              flexDirection: "column",
              justifyContent: "space-between",
              alignItems: effectivePreset() === "showcase_right" ? "flex-end" : "flex-start",
              gap: scaled(16),
            }}
          >
            <HeroLogo
              compact={() => props.metrics().compactHeight}
              align={effectiveHeroAlign()}
              maxWidthOverride={sideColumnWidth}
              customHero={() => activeTheme()?.hero ?? null}
              versionBadgeLabel={versionBadgeLabel}
            />

            {renderActionStack(sideColumnWidth())}

            <View
              style={{
                width: "100%",
                flexDirection: "column",
                alignItems: effectivePreset() === "showcase_right" ? "flex-end" : "flex-start",
                gap: scaled(10),
              }}
            >
              {renderStatsBlock(true)}
              {renderProfileButtons()}
            </View>
          </View>

          <View
            style={{
              flex: 1,
              flexDirection: "column",
              alignItems: effectivePreset() === "showcase_right" ? "flex-start" : "flex-end",
              justifyContent: "flex-end",
            }}
          >
            {showSkin3d() ? renderSkinCorner() : null}
          </View>
        </View>
      ) : effectivePreset() === "cinematic_bottom" ? (
        <View
          style={{
            flex: 1,
            width: "100%",
            flexDirection: "column",
            justifyContent: "space-between",
          }}
        >
          <View style={{ width: "100%", alignItems: "center", justifyContent: "center" }}>
            <HeroLogo
              compact={() => props.metrics().compactHeight}
              align={effectiveHeroAlign()}
              customHero={() => activeTheme()?.hero ?? null}
              versionBadgeLabel={versionBadgeLabel}
            />
          </View>

          {/* Compact single-row bottom cinematic dock maximizing backdrop canvas */}
          <View
            style={{
              width: "100%",
              flexDirection: "row",
              alignItems: "flex-end",
              justifyContent: "space-between",
              gap: scaled(16),
              padding: rem(1.2),
              backgroundColor: "rgba(24, 25, 28, 0.72)",
              borderWidth: pxBorder(2),
              borderColor: "#1E1E1F",
            }}
          >
            <View style={{ flexDirection: "column", gap: scaled(8), flexShrink: 0 }}>
              {renderStatsBlock(true)}
              {renderProfileButtons()}
            </View>

            <View
              style={{
                flex: 1,
                flexDirection: "row",
                alignItems: "center",
                justifyContent: "center",
                gap: scaled(10),
              }}
            >
              <View style={{ width: scaled(210) }}>
                <Button
                  {...launchFocus}
                  variant={launchCta().variant}
                  size="md"
                  fullWidth={true}
                  isLoading={launchCta().isLoading}
                  prefix={
                    <OreIcon
                      name={launchCta().icon}
                      size={scaled(16)}
                      color={launchCta().iconColor}
                    />
                  }
                  onPress={handleLaunchPress}
                >
                  {launchCta().label}
                </Button>
              </View>
              <Button
                {...selectInstanceFocus}
                variant="secondary"
                size="md"
                onPress={() => selectorOpen.set(true)}
              >
                {selectedInstance()
                  ? selectedInstance()?.name ?? t("home.select_instance")
                  : t("home.select_instance")}
              </Button>
              <Button
                {...instanceDetailFocus}
                variant="neutral"
                size="md"
                onPress={handleOpenInstanceDetail}
              >
                {t("home.instance_detail")}
              </Button>
              {homeLayout()?.notesMarkdown ? (
                <Button
                  {...notesBtnFocus}
                  variant="neutral"
                  size="md"
                  onPress={() => notesOpen.set(true)}
                >
                  {t("home.pipack_notes_btn")}
                </Button>
              ) : null}
            </View>
          </View>
        </View>
      ) : (
        /* Classic Bedrock HomePage composition (default) */
        <View style={{ flex: 1, flexDirection: "column", justifyContent: "space-between" }}>
          <View
            style={{
              width: "100%",
              alignItems: "center",
              justifyContent: "center",
              flexShrink: 0,
            }}
          >
            <HeroLogo
              compact={() => props.metrics().compactHeight}
              align={effectiveHeroAlign()}
              customHero={() => activeTheme()?.hero ?? null}
              versionBadgeLabel={versionBadgeLabel}
            />
          </View>

          <View
            style={{
              flex: 1,
              flexDirection: "row",
              alignItems: "stretch",
              justifyContent: "space-between",
              width: "100%",
              gap: props.metrics().compactHeight ? 12 : scaled(20),
            }}
          >
            <View
              style={{
                width: props.metrics().compactHeight ? 164 : scaled(240),
                flexShrink: 0,
                flexDirection: "column",
                alignItems: "flex-start",
                justifyContent: "flex-end",
                gap: props.metrics().compactHeight ? 8 : scaled(14),
              }}
            >
              {renderStatsBlock(false)}
              {renderProfileButtons()}
            </View>

            <View
              style={{
                flex: 1,
                alignItems: "center",
                justifyContent: props.metrics().compactHeight ? "flex-end" : "center",
                paddingBottom: props.metrics().compactHeight ? 0 : scaled(36),
              }}
            >
              {renderActionStack(
                Math.min(
                  scaled(props.metrics().compactHeight ? 268 : 320),
                  Math.max(
                    200,
                    safeViewportSize(props.metrics().compactHeight).width -
                      (props.metrics().compactHeight ? 368 : scaled(540)),
                  ),
                ),
              )}
            </View>

            {renderSkinCorner()}
          </View>
        </View>
      )}

      <InstanceSelectorDialog
        open={() => selectorOpen()}
        onClose={() => selectorOpen.set(false)}
        instances={props.instances}
        selectedId={() => selectedInstance()?.id ?? null}
        onSelect={props.onSelectInstance}
        onOpenCreateInstance={() => props.onOpenCreateInstance?.()}
      />

      <Dialog
        open={notesOpen()}
        title={t("home.pipack_notes_title")}
        footerLayout="stacked"
        onClose={() => notesOpen.set(false)}
        footer={
          <Button
            {...notesCloseFocus}
            variant="secondary"
            size="md"
            fullWidth={true}
            onPress={() => notesOpen.set(false)}
          >
            {t("common.close")}
          </Button>
        }
      >
        <View style={{ width: "100%", maxHeight: 320 }}>
          <ScrollArea accessibilityLabel={t("home.pipack_notes_title")}>
            <Text style={TYPO.body}>{homeLayout()?.notesMarkdown ?? ""}</Text>
          </ScrollArea>
        </View>
      </Dialog>

      <View
        style={{
          position: "absolute",
          right: props.metrics().compactHeight ? 16 : scaled(28),
          bottom: props.metrics().compactHeight ? 8 : scaled(24),
          width: Math.min(
            scaled(420),
            Math.max(240, safeViewportSize(props.metrics().compactHeight).width - scaled(32)),
          ),
          pointerEvents: toastOpen() ? "auto" : "none",
        }}
      >
        <Toast
          open={toastOpen()}
          tone={toastTone()}
          title={toastTitle()}
          description={toastDesc()}
          dismissible={true}
          onDismiss={() => toastOpen.set(false)}
        />
      </View>
    </View>
  );
}
