import { View, windowSize } from "nsh";
import { Button, Dialog } from "nsh-oreui";
import { useFocusScope, useFocusable } from "../focus";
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
        { action: "confirm", label: "确认" },
        { action: "back", label: "取消登录" },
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

  return (
    <Dialog
      open={props.open()}
      title="登录微软正版账号"
      footerLayout="stacked"
      maxWidth={580}
      onOpenChange={({ open }) => {
        if (!open) handleCancelAndClose();
      }}
      footer={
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
                打开验证网页
              </Button>
              <Button
                {...copyCodeFocus}
                variant="secondary"
                size="md"
                fullWidth={true}
                isDisabled={!ctrl.isWaiting()}
                onPress={ctrl.handleCopyCode}
              >
                {ctrl.manualCopyFeedback() ? "已重新复制验证码" : "复制验证码"}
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
              重新获取验证码
            </Button>
          ) : null}

          <Button
            {...cancelFocus}
            variant="neutral"
            size="md"
            fullWidth={true}
            onPress={handleCancelAndClose}
          >
            {ctrl.showAuthCard() ? "取消登录" : "关闭"}
          </Button>
        </View>
      }
    >
      <MicrosoftLoginStatusView
        controller={ctrl}
        msaClientConfigured={props.msaClientConfigured}
        launchPrompt={props.launchPrompt}
        compact={() => windowSize().height < 520}
      />
    </Dialog>
  );
}
