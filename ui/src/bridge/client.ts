import {
  LauncherAccounts,
  LauncherApp,
  LauncherAudio,
  LauncherBackdrop,
  LauncherDiagnostics,
  LauncherDownloads,
  LauncherInput,
  LauncherInstances,
  LauncherJava,
  LauncherMarket,
  LauncherMods,
  LauncherPackTransfer,
  LauncherPacks,
  LauncherScreenshots,
  LauncherSettings,
  LauncherStorage,
  LauncherTasks,
  LauncherVersions,
} from "ore/launcher";

/**
 * Single runtime gateway to Rust NSH native modules (`ore/launcher`).
 *
 * UI pages, components, layout helpers, and stores must consume these domain
 * facades (or `ui/src/stores/`) rather than importing runtime symbols from
 * `"ore/launcher"` directly.
 */
export const accountsBridge = LauncherAccounts;
export const appBridge = LauncherApp;
export const audioBridge = LauncherAudio;
export const backdropBridge = LauncherBackdrop;
export const diagnosticsBridge = LauncherDiagnostics;
export const downloadsBridge = LauncherDownloads;
export const inputBridge = LauncherInput;
export const instancesBridge = LauncherInstances;
export const javaBridge = LauncherJava;
export const marketBridge = LauncherMarket;
export const modsBridge = LauncherMods;
export const packTransferBridge = LauncherPackTransfer;
export const packsBridge = LauncherPacks;
export const screenshotsBridge = LauncherScreenshots;
export const settingsBridge = LauncherSettings;
export const storageBridge = LauncherStorage;
export const tasksBridge = LauncherTasks;
export const versionsBridge = LauncherVersions;

export const launcherBridge = {
  accounts: accountsBridge,
  app: appBridge,
  audio: audioBridge,
  backdrop: backdropBridge,
  diagnostics: diagnosticsBridge,
  downloads: downloadsBridge,
  input: inputBridge,
  instances: instancesBridge,
  java: javaBridge,
  market: marketBridge,
  mods: modsBridge,
  packTransfer: packTransferBridge,
  packs: packsBridge,
  screenshots: screenshotsBridge,
  settings: settingsBridge,
  storage: storageBridge,
  tasks: tasksBridge,
  versions: versionsBridge,
} as const;
