use chrono::Utc;
use sqlx::SqlitePool;

use crate::{
    auth::hash_password,
    config::AppConfig,
    domain::{
        PushTargetRules, SiteConfig, SiteFaqItem, SiteFeatureItem, SiteLinkItem,
        SiteScreenshotItem,
    },
    error::{AppError, AppResult},
};

use super::translations::default_site_translations;

pub fn default_site_config() -> SiteConfig {
    SiteConfig {
        site_name: "PiLauncher".to_owned(),
        tagline: "基于 Rust 构建的跨平台 Minecraft 启动器，支持桌面与手柄操作。".to_owned(),
        hero_title: "开源的跨平台 Minecraft 启动器".to_owned(),
        hero_subtitle: "使用 Rust 与原生图形界面编写，支持 Windows、Linux、Steam Deck、macOS 与 Android。可管理多版本与多加载器实例，并直接适配手柄操作。".to_owned(),
        announcement_enabled: false,
        announcement_text: "PiLauncher 目前处于 Alpha 测试阶段，如遇问题欢迎在 GitHub 提交反馈。".to_owned(),
        announcement_url: "/changelog".to_owned(),
        seo_title: "PiLauncher — 开源跨平台 Minecraft 启动器".to_owned(),
        seo_description: "PiLauncher 是一款基于 Rust 编写的开源跨平台 Minecraft 启动器（GPL-3.0），支持 Windows、Linux、macOS、Steam Deck 与 Android，内置多加载器实例管理、Modrinth/CurseForge 资源检索与手柄导航。".to_owned(),
        seo_keywords: "PiLauncher,Minecraft启动器,开源Minecraft启动器,Rust,Steam Deck,Linux,Flatpak".to_owned(),
        og_image_url: "/api/og".to_owned(),
        canonical_url: "http://pilauncher.com/".to_owned(),
        github_url: "https://github.com/MrShellad/pilauncher".to_owned(),
        community_url: "https://github.com/MrShellad/pilauncher/discussions".to_owned(),
        docs_url: "https://github.com/MrShellad/pilauncher#readme".to_owned(),
        license_name: "GNU GPL v3.0-only".to_owned(),
        show_public_stats: false,
        features: vec![
            SiteFeatureItem {
                id: "feat-native".to_owned(),
                tag: "RUST".to_owned(),
                title: "原生界面与低资源占用".to_owned(),
                description: "核心逻辑采用 Rust 编写，使用原生窗口与 GPU 绘制界面，不依赖浏览器内核，日常启动较快且内存占用较低。".to_owned(),
            },
            SiteFeatureItem {
                id: "feat-handheld".to_owned(),
                tag: "GAMEPAD".to_owned(),
                title: "手柄与掌机友好".to_owned(),
                description: "内置方向焦点导航、按键提示栏与界面缩放，在 Steam Deck、掌机及电视大屏上可直接用手柄完成常用操作。".to_owned(),
            },
            SiteFeatureItem {
                id: "feat-market".to_owned(),
                tag: "MODS".to_owned(),
                title: "多加载器与资源管理".to_owned(),
                description: "支持 Vanilla、Fabric、NeoForge、Forge 与 Quilt 实例管理，可直接从 Modrinth 和 CurseForge 检索并安装 Mod、整合包与资源包。".to_owned(),
            },
            SiteFeatureItem {
                id: "feat-privacy".to_owned(),
                tag: "PRIVACY".to_owned(),
                title: "账号安全与隐私保护".to_owned(),
                description: "通过微软 Device Code 直接登录官方服务，日志与崩溃报告会自动隐藏 Token 及本机路径用户名，硬件统计需手动确认后才会提交。".to_owned(),
            },
        ],
        screenshots: vec![
            SiteScreenshotItem {
                title: "首页启动与角色预览".to_owned(),
                caption: "简洁的深色界面，支持查看角色皮肤与披风并快速启动实例。".to_owned(),
                image_url: "/previews/001.png".to_owned(),
            },
            SiteScreenshotItem {
                title: "实例创建与加载器配置".to_owned(),
                caption: "按需选择游戏版本与 Vanilla、Fabric、NeoForge、Forge 或 Quilt 加载器。".to_owned(),
                image_url: "/previews/002.png".to_owned(),
            },
            SiteScreenshotItem {
                title: "Mod 与资源包浏览".to_owned(),
                caption: "支持在启动器内检索 Mod、整合包、资源包与光影包，并自动处理依赖。".to_owned(),
                image_url: "/previews/003.png".to_owned(),
            },
        ],
        faqs: vec![
            SiteFaqItem {
                id: "faq-1".to_owned(),
                question: "PiLauncher 是免费且开源的吗？".to_owned(),
                answer: "是的。PiLauncher 使用 GNU GPL v3.0-only 开源协议，源代码公开在 GitHub，不包含广告或捆绑软件。".to_owned(),
            },
            SiteFaqItem {
                id: "faq-2".to_owned(),
                question: "统计功能会收集我的 Minecraft 账号信息吗？".to_owned(),
                answer: "不会。基础版本统计仅使用本地随机生成的匿名标识，不包含用户名、UUID 或登录凭据；硬件调查默认关闭，仅在展示明文预览并经您确认后才会发送。".to_owned(),
            },
            SiteFaqItem {
                id: "faq-3".to_owned(),
                question: "在 Steam Deck 上需要额外映射按键吗？".to_owned(),
                answer: "不需要。启动器内置手柄输入支持，兼容 Steam Input，连接手柄后会自动显示按键提示并支持方向导航。".to_owned(),
            },
        ],
        footer_links: vec![
            SiteLinkItem {
                label: "GitHub 仓库".to_owned(),
                url: "https://github.com/MrShellad/pilauncher".to_owned(),
            },
            SiteLinkItem {
                label: "nsh-oreui 组件库".to_owned(),
                url: "https://github.com/MrShellad/OreUI-NSH".to_owned(),
            },
            SiteLinkItem {
                label: "更新日志".to_owned(),
                url: "/changelog".to_owned(),
            },
            SiteLinkItem {
                label: "组件展厅".to_owned(),
                url: "/ui-gallery".to_owned(),
            },
        ],
        translations: default_site_translations(),
    }
}


