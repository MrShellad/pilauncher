import { Text, View } from "nsh";
import { Button, Tag } from "nsh-oreui";
import type {
  MarketProjectDetailDto,
  MarketProjectVersionDto,
  MarketVersionDependencyDto,
} from "../../bridge";
import { SettingsDivider } from "../../components/BedrockSettingsSheet";
import { OreIcon, type OreIconName } from "../../components/OreIcon";
import { useFocusable } from "../../focus";
import { t } from "../../i18n";
import { TYPO } from "../../layout/typography";
import {
  formatByteSize,
  formatMarketLoaderLabel,
  formatProviderLabel,
  formatRelativeTimeZh,
} from "./marketplaceData";

export type DetailTab = "overview" | "versions" | "dependencies";

export const VERSIONS_PER_PAGE = 8;

export function environmentMeta(env: string): {
  icon: OreIconName;
  label: string;
} {
  switch (env) {
    case "server":
      return { icon: "server", label: t("market.env.server") };
    case "both":
      return { icon: "globe", label: t("market.env.both") };
    case "client":
    default:
      return { icon: "monitor", label: t("market.env.client") };
  }
}

export function versionChannelLabel(vtype: string): {
  label: string;
  tone: "success" | "warning" | "danger" | "neutral";
} {
  switch (vtype.toLowerCase()) {
    case "release":
      return { label: t("market.channel.release"), tone: "success" };
    case "beta":
      return { label: "Beta", tone: "warning" };
    case "alpha":
      return { label: "Alpha", tone: "danger" };
    default:
      return { label: vtype, tone: "neutral" };
  }
}

export function depTypeLabel(depType: string): {
  label: string;
  tone: "warning" | "info" | "danger" | "neutral";
} {
  switch (depType) {
    case "required":
      return { label: t("market.dep_type.required"), tone: "warning" };
    case "optional":
      return { label: t("market.dep_type.optional"), tone: "info" };
    case "incompatible":
      return { label: t("market.dep_type.incompatible"), tone: "danger" };
    case "embedded":
      return { label: t("market.dep_type.embedded"), tone: "neutral" };
    default:
      return { label: depType, tone: "neutral" };
  }
}

