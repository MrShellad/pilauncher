import { View, signal } from "nsh";
import {
  CalloutBanner,
  DescriptionList,
  Dialog,
  ScrollArea,
  StatItem,
} from "nsh-oreui";
import {
  instancesBridge,
  type InstanceDto,
  type InstanceReadinessDto,
  type SettingsDto,
} from "../bridge";
import { useFocusScope, useFocusable } from "../focus";
import { t } from "../i18n";
import {
  AdaptiveDialogActions,
  type AdaptiveDialogAction,
  adaptiveDialogFooterLayout,
  adaptiveDialogMaxWidth,
  isCompactLandscapeDialog,
} from "./AdaptiveDialogFooter";

interface InstanceRequirementsDialogProps {
  open: () => boolean;
  onClose: () => void;
  instance: () => InstanceDto | null;
  settings: () => SettingsDto;
  isSteamDeck: boolean;
  onDeploy?: (id: string) => void;
}

/** Pure helper mapping Minecraft Java version (both 26.x year-drops and classic 1.x) to its official required Java major version. */
export function requiredJavaMajorForVersion(mcVersion: string): number {
  const core = mcVersion.split("-")[0];
  const parts = core.split(".").map((n) => Number.parseInt(n, 10));
  const major = Number.isFinite(parts[0]) ? parts[0] : 1;
  const minor = Number.isFinite(parts[1]) ? parts[1] : 21;
  const patch = Number.isFinite(parts[2]) ? parts[2] : 0;

  if (major >= 26) return 25;
  if (major === 1) {
    if (minor < 17) return 8;
    if (minor === 17) return 16;
    if (minor < 20 || (minor === 20 && patch < 5)) return 17;
    return 21;
  }
  const snapMatch = /^(\d{2})w\d{2}/i.exec(mcVersion);
  if (snapMatch) {
    const yy = Number.parseInt(snapMatch[1], 10);
    if (yy >= 26) return 25;
    if (yy >= 24) return 21;
    if (yy >= 21) return 17;
    return 8;
  }
  return 21;
}

function statusText(status: string, readiness: InstanceReadinessDto | null): string {
  if (status === "installing") return t("instances.requirements.status_installing");
  if (readiness) {
    if (readiness.isReady) return t("instances.requirements.status_ready_all");
    return t("instances.requirements.status_missing_files", {
      count: readiness.totalMissingFiles,
    });
  }
  switch (status) {
    case "ready":
      return t("instances.requirements.status_ready");
    case "broken":
      return t("instances.requirements.status_broken");
    case "running":
      return t("instances.requirements.status_running");
    default:
      return t("instances.requirements.status_draft");
  }
}

/**
 * Displays runtime requirements (Java version, memory, integrity, platform readiness) for the selected instance.
 */
