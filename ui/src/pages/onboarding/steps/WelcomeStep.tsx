import { Text, View } from "nsh";
import { Button, ListItem, ScrollArea } from "nsh-oreui";
import { HeroLogo } from "../../../components/HeroLogo";
import { OreIcon } from "../../../components/OreIcon";
import { useFocusable } from "../../../focus";
import { t } from "../../../i18n";
import type { LayoutMetrics } from "../../../layout/breakpoints";
import { uiThemePalette } from "../../../layout/themePalette";
import { TYPO } from "../../../layout/typography";
import { pxBorder, rem, scaled } from "../../../layout/uiScale";
import { safeViewportSize } from "../../../layout/windowChrome";
import type { OnboardingStore } from "../onboardingState";

export const WELCOME_SCOPE_ID = "onboarding.welcome";

interface LanguageChoice {
  value: "zh-CN" | "en" | "system";
  title: string;
  subtitle: string;
  badge: string;
}

const LANGUAGE_CHOICES: readonly LanguageChoice[] = [
  {
    value: "zh-CN",
    title: "简体中文",
    subtitle: "Chinese (Simplified)",
    badge: "中",
  },
  {
    value: "en",
    title: "English",
    subtitle: "English (United States)",
    badge: "EN",
  },
  {
    value: "system",
    get title() {
      return t("common.system");
    },
    get subtitle() {
      return t("onboarding.welcome.system_subtitle");
    },
    badge: "OS",
  },
];

function formatHostMetaLine(
  os: string,
  arch: string,
  version: string,
  isSteamDeck: boolean,
  isGamescope: boolean,
): string {
  const host = isGamescope
    ? "Steam Deck · Gamescope"
    : isSteamDeck
      ? "SteamOS Handheld"
      : `${os === "windows" ? "Windows" : os === "macos" ? "macOS" : os === "linux" ? "Linux" : os === "android" ? "Android" : os} ${arch}`;
  return `${host} · v${version} · GNU GPL v3.0`;
}

/**
 * Step 0 (Welcome — Scheme A: Console Hero Split):
 * - Left Hero Stage: Large optically left-aligned 3D HeroLogo + display headline + subtitle
 *   + single-line host/version metadata caption.
 * - Right Floating Bedrock 1.27 Stone Card: Solid `#48494A` frame + scrollable `ListItem`
 *   language card list (scales effortlessly as more locales are added) + non-green `gold`
 *   3D beveled CTA button echoing the golden HeroLogo.
 */