export function collectUniqueDependencies(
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

export function SidebarMetaRow(props: { label: string; value: string }) {
  return (
    <View class="flex-row items-center justify-between gap-3 w-full">
      <Text style={TYPO.caption}>{props.label}</Text>
      <Text class="truncate" style={TYPO.meta}>
        {props.value}
      </Text>
    </View>
  );
}

export function DetailRetryButton(props: {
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
      {t("common.retry")}
    </Button>
  );
}

export function DetailVersionRow(props: {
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

export function DetailVersionPagination(props: {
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
          {t("market.detail.prev_page")}
        </Button>

        <Text style={TYPO.meta}>
          {t("market.detail.page_summary", {
            page: props.safePage(),
            totalPages: props.totalPages(),
            totalVersions: props.totalVersions(),
          })}
        </Text>

        <Button
          {...nextFocus}
          variant="neutral"
          size="sm"
          minWidth={props.unit * 46}
          isDisabled={props.safePage() >= props.totalPages()}
          onPress={props.onNext}
        >
          {t("market.detail.next_page")}
        </Button>
      </View>
    </View>
  );
}

export interface MarketDetailMetadataSectionsProps {
  sectionPad: number;
  unit: number;
  scale: number;
  innerGap: number;
  badgeHeight: number;
  chipHeight: number;
  isMobileFlush: boolean;
  providerId: () => string;
  detailLoading: () => boolean;
  latestVersion: () => MarketProjectVersionDto | null;
  licenseId: () => string | null | undefined;
  env: () => { icon: OreIconName; label: string };
  loaders: () => string[];
  visibleGameVersions: () => string[];
  hiddenVersionCount: () => number;
}

export function MarketDetailMetadataSections(
  props: MarketDetailMetadataSectionsProps,
) {
  return (
    <>
      <View
        style={{
          width: "100%",
          padding: props.sectionPad,
          flexDirection: "column",
          gap: props.unit * 3,
        }}
      >
        <SidebarMetaRow
          label={t("market.detail.meta_provider")}
          value={formatProviderLabel(props.providerId())}
        />
        <SidebarMetaRow
          label={t("market.detail.meta_latest_version")}
          value={
            props.latestVersion()?.versionNumber ??
            (props.detailLoading() ? t("common.loading") : "—")
          }
        />
        <SidebarMetaRow
          label={t("market.detail.meta_file_size")}
          value={
            props.latestVersion()
              ? formatByteSize(props.latestVersion()!.primaryFileSize)
              : "—"
          }
        />
        {props.licenseId() ? (
          <SidebarMetaRow
            label={t("market.detail.meta_license")}
            value={props.licenseId() ?? ""}
          />
        ) : null}
      </View>

      <SettingsDivider level={0} />

      {/* Environment — sole display location */}
      <View
        style={{
          width: "100%",
          padding: props.sectionPad,
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: props.innerGap,
        }}
      >
        <Text style={props.isMobileFlush ? TYPO.meta : TYPO.heading}>
          {t("market.detail.section_environment")}
        </Text>
        <View
          style={{
            height: props.badgeHeight,
            backgroundColor: "#2B2C2E",
            borderWidth: 2,
            borderColor: "#1E1E1F",
            paddingHorizontal: props.unit * 4,
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "center",
            gap: props.unit * 2,
            flexShrink: 0,
          }}
        >
          <OreIcon name={props.env().icon} size={props.unit * 6} color="#FFFFFF" />
          <Text
            style={{
              fontSize: Math.round(12 * props.scale),
              lineHeight: props.unit * 8,
              fontWeight: "400",
              color: "#FFFFFF",
            }}
          >
            {props.env().label}
          </Text>
        </View>
      </View>

      <SettingsDivider level={0} />

      {/* Supported Loaders — sole display location */}
      <View
        style={{
          width: "100%",
          padding: props.sectionPad,
          flexDirection: "column",
          gap: props.unit * 4,
        }}
      >
        <Text style={props.isMobileFlush ? TYPO.meta : TYPO.heading}>
          {t("market.detail.section_loaders")}
        </Text>
        <View
          style={{
            flexDirection: "row",
            alignItems: "center",
            flexWrap: "wrap",
            gap: props.unit * 3,
            width: "100%",
          }}
        >
          {props.loaders().length === 0 ? (
            <Text style={TYPO.caption}>{t("market.detail.any_loader")}</Text>
          ) : (
            props.loaders().map((loader) => (
              <View
                style={{
                  height: props.isMobileFlush ? props.badgeHeight : props.chipHeight,
                  backgroundColor: "#2B2C2E",
                  borderWidth: 2,
                  borderColor: "#1E1E1F",
                  paddingHorizontal: props.unit * 4,
                  flexDirection: "row",
                  alignItems: "center",
                  gap: props.unit * 2.5,
                }}
              >
                {loader === "fabric" ||
                loader === "neoforge" ||
                loader === "forge" ||
                loader === "quilt" ? (
                  <OreIcon
                    name={loader as OreIconName}
                    size={props.isMobileFlush ? props.unit * 6 : props.unit * 7}
                    color="#D6C285"
                  />
                ) : null}
                <Text
                  style={{
                    fontSize: Math.round(12 * props.scale),
                    lineHeight: props.unit * 8,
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
          padding: props.sectionPad,
          flexDirection: "column",
          gap: props.unit * 4,
        }}
      >
        <Text style={props.isMobileFlush ? TYPO.meta : TYPO.heading}>
          {t("market.detail.section_game_versions")}
        </Text>
        <View
          style={{
            flexDirection: "row",
            alignItems: "center",
            flexWrap: "wrap",
            gap: props.unit * 3,
            width: "100%",
          }}
        >
          {props.visibleGameVersions().map((ver) => (
            <View
              style={{
                height: props.badgeHeight,
                backgroundColor: "#2B2C2E",
                borderWidth: 2,
                borderColor: "#1E1E1F",
                paddingHorizontal: props.unit * 3.5,
                alignItems: "center",
                justifyContent: "center",
              }}
            >
              <Text
                style={{
                  fontSize: Math.round(12 * props.scale),
                  lineHeight: props.unit * 8,
                  fontWeight: "400",
                  color: "#E6E8EB",
                }}
              >
                {ver}
              </Text>
            </View>
          ))}
          {props.hiddenVersionCount() > 0 ? (
            <View
              style={{
                height: props.badgeHeight,
                backgroundColor: "#242425",
                borderWidth: 2,
                borderColor: "#1E1E1F",
                paddingHorizontal: props.unit * 3.5,
                alignItems: "center",
                justifyContent: "center",
              }}
            >
              <Text style={TYPO.caption}>{`+${props.hiddenVersionCount()}`}</Text>
            </View>
          ) : null}
        </View>
      </View>
    </>
  );
}
