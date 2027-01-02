use sqlx::SqlitePool;

use crate::error::AppResult;

pub(super) async fn run_schema(pool: &SqlitePool) -> AppResult<()> {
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
        r#"
        CREATE TABLE IF NOT EXISTS admin_api_keys (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            key_prefix TEXT NOT NULL,
            key_hash TEXT NOT NULL UNIQUE,
            scopes_json TEXT NOT NULL,
            created_by TEXT NOT NULL,
            last_used_at TEXT,
            expires_at TEXT,
            revoked INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS crash_reports (
            id TEXT PRIMARY KEY,
            fingerprint TEXT NOT NULL,
            crash_type TEXT NOT NULL,
            title TEXT NOT NULL,
            exception_class TEXT,
            exit_code INTEGER,
            stack_summary TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'open',
            admin_note TEXT,
            install_id TEXT,
            app_version TEXT,
            channel TEXT,
            os TEXT,
            arch TEXT,
            gpu_vendor TEXT,
            gpu_driver TEXT,
            java_major TEXT,
            loader_type TEXT,
            mc_version TEXT,
            is_steam_deck INTEGER NOT NULL DEFAULT 0,
            created_date TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS webhook_endpoints (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            provider TEXT NOT NULL,
            url TEXT NOT NULL,
            secret TEXT,
            events_json TEXT NOT NULL,
            enabled INTEGER NOT NULL DEFAULT 1,
            last_status TEXT,
            last_triggered_at TEXT,
            created_at TEXT NOT NULL
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS webhook_deliveries (
            id TEXT PRIMARY KEY,
            webhook_id TEXT NOT NULL REFERENCES webhook_endpoints(id) ON DELETE CASCADE,
            webhook_name TEXT NOT NULL,
            event_type TEXT NOT NULL,
            success INTEGER NOT NULL,
            http_status INTEGER,
            latency_ms INTEGER,
            error_message TEXT,
            created_at TEXT NOT NULL
        );
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS media_assets (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            category TEXT NOT NULL DEFAULT 'screenshot',
            file_name TEXT NOT NULL,
            content_type TEXT NOT NULL,
            storage_key TEXT NOT NULL,
            file_size INTEGER NOT NULL,
            sha256 TEXT NOT NULL,
            uploaded_by TEXT NOT NULL,
            created_at TEXT NOT NULL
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
        "CREATE INDEX IF NOT EXISTS idx_api_keys_hash ON admin_api_keys(key_hash);",
        "CREATE INDEX IF NOT EXISTS idx_audit_logs_created ON admin_audit_logs(created_at DESC);",
        "CREATE INDEX IF NOT EXISTS idx_audit_logs_action ON admin_audit_logs(action);",
        "CREATE INDEX IF NOT EXISTS idx_crashes_fp ON crash_reports(fingerprint);",
        "CREATE INDEX IF NOT EXISTS idx_crashes_status_created ON crash_reports(status, created_at DESC);",
        "CREATE INDEX IF NOT EXISTS idx_webhook_deliveries_created ON webhook_deliveries(created_at DESC);",
        "CREATE INDEX IF NOT EXISTS idx_media_category_created ON media_assets(category, created_at DESC);",
    ];

    for sql in statements {
        sqlx::query(sql).execute(pool).await?;
    }

    // Safe column migrations for existing local SQLite databases
    let rel_cols: Vec<(i64, String, String, i64, Option<String>, i64)> =
        sqlx::query_as("PRAGMA table_info(releases)")
            .fetch_all(pool)
            .await?;
    if !rel_cols.iter().any(|c| c.1 == "scheduled_publish_at") {
        sqlx::query("ALTER TABLE releases ADD COLUMN scheduled_publish_at TEXT")
            .execute(pool)
            .await?;
    }
    if !rel_cols.iter().any(|c| c.1 == "rollout_percent") {
        sqlx::query("ALTER TABLE releases ADD COLUMN rollout_percent INTEGER NOT NULL DEFAULT 100")
            .execute(pool)
            .await?;
    }
    if !rel_cols.iter().any(|c| c.1 == "yank_reason") {
        sqlx::query("ALTER TABLE releases ADD COLUMN yank_reason TEXT")
            .execute(pool)
            .await?;
    }
    if !rel_cols.iter().any(|c| c.1 == "translations_json") {
        sqlx::query(
            "ALTER TABLE releases ADD COLUMN translations_json TEXT NOT NULL DEFAULT '{}'",
        )
        .execute(pool)
        .await?;
    }
    sqlx::query(
        "CREATE INDEX IF NOT EXISTS idx_releases_scheduled ON releases(status, scheduled_publish_at);",
    )
    .execute(pool)
    .await?;

    let art_cols: Vec<(i64, String, String, i64, Option<String>, i64)> =
        sqlx::query_as("PRAGMA table_info(release_artifacts)")
            .fetch_all(pool)
            .await?;
    if !art_cols.iter().any(|c| c.1 == "mirrors_json") {
        sqlx::query("ALTER TABLE release_artifacts ADD COLUMN mirrors_json TEXT NOT NULL DEFAULT '[]'")
            .execute(pool)
            .await?;
    }

    let sess_cols: Vec<(i64, String, String, i64, Option<String>, i64)> =
        sqlx::query_as("PRAGMA table_info(admin_sessions)")
            .fetch_all(pool)
            .await?;
    if !sess_cols.iter().any(|c| c.1 == "user_agent") {
        sqlx::query("ALTER TABLE admin_sessions ADD COLUMN user_agent TEXT")
            .execute(pool)
            .await?;
    }
    if !sess_cols.iter().any(|c| c.1 == "last_seen_at") {
        sqlx::query("ALTER TABLE admin_sessions ADD COLUMN last_seen_at TEXT")
            .execute(pool)
            .await?;
    }

    Ok(())
}

