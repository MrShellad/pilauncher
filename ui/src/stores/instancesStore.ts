import { signal } from "nsh";
import { instancesBridge, type InstanceDto, type UpdateInstanceInputDto } from "../bridge";
import type { CreateInstanceDraft } from "../components/CreateInstanceFlow";
import type { NavSection } from "../layout/AppShell";
import type { InstanceDetailSection } from "../pages/InstanceDetailPage";
import type { RequestedInstanceDetailTarget } from "../pages/InstancesManagePage";

function instancesFingerprint(list: readonly InstanceDto[]): string {
  if (list.length === 0) return "";
  return list
    .map((i) => {
      const j = i.javaConfig;
      return `${i.id}|${i.slug}|${i.name}|${i.gameVersion}|${i.loaderKind}|${i.loaderVersion ?? ""}|${i.status}|${i.totalPlaySecs}|${j?.memoryMaxMb ?? ""}|${j?.javaOverridePath ?? ""}|${j?.extraJvmArgs ?? ""}|${j?.windowWidth ?? ""}|${j?.windowHeight ?? ""}|${j?.fullscreen ?? ""}|${j?.wrapperCommand ?? ""}`;
    })
    .join(";");
}

export interface InstancesStore {
  initialInstances: InstanceDto[];
  initialSelectedInstanceId: string | null;
  instances: ReturnType<typeof signal<InstanceDto[]>>;
  selectedInstanceId: ReturnType<typeof signal<string | null>>;
  requestedDetailTarget: ReturnType<typeof signal<RequestedInstanceDetailTarget | null>>;
  requestedCreateSeq: ReturnType<typeof signal<number>>;
  commitInstances: (next: InstanceDto[]) => void;
  refreshInstances: () => void;
  openCreateInstanceFlow: () => void;
  openInstanceDetailSection: (instanceId: string, section: InstanceDetailSection) => void;
  handleDeployInstance: (id: string, openDrawer?: boolean) => void;
  handleCancelDeployInstance: (id: string) => void;
  handleCreateQuickInstance: (name: string, gameVersion: string) => void;
  handleCreateCustomInstance: (
    draft: CreateInstanceDraft,
    autoDeploy?: boolean,
    openDrawer?: boolean,
  ) => void;
  handleUpdateInstance: (input: UpdateInstanceInputDto) => InstanceDto;
  handleDeleteInstance: (id: string) => void;
}

export interface InstancesStoreDeps {
  isEphemeralSession: boolean;
  setActiveSection: (sec: NavSection) => void;
  refreshBackdrop: (instId?: string | null) => void;
  refreshTasks: () => void;
  openTaskDrawerSilent: () => void;
  onExitedRunningInstances: (
    exitedFromRunning: readonly InstanceDto[],
    allInstances: readonly InstanceDto[],
  ) => void;
}

