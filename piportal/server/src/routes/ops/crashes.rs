use std::collections::{HashMap, HashSet};

use axum::{
    Json,
    extract::{Path as AxumPath, Query, State},
    http::StatusCode,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    auth::{AdminIdentity, write_audit_log},
    db::parse_dt,
    domain::{
        CrashGroupSummaryDto, CrashListResponse, CrashReportDto, SubmitCrashRequest,
        compute_crash_fingerprint, redact_sensitive_text, to_distribution,
    },
    error::{AppError, AppResult},
    routes::webhooks::dispatch_webhook_event,
    state::AppState,
};

// ============================================================================
// 1. Structured Crash Reports (Client Ingest + Admin Aggregation)
// ============================================================================

#[derive(Serialize)]
pub(super) struct CrashSubmitAck {
    ok: bool,
    id: String,
    fingerprint: String,
}

pub(super) async fn submit_crash_report(
    State(state): State<AppState>,
    Json(req): Json<SubmitCrashRequest>,
) -> AppResult<Json<CrashSubmitAck>> {
    let title = req.title.trim();
    let stack = req.stack_summary.trim();
    if title.is_empty() || title.len() > 200 {
        return Err(AppError::BadRequest("崩溃标题不能为空且不超过 200 字".to_owned()));
    }
    if stack.is_empty() || stack.len() > 16000 {
        return Err(AppError::BadRequest("堆栈摘要不能为空且不超过 16000 字".to_owned()));
    }

    let crash_type = match req.crash_type.trim().to_ascii_lowercase().as_str() {
        "game_crash" | "launcher_panic" | "jvm_crash" | "mod_conflict" | "other" => {
            req.crash_type.trim().to_ascii_lowercase()
        }
        _ => "other".to_owned(),
    };

    let safe_title = redact_sensitive_text(title);
    let safe_stack = redact_sensitive_text(stack);
    let clean_exc = req
        .exception_class
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(120).collect::<String>());

    let fingerprint = req
        .fingerprint
        .as_deref()
        .map(str::trim)
        .filter(|s| s.len() >= 8 && s.len() <= 64)
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| {
            compute_crash_fingerprint(
                &crash_type,
                req.exit_code,
                clean_exc.as_deref(),
                &safe_stack,
            )
        });

    let (prev_count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM crash_reports WHERE fingerprint = ?")
            .bind(&fingerprint)
            .fetch_one(&state.pool)
            .await?;

    let id = uuid::Uuid::new_v4().to_string();
    let now = Utc::now();
    let now_iso = now.to_rfc3339();
    let today = now.format("%Y-%m-%d").to_string();

    sqlx::query(
        r#"
        INSERT INTO crash_reports (
            id, fingerprint, crash_type, title, exception_class, exit_code, stack_summary,
            status, admin_note, install_id, app_version, channel, os, arch, gpu_vendor,
            gpu_driver, java_major, loader_type, mc_version, is_steam_deck, created_date,
            created_at, updated_at
        )
        VALUES (?, ?, ?, ?, ?, ?, ?, 'open', NULL, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(&id)
    .bind(&fingerprint)
    .bind(&crash_type)
    .bind(&safe_title)
    .bind(&clean_exc)
    .bind(req.exit_code)
    .bind(&safe_stack)
    .bind(req.install_id.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(&req.app_version)
    .bind(&req.channel)
    .bind(&req.os)
    .bind(&req.arch)
    .bind(&req.gpu_vendor)
    .bind(&req.gpu_driver)
    .bind(&req.java_major)
    .bind(&req.loader_type)
    .bind(&req.mc_version)
    .bind(i64::from(req.is_steam_deck.unwrap_or(false)))
    .bind(&today)
    .bind(&now_iso)
    .bind(&now_iso)
    .execute(&state.pool)
    .await?;

    if prev_count == 0 || crash_type == "launcher_panic" {
        dispatch_webhook_event(
            state.clone(),
            "crash.new",
            format!("捕获新崩溃指纹 [{fingerprint}] {safe_title}"),
            format!(
                "类型：{} | OS：{} | Loader：{} | 版本：{}",
                crash_type,
                req.os.as_deref().unwrap_or("unknown"),
                req.loader_type.as_deref().unwrap_or("unknown"),
                req.app_version.as_deref().unwrap_or("unknown"),
            ),
            json!({
                "crash_id": id,
                "fingerprint": fingerprint,
                "crash_type": crash_type,
                "exit_code": req.exit_code,
            }),
        );
    }

    Ok(Json(CrashSubmitAck {
        ok: true,
        id,
        fingerprint,
    }))
}

#[derive(Deserialize)]
pub(super) struct CrashQuery {
    status: Option<String>,
    crash_type: Option<String>,
    os: Option<String>,
    loader: Option<String>,
    fingerprint: Option<String>,
    q: Option<String>,
    limit: Option<i64>,
}

#[derive(sqlx::FromRow)]
pub(super) struct CrashDbRow {
    id: String,
    fingerprint: String,
    crash_type: String,
    title: String,
    exception_class: Option<String>,
    exit_code: Option<i64>,
    stack_summary: String,
    status: String,
    admin_note: Option<String>,
    install_id: Option<String>,
    app_version: Option<String>,
    channel: Option<String>,
    os: Option<String>,
    arch: Option<String>,
    gpu_vendor: Option<String>,
    gpu_driver: Option<String>,
    java_major: Option<String>,
    loader_type: Option<String>,
    mc_version: Option<String>,
    is_steam_deck: i64,
    created_at: String,
    updated_at: String,
}

pub(super) async fn list_crash_reports(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Query(query): Query<CrashQuery>,
) -> AppResult<Json<CrashListResponse>> {
    admin.require_session_admin()?;
    let limit = query.limit.unwrap_or(100).clamp(1, 500) as usize;

    let rows: Vec<CrashDbRow> = sqlx::query_as(
        r#"
        SELECT id, fingerprint, crash_type, title, exception_class, exit_code, stack_summary,
               status, admin_note, install_id, app_version, channel, os, arch, gpu_vendor,
               gpu_driver, java_major, loader_type, mc_version, is_steam_deck, created_at, updated_at
        FROM crash_reports
        ORDER BY created_at DESC
        LIMIT 1000
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    let total_reports = rows.len() as i64;
    let open_count = rows
        .iter()
        .filter(|r| matches!(r.status.as_str(), "open" | "investigating"))
        .count() as i64;
    let steam_deck_count = rows.iter().filter(|r| r.is_steam_deck != 0).count() as i64;

    // Distributions across all stored reports
    let mut type_counts: HashMap<String, i64> = HashMap::new();
    let mut os_counts: HashMap<String, i64> = HashMap::new();
    let mut loader_counts: HashMap<String, i64> = HashMap::new();

    struct GroupAcc {
        fingerprint: String,
        crash_type: String,
        title: String,
        exception_class: Option<String>,
        exit_code: Option<i64>,
        status: String,
        occurrences: i64,
        installs: HashSet<String>,
        latest_seen_at: String,
        os_tally: HashMap<String, i64>,
        loader_tally: HashMap<String, i64>,
        sample_id: String,
    }
    let mut groups: HashMap<String, GroupAcc> = HashMap::new();

    for r in &rows {
        *type_counts.entry(r.crash_type.clone()).or_insert(0) += 1;
        *os_counts
            .entry(r.os.clone().unwrap_or_else(|| "unknown".to_owned()))
            .or_insert(0) += 1;
        *loader_counts
            .entry(r.loader_type.clone().unwrap_or_else(|| "Unknown".to_owned()))
            .or_insert(0) += 1;

        let entry = groups.entry(r.fingerprint.clone()).or_insert_with(|| GroupAcc {
            fingerprint: r.fingerprint.clone(),
            crash_type: r.crash_type.clone(),
            title: r.title.clone(),
            exception_class: r.exception_class.clone(),
            exit_code: r.exit_code,
            status: r.status.clone(),
            occurrences: 0,
            installs: HashSet::new(),
            latest_seen_at: r.created_at.clone(),
            os_tally: HashMap::new(),
            loader_tally: HashMap::new(),
            sample_id: r.id.clone(),
        });
        entry.occurrences += 1;
        if let Some(ref iid) = r.install_id {
            entry.installs.insert(iid.clone());
        }
        *entry
            .os_tally
            .entry(r.os.clone().unwrap_or_else(|| "unknown".to_owned()))
            .or_insert(0) += 1;
        *entry
            .loader_tally
            .entry(r.loader_type.clone().unwrap_or_else(|| "Unknown".to_owned()))
            .or_insert(0) += 1;
    }

    let unique_fingerprints = groups.len() as i64;
    let mut top_groups: Vec<CrashGroupSummaryDto> = groups
        .into_values()
        .map(|g| {
            let top_os = g
                .os_tally
                .into_iter()
                .max_by_key(|(_, c)| *c)
                .map(|(k, _)| k)
                .unwrap_or_else(|| "unknown".to_owned());
            let top_loader = g
                .loader_tally
                .into_iter()
                .max_by_key(|(_, c)| *c)
                .map(|(k, _)| k)
                .unwrap_or_else(|| "Unknown".to_owned());
            CrashGroupSummaryDto {
                fingerprint: g.fingerprint,
                crash_type: g.crash_type,
                title: g.title,
                exception_class: g.exception_class,
                exit_code: g.exit_code,
                status: g.status,
                occurrences: g.occurrences,
                affected_installs: g.installs.len().max(1) as i64,
                latest_seen_at: parse_dt(&g.latest_seen_at),
                top_os,
                top_loader,
                sample_id: g.sample_id,
            }
        })
        .collect();
    top_groups.sort_by(|a, b| {
        b.occurrences
            .cmp(&a.occurrences)
            .then_with(|| b.latest_seen_at.cmp(&a.latest_seen_at))
    });
    top_groups.truncate(20);

    let to_sorted_dist = |map: HashMap<String, i64>| {
        let mut pairs: Vec<(String, i64)> = map.into_iter().collect();
        pairs.sort_by_key(|b| std::cmp::Reverse(b.1));
        to_distribution(pairs, total_reports)
    };

    let status_f = query.status.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let type_f = query
        .crash_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let os_f = query.os.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let loader_f = query.loader.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let fp_f = query
        .fingerprint
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let q_f = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);

    let items: Vec<CrashReportDto> = rows
        .into_iter()
        .filter(|r| {
            if let Some(st) = status_f
                && !r.status.eq_ignore_ascii_case(st)
            {
                return false;
            }
            if let Some(tp) = type_f
                && !r.crash_type.eq_ignore_ascii_case(tp)
            {
                return false;
            }
            if let Some(o) = os_f
                && !r.os.as_deref().unwrap_or("").eq_ignore_ascii_case(o)
            {
                return false;
            }
            if let Some(ld) = loader_f
                && !r
                    .loader_type
                    .as_deref()
                    .unwrap_or("")
                    .eq_ignore_ascii_case(ld)
            {
                return false;
            }
            if let Some(fp) = fp_f
                && r.fingerprint != fp
            {
                return false;
            }
            if let Some(ref kw) = q_f {
                let hay = format!(
                    "{} {} {} {} {}",
                    r.fingerprint,
                    r.title,
                    r.exception_class.as_deref().unwrap_or(""),
                    r.stack_summary,
                    r.mc_version.as_deref().unwrap_or("")
                )
                .to_ascii_lowercase();
                if !hay.contains(kw) {
                    return false;
                }
            }
            true
        })
        .take(limit)
        .map(|r| CrashReportDto {
            id: r.id,
            fingerprint: r.fingerprint,
            crash_type: r.crash_type,
            title: r.title,
            exception_class: r.exception_class,
            exit_code: r.exit_code,
            stack_summary: r.stack_summary,
            status: r.status,
            admin_note: r.admin_note,
            install_id: r.install_id,
            app_version: r.app_version,
            channel: r.channel,
            os: r.os,
            arch: r.arch,
            gpu_vendor: r.gpu_vendor,
            gpu_driver: r.gpu_driver,
            java_major: r.java_major,
            loader_type: r.loader_type,
            mc_version: r.mc_version,
            is_steam_deck: r.is_steam_deck != 0,
            created_at: parse_dt(&r.created_at),
            updated_at: parse_dt(&r.updated_at),
        })
        .collect();

    Ok(Json(CrashListResponse {
        total_reports,
        unique_fingerprints,
        open_count,
        steam_deck_count,
        by_type: to_sorted_dist(type_counts),
        by_os: to_sorted_dist(os_counts),
        by_loader: to_sorted_dist(loader_counts),
        top_groups,
        items,
    }))
}

#[derive(Deserialize)]
pub(super) struct UpdateCrashRequest {
    status: String,
    admin_note: Option<String>,
    apply_to_fingerprint: Option<bool>,
}

pub(super) async fn update_crash_report(
    State(state): State<AppState>,
    admin: AdminIdentity,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<UpdateCrashRequest>,
) -> AppResult<StatusCode> {
    admin.require_write("releases:write")?;
    let status = req.status.trim().to_ascii_lowercase();
    if !matches!(status.as_str(), "open" | "investigating" | "fixed" | "ignored") {
        return Err(AppError::BadRequest("崩溃处理状态无效".to_owned()));
    }

    let row: Option<(String,)> =
        sqlx::query_as("SELECT fingerprint FROM crash_reports WHERE id = ? LIMIT 1")
            .bind(&id)
            .fetch_optional(&state.pool)
            .await?;
    let (fingerprint,) = row.ok_or_else(|| AppError::NotFound("崩溃记录不存在".to_owned()))?;
    let now_iso = Utc::now().to_rfc3339();
    let note = req
        .admin_note
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    if req.apply_to_fingerprint.unwrap_or(false) {
        sqlx::query(
            "UPDATE crash_reports SET status = ?, admin_note = COALESCE(?, admin_note), updated_at = ? WHERE fingerprint = ?",
        )
        .bind(&status)
        .bind(&note)
        .bind(&now_iso)
        .bind(&fingerprint)
        .execute(&state.pool)
        .await?;
    } else {
        sqlx::query(
            "UPDATE crash_reports SET status = ?, admin_note = ?, updated_at = ? WHERE id = ?",
        )
        .bind(&status)
        .bind(&note)
        .bind(&now_iso)
        .bind(&id)
        .execute(&state.pool)
        .await?;
    }

    write_audit_log(
        &state.pool,
        &admin.username,
        "update_crash_report",
        "crash_report",
        &fingerprint,
        &format!("更新崩溃指纹 {fingerprint} 状态为 {status}"),
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn delete_crash_report(
    State(state): State<AppState>,
    admin: AdminIdentity,
    AxumPath(id): AxumPath<String>,
) -> AppResult<StatusCode> {
    admin.require_write("releases:write")?;
    sqlx::query("DELETE FROM crash_reports WHERE id = ?")
        .bind(&id)
        .execute(&state.pool)
        .await?;
    write_audit_log(
        &state.pool,
        &admin.username,
        "delete_crash_report",
        "crash_report",
        &id,
        "删除崩溃日志记录",
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

