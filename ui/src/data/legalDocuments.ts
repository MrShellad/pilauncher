/**
 * Single Source of Truth (SSOT) for OreLauncher User Agreement, Privacy Policy,
 * and Legal/Onboarding revision constants consumed by both the first-run OOBE gate
 * and `设置 -> 诊断与关于`.
 */

import { t } from "../i18n";

export const CURRENT_LEGAL_VERSION = 1;
export const CURRENT_ONBOARDING_VERSION = 1;

export type LegalDocTab = "terms" | "privacy" | "notices";

export interface LegalSummaryBullet {
  title: string;
  body: string;
}

export interface LegalSection {
  heading: string;
  paragraphs: readonly string[];
}

export interface LegalContentBundle {
  effectiveDate: string;
  summaryBullets: readonly LegalSummaryBullet[];
  termsTitle: string;
  termsSections: readonly LegalSection[];
  privacyTitle: string;
  privacySections: readonly LegalSection[];
  noticesTitle: string;
  noticesSections: readonly LegalSection[];
}

const LEGAL_ZH_CN: LegalContentBundle = {
  effectiveDate: "2026-12-28 · v1",
  summaryBullets: [
    {
      title: "非官方开源启动器（GPL v3.0-only）",
      body: "OreLauncher 并非 Minecraft 官方产品，未获 Mojang 或 Microsoft 批准或关联；游玩需拥有正版授权并遵守《Minecraft EULA》。",
    },
    {
      title: "本地优先 · 零遥测追踪",
      body: "不设自有账号与统计服务器，不收集或上传您的个人身份、游玩记录或设备指纹，所有配置仅存于本机。",
    },
    {
      title: "凭据加密 · 日志强制脱敏",
      body: "微软 OAuth 令牌与代理密码仅存于系统密钥链或本机加密库，日志与诊断报告自动脱敏掩码。",
    },
    {
      title: "第三方网络通信透明披露",
      body: "仅在触发登录、下载或市场检索时直连 Microsoft、Mojang/BMCLAPI、Modrinth 或 Adoptium/Zulu 服务端。",
    },
  ],
  termsTitle: "OreLauncher 用户协议（使用条款）",
  termsSections: [
    {
      heading: "1. 项目定位与非官方免责声明",
      paragraphs: [
        "OreLauncher 是一款基于 GNU General Public License v3.0-only（GPL-3.0-only）发布的独立开源跨平台 Minecraft 启动器。",
        "NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT. 本软件与 Mojang Studios、Microsoft Corporation 无任何隶属、赞助或背书关系。",
      ],
    },
    {
      heading: "2. 正版授权与合法使用要求",
      paragraphs: [
        "使用 OreLauncher 启动 Minecraft: Java Edition 前，您必须拥有合法有效的微软正版账号及对应游戏所有权，并严格遵守《Minecraft 最终用户许可协议（EULA）》与《Microsoft 服务协议》。",
        "OreLauncher 不内置、不分发、不提供任何受版权保护的游戏本体、贴图或音频文件。若您启用“本机 MC 动态全景背景”或“本机主菜单音乐”，启动器仅在您另行确认知情同意后，以只读方式加载您本机合法已安装的客户端资源。",
      ],
    },
    {
      heading: "3. 第三方内容与风险提示",
      paragraphs: [
        "启动器内置对 Modrinth 模组/整合包市场、主流模组加载器（Fabric、NeoForge、Forge、Quilt）以及镜像源（如 BMCLAPI）的访问支持。第三方模组、资源包、光影与镜像服务均由各自作者或运营方维护，安装与运行前请自行甄别安全性与兼容性。",
      ],
    },
    {
      heading: "4. 开源许可与责任限制",
      paragraphs: [
        "本软件按 GNU GPL v3.0-only 协议“按现状（AS IS）”提供，不附带任何明示或默示的适销性或特定用途适用性担保。因游戏版本变动、模组冲突、网络中断或第三方服务变更导致的存档损坏或数据丢失，开发者不承担赔偿责任；建议定期备份实例存档目录（saves/）。",
      ],
    },
  ],
  privacyTitle: "OreLauncher 隐私政策",
  privacySections: [
    {
      heading: "1. 零遥测与本地优先原则",
      paragraphs: [
        "OreLauncher 不运营集中式用户数据库、不嵌入广告 SDK、不收集分析埋点或崩溃自动上报。您的实例列表、游玩时长统计、全局偏好与语言设置全部保存在您本地的数据目录（settings.json 与 SQLite 数据库）中。",
      ],
    },
    {
      heading: "2. 账号凭据与敏感信息保护",
      paragraphs: [
        "使用微软 Device Code 登录时，您的微软账号密码仅在微软官方网页或手机浏览器中输入，OreLauncher 永不接触或保存您的账号密码。",
        "授权完成后返回的 OAuth 刷新令牌、Minecraft 访问令牌及可选的代理密码，仅保存在操作系统密钥链或本机加密密钥库中。所有运行日志、启动命令回显与导出的诊断报告均执行强制脱敏（***REDACTED***），不会泄露任何认证凭据。",
      ],
    },
    {
      heading: "3. 必要的第三方网络连接",
      paragraphs: [
        "仅当您主动触发对应功能时，启动器会从您的设备直接向以下第三方服务发起 HTTPS 请求，您的网络请求将受对应服务商的隐私政策约束：",
        "• Microsoft / Xbox Live / Minecraft Services：设备码授权、令牌刷新、所有权校验与皮肤/披风/好友列表获取；",
        "• Mojang 官方源 / BMCLAPI / 您自定义的镜像地址：游戏版本清单、依赖库、客户端与资产校验下载；",
        "• Modrinth API 及模组加载器元数据源（Fabric / NeoForge / Forge / Quilt）：模组搜索、详情与安装；",
        "• Adoptium (Eclipse Temurin) / Azul Zulu / Mojang Runtime：按需下载受托管的 Java 运行时。",
      ],
    },
    {
      heading: "4. 数据管理与清除权",
      paragraphs: [
        "您对本机所有数据拥有完全控制权：可随时在「设置 → 账号与安全」中注销账号并清除所有本地加密令牌，在「设置 → 存储与数据」中清理缓存或直接删除启动器数据根目录，或在「设置 → 外观与显示」随时撤回对本机游戏全景与主菜单音乐的只读授权。",
      ],
    },
  ],
  noticesTitle: "开源许可与第三方致谢",
  noticesSections: [
    {
      heading: "1. 本项目开源许可",
      paragraphs: [
        "OreLauncher 基于 GNU General Public License v3.0-only（GPL-3.0-only）协议开源发布，您可以依据该协议自由使用、研究、修改与分发源代码。",
      ],
    },
    {
      heading: "2. 致谢上游开源项目",
      paragraphs: [
        "本项目的跨平台界面、元数据解析、下载校验及图标字体得益于以下优秀开源社区与项目：",
        "• Modrinth 开源生态（daedalus — MIT；app-lib — GNU GPL v3.0-only）：提供 Minecraft 元数据规范与启动器架构设计参考（本项目不包含任何 Modrinth 品牌资产）；",
        "• Native Shell (NSH) 与 OreUI-NSH：提供跨平台原生 UI 渲染基座与 Bedrock 风格组件库；",
        "• Lucide Icons（ISC）、Fusion Pixel 像素字体（SIL OFL 1.1）与 OPPO Sans 字体；",
        "• Rust 开源社区核心基础库（Tokio、SQLx、Reqwest、Gilrs、Tracing 等）。",
      ],
    },
    {
      heading: "3. 完整许可全文查阅",
      paragraphs: [
        "如需查阅完整的版权归属与第三方开源许可证全文，可随时前往「设置 → 诊断与关于 → 查看第三方开源许可声明（THIRD_PARTY_NOTICES）」。",
      ],
    },
  ],
};

