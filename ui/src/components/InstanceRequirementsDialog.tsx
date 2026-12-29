import { View, signal } from "nsh";
import {
  Button,
  CalloutBanner,
  DescriptionList,
  Dialog,
  ScrollArea,
  StatItem,
} from "nsh-oreui";
import {
  LauncherInstances,
  type InstanceDto,
  type InstanceReadinessDto,
  type SettingsDto,
} from "ore/launcher";
import { useFocusScope, useFocusable } from "../focus";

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
  if (status === "installing") return "正在部署下载中...";
  if (readiness) {
    if (readiness.isReady) return "已就绪 · 全部核心与资源完整";
    return `缺失 ${readiness.totalMissingFiles} 项文件，需部署或修复`;
  }
  switch (status) {
    case "ready":
      return "已就绪";
    case "broken":
      return "文件异常 · 建议修复";
    case "running":
      return "运行中";
    default:
      return "待部署（未下载核心与资源）";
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
        { action: "confirm", label: "确认" },
        { action: "back", label: "关闭弹窗" },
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
    void LauncherInstances.verify(instId)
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

  return (
    <Dialog
      open={props.open()}
      title="实例运行需求与环境检查"
      footerLayout="stacked"
      onOpenChange={({ open }) => {
        if (!open) props.onClose();
      }}
      footer={
        <View class="flex-col gap-2 w-full">
          {(() => {
            const inst = currentInstance();
            if (!inst || !props.onDeploy) return null;
            const isInstalling = inst.status === "installing";
            const isVanilla = inst.loaderKind === "vanilla";
            return (
              <Button
                {...deployFocus}
                variant="primary"
                isDisabled={isInstalling}
                onPress={() => props.onDeploy?.(inst.id)}
              >
                {isInstalling
                  ? "正在部署中..."
                  : inst.status === "ready"
                    ? isVanilla
                      ? "校验并修复原版文件"
                      : "校验并修复实例文件"
                    : isVanilla
                      ? "立即下载并部署原版"
                      : "立即下载并部署实例"}
              </Button>
            );
          })()}
          <Button {...closeReqFocus} variant="secondary" onPress={props.onClose}>
            关闭
          </Button>
        </View>
      }
    >
      <ScrollArea maxHeight={340} accessibilityLabel="实例需求详情">
        <View class="flex-col gap-3 p-1">
          {currentInstance() === null ? (
            <CalloutBanner
              tone="warning"
              title="尚未选择实例"
              description="请先点击「选择实例」创建或选中一个原版 Java 实例，系统将自动计算所需的 Java 版本、资源清单与内存需求。"
            />
          ) : (
            (() => {
              const inst = currentInstance()!;
              const rep = readiness();
              const javaMajor =
                rep?.requiredJavaMajor ?? requiredJavaMajorForVersion(inst.gameVersion);
              const javaValue = rep?.javaReady
                ? `Java ${javaMajor} 已就绪 (${rep.resolvedJavaVersion ?? "本地绑定"})`
                : `Java ${javaMajor} (部署时自动检测或托管下载)`;
              return (
                <View class="flex-col gap-3">
                  <DescriptionList title="当前实例需求清单" bordered={true}>
                    <StatItem label="实例名称" value={inst.name} />
                    <StatItem
                      label="游戏版本 / 引擎"
                      value={`Java ${inst.gameVersion} (${inst.loaderKind})`}
                      striped={true}
                    />
                    <StatItem label="所需 Java 运行时" value={javaValue} />
                    <StatItem
                      label="推荐最大内存 (Xmx)"
                      value={`${inst.memoryMaxMb ?? props.settings().defaultMemoryMaxMb} MB`}
                      striped={true}
                    />
                    <StatItem
                      label="部署完整性状态"
                      value={verifying() ? "正在检查本地文件..." : statusText(inst.status, rep)}
                    />
                    {rep && rep.librariesTotal > 0 ? (
                      <StatItem
                        label="核心与依赖库"
                        value={`${rep.clientJarOk ? "Client ✓" : "Client 缺失"} · 依赖 ${rep.librariesOk}/${rep.librariesTotal} · 资源 ${rep.assetsOk}/${rep.assetsTotal}`}
                        striped={true}
                      />
                    ) : null}
                    <StatItem
                      label="独立实例目录"
                      value={`instances/${inst.slug}`}
                      striped={!(rep && rep.librariesTotal > 0)}
                    />
                  </DescriptionList>

                  <CalloutBanner
                    tone="info"
                    title={props.isSteamDeck ? "Steam Deck / Gamescope 兼容就绪" : "跨平台隔离部署"}
                    description="资产池（assets / libraries / versions）全局共享并执行 SHA-1 校验，实例存档、Natives 与配置完全隔离。"
                  />
                </View>
              );
            })()
          )}
        </View>
      </ScrollArea>
    </Dialog>
  );
}
