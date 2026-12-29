import { Image, Text, View, signal } from "nsh";
import { isAvailable as isDesktopAvailable } from "nsh/desktop";
import {
  Button,
  CalloutBanner,
  ScrollArea,
  Spinner,
  Tag,
} from "nsh-oreui";
import type {
  MarketProjectDetailDto,
  MarketProjectSummaryDto,
  MarketProjectVersionDto,
  MarketVersionDependencyDto,
} from "ore/launcher";
import {
  BedrockSettingsSheet,
  SettingsDivider,
} from "../../components/BedrockSettingsSheet";
import { OreIcon, type OreIconName } from "../../components/OreIcon";
import {
  FocusableSegmentedControl,
  effectiveInputMode,
  focusNodeById,
  useFocusScope,
  useFocusable,
} from "../../focus";
import { TYPO } from "../../layout/typography";
import { resolveChromeInsets, safeViewportSize } from "../../layout/windowChrome";
import {
  categoryIconName,
  formatByteSize,
  formatLocalizedCount,
  formatMarkdownBodyPlain,
  formatMarketLoaderLabel,
  formatProviderLabel,
  formatRelativeTimeZh,
  localizeCategoryLabel,
} from "./marketplaceData";
import type { MarketplaceStore } from "./marketplaceState";

type DetailTab = "overview" | "versions" | "dependencies";

const VERSIONS_PER_PAGE = 8;

function environmentMeta(env: string): {
  icon: OreIconName;
  label: string;
} {
  switch (env) {
    case "server":
      return { icon: "server", label: "服务端" };
    case "both":
      return { icon: "globe", label: "双端" };
    case "client":
    default:
      return { icon: "monitor", label: "客户端" };
  }
}

function versionChannelLabel(vtype: string): {
  label: string;
  tone: "success" | "warning" | "danger" | "neutral";
} {
  switch (vtype.toLowerCase()) {
    case "release":
      return { label: "正式版", tone: "success" };
    case "beta":
      return { label: "Beta", tone: "warning" };
    case "alpha":
      return { label: "Alpha", tone: "danger" };
    default:
      return { label: vtype, tone: "neutral" };
  }
}

function depTypeLabel(depType: string): {
  label: string;
  tone: "warning" | "info" | "danger" | "neutral";
} {
  switch (depType) {
    case "required":
      return { label: "必需前置", tone: "warning" };
    case "optional":
      return { label: "可选扩展", tone: "info" };
    case "incompatible":
      return { label: "已知冲突", tone: "danger" };
    case "embedded":
      return { label: "内置打包", tone: "neutral" };
    default:
      return { label: depType, tone: "neutral" };
  }
}

function collectUniqueDependencies(
  detail: MarketProjectDetailDto | null,
): MarketVersionDependencyDto[] {
  if (!detail) return [];
  const seen = new Set<string>();
  const out: MarketVersionDependencyDto[] = [];
  for (const ver of detail.versions.slice(0, 10)) {
    for (const dep of ver.dependencies) {
      const key = `${dep.dependencyType}:${dep.projectId ?? dep.versionId ?? ""}`;
      if (!dep.projectId || seen.has(key)) continue;
      seen.add(key);
      out.push(dep);
    }
  }
  return out.sort((a, b) => {
    const rank = (t: string) =>
      t === "required" ? 0 : t === "optional" ? 1 : t === "embedded" ? 2 : 3;
    return rank(a.dependencyType) - rank(b.dependencyType);
  });
}

function SidebarMetaRow(props: { label: string; value: string }) {
  return (
    <View class="flex-row items-center justify-between gap-3 w-full">
      <Text style={TYPO.caption}>{props.label}</Text>
      <Text class="truncate" style={TYPO.meta}>
        {props.value}
      </Text>
    </View>
  );
}

function DetailRetryButton(props: {
  scopeId: string;
  onPress: () => void;
}) {
  const retryFocus = useFocusable(props.scopeId, `${props.scopeId}.retry`, {
    onActivate: props.onPress,
  });
  return (
    <Button
      {...retryFocus}
      variant="secondary"
      size="sm"
      onPress={props.onPress}
    >
      重试
    </Button>
  );
}

