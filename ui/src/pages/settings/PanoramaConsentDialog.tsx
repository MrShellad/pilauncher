import { Text, View } from "nsh";
import { Button, Dialog } from "nsh-oreui";
import { useFocusScope, useFocusable } from "../../focus";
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
        { action: "confirm", label: "确认" },
        { action: "back", label: "取消" },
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
      title="授权读取本机游戏全景背景"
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
            同意并启用 MC 动态全景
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
            • 启动器不内置、不联网下载、不复制或导出任何游戏全景贴图文件。
          </Text>
          <Text style={{ ...TYPO.bodyDimmer, color: pal().textSecondary }}>
            • 仅在已登录微软正版账号状态下，只读加载本机已安装 Minecraft Java
            版客户端核心或实例材质包中的标准 PNG 全景图（panorama_0..5.png）。
          </Text>
          <Text style={{ ...TYPO.bodyDimmer, color: pal().textSecondary }}>
            • 贴图版权归 Mojang / Microsoft 及对应材质包作者所有，仅限个人本机展示；切换至非首页或运行游戏时将自动暂停旋转以节省功耗，可随时关闭或撤回授权。
          </Text>
        </View>
      </View>
    </Dialog>
  );
}
