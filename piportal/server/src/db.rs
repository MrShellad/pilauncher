use std::path::Path;

use chrono::{DateTime, Utc};
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};
use std::str::FromStr;

use crate::{
    auth::hash_password,
    config::AppConfig,
    domain::{
        PushMessageDto, PushTargetRules, ReleaseArtifactDto, ReleaseDto, SiteConfig, SiteFaqItem,
        SiteFeatureItem, SiteLinkItem, SiteScreenshotItem,
    },
    error::{AppError, AppResult},
};

pub async fn init_pool_and_migrate(config: &AppConfig) -> AppResult<SqlitePool> {
    if let Some(file_part) = config
        .database_url
        .strip_prefix("sqlite://")
        .map(|s| s.split('?').next().unwrap_or(s))
        && !file_part.is_empty()
        && file_part != ":memory:"
        && let Some(parent) = Path::new(file_part).parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| AppError::Storage(e.to_string()))?;
    }

    let opts = SqliteConnectOptions::from_str(&config.database_url)
        .map_err(|e| AppError::Internal(format!("invalid database url: {e}")))?
        .create_if_missing(true)
        .foreign_keys(true);

    let pool = SqlitePool::connect_with(opts).await?;

    sqlx::query("PRAGMA journal_mode = WAL;").execute(&pool).await?;
    sqlx::query("PRAGMA synchronous = NORMAL;").execute(&pool).await?;
    sqlx::query("PRAGMA temp_store = MEMORY;").execute(&pool).await?;
    sqlx::query("PRAGMA busy_timeout = 5000;").execute(&pool).await?;
    sqlx::query("PRAGMA cache_size = -32000;").execute(&pool).await?;
    let _ = sqlx::query("PRAGMA mmap_size = 134217728;").execute(&pool).await;

    run_schema(&pool).await?;
    seed_defaults(&pool, config).await?;
    Ok(pool)
}