export function WelcomeStep(props: {
  store: OnboardingStore;
  metrics: () => LayoutMetrics;
}) {
  const { store } = props;
  const pal = () => uiThemePalette();
  const compact = () => props.metrics().compactHeight;
  const activeLocale = () => store.settings().locale || "system";

  const zhFocus = useFocusable(WELCOME_SCOPE_ID, "ob.welcome.lang.zh_cn", {
    onActivate: () => store.setLocale("zh-CN"),
  });
  const enFocus = useFocusable(WELCOME_SCOPE_ID, "ob.welcome.lang.en", {
    onActivate: () => store.setLocale("en"),
  });
  const sysFocus = useFocusable(WELCOME_SCOPE_ID, "ob.welcome.lang.system", {
    onActivate: () => store.setLocale("system"),
  });
  const continueFocus = useFocusable(WELCOME_SCOPE_ID, "ob.welcome.continue", {
    autoFocus: true,
    onActivate: store.goNext,
  });

  const focusForLang = (val: LanguageChoice["value"]) => {
    if (val === "zh-CN") return zhFocus;
    if (val === "en") return enFocus;
    return sysFocus;
  };

  const safeVp = () => safeViewportSize(compact(), false, false);
  const safeW = () => safeVp().width;
  const langListMaxH = () =>
    compact()
      ? Math.round(Math.min(164, Math.max(96, safeVp().height - 156)))
      : 268;
  const containerMaxW = () =>
    Math.min(scaled(1160), Math.max(480, safeW() - (compact() ? 24 : 56)));
  const rightCardW = () =>
    compact()
      ? Math.min(340, Math.round(safeW() * 0.43))
      : Math.min(scaled(420), Math.round(containerMaxW() * 0.37));
  const leftLogoMaxW = () =>
    compact()
      ? Math.min(340, Math.round(safeW() * 0.44))
      : Math.min(scaled(620), Math.max(460, containerMaxW() - rightCardW() - scaled(44)));

  return (
    <View
      style={{
        flex: 1,
        width: "100%",
        alignItems: "center",
        justifyContent: "center",
        paddingHorizontal: compact() ? 8 : scaled(16),
        paddingVertical: compact() ? 4 : scaled(12),
      }}
    >
      <View
        style={{
          width: "100%",
          maxWidth: containerMaxW(),
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: compact() ? scaled(20) : scaled(40),
        }}
      >
        {/* Left Hero Stage: Centered HeroLogo, headline, subtitle & metadata along one vertical axis */}
        <View
          style={{
            flex: 1,
            minWidth: 0,
            flexDirection: "column",
            alignItems: "center",
            justifyContent: "center",
            gap: compact() ? rem(0.9) : rem(1.6),
          }}
        >
          <HeroLogo
            compact={compact}
            align="center"
            flush={true}
            maxWidthOverride={leftLogoMaxW}
          />

          <View
            style={{
              flexDirection: "column",
              alignItems: "center",
              gap: compact() ? rem(0.4) : rem(0.8),
              width: "100%",
            }}
          >
            <Text
              accessibilityLabel={t("onboarding.welcome.headline_a11y")}
              style={{
                ...(compact() ? TYPO.header5 : TYPO.header4),
                textAlign: "center",
                color: "#FFFFFF",
              }}
            >
              {t("onboarding.welcome.headline")}
            </Text>
            <Text
              style={{
                ...TYPO.bodyDimmer,
                textAlign: "center",
                color: "#E4E6EA",
              }}
            >
              {t("onboarding.welcome.subtitle")}
            </Text>
          </View>

          <Text
            style={{
              ...TYPO.caption,
              textAlign: "center",
              marginTop: compact() ? rem(0.6) : rem(1.8),
              color: "rgba(220, 222, 226, 0.78)",
            }}
          >
            {formatHostMetaLine(
              store.platformInfo.os,
              store.platformInfo.arch,
              store.platformInfo.version,
              store.platformInfo.isSteamDeck,
              store.platformInfo.isGamescopeSession,
            )}
          </Text>
        </View>

        {/* Right Floating Bedrock 1.27 Stone Card (Header -> Scrollable Language Card List -> Gold CTA) */}
        <View
          style={{
            width: rightCardW(),
            flexShrink: 0,
            backgroundColor: pal().sheetBg,
            borderWidth: pxBorder(2),
            borderColor: pal().border,
            flexDirection: "column",
          }}
        >
          {/* Top Bedrock Stone Header Strip (no setup time estimate) */}
          <View
            style={{
              width: "100%",
              paddingHorizontal: compact() ? rem(1.4) : rem(1.8),
              paddingVertical: compact() ? rem(0.9) : rem(1.3),
              borderBottomWidth: pxBorder(2),
              borderColor: pal().border,
              backgroundColor: pal().sheetBg,
              flexDirection: "row",
              alignItems: "center",
              justifyContent: "space-between",
              gap: rem(0.8),
            }}
          >
            <View class="flex-row items-center gap-2">
              <OreIcon name="globe" size={scaled(16)} color={pal().textPrimary} />
              <Text style={{ ...TYPO.bodyActive, color: pal().textPrimary }}>
                {t("onboarding.welcome.select_language_header")}
              </Text>
            </View>
          </View>

          {/* Recessed Dark Stone Scrollable Language Card List (#313233) */}
          <View
            style={{
              width: "100%",
              backgroundColor: pal().level1Bg,
              paddingHorizontal: compact() ? rem(1.0) : rem(1.4),
              paddingVertical: compact() ? rem(0.9) : rem(1.3),
              flexDirection: "column",
            }}
          >
            <ScrollArea
              maxHeight={langListMaxH()}
              accessibilityLabel={t("onboarding.welcome.language_list_a11y")}
            >
              <View
                style={{
                  flexDirection: "column",
                  gap: compact() ? rem(0.6) : rem(0.8),
                  width: "100%",
                  padding: pxBorder(2),
                }}
              >
                {LANGUAGE_CHOICES.map((opt) => {
                  const selected = () => activeLocale() === opt.value;
                  return (
                    <ListItem
                      {...focusForLang(opt.value)}
                      title={opt.title}
                      description={opt.subtitle}
                      isSelected={selected()}
                      selectedAccent={true}
                      accessibilityLabel={`${opt.title} ${opt.subtitle}`}
                      leading={
                        <View
                          style={{
                            width: rem(3.2),
                            height: rem(3.2),
                            backgroundColor: selected()
                              ? "rgba(18, 42, 13, 0.72)"
                              : pal().level2Bg,
                            borderWidth: pxBorder(2),
                            borderColor: selected()
                              ? "rgba(255, 255, 255, 0.42)"
                              : pal().border,
                            alignItems: "center",
                            justifyContent: "center",
                            flexShrink: 0,
                          }}
                        >
                          <Text
                            style={{
                              ...TYPO.meta,
                              color: selected() ? "#FFFFFF" : pal().textSecondary,
                            }}
                          >
                            {opt.badge}
                          </Text>
                        </View>
                      }
                      onPress={() => store.setLocale(opt.value)}
                    />
                  );
                })}
              </View>
            </ScrollArea>
          </View>

          {/* Bottom Bedrock Stone Action Footer with Non-Green Gold CTA */}
          <View
            style={{
              width: "100%",
              backgroundColor: pal().sheetBg,
              borderTopWidth: pxBorder(2),
              borderColor: pal().border,
              paddingHorizontal: compact() ? rem(1.4) : rem(1.8),
              paddingVertical: compact() ? rem(1.0) : rem(1.4),
              flexDirection: "column",
            }}
          >
            <Button
              {...continueFocus}
              variant="gold"
              size={compact() ? "md" : "lg"}
              fullWidth={true}
              onPress={store.goNext}
            >
              {t("onboarding.welcome.continue_cta")}
            </Button>
          </View>
        </View>
      </View>
    </View>
  );
}
