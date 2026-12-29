import { Text, View } from "nsh";
import { Button, CalloutBanner, Tag, TextField } from "nsh-oreui";
import { requiredJavaMajorForVersion } from "../../../components/InstanceRequirementsDialog";
import { OreIcon } from "../../../components/OreIcon";
import { VersionCoverArt } from "../../../components/VersionCoverArt";
import {
  FocusableSegmentedControl,
  useFocusable,
  useTextFieldFocus,
} from "../../../focus";
import type { LayoutMetrics } from "../../../layout/breakpoints";
import { uiThemePalette } from "../../../layout/themePalette";
import { TYPO } from "../../../layout/typography";
import { pxBorder, rem } from "../../../layout/uiScale";
import { sharedVersionArtworkUris } from "../../../utils/instanceVisuals";
import { resolveInstanceCover } from "../../../utils/versionCover";
import { OnboardingStepLayout } from "../OnboardingStepLayout";
import type {
  FirstInstancePreset,
  ModdedLoaderChoice,
  OnboardingStore,
  SkipDestination,
} from "../onboardingState";

export const FIRST_INSTANCE_SCOPE_ID = "onboarding.first_instance";

/**
 * Step 6 (First Instance Quick-Start — Zero-Typing Closing Loop):
 * Eliminates the cold-start empty-home dead end by letting users pick a ready-to-play
 * Vanilla or Modded instance (or jump straight to Modpacks / Home) with zero typing.
 */
