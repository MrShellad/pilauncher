import type { Locale } from "./config";

export interface UiMessages {
  nav: {
    home: string;
    download: string;
    changelog: string;
    gallery: string;
    brandSubtitle: string;
    mainNavAria: string;
    mobileNavAria: string;
    openMenuAria: string;
    drawerTitle: (siteName: string) => string;
    githubRepo: string;
    languageAria: string;
    languageSectionLabel: string;
  };
  home: {
    latestAnnouncement: string;
    viewDetails: string;
    steamDeckTag: string;
    downloadForOs: (osName: string) => string;
    goToDownloads: string;
    lastUpdated: (date: string) => string;
    supportedPlatformsIos: string;
    supportedPlatformsFallback: string;
    allPlatforms: string;
    githubSource: string;
    switchPreviewHint: string;
    totalActivations: string;
    totalDownloads: string;
    latestRelease: string;
    coreFeaturesTitle: string;
    changelogSectionTitle: string;
    viewFullTimeline: string;
    faqSectionTitle: string;
    getVersion: (version: string) => string;
  };
  download: {
    pageTitle: string;
    metaTitle: (siteName: string) => string;
    metaDescription: (siteName: string) => string;
    allPlatformsTab: string;
    emptyReleases: string;
    publishedAt: (date: string) => string;
    noMatchingArtifacts: string;
    hostedSource: string;
    externalSource: string;
    fileSize: string;
    downloadCount: string;
    downloadArtifact: string;
    unknownSize: string;
    flatpakRepoTitle: string;
    flatpakRepoDesc: string;
    flatpakRepoDownload: string;
    flatpakRepoCopyCmd: string;
    flatpakRepoCopied: string;
  };
  changelog: {
    pageTitle: string;
    metaTitle: (siteName: string) => string;
    metaDescription: (siteName: string) => string;
    allChannels: string;
    downloadVersion: (version: string) => string;
    emptyText: string;
    timelineMeta: (count: number, platforms: string, downloads: string) => string;
    timelineMilestoneOnly: string;
  };
  og: {
    steamDeckBadge: string;
    freeOpenSourceCta: string;
    getVersionCta: (version: string) => string;
    recentUpdateCta: (date: string) => string;
    viewVersionCta: (version: string) => string;
    downloadHeadline: (siteName: string) => string;
    downloadSubtitle: string;
    changelogHeadline: (siteName: string) => string;
    changelogLatestSubtitle: (version: string, title: string) => string;
    changelogFallbackSubtitle: string;
    lastUpdatedPrefix: (date: string) => string;
    previewFooterLeft: string;
    previewFooterRight: string;
  };
  footer: {
    disclaimerEn: string;
    disclaimerLocal: string;
  };
}