function DetailVersionRow(props: {
  scopeId: string;
  ver: MarketProjectVersionDto;
  unit: number;
  innerGap: number;
  compact?: boolean;
  isInstalling: () => boolean;
  actionLabel: string;
  onInstall: () => void;
}) {
  const { ver, unit, innerGap, compact } = props;
  const ch = versionChannelLabel(ver.versionType);
  const mcLabel =
    ver.gameVersions.length > 3
      ? `${ver.gameVersions.slice(0, 3).join(", ")} +${ver.gameVersions.length - 3}`
      : ver.gameVersions.join(", ");
  const btnFocus = useFocusable(props.scopeId, `${props.scopeId}.ver.${ver.id}`, {
    isDisabled: props.isInstalling,
    onActivate: props.onInstall,
  });

  return (
    <View
      style={{
        width: "100%",
        backgroundColor: "#313233",
        borderWidth: 2,
        borderColor: "#1E1E1F",
        paddingHorizontal: compact ? unit * 5 : unit * 7,
        paddingVertical: compact ? unit * 4 : unit * 6,
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        gap: compact ? unit * 4 : innerGap,
      }}
    >
      <View class="flex-col gap-1 flex-1 min-w-0">
        <View class="flex-row items-center gap-2 flex-wrap">
          <Text class="truncate" style={compact ? TYPO.meta : TYPO.body}>
            {ver.versionNumber || ver.name}
          </Text>
          <Tag tone={ch.tone} label={ch.label} />
          {mcLabel ? <Tag tone="info" label={mcLabel} /> : null}
        </View>
        <Text style={TYPO.caption}>
          {`${ver.loaders.map(formatMarketLoaderLabel).join(" / ")} · ${formatByteSize(ver.primaryFileSize)} · ${formatRelativeTimeZh(ver.datePublished)}`}
        </Text>
      </View>
      <View style={{ flexShrink: 0 }}>
        <Button
          {...btnFocus}
          variant="primary"
          size="sm"
          minWidth={compact ? unit * 36 : unit * 48}
          isLoading={props.isInstalling()}
          prefix={<OreIcon name="download" size={14} color="#FFFFFF" />}
          onPress={props.onInstall}
        >
          {props.actionLabel}
        </Button>
      </View>
    </View>
  );
}

function DetailVersionPagination(props: {
  scopeId: string;
  unit: number;
  pad: number;
  innerGap: number;
  safePage: () => number;
  totalPages: () => number;
  totalVersions: () => number;
  onPrev: () => void;
  onNext: () => void;
}) {
  const prevFocus = useFocusable(props.scopeId, `${props.scopeId}.ver_page.prev`, {
    isDisabled: () => props.safePage() <= 1,
    onActivate: props.onPrev,
  });
  const nextFocus = useFocusable(props.scopeId, `${props.scopeId}.ver_page.next`, {
    isDisabled: () => props.safePage() >= props.totalPages(),
    onActivate: props.onNext,
  });

  return (
    <View style={{ width: "100%", flexShrink: 0, flexDirection: "column" }}>
      <SettingsDivider level={0} />
      <View
        style={{
          width: "100%",
          paddingHorizontal: props.pad,
          paddingVertical: props.unit * 5,
          backgroundColor: "#3D3E40",
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: props.innerGap,
        }}
      >
        <Button
          {...prevFocus}
          variant="neutral"
          size="sm"
          minWidth={props.unit * 46}
          isDisabled={props.safePage() <= 1}
          onPress={props.onPrev}
        >
          上一页
        </Button>

        <Text style={TYPO.meta}>
          {`第 ${props.safePage()} / ${props.totalPages()} 页 · 共 ${props.totalVersions()} 个版本`}
        </Text>

        <Button
          {...nextFocus}
          variant="neutral"
          size="sm"
          minWidth={props.unit * 46}
          isDisabled={props.safePage() >= props.totalPages()}
          onPress={props.onNext}
        >
          下一页
        </Button>
      </View>
    </View>
  );
}

/**
 * Pixel-aligned, fixed-chrome live Modrinth Project Detail subpage:
 * - Pinned Hero header (solid `#2B2C2E` icon background), pinned centered `SegmentedControl`,
 *   and pinned inspector sidebar never scroll away;
 * - Dedicated `<ScrollArea>` lives strictly inside the active content panel (`项目简介` /
 *   `版本列表` / `依赖关系`);
 * - `版本列表` includes a pinned bottom pagination bar (`上一页 / 第 X / Y 页 / 下一页`).
 */
