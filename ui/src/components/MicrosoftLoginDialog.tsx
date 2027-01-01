import { windowSize } from "nsh";
import { isAvailable as isDesktopAvailable } from "nsh/desktop";
import { Dialog } from "nsh-oreui";
import { useFocusScope, useFocusable } from "../focus";
import { t } from "../i18n";
import {
  AdaptiveDialogActions,
  type AdaptiveDialogAction,
  adaptiveDialogFooterLayout,
  adaptiveDialogMaxWidth,
} from "./AdaptiveDialogFooter";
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

  const dialogActions = (): AdaptiveDialogAction[] => {
    const list: AdaptiveDialogAction[] = [];
    if (ctrl.showAuthCard()) {
      list.push(
        {
          focusProps: openBrowserFocus,
          variant: "primary",
          label: t("accounts.msa.open_browser"),
          isDisabled: !ctrl.isWaiting(),
          mobileFlex: 1.35,
          mobileMinWidth: 140,
          onPress: ctrl.handleOpenBrowser,
        },
        {
          focusProps: copyCodeFocus,
          variant: "secondary",
          label: ctrl.manualCopyFeedback()
            ? t("accounts.msa.code_recopied")
            : t("accounts.msa.copy_code"),
          isDisabled: !ctrl.isWaiting(),
          mobileFlex: 1.05,
          mobileMinWidth: 112,
          onPress: ctrl.handleCopyCode,
        },
      );
    } else if (ctrl.hasFailure() && props.msaClientConfigured) {
      list.push({
        focusProps: retryFocus,
        variant: "primary",
        label: t("accounts.msa.retry_code"),
        isLoading: ctrl.starting(),
        mobileFlex: 1.4,
        mobileMinWidth: 140,
        onPress: ctrl.beginLogin,
      });
    }
    list.push({
      focusProps: cancelFocus,
      variant: "neutral",
      label: ctrl.showAuthCard()
        ? t("accounts.msa.cancel_login")
        : t("common.close"),
      mobileFlex: ctrl.showAuthCard() ? 0.9 : 1,
      mobileMinWidth: 96,
      onPress: handleCancelAndClose,
    });
    return list;
  };

  return (
    <Dialog
      open={props.open()}
      title={t("accounts.msa.dialog_title")}
      footerLayout={adaptiveDialogFooterLayout()}
      maxWidth={adaptiveDialogMaxWidth(580, 680)}
      onOpenChange={({ open }) => {
        if (!open) handleCancelAndClose();
      }}
      footer={<AdaptiveDialogActions actions={dialogActions} />}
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
