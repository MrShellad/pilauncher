import { Text, View, signal } from "nsh";
import { Button, CalloutBanner, Tag, TextField } from "nsh-oreui";
import {
  LauncherMarket,
  type MarketProjectDetailDto,
  type MarketProjectSummaryDto,
  type MarketProjectVersionDto,
  type ModpackInstallResultDto,
} from "ore/launcher";
import { suggestFolderName, type LoaderId } from "../data/gameVersions";
import { useFocusable, useTextFieldFocus } from "../focus";
import { TYPO } from "../layout/typography";
import {
  formatByteSize,
  formatMarketLoaderLabel,
} from "../pages/downloads/marketplaceData";
import {
  BedrockSideDrawer,
  DrawerSectionCard,
  DrawerStatusStrip,
} from "./BedrockSideDrawer";
import { OreIcon } from "./OreIcon";

export interface ModpackInstallDrawerProps {
  open: () => boolean;
  providerId: () => string;
  summary: () => MarketProjectSummaryDto | null;
  detail: () => MarketProjectDetailDto | null;
  explicitVersionId: () => string | null;
  onClose: () => void;
  onInstalled: (result: ModpackInstallResultDto) => void;
}

function resolveVersionForDrawer(
  detail: MarketProjectDetailDto | null,
  explicitVersionId: string | null,
): MarketProjectVersionDto | null {
  if (!detail || detail.versions.length === 0) return null;
  if (explicitVersionId) {
    const exact = detail.versions.find((v) => v.id === explicitVersionId);
    if (exact) return exact;
  }
  return (
    detail.versions.find((v) => v.versionType.toLowerCase() === "release") ??
    detail.versions[0] ??
    null
  );
}

function inferLoaderId(loaders: readonly string[]): LoaderId {
  for (const raw of loaders) {
    const lower = raw.trim().toLowerCase();
    if (
      lower === "neoforge" ||
      lower === "fabric" ||
      lower === "forge" ||
      lower === "quilt"
    ) {
      return lower;
    }
  }
  return "vanilla";
}

/**
 * Right-docked Bedrock 1.27 confirmation drawer for creating a brand-new Minecraft instance
 * from a marketplace modpack (`.mrpack`).
 */