export function InstanceRequirementsDialog(props: InstanceRequirementsDialogProps) {
  const readiness = signal<InstanceReadinessDto | null>(null);
  const verifying = signal(false);
  let lastCheckedId: string | null = null;

  const REQ_SCOPE_ID = "dialog.instance_requirements";
  useFocusScope(
    {
      id: REQ_SCOPE_ID,
      trap: true,
      defaultFocusId: "req.close",
      onBack: props.onClose,
      legend: () => [
        { action: "confirm", label: t("common.confirm") },
        { action: "back", label: t("instances.selector.legend_close_dialog") },
      ],
    },
    props.open,
  );

  const deployFocus = useFocusable(REQ_SCOPE_ID, "req.deploy", {
    isDisabled: () => currentInstance()?.status === "installing",
    onActivate: () => {
      const inst = currentInstance();
      if (inst && inst.status !== "installing") {
        props.onDeploy?.(inst.id);
      }
    },
  });
  const closeReqFocus = useFocusable(REQ_SCOPE_ID, "req.close", {
    autoFocus: true,
    onActivate: props.onClose,
  });

  const runVerify = (instId: string) => {
    if (verifying()) return;
    verifying.set(true);
    void instancesBridge.verify(instId)
      .then((rep) => {
        readiness.set(rep);
      })
      .catch(() => {
        readiness.set(null);
      })
      .finally(() => {
        verifying.set(false);
      });
  };

  const currentInstance = () => {
    const inst = props.instance();
    if (props.open() && inst && lastCheckedId !== inst.id) {
      lastCheckedId = inst.id;
      readiness.set(null);
      runVerify(inst.id);
    } else if (!props.open()) {
      lastCheckedId = null;
    }
    return inst;
  };

  const reqActions = (): AdaptiveDialogAction[] => {
    const list: AdaptiveDialogAction[] = [];
    const inst = currentInstance();
    if (inst && props.onDeploy) {
      const isInstalling = inst.status === "installing";
      const isVanilla = inst.loaderKind === "vanilla";
      list.push({
        focusProps: deployFocus,
        variant: "primary",
        isDisabled: isInstalling,
        mobileFlex: 1.4,
        mobileMinWidth: 140,
        label: isInstalling
          ? t("instances.requirements.deploying")
          : inst.status === "ready"
            ? isVanilla
              ? t("instances.requirements.verify_repair_vanilla")
              : t("instances.requirements.verify_repair_instance")
            : isVanilla
              ? t("instances.requirements.deploy_now_vanilla")
              : t("instances.requirements.deploy_now_instance"),
        onPress: () => props.onDeploy?.(inst.id),
      });
    }
    list.push({
      focusProps: closeReqFocus,
      variant: "secondary",
      mobileFlex: 0.9,
      mobileMinWidth: 88,
      label: t("common.close"),
      onPress: props.onClose,
    });
    return list;
  };

  const renderRequirementsBody = () => (
    <View class="flex-col gap-3 p-1">
      {currentInstance() === null ? (
        <CalloutBanner
          tone="warning"
          title={t("instances.requirements.no_instance_title")}
          description={t("instances.requirements.no_instance_desc")}
        />
      ) : (
        (() => {
          const inst = currentInstance()!;
          const rep = readiness();
          const javaMajor =
            rep?.requiredJavaMajor ?? requiredJavaMajorForVersion(inst.gameVersion);
          const javaValue = rep?.javaReady
            ? t("instances.requirements.java_ready_value", {
                major: javaMajor,
                version:
                  rep.resolvedJavaVersion ??
                  t("instances.requirements.java_local_binding"),
              })
            : t("instances.requirements.java_auto_value", { major: javaMajor });
          return (
            <View class="flex-col gap-3">
              <DescriptionList
                title={t("instances.requirements.list_title")}
                bordered={true}
              >
                <StatItem
                  label={t("instances.requirements.stat_name")}
                  value={inst.name}
                />
                <StatItem
                  label={t("instances.requirements.stat_version_engine")}
                  value={`Java ${inst.gameVersion} (${inst.loaderKind})`}
                  striped={true}
                />
                <StatItem
                  label={t("instances.requirements.stat_java")}
                  value={javaValue}
                />
                <StatItem
                  label={t("instances.requirements.stat_memory")}
                  value={`${inst.javaConfig?.memoryMaxMb ?? props.settings().defaultMemoryMaxMb} MB`}
                  striped={true}
                />
                <StatItem
                  label={t("instances.requirements.stat_integrity")}
                  value={
                    verifying()
                      ? t("instances.requirements.checking_local_files")
                      : statusText(inst.status, rep)
                  }
                />
                {rep && rep.librariesTotal > 0 ? (
                  <StatItem
                    label={t("instances.requirements.stat_core_libs")}
                    value={t("instances.requirements.core_libs_value", {
                      client: rep.clientJarOk
                        ? t("instances.requirements.client_ok")
                        : t("instances.requirements.client_missing"),
                      libsOk: rep.librariesOk,
                      libsTotal: rep.librariesTotal,
                      assetsOk: rep.assetsOk,
                      assetsTotal: rep.assetsTotal,
                    })}
                    striped={true}
                  />
                ) : null}
                <StatItem
                  label={t("instances.requirements.stat_dir")}
                  value={`instances/${inst.slug}`}
                  striped={!(rep && rep.librariesTotal > 0)}
                />
              </DescriptionList>

              <CalloutBanner
                tone="info"
                title={
                  props.isSteamDeck
                    ? t("instances.requirements.steam_deck_banner_title")
                    : t("instances.requirements.cross_platform_banner_title")
                }
                description={t("instances.requirements.banner_desc")}
              />
            </View>
          );
        })()
      )}
    </View>
  );

  return (
    <Dialog
      open={props.open()}
      title={t("instances.requirements.title")}
      footerLayout={adaptiveDialogFooterLayout()}
      maxWidth={adaptiveDialogMaxWidth(560, 660)}
      onOpenChange={({ open }) => {
        if (!open) props.onClose();
      }}
      footer={<AdaptiveDialogActions actions={reqActions} />}
    >
      {isCompactLandscapeDialog() ? (
        renderRequirementsBody()
      ) : (
        <ScrollArea maxHeight={340} accessibilityLabel={t("instances.requirements.scroll_a11y")}>
          {renderRequirementsBody()}
        </ScrollArea>
      )}
    </Dialog>
  );
}
