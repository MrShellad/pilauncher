use chrono::{Duration, Utc};
use sqlx::SqlitePool;

use crate::{
    domain::{
        DailySeriesPoint, HardwareReportDto, SurveyCampaignDto, TelemetryOverview, to_distribution,
    },
    db::parse_dt,
    error::AppResult,
};

pub async fn build_telemetry_overview(pool: &SqlitePool) -> AppResult<TelemetryOverview> {
    let today = Utc::now().format("%Y-%m-%d").to_string();
    let wau_start = (Utc::now() - Duration::days(6)).format("%Y-%m-%d").to_string();
    let mau_start = (Utc::now() - Duration::days(29)).format("%Y-%m-%d").to_string();

    let (total_activations,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM client_installations")
        .fetch_one(pool)
        .await?;
    let (today_activations,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM client_installations WHERE first_seen_date = ?")
            .bind(&today)
            .fetch_one(pool)
            .await?;
    let (dau,): (i64,) =
        sqlx::query_as("SELECT COUNT(DISTINCT install_id) FROM daily_active_installs WHERE day = ?")
            .bind(&today)
            .fetch_one(pool)
            .await?;
    let (wau,): (i64,) =
        sqlx::query_as("SELECT COUNT(DISTINCT install_id) FROM daily_active_installs WHERE day >= ?")
            .bind(&wau_start)
            .fetch_one(pool)
            .await?;
    let (mau,): (i64,) =
        sqlx::query_as("SELECT COUNT(DISTINCT install_id) FROM daily_active_installs WHERE day >= ?")
            .bind(&mau_start)
            .fetch_one(pool)
            .await?;
    let (total_downloads,): (i64,) =
        sqlx::query_as("SELECT COALESCE(SUM(download_count), 0) FROM release_artifacts")
            .fetch_one(pool)
            .await?;
    let (steam_deck_count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM client_installations WHERE is_steam_deck = 1")
            .fetch_one(pool)
            .await?;

    let act_by_day: Vec<(String, i64)> = sqlx::query_as(
        "SELECT first_seen_date, COUNT(*) FROM client_installations WHERE first_seen_date >= ? GROUP BY first_seen_date",
    )
    .bind(&mau_start)
    .fetch_all(pool)
    .await?;

    let dau_by_day: Vec<(String, i64)> = sqlx::query_as(
        "SELECT day, COUNT(DISTINCT install_id) FROM daily_active_installs WHERE day >= ? GROUP BY day",
    )
    .bind(&mau_start)
    .fetch_all(pool)
    .await?;

    let mut daily_series = Vec::with_capacity(14);
    for offset in (0..14).rev() {
        let day = (Utc::now() - Duration::days(offset))
            .format("%Y-%m-%d")
            .to_string();
        let activations = act_by_day
            .iter()
            .find(|(d, _)| d == &day)
            .map(|(_, c)| *c)
            .unwrap_or(0);
        let day_dau = dau_by_day
            .iter()
            .find(|(d, _)| d == &day)
            .map(|(_, c)| *c)
            .unwrap_or(0);
        daily_series.push(DailySeriesPoint {
            date: day,
            activations,
            dau: day_dau,
        });
    }

    let os_rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT os, COUNT(*) as cnt FROM client_installations GROUP BY os ORDER BY cnt DESC",
    )
    .fetch_all(pool)
    .await?;
    let ver_rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT app_version, COUNT(*) as cnt FROM client_installations GROUP BY app_version ORDER BY cnt DESC LIMIT 10",
    )
    .fetch_all(pool)
    .await?;
    let form_rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT device_form_factor, COUNT(*) as cnt FROM client_installations GROUP BY device_form_factor ORDER BY cnt DESC",
    )
    .fetch_all(pool)
    .await?;

    Ok(TelemetryOverview {
        total_activations,
        today_activations,
        dau,
        wau,
        mau,
        total_downloads,
        steam_deck_count,
        daily_series,
        os_distribution: to_distribution(os_rows, total_activations),
        version_distribution: to_distribution(ver_rows, total_activations),
        form_factor_distribution: to_distribution(form_rows, total_activations),
    })
}