export function ModpackInstallDrawer(props: ModpackInstallDrawerProps) {
  const draftName = signal<string>("");
  const draftFolder = signal<string>("");
  const folderCustomized = signal<boolean>(false);
  const lastSeedKey = signal<string>("");
  const submitting = signal<boolean>(false);
  const submitError = signal<string | null>(null);

  const selectedVersion = () =>
    resolveVersionForDrawer(props.detail(), props.explicitVersionId());

  const ensureDraftSeeded = () => {
    const sum = props.summary();
    if (!sum || !props.open()) return;
    const ver = selectedVersion();
    const seedKey = `${sum.id}::${ver?.id ?? "latest"}`;
    if (lastSeedKey() === seedKey) return;

    const title = props.detail()?.title || sum.title;
    const mcVer = ver?.gameVersions[0] || sum.gameVersions[0] || "latest";
    const loader = inferLoaderId(ver?.loaders ?? sum.loaders);

    lastSeedKey.set(seedKey);
    draftName.set(title);
    draftFolder.set(suggestFolderName(title, mcVer, loader));
    folderCustomized.set(false);
    submitError.set(null);
  };

  const handleNameChange = (value: string) => {
    draftName.set(value);
    submitError.set(null);
    if (!folderCustomized()) {
      const ver = selectedVersion();
      const sum = props.summary();
      const mcVer = ver?.gameVersions[0] || sum?.gameVersions[0] || "latest";
      const loader = inferLoaderId(ver?.loaders ?? sum?.loaders ?? []);
      draftFolder.set(suggestFolderName(value, mcVer, loader));
    }
  };

  const handleFolderChange = (value: string) => {
    draftFolder.set(value);
    folderCustomized.set(true);
    submitError.set(null);
  };

  const handleConfirm = async () => {
    const sum = props.summary();
    if (!sum || submitting()) return;

    const name = draftName().trim();
    const folder = draftFolder().trim();
    if (name.length === 0) {
      submitError.set("实例名称不能为空。");
      return;
    }
    if (folder.length === 0) {
      submitError.set("文件夹名称不能为空。");
      return;
    }
    if (/[\\/:*?"<>|]/.test(folder) || folder.includes("..")) {
      submitError.set(
        "文件夹名称不能包含路径分隔符或非法字符（/ \\ : * ? \" < > | 或 ..）。",
      );
      return;
    }

    submitting.set(true);
    submitError.set(null);
    try {
      const ver = selectedVersion();
      const result = await LauncherMarket.installModpackAsInstance(
        sum.id,
        ver?.id ?? props.explicitVersionId() ?? undefined,
        name,
        folder,
        props.providerId(),
      );
      props.onClose();
      props.onInstalled(result);
    } catch (err) {
      submitError.set(err instanceof Error ? err.message : String(err));
    } finally {
      submitting.set(false);
    }
  };

  const sum = () => {
    ensureDraftSeeded();
    return props.summary();
  };

  const isCurseForge = () => props.providerId().toLowerCase() === "curseforge";
  const formatTagLabel = () => (isCurseForge() ? "CurseForge .zip" : ".mrpack");

  const versionSummaryLine = () => {
    const ver = selectedVersion();
    if (!ver) {
      return isCurseForge()
        ? "将自动匹配最新稳定版 CurseForge 整合包"
        : "将自动匹配最新稳定版 .mrpack";
    }
    const mc = ver.gameVersions[0] ? `MC ${ver.gameVersions[0]}` : "";
    const loaders = ver.loaders.map(formatMarketLoaderLabel).join(" / ");
    const size = formatByteSize(ver.primaryFileSize);
    return [ver.versionNumber || ver.name, mc, loaders, size]
      .filter((s) => s.length > 0)
      .join(" · ");
  };

  const MODPACK_DRAWER_SCOPE_ID = "drawer.modpack_install";
  const confirmFocus = useFocusable(
    MODPACK_DRAWER_SCOPE_ID,
    `${MODPACK_DRAWER_SCOPE_ID}.confirm`,
    {
      autoFocus: true,
      isDisabled: () => submitting(),
      onActivate: () => void handleConfirm(),
    },
  );
  const cancelFocus = useFocusable(
    MODPACK_DRAWER_SCOPE_ID,
    `${MODPACK_DRAWER_SCOPE_ID}.cancel`,
    {
      isDisabled: () => submitting(),
      onActivate: props.onClose,
    },
  );
  const nameFieldFocus = useTextFieldFocus(
    MODPACK_DRAWER_SCOPE_ID,
    `${MODPACK_DRAWER_SCOPE_ID}.name`,
  );
  const folderFieldFocus = useTextFieldFocus(
    MODPACK_DRAWER_SCOPE_ID,
    `${MODPACK_DRAWER_SCOPE_ID}.folder`,
  );

  return (
    <BedrockSideDrawer
      open={props.open()}
      scopeId={MODPACK_DRAWER_SCOPE_ID}
      defaultFocusId={`${MODPACK_DRAWER_SCOPE_ID}.confirm`}
      title="创建整合包实例"
      accessibilityLabel="确认创建整合包实例抽屉"
      scrollLabel="整合包实例配置滚动区"
      width={420}
      onClose={() => {
        if (!submitting()) props.onClose();
      }}
      topStrip={
        sum() ? (
          <DrawerStatusStrip
            label={props.detail()?.title || sum()!.title}
            sublabel={versionSummaryLine()}
            trailing={<Tag tone="info" label={formatTagLabel()} />}
          />
        ) : undefined
      }
      footer={
        <View class="flex-col gap-2 w-full">
          <Button
            {...confirmFocus}
            variant="primary"
            size="md"
            fullWidth={true}
            isLoading={submitting()}
            prefix={<OreIcon name="download" size={16} color="#FFFFFF" />}
            onPress={() => void handleConfirm()}
          >
            {submitting() ? "正在解析清单并创建..." : "确认创建并安装"}
          </Button>
          <Button
            {...cancelFocus}
            variant="secondary"
            size="md"
            fullWidth={true}
            isDisabled={submitting()}
            onPress={props.onClose}
          >
            取消
          </Button>
        </View>
      }
    >
      {submitError() ? (
        <CalloutBanner
          tone="danger"
          title="创建整合包实例失败"
          description={submitError() ?? ""}
        />
      ) : null}

      <DrawerSectionCard tone="surface">
        <View class="flex-col gap-3 w-full">
          <Text style={TYPO.heading}>实例基本信息</Text>
          <TextField
            {...nameFieldFocus}
            label="实例名称"
            placeholder="例如 Fabulously Optimized"
            value={draftName()}
            clearable={true}
            accessibilityLabel="整合包实例名称输入框"
            onChange={({ value }) => handleNameChange(value)}
          />
          <TextField
            {...folderFieldFocus}
            label="目录名称"
            placeholder="例如 fabulously-optimized-1-21-4"
            value={draftFolder()}
            accessibilityLabel="整合包实例目录名称输入框"
            onChange={({ value }) => handleFolderChange(value)}
          />
        </View>
      </DrawerSectionCard>

      <DrawerSectionCard tone="recessed">
        <View class="flex-col gap-1.5 w-full">
          <Text style={TYPO.body}>自动部署流程</Text>
          <Text style={TYPO.caption}>
            {isCurseForge()
              ? "1. 下载并解析 manifest.json 清单，自动锁定整合包声明的 Minecraft 与引导器版本；"
              : "1. 下载并校验 .mrpack 清单，自动锁定整合包声明的 Minecraft 与引导器版本；"}
          </Text>
          <Text style={TYPO.caption}>
            2. 解压 overrides 配置，并并发校验下载全部整合包模组与资源；
          </Text>
          <Text style={TYPO.caption}>
            3. 自动触发核心游戏文件与对应 Java 运行时部署，可在任务中心实时查看进度。
          </Text>
        </View>
      </DrawerSectionCard>
    </BedrockSideDrawer>
  );
}