async fn run_schema(pool: &SqlitePool) -> AppResult<()> {
    let statements = [
        r#"
        CREATE TABLE IF NOT EXISTS admin_users (
            id TEXT PRIMARY KEY,
            username TEXT NOT NULL UNIQUE,
            password_hash TEXT NOT NULL,
            role TEXT NOT NULL DEFAULT 'owner',
            created_at TEXT NOT NULL
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS admin_sessions (
            id TEXT PRIMARY KEY,
            user_id TEXT NOT NULL REFERENCES admin_users(id) ON DELETE CASCADE,
            token_hash TEXT NOT NULL UNIQUE,
            expires_at TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS admin_audit_logs (
            id TEXT PRIMARY KEY,
            actor_username TEXT NOT NULL,
            action TEXT NOT NULL,
            target_type TEXT NOT NULL,
            target_id TEXT NOT NULL,
            detail TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS site_settings (
            key TEXT PRIMARY KEY,
            value_json TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS releases (
            id TEXT PRIMARY KEY,
            version TEXT NOT NULL UNIQUE,
            channel TEXT NOT NULL,
            status TEXT NOT NULL,
            title TEXT NOT NULL,
            changelog_md TEXT NOT NULL,
            min_supported_version TEXT,
            is_latest INTEGER NOT NULL DEFAULT 0,
            scheduled_publish_at TEXT,
            published_at TEXT,
            created_at TEXT NOT NULL
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS release_artifacts (
            id TEXT PRIMARY KEY,
            release_id TEXT NOT NULL REFERENCES releases(id) ON DELETE CASCADE,
            os TEXT NOT NULL,
            arch TEXT NOT NULL,
            package_format TEXT NOT NULL,
            source_type TEXT NOT NULL,
            file_name TEXT NOT NULL,
            storage_key TEXT,
            external_url TEXT,
            file_size INTEGER NOT NULL DEFAULT 0,
            sha256 TEXT NOT NULL DEFAULT '',
            download_count INTEGER NOT NULL DEFAULT 0,
            is_recommended INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS client_installations (
            install_id TEXT PRIMARY KEY,
            first_seen_at TEXT NOT NULL,
            first_seen_date TEXT NOT NULL,
            last_seen_at TEXT NOT NULL,
            app_version TEXT NOT NULL,
            channel TEXT NOT NULL,
            os TEXT NOT NULL,
            os_version TEXT,
            arch TEXT NOT NULL,
            device_form_factor TEXT NOT NULL DEFAULT 'desktop',
            is_steam_deck INTEGER NOT NULL DEFAULT 0,
            locale TEXT
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS daily_active_installs (
            day TEXT NOT NULL,
            install_id TEXT NOT NULL,
            app_version TEXT NOT NULL,
            os TEXT NOT NULL,
            PRIMARY KEY (day, install_id)
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS survey_campaigns (
            id TEXT PRIMARY KEY,
            slug TEXT NOT NULL UNIQUE,
            title TEXT NOT NULL,
            description TEXT NOT NULL,
            active INTEGER NOT NULL DEFAULT 1,
            sample_rate_percent INTEGER NOT NULL DEFAULT 100,
            cooldown_days INTEGER NOT NULL DEFAULT 90,
            starts_at TEXT NOT NULL,
            ends_at TEXT,
            created_at TEXT NOT NULL
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS hardware_submissions (
            id TEXT PRIMARY KEY,
            campaign_id TEXT NOT NULL REFERENCES survey_campaigns(id) ON DELETE CASCADE,
            install_id TEXT NOT NULL,
            os TEXT NOT NULL,
            os_version TEXT NOT NULL,
            arch TEXT NOT NULL,
            device_form_factor TEXT NOT NULL,
            is_steam_deck INTEGER NOT NULL DEFAULT 0,
            cpu_vendor TEXT NOT NULL,
            cpu_model TEXT NOT NULL,
            cpu_cores_logical INTEGER NOT NULL,
            cpu_cores_bucket TEXT NOT NULL,
            ram_total_mb INTEGER NOT NULL,
            ram_bucket TEXT NOT NULL,
            gpu_vendor TEXT NOT NULL,
            gpu_model TEXT NOT NULL,
            gpu_backend TEXT,
            resolution_bucket TEXT NOT NULL,
            ui_scale REAL,
            gamepad_type TEXT NOT NULL,
            java_major TEXT NOT NULL,
            preferred_loader TEXT NOT NULL,
            jvm_max_mem_mb INTEGER,
            locale TEXT,
            raw_json TEXT NOT NULL,
            submitted_at TEXT NOT NULL,
            UNIQUE (campaign_id, install_id)
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS push_messages (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            body TEXT NOT NULL,
            kind TEXT NOT NULL,
            priority TEXT NOT NULL,
            action_label TEXT,
            action_url TEXT,
            dismissible INTEGER NOT NULL DEFAULT 1,
            status TEXT NOT NULL DEFAULT 'active',
            target_rules_json TEXT NOT NULL,
            starts_at TEXT NOT NULL,
            expires_at TEXT,
            created_at TEXT NOT NULL
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS push_message_events (
            message_id TEXT NOT NULL REFERENCES push_messages(id) ON DELETE CASCADE,
            install_id TEXT NOT NULL,
            event_type TEXT NOT NULL,
            created_at TEXT NOT NULL,
            PRIMARY KEY (message_id, install_id, event_type)
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS download_daily_stats (
            day TEXT NOT NULL,
            os TEXT NOT NULL,
            arch TEXT NOT NULL,
            release_id TEXT NOT NULL,
            artifact_id TEXT NOT NULL,
            downloads INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (day, artifact_id)
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS user_feedback (
            id TEXT PRIMARY KEY,
            install_id TEXT,
            category TEXT NOT NULL,
            title TEXT NOT NULL,
            message TEXT NOT NULL,
            rating INTEGER,
            status TEXT NOT NULL DEFAULT 'open',
            admin_note TEXT,
            app_version TEXT,
            channel TEXT,
            os TEXT,
            arch TEXT,
            device_form_factor TEXT,
            is_steam_deck INTEGER NOT NULL DEFAULT 0,
            locale TEXT,
            contact TEXT,
            diagnostics_summary TEXT,
            created_date TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        "#,
        "CREATE INDEX IF NOT EXISTS idx_installs_date_os ON client_installations(first_seen_date, os);",
        "CREATE INDEX IF NOT EXISTS idx_installs_version ON client_installations(app_version);",
        "CREATE INDEX IF NOT EXISTS idx_dau_day_os ON daily_active_installs(day, os);",
        "CREATE INDEX IF NOT EXISTS idx_hw_campaign_os ON hardware_submissions(campaign_id, os);",
        "CREATE INDEX IF NOT EXISTS idx_hw_submitted_at ON hardware_submissions(submitted_at);",
        "CREATE INDEX IF NOT EXISTS idx_dl_daily_day_os ON download_daily_stats(day, os);",
        "CREATE INDEX IF NOT EXISTS idx_feedback_status_created ON user_feedback(status, created_at DESC);",
        "CREATE INDEX IF NOT EXISTS idx_feedback_date_cat ON user_feedback(created_date, category);",
    ];

    for sql in statements {
        sqlx::query(sql).execute(pool).await?;
    }

    // Ensure existing local SQLite databases gain `scheduled_publish_at` seamlessly
    let cols: Vec<(i64, String, String, i64, Option<String>, i64)> =
        sqlx::query_as("PRAGMA table_info(releases)")
            .fetch_all(pool)
            .await?;
    if !cols.iter().any(|c| c.1 == "scheduled_publish_at") {
        sqlx::query("ALTER TABLE releases ADD COLUMN scheduled_publish_at TEXT")
            .execute(pool)
            .await?;
    }
    sqlx::query(
        "CREATE INDEX IF NOT EXISTS idx_releases_scheduled ON releases(status, scheduled_publish_at);",
    )
    .execute(pool)
    .await?;

    Ok(())
}

pub fn default_site_config() -> SiteConfig {
    SiteConfig {
        site_name: "PiLauncher".to_owned(),
        tagline: "Rust 原生驱动 · Ore UI 视觉 · 掌机与大屏一等公民".to_owned(),
        hero_title: "为全平台与掌机重塑的开源 Minecraft 启动器".to_owned(),
        hero_subtitle: "基于 Rust、Native Shell (NSH 0.11) 与 nsh-oreui 打造。从桌面键鼠到 Steam Deck 手柄与客厅大屏，带来原生 GPU 渲染性能、无鼠标闭环体验与完整的多源资源市场。".to_owned(),
        announcement_enabled: true,
        announcement_text: "PiLauncher Alpha 公开测试中 · 支持 Steam Deck 原生手柄焦点导航与 Modrinth / CurseForge 多源资源市场".to_owned(),
        announcement_url: "/download".to_owned(),
        seo_title: "PiLauncher — 开源跨平台 Minecraft 启动器 | Rust + Ore UI + Steam Deck 手柄原生支持".to_owned(),
        seo_description: "PiLauncher 是一款基于 Rust 与 Ore UI 设计语言的开源跨平台 Minecraft 启动器（GPL-3.0），支持 Windows、Linux、macOS、Steam Deck 与 Android，内置多加载器部署、Modrinth/CurseForge 市场与原生手柄导航。".to_owned(),
        seo_keywords: "PiLauncher,Minecraft启动器,开源Minecraft启动器,Rust启动器,Steam Deck Minecraft,Ore UI".to_owned(),
        og_image_url: "/og-cover.png".to_owned(),
        canonical_url: "http://pilauncher.com/".to_owned(),
        github_url: "https://github.com/MrShellad/pilauncher".to_owned(),
        community_url: "https://github.com/MrShellad/pilauncher/discussions".to_owned(),
        docs_url: "https://github.com/MrShellad/pilauncher#readme".to_owned(),
        license_name: "GNU GPL v3.0-only".to_owned(),
        show_public_stats: false,
        features: vec![
            SiteFeatureItem {
                id: "feat-native".to_owned(),
                tag: "RUST + GPU".to_owned(),
                title: "原生渲染与极致低占用".to_owned(),
                description: "核心业务全量 Rust 2024 实现，结合 NSH 原生窗口与 GPU 渲染，冷启动与列表滚动顺滑无卡顿。".to_owned(),
            },
            SiteFeatureItem {
                id: "feat-handheld".to_owned(),
                tag: "STEAM DECK FIRST".to_owned(),
                title: "100% 无鼠标手柄闭环".to_owned(),
                description: "内置空间焦点寻路、动态 InputLegend 键位提示与 ui_scale 自适应缩放，Steam Deck 与客厅电视开箱即用。".to_owned(),
            },
            SiteFeatureItem {
                id: "feat-market".to_owned(),
                tag: "MULTI-SOURCE".to_owned(),
                title: "Modrinth & CurseForge 融合市场".to_owned(),
                description: "支持 Vanilla / Fabric / NeoForge / Forge / Quilt，自动依赖解析、本地指纹识别与批量更新检查。".to_owned(),
            },
            SiteFeatureItem {
                id: "feat-privacy".to_owned(),
                tag: "ZERO LEAK".to_owned(),
                title: "透明隐私与凭据强制脱敏".to_owned(),
                description: "支持微软 Device Code 扫码登录，日志与诊断报告自动脱敏所有 Token，硬件统计完全匿名且由用户主动授权。".to_owned(),
            },
        ],
        screenshots: vec![
            SiteScreenshotItem {
                title: "首页快速启动与 3D 角色衣柜".to_owned(),
                caption: "Ore UI 暗色质感，支持原生 GPU 皮肤与披风预览。".to_owned(),
                image_url: "/previews/001.png".to_owned(),
            },
            SiteScreenshotItem {
                title: "多加载器实例创建向导".to_owned(),
                caption: "一键切换 Vanilla、Fabric、NeoForge、Forge 与 Quilt。".to_owned(),
                image_url: "/previews/002.png".to_owned(),
            },
            SiteScreenshotItem {
                title: "多源资源下载市场".to_owned(),
                caption: "支持 Mod、整合包、资源包与光影包的一键检索与依赖安装。".to_owned(),
                image_url: "/previews/003.png".to_owned(),
            },
        ],
        faqs: vec![
            SiteFaqItem {
                id: "faq-1".to_owned(),
                question: "PiLauncher 是免费且开源的吗？".to_owned(),
                answer: "是的。PiLauncher 采用 GNU GPL v3.0-only 开源协议，所有核心代码公开透明，不包含广告或捆绑程序。".to_owned(),
            },
            SiteFaqItem {
                id: "faq-2".to_owned(),
                question: "硬件调查与激活统计会收集我的 Minecraft 账号信息吗？".to_owned(),
                answer: "绝对不会。激活统计仅使用本地随机生成的匿名 install_id，不收集用户名、UUID、微软 Token 或可逆硬件序列号；硬件调查采用类似 Steam 的明文预览授权机制，只有您确认同意后才会上传匿名硬件配置。".to_owned(),
            },
            SiteFaqItem {
                id: "faq-3".to_owned(),
                question: "Steam Deck 或其他掌机需要手动映射手柄按键吗？".to_owned(),
                answer: "不需要。PiLauncher 内置原生手柄输入层，兼容 Steam Input 与原生手柄模式，连接手柄后自动显示对应键帽提示并支持全链路焦点导航。".to_owned(),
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
                label: "Web OreUI 展厅".to_owned(),
                url: "/ui-gallery".to_owned(),
            },
        ],
    }
}

async fn seed_defaults(pool: &SqlitePool, config: &AppConfig) -> AppResult<()> {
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

pub fn parse_dt(raw: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(raw)
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}

pub async fn load_site_config(pool: &SqlitePool) -> AppResult<SiteConfig> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT value_json FROM site_settings WHERE key = 'site_config'")
            .fetch_optional(pool)
            .await?;
    match row {
        Some((json,)) => serde_json::from_str(&json)
            .map_err(|e| AppError::Internal(format!("corrupted site_config: {e}"))),
        None => Ok(default_site_config()),
    }
}

/// Promote any `scheduled` releases whose `scheduled_publish_at <= now` to `published`.
/// Returns how many releases were promoted so callers can invalidate caches.
pub async fn promote_due_scheduled_releases(pool: &SqlitePool) -> AppResult<usize> {
    let now_iso = Utc::now().to_rfc3339();
    let due: Vec<(String, String, String, i64)> = sqlx::query_as(
        r#"
        SELECT id, version, channel, is_latest
        FROM releases
        WHERE status = 'scheduled'
          AND scheduled_publish_at IS NOT NULL
          AND scheduled_publish_at <= ?
        ORDER BY scheduled_publish_at ASC
        "#,
    )
    .bind(&now_iso)
    .fetch_all(pool)
    .await?;

    if due.is_empty() {
        return Ok(0);
    }

    for (id, version, channel, is_latest) in &due {
        if *is_latest != 0 {
            sqlx::query("UPDATE releases SET is_latest = 0 WHERE channel = ? AND id != ?")
                .bind(channel)
                .bind(id)
                .execute(pool)
                .await?;
        }
        sqlx::query(
            "UPDATE releases SET status = 'published', published_at = ?, scheduled_publish_at = NULL WHERE id = ?",
        )
        .bind(&now_iso)
        .bind(id)
        .execute(pool)
        .await?;
        tracing::info!(release_id = %id, version = %version, channel = %channel, "scheduled release automatically published");
    }

    Ok(due.len())
}

pub async fn load_releases(
    pool: &SqlitePool,
    public_base_url: &str,
    published_only: bool,
) -> AppResult<Vec<ReleaseDto>> {
    let _ = promote_due_scheduled_releases(pool).await;

    type RelRow = (
        String,
        String,
        String,
        String,
        String,
        String,
        Option<String>,
        i64,
        Option<String>,
        Option<String>,
        String,
    );

    let sql = if published_only {
        "SELECT id, version, channel, status, title, changelog_md, min_supported_version, is_latest, scheduled_publish_at, published_at, created_at FROM releases WHERE status = 'published' ORDER BY is_latest DESC, COALESCE(published_at, created_at) DESC"
    } else {
        "SELECT id, version, channel, status, title, changelog_md, min_supported_version, is_latest, scheduled_publish_at, published_at, created_at FROM releases ORDER BY is_latest DESC, created_at DESC"
    };

    let rel_rows: Vec<RelRow> = sqlx::query_as(sql).fetch_all(pool).await?;

    type ArtRow = (
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        Option<String>,
        i64,
        String,
        i64,
        i64,
        String,
    );

    let art_rows: Vec<ArtRow> = sqlx::query_as(
        "SELECT id, release_id, os, arch, package_format, source_type, file_name, external_url, file_size, sha256, download_count, is_recommended, created_at FROM release_artifacts ORDER BY is_recommended DESC, os ASC, arch ASC",
    )
    .fetch_all(pool)
    .await?;

    let base = public_base_url.trim_end_matches('/');
    let mut results = Vec::with_capacity(rel_rows.len());

    for (
        id,
        version,
        channel,
        status,
        title,
        changelog_md,
        min_sup,
        is_latest,
        sched_at,
        pub_at,
        created_at,
    ) in rel_rows
    {
        let artifacts = art_rows
            .iter()
            .filter(|a| a.1 == id)
            .map(|a| ReleaseArtifactDto {
                id: a.0.clone(),
                release_id: a.1.clone(),
                os: a.2.clone(),
                arch: a.3.clone(),
                package_format: a.4.clone(),
                source_type: a.5.clone(),
                file_name: a.6.clone(),
                download_url: format!("{base}/dl/{}", a.0),
                external_url: a.7.clone(),
                file_size: a.8,
                sha256: a.9.clone(),
                download_count: a.10,
                is_recommended: a.11 != 0,
                created_at: parse_dt(&a.12),
            })
            .collect();

        results.push(ReleaseDto {
            id,
            version,
            channel,
            status,
            title,
            changelog_md,
            min_supported_version: min_sup,
            is_latest: is_latest != 0,
            scheduled_publish_at: sched_at.as_deref().map(parse_dt),
            published_at: pub_at.as_deref().map(parse_dt),
            created_at: parse_dt(&created_at),
            artifacts,
        });
    }

    Ok(results)
}

pub async fn load_push_messages(pool: &SqlitePool) -> AppResult<Vec<PushMessageDto>> {
    type MsgRow = (
        String,
        String,
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        i64,
        String,
        String,
        String,
        Option<String>,
        String,
    );

    let rows: Vec<MsgRow> = sqlx::query_as(
        "SELECT id, title, body, kind, priority, action_label, action_url, dismissible, status, target_rules_json, starts_at, expires_at, created_at FROM push_messages ORDER BY created_at DESC",
    )
    .fetch_all(pool)
    .await?;

    let metric_rows: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT message_id, event_type, COUNT(*) FROM push_message_events GROUP BY message_id, event_type",
    )
    .fetch_all(pool)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for (
        id,
        title,
        body,
        kind,
        priority,
        action_label,
        action_url,
        dismissible,
        status,
        rules_json,
        starts_at,
        expires_at,
        created_at,
    ) in rows
    {
        let mut impressions = 0;
        let mut clicks = 0;
        let mut dismissals = 0;
        for (mid, ev, cnt) in &metric_rows {
            if mid == &id {
                match ev.as_str() {
                    "impression" => impressions = *cnt,
                    "click" => clicks = *cnt,
                    "dismiss" => dismissals = *cnt,
                    _ => {}
                }
            }
        }
        let target_rules: PushTargetRules =
            serde_json::from_str(&rules_json).unwrap_or_default();
        out.push(PushMessageDto {
            id,
            title,
            body,
            kind,
            priority,
            action_label,
            action_url,
            dismissible: dismissible != 0,
            status,
            target_rules,
            starts_at: parse_dt(&starts_at),
            expires_at: expires_at.as_deref().map(parse_dt),
            created_at: parse_dt(&created_at),
            impressions,
            clicks,
            dismissals,
        });
    }

    Ok(out)
}
