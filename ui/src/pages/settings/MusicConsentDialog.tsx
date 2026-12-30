import { Text, View } from "nsh";
import { Button, Dialog } from "nsh-oreui";
import { useFocusScope, useFocusable } from "../../focus";
import { t } from "../../i18n";
import { uiThemePalette } from "../../layout/themePalette";
import { TYPO } from "../../layout/typography";
import { pxBorder, rem } from "../../layout/uiScale";
import type { SettingsUiStore } from "./settingsState";

const MUSIC_CONSENT_SCOPE_ID = "dialog.music_consent";

/**
 * Explicit informed-consent modal shown before enabling read-only playback of
 * locally installed Minecraft Java Edition main menu music (`minecraft/sounds/music/menu/*.ogg`).
 */
export function MusicConsentDialog(props: { store: SettingsUiStore }) {
  const { store } = props;
  const pal = () => uiThemePalette();
  const closeDialog = () => store.musicConsentDialogOpen.set(false);

  useFocusScope(
    {
      id: MUSIC_CONSENT_SCOPE_ID,
      trap: true,
      defaultFocusId: "music_consent.confirm",
      onBack: closeDialog,
      legend: () => [
        { action: "confirm", label: t("legend.confirm") },
        { action: "back", label: t("common.cancel") },
      ],
    },
    () => store.musicConsentDialogOpen(),
  );

  const confirmFocus = useFocusable(MUSIC_CONSENT_SCOPE_ID, "music_consent.confirm", {
    autoFocus: true,
    onActivate: store.confirmGameMusicConsent,
  });
  const cancelFocus = useFocusable(MUSIC_CONSENT_SCOPE_ID, "music_consent.cancel", {
    onActivate: closeDialog,
  });

  return (
    <Dialog
      open={store.musicConsentDialogOpen()}
      title={t("settings.music_consent.title")}
      footerLayout="stacked"
      maxWidth={560}
      onOpenChange={({ open }) => store.musicConsentDialogOpen.set(open)}
      footer={
        <View class="flex-col gap-2 w-full">
          <Button
            {...confirmFocus}
            variant="primary"
            size="md"
            fullWidth={true}
            onPress={store.confirmGameMusicConsent}
          >
            {t("settings.music_consent.confirm_btn")}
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
          {t("settings.music_consent.intro")}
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
            {t("settings.music_consent.bullet_1")}
          </Text>
          <Text style={{ ...TYPO.bodyDimmer, color: pal().textSecondary }}>
            {t("settings.music_consent.bullet_2")}
          </Text>
          <Text style={{ ...TYPO.bodyDimmer, color: pal().textSecondary }}>
            {t("settings.music_consent.bullet_3")}
          </Text>
        </View>
      </View>
    </Dialog>
  );
}