export const MESSAGES: Record<Locale, UiMessages> = {
  "zh-CN": {
    nav: {
      home: "首页",
      download: "下载中心",
      changelog: "更新日志",
      gallery: "组件展厅",
      brandSubtitle: "开源跨平台启动器",
      mainNavAria: "主导航",
      mobileNavAria: "移动端导航",
      openMenuAria: "打开导航菜单",
      drawerTitle: (siteName) => `${siteName} 导航`,
      githubRepo: "GitHub 开源仓库",
      languageAria: "切换语言",
      languageSectionLabel: "界面语言",
    },
    home: {
      latestAnnouncement: "公告",
      viewDetails: "查看详情",
      steamDeckTag: "支持 Steam Deck 与手柄",
      downloadForOs: (osName) => `下载 ${osName} 版`,
      goToDownloads: "前往下载中心",
      lastUpdated: (date) => `最后更新：${date}`,
      supportedPlatformsIos: "支持 Windows、Linux / Steam Deck、macOS 与 Android",
      supportedPlatformsFallback: "支持桌面与掌机平台",
      allPlatforms: "全部平台包体",
      githubSource: "GitHub 源码",
      switchPreviewHint: "切换界面预览",
      totalActivations: "累计安装数",
      totalDownloads: "累计下载次数",
      latestRelease: "当前最新版本",
      coreFeaturesTitle: "主要功能",
      changelogSectionTitle: "更新日志",
      viewFullTimeline: "查看全部日志",
      faqSectionTitle: "常见问题",
      getVersion: (version) => `获取 v${version}`,
    },
    download: {
      pageTitle: "下载中心与版本归档",
      metaTitle: (siteName) => `下载中心 — ${siteName}`,
      metaDescription: (siteName) =>
        `下载最新版 ${siteName}（Windows、Linux、Steam Deck、macOS、Android），提供 SHA-256 校验与完整更新日志。`,
      allPlatformsTab: "全部平台",
      emptyReleases: "暂无已发布的版本。",
      publishedAt: (date) => `发布时间：${date}`,
      noMatchingArtifacts: "该版本暂无匹配当前 OS 筛选的包体。",
      hostedSource: "站内托管",
      externalSource: "外部链接",
      fileSize: "体积",
      downloadCount: "下载次数",
      downloadArtifact: "下载此包体",
      unknownSize: "未知大小",
      flatpakRepoTitle: "Linux / Steam Deck Flatpak 自定义软件源",
      flatpakRepoDesc:
        "下载签名源配置文件（.flatpakrepo）双击导入 Discover / GNOME Software，或复制终端命令一键订阅并获取自动更新。",
      flatpakRepoDownload: "下载 .flatpakrepo 配置",
      flatpakRepoCopyCmd: "复制终端订阅命令",
      flatpakRepoCopied: "已复制命令",
    },
    changelog: {
      pageTitle: "更新日志时间轴",
      metaTitle: (siteName) => `更新日志时间轴 — ${siteName}`,
      metaDescription: (siteName) =>
        `查看 ${siteName} 完整版本发布时间轴、更新内容与各平台下载包体。`,
      allChannels: "全部版本",
      downloadVersion: (version) => `下载 v${version}`,
      emptyText: "当前渠道暂无已发布的更新日志，可在管理面板发布版本后自动同步显示。",
      timelineMeta: (count, platforms, downloads) =>
        `包含 ${count} 个平台包体 (${platforms}) · 累计下载 ${downloads}`,
      timelineMilestoneOnly: "里程碑记录（无独立二进制包体）",
    },
    og: {
      steamDeckBadge: "支持 Steam Deck 与手柄",
      freeOpenSourceCta: "获取最新版本",
      getVersionCta: (version) => `下载 ${version}`,
      recentUpdateCta: (date) => `最近更新 ${date}`,
      viewVersionCta: (version) => `查看 ${version}`,
      downloadHeadline: (siteName) => `${siteName} 下载中心`,
      downloadSubtitle:
        "提供 Windows、Linux / Steam Deck、macOS 与 Android 安装包，附带 SHA-256 校验值。",
      changelogHeadline: (siteName) => `${siteName} 更新日志`,
      changelogLatestSubtitle: (version, title) => `最新版本 ${version}：${title}`,
      changelogFallbackSubtitle: "查看各版本更新内容与各平台安装包。",
      lastUpdatedPrefix: (date) => `最后更新：${date}`,
      previewFooterLeft: "Rust 原生界面 · 跨平台",
      previewFooterRight: "GPL-3.0 开源",
    },
    footer: {
      disclaimerEn:
        "NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.",
      disclaimerLocal:
        "非官方 Minecraft 产品，未经 Mojang 或 Microsoft 批准或与其关联。Web 组件体系 1:1 衍生自开源 nsh-oreui（MIT），页面动效受 showheyohtaki/motion-prompt（MIT）启发，不含任何游戏专有素材或版权字体。",
    },
  },
  en: {
    nav: {
      home: "Home",
      download: "Downloads",
      changelog: "Changelog",
      gallery: "UI Gallery",
      brandSubtitle: "Open-Source Launcher",
      mainNavAria: "Primary navigation",
      mobileNavAria: "Mobile navigation",
      openMenuAria: "Open navigation menu",
      drawerTitle: (siteName) => `${siteName} Menu`,
      githubRepo: "GitHub Repository",
      languageAria: "Switch language",
      languageSectionLabel: "Language",
    },
    home: {
      latestAnnouncement: "Notice",
      viewDetails: "Details",
      steamDeckTag: "Steam Deck & Gamepad",
      downloadForOs: (osName) => `Download for ${osName}`,
      goToDownloads: "Go to Downloads",
      lastUpdated: (date) => `Updated ${date}`,
      supportedPlatformsIos: "Available for Windows, Linux / Steam Deck, macOS & Android",
      supportedPlatformsFallback: "Desktop & handheld support",
      allPlatforms: "All Platforms",
      githubSource: "GitHub Source",
      switchPreviewHint: "Switch preview",
      totalActivations: "Total Installs",
      totalDownloads: "Downloads",
      latestRelease: "Latest Release",
      coreFeaturesTitle: "Features",
      changelogSectionTitle: "Changelog",
      viewFullTimeline: "All Releases",
      faqSectionTitle: "FAQ",
      getVersion: (version) => `Get v${version}`,
    },
    download: {
      pageTitle: "Downloads & Release Archive",
      metaTitle: (siteName) => `Downloads — ${siteName}`,
      metaDescription: (siteName) =>
        `Download the latest ${siteName} for Windows, Linux, Steam Deck, macOS, and Android with SHA-256 verification and mirrors.`,
      allPlatformsTab: "All Platforms",
      emptyReleases: "No published releases yet.",
      publishedAt: (date) => `Released: ${date}`,
      noMatchingArtifacts: "No artifacts match the selected platform for this release.",
      hostedSource: "Hosted",
      externalSource: "External",
      fileSize: "Size",
      downloadCount: "Downloads",
      downloadArtifact: "Download Package",
      unknownSize: "Unknown size",
      flatpakRepoTitle: "Linux / Steam Deck Custom Flatpak Repository",
      flatpakRepoDesc:
        "Download the GPG-signed .flatpakrepo config to add PiLauncher to Discover / GNOME Software, or run the one-line command for automatic updates.",
      flatpakRepoDownload: "Download .flatpakrepo",
      flatpakRepoCopyCmd: "Copy CLI Command",
      flatpakRepoCopied: "Copied",
    },
    changelog: {
      pageTitle: "Release Timeline",
      metaTitle: (siteName) => `Changelog — ${siteName}`,
      metaDescription: (siteName) =>
        `Explore the complete ${siteName} release timeline, version highlights, and platform downloads.`,
      allChannels: "All Releases",
      downloadVersion: (version) => `Download v${version}`,
      emptyText: "No published releases in this channel yet.",
      timelineMeta: (count, platforms, downloads) =>
        `${count} platform builds (${platforms}) · ${downloads} downloads`,
      timelineMilestoneOnly: "Milestone entry (no binary artifacts)",
    },
    og: {
      steamDeckBadge: "Steam Deck & Gamepad",
      freeOpenSourceCta: "Download Latest",
      getVersionCta: (version) => `Get ${version}`,
      recentUpdateCta: (date) => `Updated ${date}`,
      viewVersionCta: (version) => `View ${version}`,
      downloadHeadline: (siteName) => `${siteName} Downloads`,
      downloadSubtitle:
        "Builds for Windows, Linux / Steam Deck, macOS, and Android with SHA-256 checksums.",
      changelogHeadline: (siteName) => `${siteName} Changelog`,
      changelogLatestSubtitle: (version, title) => `Latest ${version}: ${title}`,
      changelogFallbackSubtitle: "Release notes and downloads for each version.",
      lastUpdatedPrefix: (date) => `Updated: ${date}`,
      previewFooterLeft: "Rust Native UI · Cross-Platform",
      previewFooterRight: "GPL-3.0",
    },
    footer: {
      disclaimerEn:
        "NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.",
      disclaimerLocal:
        "Web UI components are derived 1:1 from open-source nsh-oreui (MIT), with motion inspired by showheyohtaki/motion-prompt (MIT). Contains no proprietary game assets or copyrighted fonts.",
    },
  },
  "zh-TW": {
    nav: {
      home: "首頁",
      download: "下載中心",
      changelog: "更新日誌",
      gallery: "元件展廳",
      brandSubtitle: "開源跨平台啟動器",
      mainNavAria: "主導覽",
      mobileNavAria: "行動端導覽",
      openMenuAria: "開啟導覽選單",
      drawerTitle: (siteName) => `${siteName} 導覽`,
      githubRepo: "GitHub 開源儲存庫",
      languageAria: "切換語言",
      languageSectionLabel: "介面語言",
    },
    home: {
      latestAnnouncement: "公告",
      viewDetails: "查看詳情",
      steamDeckTag: "支援 Steam Deck 與手把",
      downloadForOs: (osName) => `下載 ${osName} 版`,
      goToDownloads: "前往下載中心",
      lastUpdated: (date) => `最後更新：${date}`,
      supportedPlatformsIos: "支援 Windows、Linux / Steam Deck、macOS 與 Android",
      supportedPlatformsFallback: "支援桌面與掌機平台",
      allPlatforms: "全部平台套件",
      githubSource: "GitHub 原始碼",
      switchPreviewHint: "切換介面預覽",
      totalActivations: "累計安裝數",
      totalDownloads: "累計下載次數",
      latestRelease: "目前最新版本",
      coreFeaturesTitle: "主要功能",
      changelogSectionTitle: "更新日誌",
      viewFullTimeline: "查看全部日誌",
      faqSectionTitle: "常見問題",
      getVersion: (version) => `取得 v${version}`,
    },
    download: {
      pageTitle: "下載中心與版本歸檔",
      metaTitle: (siteName) => `下載中心 — ${siteName}`,
      metaDescription: (siteName) =>
        `下載最新版 ${siteName}（Windows、Linux、Steam Deck、macOS、Android），提供 SHA-256 校驗與完整更新日誌。`,
      allPlatformsTab: "全部平台",
      emptyReleases: "暫無已發佈的版本。",
      publishedAt: (date) => `發佈時間：${date}`,
      noMatchingArtifacts: "此版本暫無符合目前作業系統篩選的套件。",
      hostedSource: "站內託管",
      externalSource: "外部連結",
      fileSize: "大小",
      downloadCount: "下載次數",
      downloadArtifact: "下載此套件",
      unknownSize: "未知大小",
      flatpakRepoTitle: "Linux / Steam Deck Flatpak 自訂軟體源",
      flatpakRepoDesc:
        "下載簽章源設定檔（.flatpakrepo）雙擊匯入 Discover / GNOME Software，或複製終端指令一鍵訂閱並自動更新。",
      flatpakRepoDownload: "下載 .flatpakrepo 設定",
      flatpakRepoCopyCmd: "複製終端訂閱指令",
      flatpakRepoCopied: "已複製指令",
    },
    changelog: {
      pageTitle: "更新日誌時間軸",
      metaTitle: (siteName) => `更新日誌時間軸 — ${siteName}`,
      metaDescription: (siteName) =>
        `查看 ${siteName} 完整版本發佈時間軸、更新內容與各平台下載套件。`,
      allChannels: "全部版本",
      downloadVersion: (version) => `下載 v${version}`,
      emptyText: "目前通道暫無已發佈的更新日誌。",
      timelineMeta: (count, platforms, downloads) =>
        `包含 ${count} 個平台套件 (${platforms}) · 累計下載 ${downloads}`,
      timelineMilestoneOnly: "里程碑記錄（無獨立二進位套件）",
    },
    og: {
      steamDeckBadge: "支援 Steam Deck 與手把",
      freeOpenSourceCta: "取得最新版本",
      getVersionCta: (version) => `下載 ${version}`,
      recentUpdateCta: (date) => `最近更新 ${date}`,
      viewVersionCta: (version) => `查看 ${version}`,
      downloadHeadline: (siteName) => `${siteName} 下載中心`,
      downloadSubtitle:
        "提供 Windows、Linux / Steam Deck、macOS 與 Android 安裝檔，附帶 SHA-256 校驗值。",
      changelogHeadline: (siteName) => `${siteName} 更新日誌`,
      changelogLatestSubtitle: (version, title) => `最新版本 ${version}：${title}`,
      changelogFallbackSubtitle: "查看各版本更新內容與各平台安裝檔。",
      lastUpdatedPrefix: (date) => `最後更新：${date}`,
      previewFooterLeft: "Rust 原生介面 · 跨平台",
      previewFooterRight: "GPL-3.0 開源",
    },
    footer: {
      disclaimerEn:
        "NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.",
      disclaimerLocal:
        "非官方 Minecraft 產品，未經 Mojang 或 Microsoft 批准或與其關聯。Web 元件體系 1:1 衍生自開源 nsh-oreui（MIT），頁面動效受 showheyohtaki/motion-prompt（MIT）啟發，不含任何遊戲專有素材或版權字體。",
    },
  },
  ja: {
    nav: {
      home: "ホーム",
      download: "ダウンロード",
      changelog: "更新履歴",
      gallery: "UIギャラリー",
      brandSubtitle: "オープンソースランチャー",
      mainNavAria: "メインナビゲーション",
      mobileNavAria: "モバイルナビゲーション",
      openMenuAria: "メニューを開く",
      drawerTitle: (siteName) => `${siteName} メニュー`,
      githubRepo: "GitHub リポジトリ",
      languageAria: "言語を切り替え",
      languageSectionLabel: "表示言語",
    },
    home: {
      latestAnnouncement: "お知らせ",
      viewDetails: "詳細",
      steamDeckTag: "Steam Deck・パッド対応",
      downloadForOs: (osName) => `${osName} 版をダウンロード`,
      goToDownloads: "ダウンロードセンターへ",
      lastUpdated: (date) => `最終更新：${date}`,
      supportedPlatformsIos: "Windows・Linux / Steam Deck・macOS・Android に対応",
      supportedPlatformsFallback: "デスクトップ・携帯機対応",
      allPlatforms: "全プラットフォーム",
      githubSource: "GitHub ソース",
      switchPreviewHint: "プレビュー切替",
      totalActivations: "累計インストール数",
      totalDownloads: "累計ダウンロード数",
      latestRelease: "最新リリース",
      coreFeaturesTitle: "主な機能",
      changelogSectionTitle: "更新履歴",
      viewFullTimeline: "すべての履歴を見る",
      faqSectionTitle: "よくある質問",
      getVersion: (version) => `v${version} を入手`,
    },
    download: {
      pageTitle: "ダウンロード＆アーカイブ",
      metaTitle: (siteName) => `ダウンロード — ${siteName}`,
      metaDescription: (siteName) =>
        `最新の ${siteName}（Windows・Linux・Steam Deck・macOS・Android）を SHA-256 検証付きでダウンロード。`,
      allPlatformsTab: "すべて",
      emptyReleases: "公開済みのリリースはまだありません。",
      publishedAt: (date) => `公開日：${date}`,
      noMatchingArtifacts: "選択した OS に一致するパッケージはありません。",
      hostedSource: "公式ホスト",
      externalSource: "外部リンク",
      fileSize: "サイズ",
      downloadCount: "DL 数",
      downloadArtifact: "ダウンロード",
      unknownSize: "不明",
      flatpakRepoTitle: "Linux / Steam Deck カスタム Flatpak リポジトリ",
      flatpakRepoDesc:
        "GPG 署名済み .flatpakrepo をダウンロードして Discover / GNOME Software に登録するか、コマンドで購読して自動更新を受け取れます。",
      flatpakRepoDownload: ".flatpakrepo をダウンロード",
      flatpakRepoCopyCmd: "コマンドをコピー",
      flatpakRepoCopied: "コピー済み",
    },
    changelog: {
      pageTitle: "更新履歴タイムライン",
      metaTitle: (siteName) => `更新履歴 — ${siteName}`,
      metaDescription: (siteName) =>
        `${siteName} のリリース履歴、新機能、各プラットフォーム向けパッケージを確認できます。`,
      allChannels: "すべて",
      downloadVersion: (version) => `v${version} をDL`,
      emptyText: "このチャンネルには公開済みの更新履歴がありません。",
      timelineMeta: (count, platforms, downloads) =>
        `${count} 種のビルド (${platforms}) · 累計 ${downloads} DL`,
      timelineMilestoneOnly: "マイルストーン記録（バイナリなし）",
    },
    og: {
      steamDeckBadge: "Steam Deck・パッド対応",
      freeOpenSourceCta: "最新版を入手",
      getVersionCta: (version) => `${version} を入手`,
      recentUpdateCta: (date) => `最新更新 ${date}`,
      viewVersionCta: (version) => `${version} を見る`,
      downloadHeadline: (siteName) => `${siteName} ダウンロード`,
      downloadSubtitle:
        "Windows・Linux / Steam Deck・macOS・Android 向けビルドを SHA-256 検証付きで配布。",
      changelogHeadline: (siteName) => `${siteName} 更新履歴`,
      changelogLatestSubtitle: (version, title) => `最新版 ${version}：${title}`,
      changelogFallbackSubtitle: "各バージョンの変更点とビルドを確認できます。",
      lastUpdatedPrefix: (date) => `最終更新：${date}`,
      previewFooterLeft: "Rust ネイティブ UI · マルチOS",
      previewFooterRight: "GPL-3.0",
    },
    footer: {
      disclaimerEn:
        "NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.",
      disclaimerLocal:
        "非公式の Minecraft 関連製品であり、Mojang や Microsoft の承認・提携はありません。Web コンポーネントはオープンソース nsh-oreui（MIT）から派生しており、ゲーム固有素材や権利フォントは含みません。",
    },
  },
};

export function getMessages(locale: Locale): UiMessages {
  return MESSAGES[locale] || MESSAGES["zh-CN"];
}
