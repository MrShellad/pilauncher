import { cleanup, signal } from "nsh";
import { callBridgeSafe, tasksBridge, type InstanceDto, type TaskDto } from "../bridge";
import { summarizeTasks } from "../utils/tasks";

function safeListTasks(): TaskDto[] {
  return callBridgeSafe(() => tasksBridge.list(), []);
}

function tasksFingerprint(list: readonly TaskDto[]): string {
  if (list.length === 0) return "";
  return list
    .map((t) => {
      const stepsSig = t.steps
        .map((s) => `${s.id}:${s.state}:${s.completedUnits}/${s.totalUnits}`)
        .join(",");
      return `${t.taskId}|${t.state}|${t.phase}|${t.stage}|${t.currentStepIndex}|${t.completedItems}/${t.totalItems}|${t.failedItems}|${t.downloadedBytes}/${t.totalBytes}|${t.speedBytesPerSec}|${t.cancellable ? 1 : 0}|${t.statusMessage ?? ""}|${t.activeFile ?? ""}|${t.errorMessage ?? ""}|${stepsSig}`;
    })
    .join(";");
}

export interface TasksStore {
  managedTasks: ReturnType<typeof signal<TaskDto[]>>;
  taskDrawerOpen: ReturnType<typeof signal<boolean>>;
  taskSummary: () => ReturnType<typeof summarizeTasks>;
  refreshTasks: () => void;
  openTaskDrawer: () => void;
  toggleTaskDrawer: () => void;
  startTaskPolling: () => void;
}

export interface TasksStoreDeps {
  getInstances: () => InstanceDto[];
  refreshInstances: () => void;
  isOnboardingActive: () => boolean;
}

export function createTasksStore(deps: TasksStoreDeps): TasksStore {
  const initialTasks = safeListTasks();
  const managedTasks = signal<TaskDto[]>(initialTasks);
  const taskDrawerOpen = signal(false);
  let lastTasksFp = tasksFingerprint(initialTasks);

  const refreshTasks = () => {
    const next = safeListTasks();
    const fp = tasksFingerprint(next);
    if (fp !== lastTasksFp) {
      const hadInstanceTask =
        managedTasks().some((t) => t.taskKind === "install_instance") ||
        next.some((t) => t.taskKind === "install_instance");
      lastTasksFp = fp;
      managedTasks.set(next);
      if (hadInstanceTask) {
        deps.refreshInstances();
      }
    } else if (
      deps.getInstances().some((i) => i.status === "installing" || i.status === "running")
    ) {
      deps.refreshInstances();
    }
  };

  const taskSummary = () => summarizeTasks(managedTasks());

  const openTaskDrawer = () => {
    refreshTasks();
    taskDrawerOpen.set(true);
  };

  const toggleTaskDrawer = () => {
    if (deps.isOnboardingActive()) return;
    if (taskDrawerOpen()) {
      taskDrawerOpen.set(false);
    } else {
      openTaskDrawer();
    }
  };

  const startTaskPolling = () => {
    // Throttled global Task Manager & running-game polling (300ms when active, 600ms idle).
    // Only commits to signals when snapshots actually change.
    let idleTick = 0;
    const taskPollTimer = setInterval(() => {
      const isOpen = taskDrawerOpen();
      const current = managedTasks();
      const hadActive =
        current.some((t) => t.state === "running" || t.state === "queued") ||
        deps.getInstances().some((i) => i.status === "installing" || i.status === "running");
      if (!isOpen && !hadActive) {
        idleTick += 1;
        if (idleTick % 2 !== 0) return;
      }
      refreshTasks();
    }, 300);
    cleanup(() => clearInterval(taskPollTimer));
  };

  return {
    managedTasks,
    taskDrawerOpen,
    taskSummary,
    refreshTasks,
    openTaskDrawer,
    toggleTaskDrawer,
    startTaskPolling,
  };
}