export function FirstInstanceStep(props: {
  store: OnboardingStore;
  metrics: () => LayoutMetrics;
}) {
  const { store } = props;
  const pal = () => uiThemePalette();
  const compact = () => props.metrics().compactHeight;

  const latestVer = () => store.latestRelease();
  const resolvedCover = () =>
    resolveInstanceCover(
      latestVer(),
      store.versionCatalog().groups,
      sharedVersionArtworkUris(),
    );
  const coverGroup = () => resolvedCover().groupId;
  const coverArtworkSrc = () => resolvedCover().artworkSrc;
  const neededJava = () => requiredJavaMajorForVersion(latestVer());

  const vanillaCardFocus = useFocusable(FIRST_INSTANCE_SCOPE_ID, "ob.inst.vanilla", {
    autoFocus: true,
    onActivate: () => store.selectPreset("vanilla_latest"),
  });
  const moddedCardFocus = useFocusable(FIRST_INSTANCE_SCOPE_ID, "ob.inst.modded", {
    onActivate: () => store.selectPreset("modded_latest"),
  });
  const skipCardFocus = useFocusable(FIRST_INSTANCE_SCOPE_ID, "ob.inst.skip", {
    onActivate: () => store.selectPreset("skip"),
  });
  const nameInputFocus = useTextFieldFocus(FIRST_INSTANCE_SCOPE_ID, "ob.inst.name", {
    isDisabled: () => store.selectedPreset() === "skip",
  });
  const backFocus = useFocusable(FIRST_INSTANCE_SCOPE_ID, "ob.inst.back", {
    onActivate: store.goBack,
  });
  const finishFocus = useFocusable(FIRST_INSTANCE_SCOPE_ID, "ob.inst.finish", {
    onActivate: store.completeFirstInstance,
  });

  const renderPresetOption = (
    preset: FirstInstancePreset,
    title: string,
    subtitle: string,
    badge: string,
    focusProps: ReturnType<typeof useFocusable>,
  ) => {
    const selected = () => store.selectedPreset() === preset;
    return (
      <View
        style={{
          width: "100%",
          backgroundColor: selected() ? "#253922" : pal().level1Bg,
          borderWidth: pxBorder(2),
          borderColor: selected() ? "#6CC349" : pal().border,
          padding: compact() ? rem(0.9) : rem(1.2),
          flexDirection: "column",
          gap: rem(0.5),
        }}
      >
        <View class="flex-row items-center justify-between gap-3 w-full">
          <View style={{ flex: 1, flexDirection: "column", gap: 2 }}>
            <View class="flex-row items-center gap-2">
              <Text style={{ ...TYPO.bodyActive, color: pal().textPrimary }}>
                {title}
              </Text>
              <Tag tone={selected() ? "primary" : "neutral"} label={badge} />
            </View>
            <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
              {subtitle}
            </Text>
          </View>
          <Button
            {...focusProps}
            variant={selected() ? "primary" : "secondary"}
            size="sm"
            minWidth={compact() ? 84 : 100}
            onPress={() => store.selectPreset(preset)}
          >
            {selected() ? "已选中" : "选择"}
          </Button>
        </View>
      </View>
    );
  };

  const finishLabel = () => {
    if (store.selectedPreset() === "skip") {
      return store.skipDestination() === "downloads"
        ? "完成引导并前往整合包市场"
        : "完成引导并进入首页";
    }
    return store.storageSummary().restartRequired
      ? "完成并创建实例（重启后部署）"
      : "完成并后台部署实例";
  };

  return (
    <OnboardingStepLayout
      compact={compact}
      leftWidthCompact="34%"
      leftWidthRegular="36%"
      leftMinWidth={250}
      leftScrollLabel="首个实例概览区"
      rightScrollable={true}
      rightScrollLabel="首个实例方案选择"
      leftHeader={
        <View class="flex-row items-center justify-between gap-2 w-full">
          <View class="flex-row items-center gap-2 flex-1 min-w-0">
            <OreIcon name="server" size={18} color="#7EE05A" />
            <Text class="truncate" style={{ ...TYPO.heading, color: pal().textPrimary }}>
              创建首个实例
            </Text>
          </View>
          <Tag tone="info" label={`MC ${latestVer()}`} />
        </View>
      }
      leftBody={
        <>
          <VersionCoverArt
            groupId={coverGroup}
            artworkSrc={coverArtworkSrc}
            height={() => (compact() ? 84 : 148)}
          />

          <View
            style={{
              backgroundColor: pal().level1Bg,
              borderWidth: pxBorder(2),
              borderColor: pal().border,
              padding: compact() ? rem(0.85) : rem(1.0),
              flexDirection: "column",
              gap: rem(0.35),
            }}
          >
            <Text style={{ ...TYPO.bodyActive, color: pal().textPrimary }}>
              {store.selectedPreset() === "skip"
                ? "稍后按需创建"
                : store.customInstanceName() || `Minecraft ${latestVer()}`}
            </Text>
            <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
              {store.selectedPreset() === "vanilla_latest"
                ? `原版 Vanilla · 自动匹配 Java ${neededJava()}`
                : store.selectedPreset() === "modded_latest"
                  ? `${store.selectedModLoader().toUpperCase()} 模组环境 · 自动匹配 Java ${neededJava()}`
                  : "不会自动发起任何大体积下载任务"}
            </Text>
          </View>

          <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
            点击完成后将直接进入首页，后台部署进度实时显示在底部任务条，不遮挡操作。
          </Text>
        </>
      }
      rightContent={
        <>
          {renderPresetOption(
            "vanilla_latest",
            `快速开玩最新原版（Minecraft ${latestVer()}）`,
            "最稳妥的新手起点，自动下载核心资源与匹配 Java，装好即玩。",
            "推荐",
            vanillaCardFocus,
          )}

          {renderPresetOption(
            "modded_latest",
            `最新模组就绪版（Minecraft ${latestVer()}）`,
            "内置主流模组加载器，进入启动器后可直接前往「下载」页安装 Mod 与光影。",
            "模组玩家",
            moddedCardFocus,
          )}

          {store.selectedPreset() === "modded_latest" ? (
            <View
              style={{
                backgroundColor: pal().level1Bg,
                borderWidth: pxBorder(2),
                borderColor: pal().border,
                padding: rem(1.0),
                flexDirection: "column",
                gap: rem(0.6),
              }}
            >
              <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
                选择模组加载器
              </Text>
              <FocusableSegmentedControl
                scopeId={FIRST_INSTANCE_SCOPE_ID}
                groupId="ob.inst.loader"
                size={compact() ? "sm" : "md"}
                value={store.selectedModLoader}
                options={() => [
                  { value: "fabric", label: "Fabric（轻量流畅）" },
                  { value: "neoforge", label: "NeoForge（大型模组）" },
                ]}
                onChange={(val) => {
                  if (val === "fabric" || val === "neoforge") {
                    store.selectModLoader(val as ModdedLoaderChoice);
                  }
                }}
              />
            </View>
          ) : null}

          {renderPresetOption(
            "skip",
            "暂不创建，稍后自定义或安装整合包",
            "先进入启动器逛逛，或直接前往 Modrinth 市场挑选现成整合包。",
            "可跳过",
            skipCardFocus,
          )}

          {store.selectedPreset() === "skip" ? (
            <View
              style={{
                backgroundColor: pal().level1Bg,
                borderWidth: pxBorder(2),
                borderColor: pal().border,
                padding: rem(1.0),
                flexDirection: "column",
                gap: rem(0.6),
              }}
            >
              <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
                完成后前往
              </Text>
              <FocusableSegmentedControl
                scopeId={FIRST_INSTANCE_SCOPE_ID}
                groupId="ob.inst.skip_dest"
                size={compact() ? "sm" : "md"}
                value={store.skipDestination}
                options={() => [
                  { value: "home", label: "启动器首页" },
                  { value: "downloads", label: "模组与整合包市场" },
                ]}
                onChange={(val) => {
                  if (val === "home" || val === "downloads") {
                    store.skipDestination.set(val as SkipDestination);
                  }
                }}
              />
            </View>
          ) : (
            <TextField
              {...nameInputFocus}
              label="实例名称（已自动预填，无需打字）"
              value={store.customInstanceName()}
              onChange={({ value }) => {
                store.nameTouched.set(true);
                store.customInstanceName.set(value);
              }}
            />
          )}

          {store.storageSummary().restartRequired && store.selectedPreset() !== "skip" ? (
            <CalloutBanner
              tone="warning"
              title="检测到数据目录已更改（待重启）"
              description="为避免向旧目录重复下载数 GB 资源，本次将仅保存实例配置，重启启动器生效新目录后再点部署。"
            />
          ) : null}
        </>
      }
      footer={
        <>
          <Button
            {...backFocus}
            variant="secondary"
            size={compact() ? "sm" : "md"}
            minWidth={compact() ? undefined : 130}
            onPress={store.goBack}
          >
            上一步
          </Button>

          <Button
            {...finishFocus}
            variant="hero"
            size={compact() ? "sm" : "md"}
            minWidth={compact() ? undefined : 240}
            onPress={store.completeFirstInstance}
          >
            {finishLabel()}
          </Button>
        </>
      }
    />
  );
}
