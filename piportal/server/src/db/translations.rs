pub fn default_site_translations() -> std::collections::BTreeMap<String, crate::domain::SiteLocaleTranslation> {
    use std::collections::BTreeMap;
    use crate::domain::{
        SiteFaqItem, SiteFeatureItem, SiteLinkItem, SiteLocaleTranslation, SiteScreenshotItem,
    };

    let mut map = BTreeMap::new();

    map.insert(
        "en".to_owned(),
        SiteLocaleTranslation {
            tagline: Some(
                "Cross-platform Minecraft launcher written in Rust with desktop and controller support."
                    .to_owned(),
            ),
            hero_title: Some("Open-Source Cross-Platform Minecraft Launcher".to_owned()),
            hero_subtitle: Some(
                "Built with Rust and a native UI for Windows, Linux, Steam Deck, macOS, and Android. Manage game instances, mod loaders, and downloads with keyboard, mouse, or gamepad."
                    .to_owned(),
            ),
            announcement_text: Some(
                "PiLauncher is currently in alpha testing. Feedback and bug reports are welcome on GitHub."
                    .to_owned(),
            ),
            seo_title: Some("PiLauncher — Open-Source Cross-Platform Minecraft Launcher".to_owned()),
            seo_description: Some(
                "PiLauncher is an open-source (GPL-3.0) cross-platform Minecraft launcher written in Rust for Windows, Linux, macOS, Steam Deck, and Android."
                    .to_owned(),
            ),
            seo_keywords: Some(
                "PiLauncher,Minecraft Launcher,Open Source Minecraft Launcher,Rust,Steam Deck,Flatpak"
                    .to_owned(),
            ),
            features: Some(vec![
                SiteFeatureItem {
                    id: "feat-native".to_owned(),
                    tag: "RUST".to_owned(),
                    title: "Native UI & Low Memory Usage".to_owned(),
                    description: "Written in Rust with native windows and GPU rendering—no embedded browser runtime—for quick startup and modest memory usage."
                        .to_owned(),
                },
                SiteFeatureItem {
                    id: "feat-handheld".to_owned(),
                    tag: "GAMEPAD".to_owned(),
                    title: "Controller & Handheld Support".to_owned(),
                    description: "Includes directional focus navigation, on-screen button prompts, and UI scaling so you can navigate comfortably on Steam Deck or a TV."
                        .to_owned(),
                },
                SiteFeatureItem {
                    id: "feat-market".to_owned(),
                    tag: "MODS".to_owned(),
                    title: "Mod Loaders & Content Management".to_owned(),
                    description: "Manage Vanilla, Fabric, NeoForge, Forge, and Quilt instances, and browse Mods, Modpacks, Resource Packs, and Shaders from Modrinth and CurseForge."
                        .to_owned(),
                },
                SiteFeatureItem {
                    id: "feat-privacy".to_owned(),
                    tag: "PRIVACY".to_owned(),
                    title: "Account Safety & Privacy".to_owned(),
                    description: "Signs in directly with Microsoft Device Code. Logs and crash reports automatically strip tokens and local usernames, and hardware surveys are strictly opt-in."
                        .to_owned(),
                },
            ]),
            screenshots: Some(vec![
                SiteScreenshotItem {
                    title: "Home & Character Preview".to_owned(),
                    caption: "Clean dark interface with quick instance launch and skin/cape preview."
                        .to_owned(),
                    image_url: "/previews/001.png".to_owned(),
                },
                SiteScreenshotItem {
                    title: "Instance & Loader Setup".to_owned(),
                    caption: "Pick your Minecraft version alongside Vanilla, Fabric, NeoForge, Forge, or Quilt."
                        .to_owned(),
                    image_url: "/previews/002.png".to_owned(),
                },
                SiteScreenshotItem {
                    title: "Mod & Pack Browser".to_owned(),
                    caption: "Search and install mods, modpacks, resource packs, and shaders with dependency handling."
                        .to_owned(),
                    image_url: "/previews/003.png".to_owned(),
                },
            ]),
            faqs: Some(vec![
                SiteFaqItem {
                    id: "faq-1".to_owned(),
                    question: "Is PiLauncher free and open source?".to_owned(),
                    answer: "Yes. PiLauncher is released under GNU GPL v3.0-only with public source code on GitHub, no ads, and no bundled software."
                        .to_owned(),
                },
                SiteFaqItem {
                    id: "faq-2".to_owned(),
                    question: "Does telemetry collect my Minecraft account information?".to_owned(),
                    answer: "No. Basic version counts use only a random local anonymous ID without usernames, UUIDs, or tokens. Hardware surveys are off by default and show a plaintext preview before you opt in."
                        .to_owned(),
                },
                SiteFaqItem {
                    id: "faq-3".to_owned(),
                    question: "Do I need custom button mappings on Steam Deck?".to_owned(),
                    answer: "No. Built-in controller support works with Steam Input, showing button prompts and directional navigation automatically."
                        .to_owned(),
                },
            ]),
            footer_links: Some(vec![
                SiteLinkItem {
                    label: "GitHub Repository".to_owned(),
                    url: "https://github.com/MrShellad/pilauncher".to_owned(),
                },
                SiteLinkItem {
                    label: "nsh-oreui Library".to_owned(),
                    url: "https://github.com/MrShellad/OreUI-NSH".to_owned(),
                },
                SiteLinkItem {
                    label: "Changelog".to_owned(),
                    url: "/changelog".to_owned(),
                },
                SiteLinkItem {
                    label: "UI Gallery".to_owned(),
                    url: "/ui-gallery".to_owned(),
                },
            ]),
        },
    );

    map.insert(
        "zh-TW".to_owned(),
        SiteLocaleTranslation {
            tagline: Some("基於 Rust 建構的跨平台 Minecraft 啟動器，支援桌面與手把操作。".to_owned()),
            hero_title: Some("開源的跨平台 Minecraft 啟動器".to_owned()),
            hero_subtitle: Some(
                "使用 Rust 與原生圖形介面編寫，支援 Windows、Linux、Steam Deck、macOS 與 Android。可管理多版本與多載入器實例，並直接相容手把操作。"
                    .to_owned(),
            ),
            announcement_text: Some(
                "PiLauncher 目前處於 Alpha 測試階段，如遇問題歡迎於 GitHub 回報。".to_owned(),
            ),
            seo_title: Some("PiLauncher — 開源跨平台 Minecraft 啟動器".to_owned()),
            seo_description: Some(
                "PiLauncher 是一款基於 Rust 編寫的開源跨平台 Minecraft 啟動器（GPL-3.0），支援 Windows、Linux、macOS、Steam Deck 與 Android。"
                    .to_owned(),
            ),
            seo_keywords: Some(
                "PiLauncher,Minecraft啟動器,開源Minecraft啟動器,Rust,Steam Deck,Flatpak"
                    .to_owned(),
            ),
            features: Some(vec![
                SiteFeatureItem {
                    id: "feat-native".to_owned(),
                    tag: "RUST".to_owned(),
                    title: "原生介面與低資源佔用".to_owned(),
                    description: "核心邏輯採用 Rust 編寫，使用原生視窗與 GPU 繪製介面，不依賴瀏覽器核心，日常啟動較快且記憶體佔用較低。"
                        .to_owned(),
                },
                SiteFeatureItem {
                    id: "feat-handheld".to_owned(),
                    tag: "GAMEPAD".to_owned(),
                    title: "手把與掌機友善".to_owned(),
                    description: "內建方向焦點導覽、按鍵提示列與介面縮放，在 Steam Deck、掌機及電視大螢幕上可直接用手把完成常用操作。"
                        .to_owned(),
                },
                SiteFeatureItem {
                    id: "feat-market".to_owned(),
                    tag: "MODS".to_owned(),
                    title: "多載入器與資源管理".to_owned(),
                    description: "支援 Vanilla、Fabric、NeoForge、Forge 與 Quilt 實例管理，可直接從 Modrinth 與 CurseForge 檢索並安裝模組、整合包與資源包。"
                        .to_owned(),
                },
                SiteFeatureItem {
                    id: "feat-privacy".to_owned(),
                    tag: "PRIVACY".to_owned(),
                    title: "帳號安全與隱私保護".to_owned(),
                    description: "透過微軟 Device Code 直接登入官方服務，日誌與崩潰報告會自動隱藏 Token 及本機路徑使用者名稱，硬體統計需手動確認後才會提交。"
                        .to_owned(),
                },
            ]),
            screenshots: Some(vec![
                SiteScreenshotItem {
                    title: "首頁啟動與角色預覽".to_owned(),
                    caption: "簡潔的深色介面，支援檢視角色造型與披風並快速啟動實例。".to_owned(),
                    image_url: "/previews/001.png".to_owned(),
                },
                SiteScreenshotItem {
                    title: "實例建立與載入器設定".to_owned(),
                    caption: "依需求選擇遊戲版本與 Vanilla、Fabric、NeoForge、Forge 或 Quilt 載入器。"
                        .to_owned(),
                    image_url: "/previews/002.png".to_owned(),
                },
                SiteScreenshotItem {
                    title: "模組與資源包瀏覽".to_owned(),
                    caption: "支援在啟動器內檢索模組、整合包、資源包與光影包，並自動處理相依項目。"
                        .to_owned(),
                    image_url: "/previews/003.png".to_owned(),
                },
            ]),
            faqs: Some(vec![
                SiteFaqItem {
                    id: "faq-1".to_owned(),
                    question: "PiLauncher 是免費且開源的嗎？".to_owned(),
                    answer: "是的。PiLauncher 使用 GNU GPL v3.0-only 開源授權，原始碼公開在 GitHub，不包含廣告或捆綁軟體。"
                        .to_owned(),
                },
                SiteFaqItem {
                    id: "faq-2".to_owned(),
                    question: "統計功能會收集我的 Minecraft 帳號資訊嗎？".to_owned(),
                    answer: "不會。基礎版本統計僅使用本機隨機產生的匿名識別碼，不包含使用者名稱、UUID 或登入憑證；硬體調查預設關閉，僅在顯示明文預覽並經您確認後才會送出。"
                        .to_owned(),
                },
                SiteFaqItem {
                    id: "faq-3".to_owned(),
                    question: "在 Steam Deck 上需要額外對應按鍵嗎？".to_owned(),
                    answer: "不需要。啟動器內建手把輸入支援，相容 Steam Input，連接手把後會自動顯示按鍵提示並支援方向導覽。"
                        .to_owned(),
                },
            ]),
            footer_links: Some(vec![
                SiteLinkItem {
                    label: "GitHub 儲存庫".to_owned(),
                    url: "https://github.com/MrShellad/pilauncher".to_owned(),
                },
                SiteLinkItem {
                    label: "nsh-oreui 元件庫".to_owned(),
                    url: "https://github.com/MrShellad/OreUI-NSH".to_owned(),
                },
                SiteLinkItem {
                    label: "更新日誌".to_owned(),
                    url: "/changelog".to_owned(),
                },
                SiteLinkItem {
                    label: "元件展廳".to_owned(),
                    url: "/ui-gallery".to_owned(),
                },
            ]),
        },
    );

    map.insert(
        "ja".to_owned(),
        SiteLocaleTranslation {
            tagline: Some(
                "Rust で書かれたクロスプラットフォームの Minecraft ランチャー。デスクトップとゲームパッドに対応。"
                    .to_owned(),
            ),
            hero_title: Some("オープンソースの Minecraft ランチャー".to_owned()),
            hero_subtitle: Some(
                "Rust とネイティブ UI で構築され、Windows・Linux・Steam Deck・macOS・Android に対応しています。複数バージョンや Mod ローダーの管理、ゲームパッド操作を行えます。"
                    .to_owned(),
            ),
            announcement_text: Some(
                "PiLauncher は現在アルファテスト中です。不具合やご意見は GitHub までお寄せください。"
                    .to_owned(),
            ),
            seo_title: Some("PiLauncher — オープンソース Minecraft ランチャー".to_owned()),
            seo_description: Some(
                "PiLauncher は Rust で開発されたオープンソース（GPL-3.0）のクロスプラットフォーム Minecraft ランチャーです。Windows / Linux / macOS / Steam Deck / Android に対応しています。"
                    .to_owned(),
            ),
            seo_keywords: Some(
                "PiLauncher,Minecraftランチャー,オープンソース,Rust,Steam Deck,Flatpak"
                    .to_owned(),
            ),
            features: Some(vec![
                SiteFeatureItem {
                    id: "feat-native".to_owned(),
                    tag: "RUST".to_owned(),
                    title: "ネイティブ UI と軽量な動作".to_owned(),
                    description: "ブラウザエンジンを使わず Rust とネイティブウィンドウで構築しており、起動が速くメモリ消費を抑えられます。"
                        .to_owned(),
                },
                SiteFeatureItem {
                    id: "feat-handheld".to_owned(),
                    tag: "GAMEPAD".to_owned(),
                    title: "ゲームパッド・携帯機対応".to_owned(),
                    description: "方向フォーカス移動、ボタンガイド、UI スケーリングを備え、Steam Deck やテレビ画面でもコントローラーで操作できます。"
                        .to_owned(),
                },
                SiteFeatureItem {
                    id: "feat-market".to_owned(),
                    tag: "MODS".to_owned(),
                    title: "Mod ローダーとコンテンツ管理".to_owned(),
                    description: "Vanilla・Fabric・NeoForge・Forge・Quilt のインスタンス管理に対応し、Modrinth や CurseForge から Mod・Modpack・リソースパックを導入できます。"
                        .to_owned(),
                },
                SiteFeatureItem {
                    id: "feat-privacy".to_owned(),
                    tag: "PRIVACY".to_owned(),
                    title: "アカウント保護とプライバシー".to_owned(),
                    description: "Microsoft Device Code で公式サーバーへ直接ログインします。ログやクラッシュ報告からトークンとローカルユーザー名を自動除去し、ハードウェア調査は同意制です。"
                        .to_owned(),
                },
            ]),
            screenshots: Some(vec![
                SiteScreenshotItem {
                    title: "ホームとキャラクター表示".to_owned(),
                    caption: "落ち着いたダーク UI でスキン・マントの確認と素早い起動を行えます。"
                        .to_owned(),
                    image_url: "/previews/001.png".to_owned(),
                },
                SiteScreenshotItem {
                    title: "インスタンス作成とローダー設定".to_owned(),
                    caption: "ゲームバージョンと Vanilla / Fabric / NeoForge / Forge / Quilt を選択して環境を作成できます。"
                        .to_owned(),
                    image_url: "/previews/002.png".to_owned(),
                },
                SiteScreenshotItem {
                    title: "Mod・パック検索".to_owned(),
                    caption: "ランチャー内から Mod・Modpack・リソースパック・シェーダーを検索し、依存関係を含めて導入できます。"
                        .to_owned(),
                    image_url: "/previews/003.png".to_owned(),
                },
            ]),
            faqs: Some(vec![
                SiteFaqItem {
                    id: "faq-1".to_owned(),
                    question: "PiLauncher は無料でオープンソースですか？".to_owned(),
                    answer: "はい。GNU GPL v3.0-only ライセンスの下で GitHub に公開されており、広告や不要なバンドルソフトは含まれていません。"
                        .to_owned(),
                },
                SiteFaqItem {
                    id: "faq-2".to_owned(),
                    question: "統計機能で Minecraft アカウント情報は収集されますか？".to_owned(),
                    answer: "収集しません。基本統計にはローカル生成の匿名 ID のみを使用し、ハードウェア調査も事前プレビュー後の明示的な同意が必要です。"
                        .to_owned(),
                },
                SiteFaqItem {
                    id: "faq-3".to_owned(),
                    question: "Steam Deck で個別のキー割り当ては必要ですか？".to_owned(),
                    answer: "不要です。Steam Input 互換のコントローラー入力を内蔵しており、接続すると自動的にボタン表示とフォーカス移動が有効になります。"
                        .to_owned(),
                },
            ]),
            footer_links: Some(vec![
                SiteLinkItem {
                    label: "GitHub リポジトリ".to_owned(),
                    url: "https://github.com/MrShellad/pilauncher".to_owned(),
                },
                SiteLinkItem {
                    label: "nsh-oreui ライブラリ".to_owned(),
                    url: "https://github.com/MrShellad/OreUI-NSH".to_owned(),
                },
                SiteLinkItem {
                    label: "更新履歴".to_owned(),
                    url: "/changelog".to_owned(),
                },
                SiteLinkItem {
                    label: "UIギャラリー".to_owned(),
                    url: "/ui-gallery".to_owned(),
                },
            ]),
        },
    );

    map
}