export function createInstancesStore(deps: InstancesStoreDeps): InstancesStore {
  const initialInstances = instancesBridge.list();
  const instances = signal<InstanceDto[]>(initialInstances);
  const initialSelectedInstanceId =
    initialInstances.length > 0 ? initialInstances[0].id : null;
  const selectedInstanceId = signal<string | null>(initialSelectedInstanceId);
  const requestedDetailTarget = signal<RequestedInstanceDetailTarget | null>(null);
  let detailRequestSeq = 0;
  const requestedCreateSeq = signal(0);
  let createRequestSeq = 0;

  let lastInstancesFp = instancesFingerprint(initialInstances);
  const prevInstanceStatuses = new Map<string, string>(
    initialInstances.map((inst) => [inst.id, inst.status]),
  );

  const openCreateInstanceFlow = () => {
    createRequestSeq += 1;
    requestedCreateSeq.set(createRequestSeq);
    deps.setActiveSection("instances");
  };

  const openInstanceDetailSection = (
    instanceId: string,
    section: InstanceDetailSection,
  ) => {
    selectedInstanceId.set(instanceId);
    detailRequestSeq += 1;
    requestedDetailTarget.set({
      instanceId,
      section,
      seq: detailRequestSeq,
    });
    deps.setActiveSection("instances");
  };

  const commitInstances = (next: InstanceDto[]) => {
    const exitedFromRunning: InstanceDto[] = [];
    for (const inst of next) {
      if (prevInstanceStatuses.get(inst.id) === "running" && inst.status !== "running") {
        exitedFromRunning.push(inst);
      }
    }
    prevInstanceStatuses.clear();
    for (const inst of next) {
      prevInstanceStatuses.set(inst.id, inst.status);
    }

    const fp = instancesFingerprint(next);
    if (fp !== lastInstancesFp) {
      lastInstancesFp = fp;
      instances.set(next);
      deps.refreshBackdrop(selectedInstanceId());
    }
    const currentSelected = selectedInstanceId();
    if (currentSelected && !next.some((inst) => inst.id === currentSelected)) {
      selectedInstanceId.set(next.length > 0 ? next[0].id : null);
    }

    if (exitedFromRunning.length > 0) {
      deps.onExitedRunningInstances(exitedFromRunning, next);
    }
  };

  const refreshInstances = () => {
    try {
      commitInstances(instancesBridge.list());
    } catch {
      // Keep previous list on transient bridge error.
    }
  };

  const handleDeployInstance = (id: string, openDrawer = true) => {
    void instancesBridge
      .deploy(id, true)
      .then(() => {
        refreshInstances();
        deps.refreshTasks();
        if (openDrawer) {
          deps.openTaskDrawerSilent();
        }
      })
      .catch(() => {
        refreshInstances();
        deps.refreshTasks();
      });
  };

  const handleCancelDeployInstance = (id: string) => {
    try {
      instancesBridge.cancelDeploy(id);
    } catch {
      // Fallback: if task already finished or detached, remove unready record cleanly.
    }
    deps.refreshTasks();
    refreshInstances();
  };

  const handleCreateQuickInstance = (name: string, gameVersion: string) => {
    const created = instancesBridge.createJava({
      name,
      gameVersion,
      loaderKind: "vanilla",
    });
    commitInstances(instancesBridge.list());
    selectedInstanceId.set(created.id);
    if (!deps.isEphemeralSession) {
      handleDeployInstance(created.id, true);
    }
  };

  const handleCreateCustomInstance = (
    draft: CreateInstanceDraft,
    autoDeploy = true,
    openDrawer = true,
  ) => {
    const created = instancesBridge.createJava({
      name: draft.name,
      folderName: draft.folderName,
      gameVersion: draft.gameVersion,
      loaderKind: draft.loaderKind,
      loaderVersion: draft.loaderVersion,
    });
    commitInstances(instancesBridge.list());
    selectedInstanceId.set(created.id);
    if (!deps.isEphemeralSession && autoDeploy) {
      handleDeployInstance(created.id, openDrawer);
    }
  };

  const handleUpdateInstance = (input: UpdateInstanceInputDto): InstanceDto => {
    const updated = instancesBridge.updateJava(input);
    commitInstances(instancesBridge.list());
    return updated;
  };

  const handleDeleteInstance = (id: string) => {
    instancesBridge.remove(id);
    const updated = instancesBridge.list();
    commitInstances(updated);
    if (selectedInstanceId() === id) {
      selectedInstanceId.set(updated.length > 0 ? updated[0].id : null);
    }
  };

  return {
    initialInstances,
    initialSelectedInstanceId,
    instances,
    selectedInstanceId,
    requestedDetailTarget,
    requestedCreateSeq,
    commitInstances,
    refreshInstances,
    openCreateInstanceFlow,
    openInstanceDetailSection,
    handleDeployInstance,
    handleCancelDeployInstance,
    handleCreateQuickInstance,
    handleCreateCustomInstance,
    handleUpdateInstance,
    handleDeleteInstance,
  };
}