pub async fn list_survey_campaigns(pool: &SqlitePool) -> AppResult<Vec<SurveyCampaignDto>> {
    type Row = (
        String,
        String,
        String,
        String,
        i64,
        i64,
        i64,
        String,
        Option<String>,
        i64,
    );

    let rows: Vec<Row> = sqlx::query_as(
        r#"
        SELECT c.id, c.slug, c.title, c.description, c.active, c.sample_rate_percent,
               c.cooldown_days, c.starts_at, c.ends_at,
               (SELECT COUNT(*) FROM hardware_submissions hs WHERE hs.campaign_id = c.id) AS sub_count
        FROM survey_campaigns c
        ORDER BY c.active DESC, c.created_at DESC
        "#,
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(
            |(id, slug, title, description, active, sample_rate, cooldown, starts_at, ends_at, sub_count)| {
                SurveyCampaignDto {
                    id,
                    slug,
                    title,
                    description,
                    active: active != 0,
                    sample_rate_percent: sample_rate,
                    cooldown_days: cooldown,
                    starts_at: parse_dt(&starts_at),
                    ends_at: ends_at.as_deref().map(parse_dt),
                    submission_count: sub_count,
                }
            },
        )
        .collect())
}

async fn group_hardware_col(
    pool: &SqlitePool,
    column: &str,
    campaign_id: Option<&str>,
    os_filter: Option<&str>,
    limit: i64,
) -> AppResult<Vec<(String, i64)>> {
    let mut query = format!("SELECT {column}, COUNT(*) as cnt FROM hardware_submissions WHERE 1=1");
    if campaign_id.is_some() {
        query.push_str(" AND campaign_id = ?");
    }
    if os_filter.is_some() {
        query.push_str(" AND LOWER(os) = LOWER(?)");
    }
    query.push_str(&format!(" GROUP BY {column} ORDER BY cnt DESC LIMIT {limit}"));

    let mut q = sqlx::query_as::<_, (String, i64)>(&query);
    if let Some(cid) = campaign_id {
        q = q.bind(cid);
    }
    if let Some(os) = os_filter {
        q = q.bind(os);
    }
    Ok(q.fetch_all(pool).await?)
}

pub async fn build_hardware_report(
    pool: &SqlitePool,
    campaign_id: Option<&str>,
    os_filter: Option<&str>,
) -> AppResult<HardwareReportDto> {
    let mut count_sql = "SELECT COUNT(*) FROM hardware_submissions WHERE 1=1".to_owned();
    if campaign_id.is_some() {
        count_sql.push_str(" AND campaign_id = ?");
    }
    if os_filter.is_some() {
        count_sql.push_str(" AND LOWER(os) = LOWER(?)");
    }
    let mut count_q = sqlx::query_as::<_, (i64,)>(&count_sql);
    if let Some(cid) = campaign_id {
        count_q = count_q.bind(cid);
    }
    if let Some(os) = os_filter {
        count_q = count_q.bind(os);
    }
    let (total,) = count_q.fetch_one(pool).await?;

    let os = group_hardware_col(pool, "os", campaign_id, os_filter, 10).await?;
    let ram = group_hardware_col(pool, "ram_bucket", campaign_id, os_filter, 10).await?;
    let gpu_vendor = group_hardware_col(pool, "gpu_vendor", campaign_id, os_filter, 10).await?;
    let gpu_model = group_hardware_col(pool, "gpu_model", campaign_id, os_filter, 12).await?;
    let cpu_cores = group_hardware_col(pool, "cpu_cores_bucket", campaign_id, os_filter, 10).await?;
    let resolution = group_hardware_col(pool, "resolution_bucket", campaign_id, os_filter, 12).await?;
    let form_factor = group_hardware_col(pool, "device_form_factor", campaign_id, os_filter, 10).await?;
    let gamepad = group_hardware_col(pool, "gamepad_type", campaign_id, os_filter, 10).await?;
    let java_major = group_hardware_col(pool, "java_major", campaign_id, os_filter, 10).await?;
    let loader = group_hardware_col(pool, "preferred_loader", campaign_id, os_filter, 10).await?;

    Ok(HardwareReportDto {
        total_submissions: total,
        campaign_id: campaign_id.map(ToOwned::to_owned),
        os: to_distribution(os, total),
        ram_bucket: to_distribution(ram, total),
        gpu_vendor: to_distribution(gpu_vendor, total),
        gpu_model: to_distribution(gpu_model, total),
        cpu_cores: to_distribution(cpu_cores, total),
        resolution: to_distribution(resolution, total),
        form_factor: to_distribution(form_factor, total),
        gamepad: to_distribution(gamepad, total),
        java_major: to_distribution(java_major, total),
        preferred_loader: to_distribution(loader, total),
    })
}
