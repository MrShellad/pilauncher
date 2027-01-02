use chrono::{DateTime, Utc};
use sqlx::SqlitePool;

use crate::{
    domain::{
        ArtifactMirrorDto, PushMessageDto, PushTargetRules, ReleaseArtifactDto, ReleaseDto,
        SiteConfig,
    },
    error::{AppError, AppResult},
};

use super::defaults::default_site_config;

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
        i64,
        Option<String>,
        Option<String>,
        Option<String>,
        String,
        String,
    );

    let sql = if published_only {
        "SELECT id, version, channel, status, title, changelog_md, min_supported_version, is_latest, rollout_percent, yank_reason, scheduled_publish_at, published_at, created_at, translations_json FROM releases WHERE status = 'published' ORDER BY is_latest DESC, COALESCE(published_at, created_at) DESC"
    } else {
        "SELECT id, version, channel, status, title, changelog_md, min_supported_version, is_latest, rollout_percent, yank_reason, scheduled_publish_at, published_at, created_at, translations_json FROM releases ORDER BY is_latest DESC, created_at DESC"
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
        String,
    );

    let art_rows: Vec<ArtRow> = sqlx::query_as(
        "SELECT id, release_id, os, arch, package_format, source_type, file_name, external_url, file_size, sha256, download_count, is_recommended, mirrors_json, created_at FROM release_artifacts ORDER BY is_recommended DESC, os ASC, arch ASC",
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
        rollout_percent,
        yank_reason,
        sched_at,
        pub_at,
        created_at,
        translations_json,
    ) in rel_rows
    {
        let translations = serde_json::from_str(&translations_json).unwrap_or_default();
        let artifacts = art_rows
            .iter()
            .filter(|a| a.1 == id)
            .map(|a| {
                let mut mirrors: Vec<ArtifactMirrorDto> =
                    serde_json::from_str(&a.12).unwrap_or_default();
                mirrors.sort_by_key(|m| m.priority);
                ReleaseArtifactDto {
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
                    mirrors,
                    created_at: parse_dt(&a.13),
                }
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
            rollout_percent: rollout_percent.clamp(0, 100),
            yank_reason,
            scheduled_publish_at: sched_at.as_deref().map(parse_dt),
            published_at: pub_at.as_deref().map(parse_dt),
            created_at: parse_dt(&created_at),
            translations,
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