const LEGAL_EN: LegalContentBundle = {
  effectiveDate: "2026-12-28 · v1",
  summaryBullets: [
    {
      title: "Unofficial Open-Source Launcher (GPL v3.0-only)",
      body: "NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT. A legitimate Minecraft license is required.",
    },
    {
      title: "Local-First & Zero Telemetry",
      body: "No proprietary analytics or tracking servers. Instances, playtime stats, and preferences stay strictly on your device.",
    },
    {
      title: "Encrypted Credentials & Redacted Logs",
      body: "Microsoft OAuth tokens and proxy passwords are stored in the OS keychain or local encrypted vault and redacted from all logs and diagnostics.",
    },
    {
      title: "Transparent Direct Network Requests",
      body: "Connects directly to Microsoft/Xbox, Mojang/BMCLAPI mirrors, Modrinth, and Adoptium/Zulu only when you use those features.",
    },
  ],
  termsTitle: "OreLauncher Terms of Use",
  termsSections: [
    {
      heading: "1. Unofficial Notice & Open-Source License",
      paragraphs: [
        "OreLauncher is an independent, open-source cross-platform Minecraft launcher licensed under GNU General Public License v3.0-only (GPL-3.0-only).",
        "NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.",
      ],
    },
    {
      heading: "2. Legitimate Ownership & Compliance",
      paragraphs: [
        "Launching Minecraft: Java Edition requires a valid Microsoft account owning Minecraft: Java Edition and compliance with the Minecraft EULA and Microsoft Services Agreement.",
        "OreLauncher does not bundle or redistribute copyrighted game assets. Optional local panorama and menu music features only perform read-only access to locally installed assets after separate explicit user consent.",
      ],
    },
    {
      heading: "3. Third-Party Content & Warranty Disclaimer",
      paragraphs: [
        "Mods, modpacks, resource packs, shaders, and download mirrors are maintained by third parties. The software is provided \"AS IS\" without warranty of any kind under GPL-3.0-only. Please back up your instance saves regularly.",
      ],
    },
  ],
  privacyTitle: "OreLauncher Privacy Policy",
  privacySections: [
    {
      heading: "1. Local-First & Zero Telemetry",
      paragraphs: [
        "OreLauncher operates no telemetry, advertising, or user-tracking backend. All launcher configuration, instance metadata, and playtime history remain stored locally in your data directory (settings.json and SQLite).",
      ],
    },
    {
      heading: "2. Credential Security & Mandatory Redaction",
      paragraphs: [
        "Microsoft Device Code sign-in happens directly on Microsoft's official verification page; OreLauncher never sees your password. Issued tokens and optional proxy passwords are stored in the OS keychain or local encrypted vault and are strictly redacted (***REDACTED***) from logs and diagnostic exports.",
      ],
    },
    {
      heading: "3. External Third-Party Services",
      paragraphs: [
        "Direct HTTPS requests are made only when you invoke related actions: Microsoft/Xbox/Minecraft Services (auth, profile, skins), Mojang/BMCLAPI/custom mirrors (game assets), Modrinth & loader APIs (Fabric/NeoForge/Forge/Quilt), and Adoptium/Zulu/Mojang runtimes (managed Java downloads).",
      ],
    },
    {
      heading: "4. Full User Control",
      paragraphs: [
        "You can sign out and wipe stored credentials at any time under Settings -> Account & Security, clear caches or remove the data directory under Settings -> Storage & Data, and revoke local panorama/music read-only consent under Settings -> Appearance.",
      ],
    },
  ],
  noticesTitle: "Open-Source License & Acknowledgments",
  noticesSections: [
    {
      heading: "1. Project License",
      paragraphs: [
        "OreLauncher is licensed under the GNU General Public License v3.0-only (GPL-3.0-only).",
      ],
    },
    {
      heading: "2. Upstream Open-Source Projects",
      paragraphs: [
        "OreLauncher builds upon and gratefully acknowledges the following open-source projects:",
        "• Modrinth open-source ecosystem (daedalus — MIT; app-lib — GNU GPL v3.0-only), with zero Modrinth brand assets included;",
        "• Native Shell (NSH) & OreUI-NSH cross-platform UI framework and component library;",
        "• Lucide Icons (ISC), Fusion Pixel font (SIL OFL 1.1), and OPPO Sans font;",
        "• Core Rust ecosystem crates (Tokio, SQLx, Reqwest, Gilrs, Tracing, and more).",
      ],
    },
    {
      heading: "3. Full Notices",
      paragraphs: [
        "Complete third-party copyright and license texts are always available under Settings -> Diagnostics & About -> Third-Party Open Source Notices.",
      ],
    },
  ],
};

export function resolveLegalBundle(localeTag: string): LegalContentBundle {
  return localeTag.toLowerCase().startsWith("en") ? LEGAL_EN : LEGAL_ZH_CN;
}

export function formatConsentDate(timestampMs: number | null | undefined): string {
  if (!timestampMs || !Number.isFinite(timestampMs) || timestampMs <= 0) {
    return t("legal.not_recorded");
  }
  const d = new Date(timestampMs);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}
