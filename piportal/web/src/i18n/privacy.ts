import type { Locale } from "./config";

export interface PrivacySection {
  id: string;
  tag: string;
  title: string;
  summary: string;
  bullets: string[];
}

export interface PrivacyContent {
  metaTitle: (siteName: string) => string;
  metaDescription: (siteName: string) => string;
  footerLinkLabel: string;
  pageTitle: string;
  effectiveLabel: string;
  effectiveDate: string;
  lead: string;
  pillars: Array<{ label: string; value: string }>;
  neverCollectTitle: string;
  neverCollectItems: string[];
  sections: PrivacySection[];
  contactTitle: string;
  contactBody: string;
  githubIssueBtn: string;
  backHomeBtn: string;
  ogHeadline: (siteName: string) => string;
  ogSubtitle: string;
  ogCta: string;
}

export const PRIVACY_CONTENT: Record<Locale, PrivacyContent> = {
  "zh-CN": {
    metaTitle: (siteName) => `隐私说明 — ${siteName}`,
    metaDescription: (siteName) =>
      `${siteName} 隐私政策与数据最小化说明：零账号凭据收集、硬件调查明文授权、日志与堆栈强制脱敏、开源透明可审计。`,
    footerLinkLabel: "隐私说明",
    pageTitle: "隐私说明与数据最小化承诺",
    effectiveLabel: "最近更新",
    effectiveDate: "2027-01-02",
    lead: "PiLauncher 与 PiPortal 官网坚持「数据最小化、默认零追踪、开源可审计」原则。本页面以透明、易懂的方式说明我们收集什么、绝不收集什么，以及您如何随时控制自己的数据。",
    pillars: [
      { label: "账号与凭据", value: "0 收集 · 0 中转" },
      { label: "硬件调查", value: "明文预览 · 主动授权" },
      { label: "崩溃与日志", value: "路径与 Token 强制脱敏" },
      { label: "官网追踪器", value: "无第三方广告/统计脚本" },
    ],
    neverCollectTitle: "我们承诺绝不收集以下敏感信息",
    neverCollectItems: [
      "绝不收集您的 Minecraft 用户名、正版 UUID、游戏存档、服务器列表或聊天记录；",
      "绝不收集、上传或中转任何微软（Microsoft）、Xbox Live、Mojang 或第三方 OAuth Access/Refresh Token 与密码；",
      "绝不收集主板序列号、MAC 地址、硬盘序列号等可逆硬件指纹；",
      "绝不向任何第三方广告商、数据经纪商出售或共享用户数据。",
    ],
    sections: [
      {
        id: "activation",
        tag: "ANONYMOUS",
        title: "1. 匿名激活与基础版本统计",
        summary: "仅用于评估不同操作系统与掌机形态的兼容优先级，无法反向识别您的身份。",
        bullets: [
          "启动器仅在本地生成随机匿名标识符（install_id），卸载重置后即重新生成，不与任何账号绑定；",
          "基础心跳仅包含：启动器版本号、更新渠道（stable/beta/alpha）、操作系统及 CPU 架构、设备形态（桌面 / Steam Deck / 掌机）与界面语言；",
          "不记录您的精准地理位置，也不用于跨站点用户画像。",
        ],
      },
      {
        id: "hardware-survey",
        tag: "OPT-IN ONLY",
        title: "2. 硬件配置调查（严格主动授权）",
        summary: "参考 Steam 硬件统计模式，全程透明且完全由您自主决定是否参与。",
        bullets: [
          "默认绝不静默上传硬件信息；仅在触发调查弹窗并展示完整明文数据预览后，由您手动点击「同意提交」才会发送；",
          "仅采集脱敏分桶后的配置摘要（例如内存档位、GPU 厂商与型号、CPU 核心数、屏幕分辨率与 Steam Deck 标识），不含任何可逆序列号；",
          "汇总结果仅用于开发团队优化渲染器与低配/掌机适配，公开官网不对外展示个人或原始样本数据。",
        ],
      },
      {
        id: "crashes-feedback",
        tag: "REDACTED",
        title: "3. 崩溃报告与用户反馈（双重自动脱敏）",
        summary: "仅在您主动提交崩溃日志或意见反馈时上传，并在落盘前执行强制脱敏。",
        bullets: [
          "客户端与服务端自动扫描并擦除所有 JWT、Bearer Token、微软会话凭据等敏感字符串；",
          "自动将堆栈与日志中的本机操作系统路径用户名替换为占位符（如 C:\\Users\\<REDACTED_USER>、/home/<REDACTED_USER>、/Users/<REDACTED_USER>）；",
          "服务端仅按异常类型与脱敏堆栈顶部生成确定性指纹用于去重聚合，加快缺陷修复。",
        ],
      },
      {
        id: "cookies",
        tag: "NO TRACKERS",
        title: "4. 官网 Cookie 与本地存储",
        summary: "PiPortal 官网不嵌入任何第三方广告脚本、行为追踪像素或商业分析 SDK。",
        bullets: [
          "公开官网仅使用 1 枚必要的功能性 Cookie（piportal_lang），用于记住您手动切换的界面语言；",
          "下载安装包时仅做匿名的下载次数累加统计，用于监控镜像可用性与版本分发进度；",
          "不使用第三方跨站追踪 Cookie。",
        ],
      },
      {
        id: "third-party",
        tag: "DIRECT",
        title: "5. 第三方直连服务说明",
        summary: "核心游戏登录与资源下载均由客户端直连对应官方服务，不经由 PiPortal 中转账号信息。",
        bullets: [
          "正版登录（Microsoft OAuth Device Code）由启动器直接与 Microsoft / Xbox Live / Mojang 官方接口通信；",
          "Mod、整合包、光影与资源包检索及下载直接访问 Modrinth、CurseForge 或您指定的官方镜像源，遵循对应平台的隐私条款。",
        ],
      },
    ],
    contactTitle: "您的控制权与开源审计",
    contactBody:
      "您可以随时在 PiLauncher 设置中关闭匿名统计或跳过硬件调查。PiLauncher 与 PiPortal 均遵循 GNU GPL v3.0-only 协议开源，欢迎随时审查每一行网络请求代码；如有隐私疑问或数据删除需求，可通过 GitHub 仓库提交 Issue 与维护者联系。",
    githubIssueBtn: "前往 GitHub 反馈 / 审计源码",
    backHomeBtn: "返回首页",
    ogHeadline: (siteName) => `${siteName} 隐私说明`,
    ogSubtitle: "零账号凭据收集 · 硬件调查明文主动授权 · 崩溃日志路径与 Token 强制脱敏 · GPL-3.0 开源透明。",
    ogCta: "开源透明可审计",
  },
  en: {
    metaTitle: (siteName) => `Privacy Policy — ${siteName}`,
    metaDescription: (siteName) =>
      `${siteName} Privacy Policy: zero account credential collection, opt-in hardware surveys with plaintext preview, mandatory path & token redaction, and open-source transparency.`,
    footerLinkLabel: "Privacy",
    pageTitle: "Privacy Policy & Data Minimization",
    effectiveLabel: "Last Updated",
    effectiveDate: "2027-01-02",
    lead: "PiLauncher and PiPortal are built on data minimization, zero third-party tracking, and full open-source auditability. This page explains clearly what we collect, what we never collect, and how you stay in full control.",
    pillars: [
      { label: "Accounts & Tokens", value: "Never Collected" },
      { label: "Hardware Survey", value: "Opt-In + Plaintext Preview" },
      { label: "Crash Reports", value: "Auto Path & Token Redaction" },
      { label: "Website Trackers", value: "Zero Ad / Analytics Scripts" },
    ],
    neverCollectTitle: "What We Never Collect",
    neverCollectItems: [
      "We never collect your Minecraft username, UUID, worlds, server lists, or chat logs.",
      "We never collect, transmit, or proxy Microsoft, Xbox Live, Mojang, or third-party OAuth tokens or passwords.",
      "We never collect reversible hardware identifiers such as motherboard serials, MAC addresses, or disk serials.",
      "We never sell, rent, or share user data with advertisers or data brokers.",
    ],
    sections: [
      {
        id: "activation",
        tag: "ANONYMOUS",
        title: "1. Anonymous Activations & Version Telemetry",
        summary: "Used solely to prioritize platform and handheld support without identifying individuals.",
        bullets: [
          "The launcher generates a random local anonymous install_id that is never linked to any user account and resets on fresh installs.",
          "Basic heartbeats contain only launcher version, release channel, OS/architecture, device form factor (Desktop / Steam Deck / Handheld), and UI locale.",
          "We do not track precise geolocation or build cross-site behavioral profiles.",
        ],
      },
      {
        id: "hardware-survey",
        tag: "OPT-IN ONLY",
        title: "2. Hardware Survey (Strictly Opt-In)",
        summary: "Modeled after the Steam Hardware Survey—transparent, optional, and previewed before sending.",
        bullets: [
          "Hardware information is never uploaded silently. You always see a complete plaintext preview and must explicitly click Accept before submission.",
          "Only coarse buckets and hardware classes are recorded (RAM tier, GPU vendor/model, CPU core count, display resolution, and Steam Deck form factor).",
          "Aggregated results are used only by maintainers to optimize GPU rendering and handheld scaling; raw or individual records are never exposed publicly.",
        ],
      },
      {
        id: "crashes-feedback",
        tag: "REDACTED",
        title: "3. Crash Reports & User Feedback (Mandatory Redaction)",
        summary: "Sent only when you choose to report an issue, with automated scrubbing on both client and server.",
        bullets: [
          "JWTs, Bearer tokens, and Microsoft authentication credentials are automatically stripped before storage.",
          "Local OS usernames inside stack traces and file paths are scrubbed to placeholders (e.g. C:\\Users\\<REDACTED_USER>, /home/<REDACTED_USER>, /Users/<REDACTED_USER>).",
          "The backend computes a deterministic SHA-256 fingerprint from the redacted stack top solely to group duplicate crashes.",
        ],
      },
      {
        id: "cookies",
        tag: "NO TRACKERS",
        title: "4. Website Cookies & Local Storage",
        summary: "PiPortal embeds zero third-party ad networks, tracking pixels, or commercial analytics scripts.",
        bullets: [
          "Public pages use only a single functional cookie (piportal_lang) to remember your chosen UI language.",
          "Artifact downloads increment an anonymous aggregate counter to monitor mirror health and release adoption.",
          "No cross-site tracking cookies are set.",
        ],
      },
      {
        id: "third-party",
        tag: "DIRECT",
        title: "5. Direct Third-Party Services",
        summary: "Authentication and content downloads connect directly from your device to official upstream providers.",
        bullets: [
          "Microsoft OAuth Device Code sign-in communicates directly with Microsoft, Xbox Live, and Mojang endpoints—never proxied through PiPortal.",
          "Mod, Modpack, Resource Pack, and Shader discovery connects directly to Modrinth, CurseForge, or your configured mirrors under their respective privacy policies.",
        ],
      },
    ],
    contactTitle: "Your Controls & Open-Source Audit",
    contactBody:
      "You can opt out of anonymous telemetry or dismiss hardware surveys at any time in PiLauncher settings. Both PiLauncher and PiPortal are open source under GNU GPL v3.0-only so you can inspect every network request. For privacy inquiries or deletion requests, please open an issue on GitHub.",
    githubIssueBtn: "Audit Source / Contact on GitHub",
    backHomeBtn: "Back to Home",
    ogHeadline: (siteName) => `${siteName} Privacy Policy`,
    ogSubtitle:
      "Zero account credentials collected · Strictly opt-in hardware surveys · Automatic path & token redaction · GPL-3.0 open source.",
    ogCta: "Open & Auditable",
  },
  "zh-TW": {
    metaTitle: (siteName) => `隱私權說明 — ${siteName}`,
    metaDescription: (siteName) =>
      `${siteName} 隱私權政策與資料最小化說明：零帳號憑證收集、硬體調查明文授權、日誌與堆疊強制去敏、開源透明可稽核。`,
    footerLinkLabel: "隱私說明",
    pageTitle: "隱私權說明與資料最小化承諾",
    effectiveLabel: "最近更新",
    effectiveDate: "2027-01-02",
    lead: "PiLauncher 與 PiPortal 官網堅持「資料最小化、預設零追蹤、開源可稽核」原則。本頁清楚說明我們收集哪些資料、絕不收集哪些資料，以及您如何隨時掌控隱私設定。",
    pillars: [
      { label: "帳號與憑證", value: "0 收集 · 0 中轉" },
      { label: "硬體調查", value: "明文預覽 · 主動授權" },
      { label: "崩潰與日誌", value: "路徑與 Token 強制去敏" },
      { label: "官網追蹤器", value: "無第三方廣告/分析腳本" },
    ],
    neverCollectTitle: "我們承諾絕不收集以下敏感資訊",
    neverCollectItems: [
      "絕不收集您的 Minecraft 使用者名稱、正版 UUID、遊戲存檔、伺服器清單或聊天紀錄；",
      "絕不收集、上傳或中轉任何微軟（Microsoft）、Xbox Live、Mojang 或第三方 OAuth Token 與密碼；",
      "絕不收集主機板序號、MAC 位址、硬碟序號等可逆硬體指紋；",
      "絕不向任何第三方廣告商或資料仲介販售或分享使用者資料。",
    ],
    sections: [
      {
        id: "activation",
        tag: "ANONYMOUS",
        title: "1. 匿名啟動與基礎版本統計",
        summary: "僅用於評估各作業系統與掌機形態的相容優先順序，無法反向識別個人身分。",
        bullets: [
          "啟動器僅於本機產生隨機匿名識別碼（install_id），移除重設後即重新產生，不與任何帳號綁定；",
          "基礎統計僅包含啟動器版本、更新通道、作業系統與架構、裝置形態（桌面 / Steam Deck / 掌機）與介面語言；",
          "不記錄精準地理位置，亦不建立跨站使用者畫像。",
        ],
      },
      {
        id: "hardware-survey",
        tag: "OPT-IN ONLY",
        title: "2. 硬體設定調查（嚴格主動授權）",
        summary: "比照 Steam 硬體統計機制，全程透明且完全由您決定是否參與。",
        bullets: [
          "預設絕不背景靜默上傳；僅在彈窗顯示完整明文預覽並經您手動點擊「同意提交」後才會送出；",
          "僅蒐集去敏分桶後的硬體摘要（記憶體區間、GPU 廠商/型號、CPU 核心數、解析度與 Steam Deck 形態）；",
          "公開官網不對外揭露任何個人或原始樣本資料。",
        ],
      },
      {
        id: "crashes-feedback",
        tag: "REDACTED",
        title: "3. 崩潰回報與意見回饋（雙重自動去敏）",
        summary: "僅於您主動提交回報時上傳，並於寫入資料庫前強制去敏。",
        bullets: [
          "客戶端與伺服器端自動清除所有 JWT、Bearer Token 與微軟登入憑證；",
          "自動將堆疊與日誌中的本機系統使用者名稱替換為 <REDACTED_USER>；",
          "伺服器僅依去敏後的異常摘要產生指紋以合併重複問題。",
        ],
      },
      {
        id: "cookies",
        tag: "NO TRACKERS",
        title: "4. 官網 Cookie 與本機儲存",
        summary: "PiPortal 官網不載入任何第三方廣告或商業分析腳本。",
        bullets: [
          "公開官網僅使用 1 枚必要功能 Cookie（piportal_lang）記住您選擇的介面語言；",
          "下載套件僅進行匿名次數累計，不設置跨站追蹤 Cookie。",
        ],
      },
      {
        id: "third-party",
        tag: "DIRECT",
        title: "5. 第三方直連服務說明",
        summary: "帳號登入與模組下載均由用戶端直連官方服務，不經由 PiPortal 中轉憑證。",
        bullets: [
          "微軟 Device Code 登入直接與 Microsoft / Xbox Live / Mojang 官方介面通訊；",
          "資源市場直接連線至 Modrinth、CurseForge 或您指定的鏡像來源。",
        ],
      },
    ],
    contactTitle: "您的控制權與開源稽核",
    contactBody:
      "您可隨時於 PiLauncher 設定中停用匿名統計或略過硬體調查。PiLauncher 與 PiPortal 皆以 GNU GPL v3.0-only 開源釋出，歡迎隨時審閱程式碼或透過 GitHub 提出隱私疑問。",
    githubIssueBtn: "前往 GitHub 回報 / 審閱原始碼",
    backHomeBtn: "返回首頁",
    ogHeadline: (siteName) => `${siteName} 隱私權說明`,
    ogSubtitle: "零帳號憑證收集 · 硬體調查明文主動授權 · 崩潰日誌路徑與 Token 強制去敏 · GPL-3.0 開源透明。",
    ogCta: "開源透明可稽核",
  },
  ja: {
    metaTitle: (siteName) => `プライバシーポリシー — ${siteName}`,
    metaDescription: (siteName) =>
      `${siteName} のプライバシー方針：アカウント認証情報の非収集、オプトイン方式のハードウェア調査、ログの自動秘匿、オープンソースによる透明性。`,
    footerLinkLabel: "プライバシー",
    pageTitle: "プライバシーポリシーとデータ最小化の約束",
    effectiveLabel: "最終更新",
    effectiveDate: "2027-01-02",
    lead: "PiLauncher および PiPortal 公式サイトは「データ最小化・トラッキングゼロ・オープンソースによる検証可能性」を基本方針としています。収集する情報・収集しない情報・ユーザーによる管理方法を明示します。",
    pillars: [
      { label: "アカウント / トークン", value: "一切収集・中継しません" },
      { label: "ハードウェア調査", value: "事前プレビュー・明示同意" },
      { label: "クラッシュ報告", value: "パスとトークンを自動秘匿" },
      { label: "外部トラッカー", value: "広告・解析スクリプトなし" },
    ],
    neverCollectTitle: "一切収集しない情報",
    neverCollectItems: [
      "Minecraft のユーザー名、UUID、ワールドデータ、サーバー一覧、チャット履歴は一切収集しません。",
      "Microsoft / Xbox Live / Mojang および外部サービスの OAuth トークンやパスワードは一切収集・中継しません。",
      "マザーボードシリアル、MAC アドレス、ディスクシリアル等の個人特定可能なハードウェア識別子は収集しません。",
      "広告事業者やデータブローカーへのデータ販売・共有は一切行いません。",
    ],
    sections: [
      {
        id: "activation",
        tag: "ANONYMOUS",
        title: "1. 匿名アクティベーションとバージョン統計",
        summary: "対応 OS や携帯機サポートの優先順位判断のみに使用し、個人を特定しません。",
        bullets: [
          "ローカルでランダム生成された匿名の install_id のみを使用し、アカウントとは紐づけません。",
          "送信内容はランチャーバージョン、チャンネル、OS / アーキテクチャ、端末形態（PC / Steam Deck 等）、表示言語のみです。",
          "正確な位置情報やクロスサイト追跡プロファイルは作成しません。",
        ],
      },
      {
        id: "hardware-survey",
        tag: "OPT-IN ONLY",
        title: "2. ハードウェア調査（完全オプトイン）",
        summary: "Steam ハードウェア調査と同様に、送信前の平文プレビューと明示的な同意を必須としています。",
        bullets: [
          "バックグラウンドでの無断送信は一切行いません。プレビューを確認し「同意して送信」を押した場合のみ送信されます。",
          "RAM 区分、GPU ベンダー/モデル、CPU コア数、解像度、Steam Deck 判定などの統計項目のみを記録します。",
          "公開サイト上には個人や生のハードウェア統計データを表示しません。",
        ],
      },
      {
        id: "crashes-feedback",
        tag: "REDACTED",
        title: "3. クラッシュ報告とフィードバック（自動秘匿処理）",
        summary: "ユーザーが明示的に送信した場合のみ受け取り、保存前に機密情報を強制除去します。",
        bullets: [
          "JWT、Bearer トークン、Microsoft 認証情報をクライアントとサーバー双方で自動除去します。",
          "スタックトレース内の OS ユーザー名パスは <REDACTED_USER> に自動置換されます。",
          "重複クラッシュの集約には秘匿済みスタックから生成したハッシュ指紋のみを利用します。",
        ],
      },
      {
        id: "cookies",
        tag: "NO TRACKERS",
        title: "4. 公式サイトの Cookie とローカルストレージ",
        summary: "第三者の広告スクリプトや外部アクセス解析 SDK は一切埋め込んでいません。",
        bullets: [
          "公開サイトで使用するのは表示言語を記憶する機能性 Cookie（piportal_lang）1 点のみです。",
          "ダウンロード数は匿名の合計カウントのみを記録します。",
        ],
      },
      {
        id: "third-party",
        tag: "DIRECT",
        title: "5. 外部サービスとの直接通信",
        summary: "認証と Mod ダウンロードは端末から各公式 API へ直接接続します。",
        bullets: [
          "Microsoft Device Code ログインは Microsoft / Xbox Live / Mojang へ直接通信し、PiPortal を経由しません。",
          "Mod・Modpack 検索は Modrinth / CurseForge 等の公式 API へ直接接続します。",
        ],
      },
    ],
    contactTitle: "ユーザーによる管理とソースコード監査",
    contactBody:
      "匿名統計の無効化やハードウェア調査のスキップはいつでも設定から変更できます。PiLauncher と PiPortal は GNU GPL v3.0-only の下で公開されており、すべての通信処理をソースコードで確認可能です。お問い合わせは GitHub Issue よりご連絡ください。",
    githubIssueBtn: "GitHub でソース監査 / 問い合わせ",
    backHomeBtn: "ホームへ戻る",
    ogHeadline: (siteName) => `${siteName} プライバシーポリシー`,
    ogSubtitle:
      "認証情報の非収集・オプトイン方式のハードウェア調査・クラッシュログ自動秘匿・GPL-3.0 オープンソース。",
    ogCta: "オープン＆透明",
  },
};

export function getPrivacyContent(locale: Locale): PrivacyContent {
  return PRIVACY_CONTENT[locale] || PRIVACY_CONTENT["zh-CN"];
}