export function MarketDetailPage(props: {
  scopeId?: string;
  summary: MarketProjectSummaryDto;
  store: MarketplaceStore;
  scale: number;
  locale: string;
  backLabel?: string;
  primaryActionLabel?: string;
  versionActionLabel?: string;
  onBack?: () => void;
  onRequestInstall?: (
    versionId: string | null,
    preferredGameVersion: string | null,
  ) => void;
}) {
  const { summary, store, scale } = props;
  const SCOPE_ID = props.scopeId ?? "downloads.detail";
  const triggerInstall = (
    versionId: string | null,
    preferredGameVersion: string | null,
  ) => {
    if (props.onRequestInstall) {
      props.onRequestInstall(versionId, preferredGameVersion);
    } else {
      store.openInstallDrawer(versionId, preferredGameVersion);
    }
  };
  const activeTab = signal<DetailTab>("overview");
  const versionPage = signal<number>(1);

  const detail = () => store.detailData();
  const title = () => detail()?.title || summary.title;
  const author = () => detail()?.author || summary.author;
  const iconUrl = () => detail()?.iconUrl ?? summary.iconUrl;
  const categories = () => {
    const d = detail();
    return d && d.categories.length > 0 ? d.categories : summary.categories;
  };
  const loaders = () => {
    const d = detail();
    return d && d.loaders.length > 0 ? d.loaders : summary.loaders;
  };
  const gameVersions = () => {
    const d = detail();
    return d && d.gameVersions.length > 0
      ? d.gameVersions
      : summary.gameVersions;
  };
  const env = () => environmentMeta(detail()?.environment ?? summary.environment);
  const downloads = () => detail()?.downloads ?? summary.downloads;
  const follows = () => detail()?.follows ?? summary.follows;
  const updatedAt = () => detail()?.updatedAt || summary.dateModified;
  const versions = () => detail()?.versions ?? [];
  const latestVersion = () => versions()[0] ?? null;
  const uniqueDeps = () => collectUniqueDependencies(detail());

  const totalVersionPages = () =>
    Math.max(1, Math.ceil(versions().length / VERSIONS_PER_PAGE));
  const safeVersionPage = () =>
    Math.max(1, Math.min(versionPage(), totalVersionPages()));
  const isMobileFlush = !isDesktopAvailable;
  const displayedVersions = () => {
    if (isMobileFlush) {
      return versions();
    }
    const page = safeVersionPage();
    const start = (page - 1) * VERSIONS_PER_PAGE;
    return versions().slice(start, start + VERSIONS_PER_PAGE);
  };

  // Strict 2px OreUI pixel-grid multiples (`unit = 2 * scale`).
  const unit = Math.max(2, Math.round(2 * scale));
  const pad = unit * 8; // 16px at 1.0x
  const gap = unit * 8; // 16px column/section gap
  const innerGap = unit * 6; // 12px internal spacing
  const iconSize = unit * 32; // 64×64px square icon aligned to 2-row header
  const badgeHeight = unit * 12; // 24px category & environment badge height
  const chipHeight = unit * 14; // 28px loader chip height
  const sideWidth = unit * 152; // 304px fixed inspector column on desktop
  const mobileChrome = () => resolveChromeInsets(true);
  const mobileSideContentWidth = () => {
    const safeW = safeViewportSize(true, false, false).width;
    return Math.max(206, Math.min(244, Math.round(safeW * 0.31)));
  };
  const mobilePad = unit * 5; // 10px compact mobile padding
  const mobileIconSize = unit * 21; // 42×42px compact identity icon

  const visibleGameVersions = () => gameVersions().slice(0, 12);
  const hiddenVersionCount = () =>
    Math.max(0, gameVersions().length - visibleGameVersions().length);

  useFocusScope({
    id: SCOPE_ID,
    defaultFocusId: `${SCOPE_ID}.install`,
    onBack: () => props.onBack?.(),
    onPrimaryAction: () => triggerInstall(null, null),
    onScroll: (dir) => {
      if (!isMobileFlush && activeTab() === "versions" && versions().length > VERSIONS_PER_PAGE) {
        if (dir === "down") {
          versionPage.set(Math.min(totalVersionPages(), safeVersionPage() + 1));
        } else {
          versionPage.set(Math.max(1, safeVersionPage() - 1));
        }
      }
    },
    legend: () => [
      { action: "confirm", label: "确认" },
      {
        action: "primary_action",
        label: props.primaryActionLabel ? "创建实例" : "下载安装",
      },
      { action: "back", label: props.backLabel ?? "返回市场" },
    ],
  });

  const installFocus = useFocusable(SCOPE_ID, `${SCOPE_ID}.install`, {
    autoFocus: true,
    isDisabled: () => store.installingProjectId() === summary.id,
    onActivate: () => triggerInstall(null, null),
  });

  // When entering the detail subpage via keyboard/gamepad, move focus immediately onto
  // the primary action button so the user never loses visual focus after the list unmounts.
  queueMicrotask(() => {
    const mode = effectiveInputMode();
    if (mode === "keyboard" || mode === "gamepad") {
      focusNodeById(SCOPE_ID, `${SCOPE_ID}.install`);
    }
  });

  const renderInstalledBanner = () =>
    store.targetInstance && store.isProjectInstalled(summary) ? (
      <View
        style={{
          width: "100%",
          height: isMobileFlush ? badgeHeight : chipHeight,
          backgroundColor: "#1E4623",
          borderWidth: 2,
          borderColor: "#3C8527",
          paddingHorizontal: unit * 4,
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "center",
          gap: unit * 3,
        }}
      >
        <OreIcon name="badge-check" size={unit * 6} color="#7EE05A" />
        <Text
          style={{
            fontSize: Math.round((isMobileFlush ? 11 : 12) * scale),
            lineHeight: unit * 8,
            fontWeight: "400",
            color: "#7EE05A",
          }}
        >
          已安装于当前实例
        </Text>
      </View>
    ) : null;

  const renderPrimaryInstallButton = () => (
    <Button
      {...installFocus}
      variant={
        store.targetInstance && store.isProjectInstalled(summary)
          ? "secondary"
          : "primary"
      }
      size={isMobileFlush ? "sm" : "md"}
      fullWidth={true}
      isLoading={store.installingProjectId() === summary.id}
      prefix={
        <OreIcon
          name="download"
          size={isMobileFlush ? 14 : 16}
          color={
            store.targetInstance && store.isProjectInstalled(summary)
              ? "#1E1E1F"
              : "#FFFFFF"
          }
        />
      }
      onPress={() => triggerInstall(null, null)}
    >
      {props.primaryActionLabel ??
        (store.targetInstance
          ? store.isProjectInstalled(summary)
            ? "重新下载到当前实例"
            : "下载到当前实例"
          : "下载安装")}
    </Button>
  );

  const renderMetadataSections = (sectionPad: number) => (
    <>
      <View
        style={{
          width: "100%",
          padding: sectionPad,
          flexDirection: "column",
          gap: unit * 3,
        }}
      >
        <SidebarMetaRow
          label="来源平台"
          value={formatProviderLabel(store.providerId())}
        />
        <SidebarMetaRow
          label="最新版本"
          value={
            latestVersion()?.versionNumber ??
            (store.detailLoading() ? "加载中..." : "—")
          }
        />
        <SidebarMetaRow
          label="文件体积"
          value={
            latestVersion()
              ? formatByteSize(latestVersion()!.primaryFileSize)
              : "—"
          }
        />
        {detail()?.licenseId ? (
          <SidebarMetaRow
            label="开源协议"
            value={detail()!.licenseId ?? ""}
          />
        ) : null}
      </View>

      <SettingsDivider level={0} />

      {/* Environment — sole display location */}
      <View
        style={{
          width: "100%",
          padding: sectionPad,
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: innerGap,
        }}
      >
        <Text style={isMobileFlush ? TYPO.meta : TYPO.heading}>运行环境</Text>
        <View
          style={{
            height: badgeHeight,
            backgroundColor: "#2B2C2E",
            borderWidth: 2,
            borderColor: "#1E1E1F",
            paddingHorizontal: unit * 4,
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "center",
            gap: unit * 2,
            flexShrink: 0,
          }}
        >
          <OreIcon name={env().icon} size={unit * 6} color="#FFFFFF" />
          <Text
            style={{
              fontSize: Math.round(12 * scale),
              lineHeight: unit * 8,
              fontWeight: "400",
              color: "#FFFFFF",
            }}
          >
            {env().label}
          </Text>
        </View>
      </View>

      <SettingsDivider level={0} />

      {/* Supported Loaders — sole display location */}
      <View
        style={{
          width: "100%",
          padding: sectionPad,
          flexDirection: "column",
          gap: unit * 4,
        }}
      >
        <Text style={isMobileFlush ? TYPO.meta : TYPO.heading}>支持加载器</Text>
        <View
          style={{
            flexDirection: "row",
            alignItems: "center",
            flexWrap: "wrap",
            gap: unit * 3,
            width: "100%",
          }}
        >
          {loaders().length === 0 ? (
            <Text style={TYPO.caption}>通用 / 不限加载器</Text>
          ) : (
            loaders().map((loader) => (
              <View
                style={{
                  height: isMobileFlush ? badgeHeight : chipHeight,
                  backgroundColor: "#2B2C2E",
                  borderWidth: 2,
                  borderColor: "#1E1E1F",
                  paddingHorizontal: unit * 4,
                  flexDirection: "row",
                  alignItems: "center",
                  gap: unit * 2.5,
                }}
              >
                {loader === "fabric" ||
                loader === "neoforge" ||
                loader === "forge" ||
                loader === "quilt" ? (
                  <OreIcon
                    name={loader as OreIconName}
                    size={isMobileFlush ? unit * 6 : unit * 7}
                    color="#D6C285"
                  />
                ) : null}
                <Text
                  style={{
                    fontSize: Math.round(12 * scale),
                    lineHeight: unit * 8,
                    fontWeight: "400",
                    color: "#FFFFFF",
                  }}
                >
                  {formatMarketLoaderLabel(loader)}
                </Text>
              </View>
            ))
          )}
        </View>
      </View>

      <SettingsDivider level={0} />

      {/* Supported Game Versions — sole display location */}
      <View
        style={{
          width: "100%",
          padding: sectionPad,
          flexDirection: "column",
          gap: unit * 4,
        }}
      >
        <Text style={isMobileFlush ? TYPO.meta : TYPO.heading}>支持游戏版本</Text>
        <View
          style={{
            flexDirection: "row",
            alignItems: "center",
            flexWrap: "wrap",
            gap: unit * 3,
            width: "100%",
          }}
        >
          {visibleGameVersions().map((ver) => (
            <View
              style={{
                height: badgeHeight,
                backgroundColor: "#2B2C2E",
                borderWidth: 2,
                borderColor: "#1E1E1F",
                paddingHorizontal: unit * 3.5,
                alignItems: "center",
                justifyContent: "center",
              }}
            >
              <Text
                style={{
                  fontSize: Math.round(12 * scale),
                  lineHeight: unit * 8,
                  fontWeight: "400",
                  color: "#E6E8EB",
                }}
              >
                {ver}
              </Text>
            </View>
          ))}
          {hiddenVersionCount() > 0 ? (
            <View
              style={{
                height: badgeHeight,
                backgroundColor: "#242425",
                borderWidth: 2,
                borderColor: "#1E1E1F",
                paddingHorizontal: unit * 3.5,
                alignItems: "center",
                justifyContent: "center",
              }}
            >
              <Text style={TYPO.caption}>{`+${hiddenVersionCount()}`}</Text>
            </View>
          ) : null}
        </View>
      </View>
    </>
  );

  const renderSegmentedTabs = () => (
    <FocusableSegmentedControl
      scopeId={SCOPE_ID}
      groupId={`${SCOPE_ID}.tab`}
      size="sm"
      value={activeTab}
      accessibilityLabel="模组详情页签"
      options={() => [
        { value: "overview", label: "项目简介" },
        {
          value: "versions",
          label: detail() ? `版本列表 (${versions().length})` : "版本列表",
        },
        {
          value: "dependencies",
          label: detail()
            ? `依赖关系 (${uniqueDeps().length})`
            : "依赖关系",
        },
      ]}
      onChange={(value) => {
        if (
          value === "overview" ||
          value === "versions" ||
          value === "dependencies"
        ) {
          activeTab.set(value);
        }
      }}
    />
  );

  const renderActiveBodyContent = (bodyPad: number, bottomExtraPad: number) => (
    <ScrollArea accessibilityLabel="项目详情内容滚动区">
      {store.detailLoading() && !detail() ? (
        <View
          style={{
            width: "100%",
            padding: unit * 14,
            paddingBottom: unit * 14 + bottomExtraPad,
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "center",
            gap: innerGap,
          }}
        >
          <Spinner size={24} accessibilityLabel="正在加载项目详情" />
          <Text style={TYPO.meta}>
            {`正在从 ${formatProviderLabel(store.providerId())} 加载项目详情与版本...`}
          </Text>
        </View>
      ) : activeTab() === "overview" ? (
        <View
          style={{
            width: "100%",
            padding: bodyPad,
            paddingBottom: bodyPad + bottomExtraPad,
            flexDirection: "column",
            gap: isMobileFlush ? unit * 4 : innerGap,
          }}
        >
          <Text style={isMobileFlush ? TYPO.bodyActive : TYPO.heading}>项目介绍</Text>
          <Text style={TYPO.bodyDimmer}>
            {detail()?.description || summary.description}
          </Text>

          {detail()?.body &&
          formatMarkdownBodyPlain(detail()!.body).length > 0 ? (
            <View class="flex-col gap-2.5 w-full">
              <View style={{ paddingVertical: unit * 1.5, width: "100%" }}>
                <SettingsDivider level={0} />
              </View>
              <Text style={isMobileFlush ? TYPO.bodyActive : TYPO.heading}>详细文档</Text>
              <Text style={TYPO.meta}>
                {formatMarkdownBodyPlain(detail()!.body)}
              </Text>
            </View>
          ) : null}
        </View>
      ) : activeTab() === "versions" ? (
        <View
          style={{
            width: "100%",
            padding: bodyPad,
            paddingBottom: bodyPad + bottomExtraPad,
            flexDirection: "column",
            gap: isMobileFlush ? unit * 4 : unit * 5,
          }}
        >
          {versions().length === 0 ? (
            <Text style={TYPO.meta}>暂无可下载的公开版本。</Text>
          ) : (
            displayedVersions().map((ver) => (
              <DetailVersionRow
                scopeId={SCOPE_ID}
                ver={ver}
                unit={unit}
                innerGap={innerGap}
                compact={isMobileFlush}
                isInstalling={() => store.installingProjectId() === summary.id}
                actionLabel={props.versionActionLabel ?? "下载"}
                onInstall={() =>
                  triggerInstall(ver.id, ver.gameVersions[0] ?? null)
                }
              />
            ))
          )}
        </View>
      ) : (
        <View
          style={{
            width: "100%",
            padding: bodyPad,
            paddingBottom: bodyPad + bottomExtraPad,
            flexDirection: "column",
            gap: isMobileFlush ? unit * 4 : unit * 5,
          }}
        >
          {uniqueDeps().length === 0 ? (
            <Text style={TYPO.meta}>
              该项目无需额外前置模组，可直接下载安装。
            </Text>
          ) : (
            uniqueDeps().map((dep) => {
              const badge = depTypeLabel(dep.dependencyType);
              return (
                <View
                  style={{
                    width: "100%",
                    backgroundColor: "#313233",
                    borderWidth: 2,
                    borderColor: "#1E1E1F",
                    paddingHorizontal: isMobileFlush ? unit * 5 : unit * 7,
                    paddingVertical: isMobileFlush ? unit * 4 : unit * 5,
                    flexDirection: "row",
                    alignItems: "center",
                    justifyContent: "space-between",
                    gap: innerGap,
                  }}
                >
                  <View class="flex-col flex-1 min-w-0 gap-0.5">
                    <Text class="truncate" style={TYPO.body}>
                      {dep.projectTitle || dep.projectId || "未知依赖"}
                    </Text>
                    {dep.projectId ? (
                      <Text style={TYPO.caption}>{`ID: ${dep.projectId}`}</Text>
                    ) : null}
                  </View>
                  <Tag tone={badge.tone} label={badge.label} />
                </View>
              );
            })
          )}
        </View>
      )}
    </ScrollArea>
  );

  // Mobile Landscape Scheme A:
  // Flush 2-column edge-to-edge workbench combining Hero Identity + CTA + scrollable attributes
  // in the slim left rail (`#313233`), freeing the entire right column (`#48494A`) for tabs + full-height content.
  if (isMobileFlush) {
    return (
      <View class="flex-1 flex-row w-full min-h-0">
        {/* Left Slim Identity + CTA + Scrollable Attributes Column */}
        <View
          accessibilityLabel="项目身份与属性侧栏"
          style={{
            width: mobileSideContentWidth() + mobileChrome().left,
            paddingLeft: mobileChrome().left,
            height: "100%",
            minHeight: 0,
            flexShrink: 0,
            backgroundColor: "#313233",
            borderRightWidth: 2,
            borderColor: "#1E1E1F",
            flexDirection: "column",
          }}
        >
          <ScrollArea accessibilityLabel="项目属性侧栏">
            <View
              style={{
                width: "100%",
                paddingBottom: mobileChrome().bottom + 12,
                flexDirection: "column",
              }}
            >
              {/* Compact Hero Identity + Primary Action */}
              <View
                style={{
                  width: "100%",
                  padding: mobilePad,
                  flexDirection: "column",
                  gap: unit * 4,
                }}
              >
                <View
                  style={{
                    width: "100%",
                    flexDirection: "row",
                    alignItems: "center",
                    gap: unit * 4,
                  }}
                >
                  <View
                    style={{
                      width: mobileIconSize,
                      height: mobileIconSize,
                      borderWidth: 2,
                      borderColor: "#1E1E1F",
                      backgroundColor: "#2B2C2E",
                      alignItems: "center",
                      justifyContent: "center",
                      overflow: "hidden",
                      flexShrink: 0,
                    }}
                  >
                    {iconUrl() ? (
                      <Image
                        src={iconUrl() ?? ""}
                        fadeDuration={120}
                        accessibilityLabel={`${title()} 详情图标`}
                        style={{
                          width: "100%",
                          height: "100%",
                          objectFit: "cover",
                        }}
                      />
                    ) : (
                      <OreIcon
                        name="package"
                        size={Math.round(mobileIconSize * 0.48)}
                        color="#8C8D90"
                      />
                    )}
                  </View>

                  <View class="flex-col flex-1 min-w-0 gap-0.5">
                    <Text class="truncate" style={TYPO.bodyActive}>
                      {title()}
                    </Text>
                    {author() ? (
                      <View class="flex-row items-center gap-1 min-w-0">
                        <OreIcon name="user" size={12} color="#B1B2B5" />
                        <Text class="truncate" style={TYPO.caption}>
                          {author()}
                        </Text>
                      </View>
                    ) : null}
                  </View>
                </View>

                {categories().length > 0 ? (
                  <View
                    style={{
                      flexDirection: "row",
                      alignItems: "center",
                      flexWrap: "wrap",
                      gap: unit * 2.5,
                      width: "100%",
                    }}
                  >
                    {categories()
                      .slice(0, 3)
                      .map((cat) => (
                        <View
                          style={{
                            height: unit * 10,
                            backgroundColor: "#5B76A8",
                            borderWidth: 2,
                            borderColor: "#1E1E1F",
                            paddingHorizontal: unit * 3,
                            flexDirection: "row",
                            alignItems: "center",
                            justifyContent: "center",
                            gap: unit * 1.5,
                            flexShrink: 0,
                          }}
                        >
                          <OreIcon
                            name={categoryIconName(cat)}
                            size={unit * 5}
                            color="#FFFFFF"
                          />
                          <Text
                            style={{
                              fontSize: Math.round(11 * scale),
                              lineHeight: unit * 7,
                              fontWeight: "400",
                              color: "#FFFFFF",
                            }}
                          >
                            {localizeCategoryLabel(cat, undefined, props.locale)}
                          </Text>
                        </View>
                      ))}
                  </View>
                ) : null}

                <View class="flex-row items-center justify-between gap-2 w-full">
                  <View class="flex-row items-center gap-1">
                    <OreIcon name="download" size={12} color="#D0D1D4" />
                    <Text style={TYPO.caption}>{formatLocalizedCount(downloads())}</Text>
                  </View>
                  <View class="flex-row items-center gap-1">
                    <OreIcon name="heart" size={12} color="#D0D1D4" />
                    <Text style={TYPO.caption}>{formatLocalizedCount(follows())}</Text>
                  </View>
                  <View class="flex-row items-center gap-1">
                    <OreIcon name="clock" size={12} color="#D0D1D4" />
                    <Text style={TYPO.caption}>{formatRelativeTimeZh(updatedAt())}</Text>
                  </View>
                </View>

                {renderInstalledBanner()}
                {renderPrimaryInstallButton()}
              </View>

              <SettingsDivider level={0} />
              {renderMetadataSections(mobilePad)}
            </View>
          </ScrollArea>
        </View>

        {/* Right Full-Height Tabbed Content Workbench */}
        <View
          style={{
            flex: 1,
            minWidth: 0,
            minHeight: 0,
            backgroundColor: "#48494A",
            paddingRight: mobileChrome().right,
            flexDirection: "column",
          }}
        >
          {/* Pinned Full-Width Compact SegmentedControl */}
          <View
            style={{
              width: "100%",
              flexShrink: 0,
              backgroundColor: "#3D3E40",
              borderBottomWidth: 2,
              borderColor: "#1E1E1F",
              paddingHorizontal: unit * 6,
              paddingVertical: unit * 4,
            }}
          >
            {renderSegmentedTabs()}
          </View>

          {store.detailError() ? (
            <View
              style={{
                width: "100%",
                flexShrink: 0,
                paddingHorizontal: unit * 6,
                paddingTop: unit * 4,
              }}
            >
              <CalloutBanner
                tone="danger"
                title="加载详情失败"
                description={store.detailError() ?? ""}
                action={
                  <DetailRetryButton
                    scopeId={SCOPE_ID}
                    onPress={() => store.retryDetail()}
                  />
                }
              />
            </View>
          ) : null}

          <View class="flex-1 min-h-0 w-full flex-col">
            {renderActiveBodyContent(unit * 6, mobileChrome().bottom + 12)}
          </View>
        </View>
      </View>
    );
  }

  return (
    <View
      class="flex-1 flex-row w-full min-h-0"
      style={{
        gap,
        paddingBottom: pad,
      }}
    >
      {/* Left Pinned Inspector Column (Desktop / Steam Deck) */}
      <View
        style={{
          width: sideWidth,
          flexShrink: 0,
          minHeight: 0,
          flexDirection: "column",
        }}
      >
        <ScrollArea accessibilityLabel="项目属性侧栏">
          <BedrockSettingsSheet>
            {/* Primary Action + Version Summary */}
            <View
              style={{
                width: "100%",
                padding: pad,
                paddingBottom: 0,
                flexDirection: "column",
                gap: innerGap,
              }}
            >
              {renderInstalledBanner()}
              {renderPrimaryInstallButton()}
            </View>

            {renderMetadataSections(pad)}
          </BedrockSettingsSheet>
        </ScrollArea>
      </View>

      {/* Right Main Column: Pinned Head + Pinned Centered Tabs + Independently Scrollable Body */}
      <View
        style={{
          flex: 1,
          minWidth: 0,
          minHeight: 0,
          flexDirection: "column",
          gap: innerGap,
        }}
      >
        {/* Pinned Hero Header — solid `#2B2C2E` icon background */}
        <View style={{ width: "100%", flexShrink: 0 }}>
          <BedrockSettingsSheet>
            <View
              style={{
                width: "100%",
                padding: pad,
                flexDirection: "row",
                alignItems: "center",
                gap,
              }}
            >
              <View
                style={{
                  width: iconSize,
                  height: iconSize,
                  borderWidth: 2,
                  borderColor: "#1E1E1F",
                  backgroundColor: "#2B2C2E",
                  alignItems: "center",
                  justifyContent: "center",
                  overflow: "hidden",
                  flexShrink: 0,
                }}
              >
                {iconUrl() ? (
                  <Image
                    src={iconUrl() ?? ""}
                    fadeDuration={120}
                    accessibilityLabel={`${title()} 详情图标`}
                    style={{
                      width: "100%",
                      height: "100%",
                      objectFit: "cover",
                    }}
                  />
                ) : (
                  <OreIcon
                    name="package"
                    size={Math.round(iconSize * 0.44)}
                    color="#8C8D90"
                  />
                )}
              </View>

              <View
                style={{
                  flex: 1,
                  minWidth: 0,
                  height: iconSize,
                  flexDirection: "column",
                  justifyContent: "space-between",
                }}
              >
                {/* Top baseline: Title + Author SVG */}
                <View class="flex-row items-center gap-3 w-full min-w-0">
                  <Text class="truncate" style={TYPO.header4}>
                    {title()}
                  </Text>
                  {author() ? (
                    <View class="flex-row items-center gap-1.5 shrink-0">
                      <OreIcon name="user" size={14} color="#B1B2B5" />
                      <Text class="truncate" style={TYPO.meta}>
                        {author()}
                      </Text>
                    </View>
                  ) : null}
                </View>

                {/* Bottom baseline (flush with icon bottom): Category tags + Stats */}
                <View
                  style={{
                    height: badgeHeight,
                    width: "100%",
                    flexDirection: "row",
                    alignItems: "center",
                    justifyContent: "space-between",
                    gap: innerGap,
                  }}
                >
                  <View class="flex-row items-center gap-2 flex-1 min-w-0">
                    {categories()
                      .slice(0, 4)
                      .map((cat) => (
                        <View
                          style={{
                            height: badgeHeight,
                            backgroundColor: "#5B76A8",
                            borderWidth: 2,
                            borderColor: "#1E1E1F",
                            paddingHorizontal: unit * 4,
                            flexDirection: "row",
                            alignItems: "center",
                            justifyContent: "center",
                            gap: unit * 2,
                            flexShrink: 0,
                          }}
                        >
                          <OreIcon
                            name={categoryIconName(cat)}
                            size={unit * 6}
                            color="#FFFFFF"
                          />
                          <Text
                            style={{
                              fontSize: Math.round(12 * scale),
                              lineHeight: unit * 8,
                              fontWeight: "400",
                              color: "#FFFFFF",
                            }}
                          >
                            {localizeCategoryLabel(cat, undefined, props.locale)}
                          </Text>
                        </View>
                      ))}
                  </View>

                  <View class="flex-row items-center gap-4 shrink-0">
                    <View class="flex-row items-center gap-1.5">
                      <OreIcon name="download" size={14} color="#D0D1D4" />
                      <Text style={TYPO.meta}>
                        {formatLocalizedCount(downloads())}
                      </Text>
                    </View>
                    <View class="flex-row items-center gap-1.5">
                      <OreIcon name="heart" size={14} color="#D0D1D4" />
                      <Text style={TYPO.meta}>
                        {formatLocalizedCount(follows())}
                      </Text>
                    </View>
                    <View class="flex-row items-center gap-1.5">
                      <OreIcon name="clock" size={14} color="#D0D1D4" />
                      <Text style={TYPO.meta}>
                        {formatRelativeTimeZh(updatedAt())}
                      </Text>
                    </View>
                  </View>
                </View>
              </View>
            </View>
          </BedrockSettingsSheet>
        </View>

        {/* Pinned Centered SegmentedControl */}
        <View
          style={{
            width: "100%",
            alignItems: "center",
            justifyContent: "center",
            flexShrink: 0,
          }}
        >
          <View style={{ width: "100%", maxWidth: unit * 240 }}>
            {renderSegmentedTabs()}
          </View>
        </View>

        {store.detailError() ? (
          <View style={{ width: "100%", flexShrink: 0 }}>
            <CalloutBanner
              tone="danger"
              title="加载详情失败"
              description={store.detailError() ?? ""}
              action={
                <DetailRetryButton
                  scopeId={SCOPE_ID}
                  onPress={() => store.retryDetail()}
                />
              }
            />
          </View>
        ) : null}

        {/* Scrollable Content Sheet — owns the scrollbar exclusively for intro/versions/deps */}
        <View
          style={{
            flex: 1,
            minHeight: 0,
            width: "100%",
            backgroundColor: "#48494A",
            borderWidth: 2,
            borderColor: "#1E1E1F",
            flexDirection: "column",
          }}
        >
          {renderActiveBodyContent(pad, 0)}

          {/* Pinned Version Pagination Footer */}
          {activeTab() === "versions" && versions().length > VERSIONS_PER_PAGE ? (
            <DetailVersionPagination
              scopeId={SCOPE_ID}
              unit={unit}
              pad={pad}
              innerGap={innerGap}
              safePage={safeVersionPage}
              totalPages={totalVersionPages}
              totalVersions={() => versions().length}
              onPrev={() => versionPage.set(Math.max(1, safeVersionPage() - 1))}
              onNext={() =>
                versionPage.set(
                  Math.min(totalVersionPages(), safeVersionPage() + 1),
                )
              }
            />
          ) : null}
        </View>
      </View>
    </View>
  );
}
