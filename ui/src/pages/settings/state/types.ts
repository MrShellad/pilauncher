import type { signal } from "nsh";
import type { ToastTone } from "nsh-oreui";
import type {
  AccountDto,
  BackdropStateDto,
  PlatformSummaryDto,
  SettingsDto,
} from "../../../bridge";
import type { OreIconName } from "../../../components/OreIcon";
import { t } from "../../../i18n";


export type SettingsSectionId =
  | "general"
  | "appearance"
  | "input"
  | "java_runtime"
  | "game_defaults"
  | "network"
  | "storage"
  | "account"
  | "diagnostics";

export type SettingsNavGroupId = "launcher" | "game" | "network_storage" | "system";

export interface SettingsNavItem {
  id: SettingsSectionId;
  group: SettingsNavGroupId;
  label: string;
  icon: OreIconName;
  accentBg: string;
  accentBorder: string;
  iconColor: string;
}

export const SETTINGS_NAV_GROUPS: readonly {
  id: SettingsNavGroupId;
  readonly label: string;
}[] = [
  {
    id: "launcher",
    get label() {
      return t("settings.nav.group_launcher");
    },
  },
  {
    id: "game",
    get label() {
      return t("settings.nav.group_game");
    },
  },
  {
    id: "network_storage",
    get label() {
      return t("settings.nav.group_network_storage");
    },
  },
  {
    id: "system",
    get label() {
      return t("settings.nav.group_system");
    },
  },
];

export const SETTINGS_NAV_ITEMS: readonly SettingsNavItem[] = [
  // 一、启动器
  {
    id: "general",
    group: "launcher",
    get label() {
      return t("settings.nav.general");
    },
    icon: "settings",
    accentBg: "#183D3D",
    accentBorder: "#2A9D8F",
    iconColor: "#7AE5D8",
  },
  {
    id: "appearance",
    group: "launcher",
    get label() {
      return t("settings.nav.appearance");
    },
    icon: "sparkles",
    accentBg: "#1D3557",
    accentBorder: "#457B9D",
    iconColor: "#8ECAE6",
  },
  {
    id: "input",
    group: "launcher",
    get label() {
      return t("settings.nav.input");
    },
    icon: "gamepad",
    accentBg: "#322449",
    accentBorder: "#7E57C2",
    iconColor: "#C4B5FD",
  },
  // 二、游戏
  {
    id: "java_runtime",
    group: "game",
    get label() {
      return t("settings.nav.java_runtime");
    },
    icon: "cpu",
    accentBg: "#1E4623",
    accentBorder: "#3C8527",
    iconColor: "#7EE05A",
  },
  {
    id: "game_defaults",
    group: "game",
    get label() {
      return t("settings.nav.game_defaults");
    },
    icon: "sliders",
    accentBg: "#24472B",
    accentBorder: "#4E9F3D",
    iconColor: "#A3F7BF",
  },
  // 三、网络与存储
  {
    id: "network",
    group: "network_storage",
    get label() {
      return t("settings.nav.network");
    },
    icon: "download",
    accentBg: "#432818",
    accentBorder: "#C86B2B",
    iconColor: "#FFA94D",
  },
  {
    id: "storage",
    group: "network_storage",
    get label() {
      return t("settings.nav.storage");
    },
    icon: "folder-input",
    accentBg: "#3C352E",
    accentBorder: "#8D7B68",
    iconColor: "#E5D3B3",
  },
  // 四、系统
  {
    id: "account",
    group: "system",
    get label() {
      return t("settings.nav.account");
    },
    icon: "user",
    accentBg: "#473812",
    accentBorder: "#C9A227",
    iconColor: "#FFE066",
  },
  {
    id: "diagnostics",
    group: "system",
    get label() {
      return t("settings.nav.diagnostics");
    },
    icon: "info",
    accentBg: "#2E3440",
    accentBorder: "#6C7A89",
    iconColor: "#D8DEE9",
  },
];

export type JavaMajorSlot = 8 | 17 | 21 | 25;

export type ConnectivityFilterTab = "all" | "dns" | "meta" | "cdn";

export interface JavaMajorSlotDef {
  major: JavaMajorSlot;
  title: string;
  readonly placeholder: string;
}

export const JAVA_MAJOR_SLOTS: readonly JavaMajorSlotDef[] = [
  {
    major: 8,
    title: "Java 8",
    get placeholder() {
      return t("settings.state.java_slot_placeholder", { major: 8 });
    },
  },
  {
    major: 17,
    title: "Java 17",
    get placeholder() {
      return t("settings.state.java_slot_placeholder", { major: 17 });
    },
  },
  {
    major: 21,
    title: "Java 21",
    get placeholder() {
      return t("settings.state.java_slot_placeholder", { major: 21 });
    },
  },
  {
    major: 25,
    title: "Java 25",
    get placeholder() {
      return t("settings.state.java_slot_placeholder", { major: 25 });
    },
  },
];

export function parseJavaMajorOption(label: string): JavaMajorSlot {
  if (label.includes("8")) return 8;
  if (label.includes("17")) return 17;
  if (label.includes("25")) return 25;
  return 21;
}

export function parseJavaProviderKey(
  label: string,
): "adoptium" | "mojang" | "zulu" | "android_openjdk" {
  const lower = label.toLowerCase();
  if (lower.includes("android")) return "android_openjdk";
  if (lower.includes("mojang")) return "mojang";
  if (lower.includes("zulu")) return "zulu";
  return "adoptium";
}

export function formatErrorMessage(err: unknown): string {
  if (err instanceof Error) return err.message;
  return String(err);
}

export function formatStorageBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  let value = bytes;
  let unitIdx = 0;
  while (value >= 1024 && unitIdx < units.length - 1) {
    value /= 1024;
    unitIdx += 1;
  }
  if (unitIdx === 0) return `${Math.round(value)} B`;
  const precision = value >= 100 ? 0 : value >= 10 ? 1 : 2;
  return `${value.toFixed(precision)} ${units[unitIdx]}`;
}

export interface SettingsStoreInit {
  platformInfo: PlatformSummaryDto;
  settings: () => SettingsDto;
  accounts: () => AccountDto[];
  selectedInstanceId?: () => string | null;
  peekBackdropState?: () => BackdropStateDto;
  initialSection?: SettingsSectionId;
  section?: () => SettingsSectionId;
  onSelectSection?: (section: SettingsSectionId) => void;
  onSettingsChange?: (next: SettingsDto) => void;
  onBackdropChange?: (next: BackdropStateDto) => void;
  onChangeUiScale: (scale: number) => void;
  onChangeDefaultMemoryMaxMb: (memoryMaxMb: number) => void;
  onBuildDiagnostics: () => string;
  onOpenLogin: () => void;
  onSelectAccount: (id: string) => void;
  onLogoutAccount: (id: string) => void;
  onRestartOnboarding?: () => void;
}

export interface SettingsSliceContext {
  init: SettingsStoreInit;
  initialSettings: SettingsDto;
  isAndroid: boolean;
  isMobile: boolean;
  isLinuxOrSteamDeck: boolean;
  showToast: (
    title: string,
    description: string,
    tone?: ToastTone,
    durationMs?: number,
  ) => void;
  clearCacheDialogOpen: ReturnType<typeof signal<boolean>>;
  noticesDialogOpen: ReturnType<typeof signal<boolean>>;
  legalDialogOpen: ReturnType<typeof signal<boolean>>;
  javaPickerMajor: ReturnType<typeof signal<JavaMajorSlot | null>>;
  javaPickerSource: ReturnType<typeof signal<"system" | "managed">>;
}
