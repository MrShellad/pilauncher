import { Text, View } from "nsh";
import { Button, Dialog } from "nsh-oreui";
import { useFocusScope, useFocusable } from "../../focus";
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
        { action: "confirm", label: "确认" },
        { action: "back", label: "取消" },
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
      title="授权读取本机游戏主菜单音乐"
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
            同意并启用主菜单音乐
          </Button>
          <Button
            {...cancelFocus}
            variant="secondary"
            size="md"
            fullWidth={true}
            onPress={closeDialog}
          >
            取消
          </Button>
        </View>
      }
    >
      <View style={{ flexDirection: "column", gap: rem(1.2), width: "100%" }}>
        <Text style={{ ...TYPO.body, color: pal().textPrimary }}>
          启用前请确认以下只读访问与版权说明：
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
            • 启动器不内置、不联网下载、不复制或导出任何游戏音频文件。
          </Text>
          <Text style={{ ...TYPO.bodyDimmer, color: pal().textSecondary }}>
            • 仅在已登录微软正版账号状态下，只读播放本机已安装 Minecraft Java
            版资源目录中的主菜单音乐。
          </Text>
          <Text style={{ ...TYPO.bodyDimmer, color: pal().textSecondary }}>
            • 音频版权归 Mojang / Microsoft 及原作曲家所有，仅限个人本机使用；启动游戏时将自动静音，可随时关闭或撤回授权。
          </Text>
        </View>
      </View>
    </Dialog>
  );
}