pub(super) async fn seed_defaults(pool: &SqlitePool, config: &AppConfig) -> AppResult<()> {
    let now = Utc::now().to_rfc3339();

    let admin_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM admin_users")
        .fetch_one(pool)
        .await?;
    if admin_count.0 == 0 {
        let hash = hash_password(&config.default_admin_password)?;
        sqlx::query(
            "INSERT INTO admin_users (id, username, password_hash, role, created_at) VALUES (?, ?, ?, 'owner', ?)",
        )
        .bind(uuid::Uuid::new_v4().to_string())
        .bind(&config.default_admin_username)
        .bind(hash)
        .bind(&now)
        .execute(pool)
        .await?;
        tracing::info!(
            username = %config.default_admin_username,
            "seeded default piportal admin account"
        );
    }

    let site_exists: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM site_settings WHERE key = 'site_config'")
            .fetch_one(pool)
            .await?;
    if site_exists.0 == 0 {
        let json = serde_json::to_string(&default_site_config())
            .map_err(|e| AppError::Internal(e.to_string()))?;
        sqlx::query("INSERT INTO site_settings (key, value_json, updated_at) VALUES ('site_config', ?, ?)")
            .bind(json)
            .bind(&now)
            .execute(pool)
            .await?;
    }

    let release_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM releases")
        .fetch_one(pool)
        .await?;
    if release_count.0 == 0 {
        let rel_id = uuid::Uuid::new_v4().to_string();
        sqlx::query(
            r#"
            INSERT INTO releases (id, version, channel, status, title, changelog_md, min_supported_version, is_latest, published_at, created_at)
            VALUES (?, '0.1.0-alpha.1', 'alpha', 'published', 'PiLauncher 0.1.0-alpha.1 首个公开测试版', ?, '0.1.0-alpha.1', 1, ?, ?)
            "#,
        )
        .bind(&rel_id)
        .bind("- 完整 Java 版 Vanilla / Fabric / NeoForge / Forge / Quilt 实例生命周期\n- Steam Deck 与大屏手柄原生焦点导航与动态 InputLegend\n- 内置 Modrinth 与 CurseForge 多源资源下载市场\n- 支持微软 OAuth Device Code 扫码登录与原生 GPU 3D 皮肤预览")
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;

        let sample_artifacts = [
            (
                "windows",
                "x64",
                "exe",
                "PiLauncher-0.1.0-alpha.1-win64-setup.exe",
                "https://github.com/MrShellad/pilauncher/releases",
                28_450_120_i64,
                1_i64,
            ),
            (
                "linux",
                "x64",
                "flatpak",
                "PiLauncher-0.1.0-alpha.1-linux-x64.flatpak",
                "https://github.com/MrShellad/pilauncher/releases",
                31_120_400_i64,
                1_i64,
            ),
            (
                "macos",
                "arm64",
                "dmg",
                "PiLauncher-0.1.0-alpha.1-macos-arm64.dmg",
                "https://github.com/MrShellad/pilauncher/releases",
                26_980_000_i64,
                1_i64,
            ),
        ];

        for (os, arch, fmt, fname, url, size, rec) in sample_artifacts {
            sqlx::query(
                r#"
                INSERT INTO release_artifacts
                (id, release_id, os, arch, package_format, source_type, file_name, storage_key, external_url, file_size, sha256, download_count, is_recommended, created_at)
                VALUES (?, ?, ?, ?, ?, 'external_url', ?, NULL, ?, ?, '0000000000000000000000000000000000000000000000000000000000000000', 0, ?, ?)
                "#,
            )
            .bind(uuid::Uuid::new_v4().to_string())
            .bind(&rel_id)
            .bind(os)
            .bind(arch)
            .bind(fmt)
            .bind(fname)
            .bind(url)
            .bind(size)
            .bind(rec)
            .bind(&now)
            .execute(pool)
            .await?;
        }

        let earlier_milestones = [
            (
                "0.1.0-alpha.0",
                "alpha",
                "PiLauncher NSH 0.11 + OreUI-NSH 架构重构基线",
                "- 完成六边形多 Crate 工作区解耦（ore-domain / ore-ports / ore-edition-java / ore-storage-sqlite）\n- 接入 nsh-oreui Bedrock 1.27 视觉体系与 5 层极光雪夜视差背景\n- 实现全链路无鼠标手柄焦点栈与 SteamOS Gamescope 自适应缩放",
                "2026-12-12T10:00:00Z",
            ),
            (
                "0.0.9-pre.1",
                "alpha",
                "Java 原版启动闭环与多源市场原型验证",
                "- 打通 Microsoft OAuth Device Code 扫码登录与敏感 Token 强制脱敏\n- 完成高并发流式下载器、SHA-1 校验与主机限流熔断保护\n- 跑通 Modrinth 与 CurseForge 资源检索与依赖解析原型",
                "2026-11-28T10:00:00Z",
            ),
        ];

        for (ver, ch, title, notes, ts) in earlier_milestones {
            sqlx::query(
                r#"
                INSERT INTO releases (id, version, channel, status, title, changelog_md, min_supported_version, is_latest, published_at, created_at)
                VALUES (?, ?, ?, 'published', ?, ?, NULL, 0, ?, ?)
                "#,
            )
            .bind(uuid::Uuid::new_v4().to_string())
            .bind(ver)
            .bind(ch)
            .bind(title)
            .bind(notes)
            .bind(ts)
            .bind(ts)
            .execute(pool)
            .await?;
        }
    }

    let campaign_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM survey_campaigns")
        .fetch_one(pool)
        .await?;
    if campaign_count.0 == 0 {
        sqlx::query(
            r#"
            INSERT INTO survey_campaigns (id, slug, title, description, active, sample_rate_percent, cooldown_days, starts_at, ends_at, created_at)
            VALUES (?, '2026-hardware-survey', '2026 PiLauncher 硬件与掌机环境调研', '匿名收集 CPU、GPU、内存、分辨率、手柄及 Java 运行环境占比，用于优化 Steam Deck 缩放与默认 JVM 策略。', 1, 100, 90, ?, NULL, ?)
            "#,
        )
        .bind(uuid::Uuid::new_v4().to_string())
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;
    }

    let msg_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM push_messages")
        .fetch_one(pool)
        .await?;
    if msg_count.0 == 0 {
        let rules = serde_json::to_string(&PushTargetRules::default())
            .map_err(|e| AppError::Internal(e.to_string()))?;
        sqlx::query(
            r#"
            INSERT INTO push_messages (id, title, body, kind, priority, action_label, action_url, dismissible, status, target_rules_json, starts_at, expires_at, created_at)
            VALUES (?, '欢迎体验 PiLauncher Alpha', '如遇 Bug 或掌机适配建议，欢迎前往 GitHub 提交反馈并附带一键导出的脱敏诊断包。', 'banner', 'normal', '查看文档', 'https://github.com/MrShellad/pilauncher', 1, 'active', ?, ?, NULL, ?)
            "#,
        )
        .bind(uuid::Uuid::new_v4().to_string())
        .bind(rules)
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;
    }

    Ok(())
}

