import { View, windowSize } from "nsh";
import { isAvailable as isDesktopAvailable } from "nsh/desktop";
import { Button, Dialog } from "nsh-oreui";
import { useFocusScope, useFocusable } from "../focus";
import { t } from "../i18n";
import {
  MicrosoftLoginStatusView,
  createMicrosoftLoginController,
} from "./MicrosoftLoginPanel";

export interface MicrosoftLoginDialogProps {
  open: () => boolean;
  msaClientConfigured: boolean;
  reducedMotion?: () => boolean;
  launchPrompt?: () => boolean;
  onClose: () => void;
  onSucceeded: () => void;
}

const LOGIN_SCOPE_ID = "dialog.microsoft_login";

/**
 * Single unified Microsoft Official Device Code Sign-In Modal shared across the entire launcher
 * (Settings -> 账号与安全, Accounts & Friends drawer, Wardrobe, and Launch guard).
 */
export function MicrosoftLoginDialog(props: MicrosoftLoginDialogProps) {
  const ctrl = createMicrosoftLoginController({
    active: props.open,
    msaClientConfigured: props.msaClientConfigured,
    reducedMotion: props.reducedMotion,
    onSucceeded: () => {
      props.onSucceeded();
      props.onClose();
    },
  });

  const handleCancelAndClose = () => {
    ctrl.cancelAndReset();
    props.onClose();
  };

  useFocusScope(
    {
      id: LOGIN_SCOPE_ID,
      trap: true,
      get defaultFocusId() {
        if (ctrl.isWaiting()) return "msa_login.open_browser";
        if (ctrl.hasFailure() && props.msaClientConfigured) return "msa_login.retry";
        return "msa_login.cancel";
      },
      onBack: handleCancelAndClose,
      legend: () => [
        { action: "confirm", label: t("common.confirm") },
        { action: "back", label: t("accounts.msa.cancel_login") },
      ],
    },
    props.open,
  );

  const openBrowserFocus = useFocusable(LOGIN_SCOPE_ID, "msa_login.open_browser", {
    autoFocus: true,
    isDisabled: () => !ctrl.isWaiting(),
    onActivate: ctrl.handleOpenBrowser,
  });
  const copyCodeFocus = useFocusable(LOGIN_SCOPE_ID, "msa_login.copy_code", {
    isDisabled: () => !ctrl.isWaiting(),
    onActivate: ctrl.handleCopyCode,
  });
  const retryFocus = useFocusable(LOGIN_SCOPE_ID, "msa_login.retry", {
    isDisabled: () => ctrl.starting() || !props.msaClientConfigured,
    onActivate: ctrl.beginLogin,
  });
  const cancelFocus = useFocusable(LOGIN_SCOPE_ID, "msa_login.cancel", {
    onActivate: handleCancelAndClose,
  });

  const isMobileInlineFooter = () =>
    !isDesktopAvailable && windowSize().height < 560;

  return (
    <Dialog
      open={props.open()}
      title={t("accounts.msa.dialog_title")}
      footerLayout={isMobileInlineFooter() ? "inline" : "stacked"}
      maxWidth={isMobileInlineFooter() ? 680 : 580}
      onOpenChange={({ open }) => {
        if (!open) handleCancelAndClose();
      }}
      footer={
        isMobileInlineFooter() ? (
          <View
            style={{
              width: "100%",
              flexDirection: "row",
              alignItems: "center",
              gap: 8,
            }}
          >
            <View
              style={{
                flex: ctrl.showAuthCard() ? 0.9 : 1,
                minWidth: 96,
              }}
            >
              <Button
                {...cancelFocus}
                variant="neutral"
                size="sm"
                fullWidth={true}
                onPress={handleCancelAndClose}
              >
                {ctrl.showAuthCard()
                  ? t("accounts.msa.cancel_login")
                  : t("common.close")}
              </Button>
            </View>

            {ctrl.showAuthCard() ? (
              <View style={{ flex: 1.05, minWidth: 112 }}>
                <Button
                  {...copyCodeFocus}
                  variant="secondary"
                  size="sm"
                  fullWidth={true}
                  isDisabled={!ctrl.isWaiting()}
                  onPress={ctrl.handleCopyCode}
                >
                  {ctrl.manualCopyFeedback()
                    ? t("accounts.msa.code_recopied")
                    : t("accounts.msa.copy_code")}
                </Button>
              </View>
            ) : null}

            {ctrl.showAuthCard() ? (
              <View style={{ flex: 1.35, minWidth: 140 }}>
                <Button
                  {...openBrowserFocus}
                  variant="primary"
                  size="sm"
                  fullWidth={true}
                  isDisabled={!ctrl.isWaiting()}
                  onPress={ctrl.handleOpenBrowser}
                >
                  {t("accounts.msa.open_browser")}
                </Button>
              </View>
            ) : ctrl.hasFailure() && props.msaClientConfigured ? (
              <View style={{ flex: 1.4, minWidth: 140 }}>
                <Button
                  {...retryFocus}
                  variant="primary"
                  size="sm"
                  fullWidth={true}
                  isLoading={ctrl.starting()}
                  onPress={ctrl.beginLogin}
                >
                  {t("accounts.msa.retry_code")}
                </Button>
              </View>
            ) : null}
          </View>
        ) : (
          <View class="flex-col gap-2 w-full">
            {ctrl.showAuthCard() ? (
              <View class="flex-col gap-2 w-full">
                <Button
                  {...openBrowserFocus}
                  variant="primary"
                  size="md"
                  fullWidth={true}
                  isDisabled={!ctrl.isWaiting()}
                  onPress={ctrl.handleOpenBrowser}
                >
                  {t("accounts.msa.open_browser")}
                </Button>
                <Button
                  {...copyCodeFocus}
                  variant="secondary"
                  size="md"
                  fullWidth={true}
                  isDisabled={!ctrl.isWaiting()}
                  onPress={ctrl.handleCopyCode}
                >
                  {ctrl.manualCopyFeedback()
                    ? t("accounts.msa.code_recopied")
                    : t("accounts.msa.copy_code")}
                </Button>
              </View>
            ) : ctrl.hasFailure() && props.msaClientConfigured ? (
              <Button
                {...retryFocus}
                variant="primary"
                size="md"
                fullWidth={true}
                isLoading={ctrl.starting()}
                onPress={ctrl.beginLogin}
              >
                {t("accounts.msa.retry_code")}
              </Button>
            ) : null}

            <Button
              {...cancelFocus}
              variant="neutral"
              size="md"
              fullWidth={true}
              onPress={handleCancelAndClose}
            >
              {ctrl.showAuthCard() ? t("accounts.msa.cancel_login") : t("common.close")}
            </Button>
          </View>
        )
      }
    >
      <MicrosoftLoginStatusView
        controller={ctrl}
        msaClientConfigured={props.msaClientConfigured}
        launchPrompt={props.launchPrompt}
        compact={() => !isDesktopAvailable || windowSize().height < 520}
      />
    </Dialog>
  );
}
