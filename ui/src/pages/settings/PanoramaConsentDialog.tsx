import { Text, View } from "nsh";
import { Button, Dialog } from "nsh-oreui";
import { useFocusScope, useFocusable } from "../../focus";
import { t } from "../../i18n";
import { uiThemePalette } from "../../layout/themePalette";
import { TYPO } from "../../layout/typography";
import { pxBorder, rem } from "../../layout/uiScale";
import type { SettingsUiStore } from "./settingsState";

const PANORAMA_CONSENT_SCOPE_ID = "dialog.panorama_consent";

/**
 * Explicit informed-consent modal shown before enabling read-only rendering of
 * locally installed Minecraft Java Edition title-screen panoramas (`panorama_0..5.png`).
 */
export function PanoramaConsentDialog(props: { store: SettingsUiStore }) {
  const { store } = props;
  const pal = () => uiThemePalette();
  const closeDialog = () => store.panoramaConsentDialogOpen.set(false);

  useFocusScope(
    {
      id: PANORAMA_CONSENT_SCOPE_ID,
      trap: true,
      defaultFocusId: "panorama_consent.confirm",
      onBack: closeDialog,
      legend: () => [
        { action: "confirm", label: t("legend.confirm") },
        { action: "back", label: t("common.cancel") },
      ],
    },
    () => store.panoramaConsentDialogOpen(),
  );

  const confirmFocus = useFocusable(
    PANORAMA_CONSENT_SCOPE_ID,
    "panorama_consent.confirm",
    {
      autoFocus: true,
      onActivate: store.confirmGamePanoramaConsent,
    },
  );
  const cancelFocus = useFocusable(
    PANORAMA_CONSENT_SCOPE_ID,
    "panorama_consent.cancel",
    {
      onActivate: closeDialog,
    },
  );

  return (
    <Dialog
      open={store.panoramaConsentDialogOpen()}
      title={t("settings.panorama_consent.title")}
      footerLayout="stacked"
      maxWidth={560}
      onOpenChange={({ open }) => store.panoramaConsentDialogOpen.set(open)}
      footer={
        <View class="flex-col gap-2 w-full">
          <Button
            {...confirmFocus}
            variant="primary"
            size="md"
            fullWidth={true}
            onPress={store.confirmGamePanoramaConsent}
          >
            {t("settings.panorama_consent.confirm_btn")}
          </Button>
          <Button
            {...cancelFocus}
            variant="secondary"
            size="md"
            fullWidth={true}
            onPress={closeDialog}
          >
            {t("common.cancel")}
          </Button>
        </View>
      }
    >
      <View style={{ flexDirection: "column", gap: rem(1.2), width: "100%" }}>
        <Text style={{ ...TYPO.body, color: pal().textPrimary }}>
          {t("settings.panorama_consent.intro")}
        </Text>
        <View
          style={{
            width: "100%",
            backgroundColor: pal().level1Bg,
            borderWidth: pxBorder(2),
            borderColor: pal().border,
            paddingHorizontal: rem(1.6),
            paddingVertical: rem(1.2),
            flexDirection: "column",
            gap: rem(0.8),
          }}
        >
          <Text style={{ ...TYPO.bodyDimmer, color: pal().textSecondary }}>
            {t("settings.panorama_consent.bullet_1")}
          </Text>
          <Text style={{ ...TYPO.bodyDimmer, color: pal().textSecondary }}>
            {t("settings.panorama_consent.bullet_2")}
          </Text>
          <Text style={{ ...TYPO.bodyDimmer, color: pal().textSecondary }}>
            {t("settings.panorama_consent.bullet_3")}
          </Text>
        </View>
      </View>
    </Dialog>
  );
}
