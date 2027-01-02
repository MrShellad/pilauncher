use std::net::IpAddr;
use std::time::{Duration, Instant};

use axum::{
    Json,
    extract::{Multipart, Path, State},
    http::StatusCode,
};
use chrono::Utc;
use serde::Deserialize;

use crate::{
    auth::{AdminIdentity, write_audit_log},
    domain::{ArtifactMirrorDto, MirrorProbeResultDto, ReleaseArtifactDto},
    error::{AppError, AppResult},
    state::AppState,
};

#[derive(Deserialize)]
pub(super) struct ArtifactMirrorInput {
    id: Option<String>,
    label: String,
    region: Option<String>,
    url: String,
    priority: Option<i32>,
    enabled: Option<bool>,
}

fn sanitize_mirrors(inputs: Vec<ArtifactMirrorInput>) -> AppResult<Vec<ArtifactMirrorDto>> {
    let mut out = Vec::with_capacity(inputs.len());
    for (idx, m) in inputs.into_iter().enumerate() {
        let label = m.label.trim();
        let url = m.url.trim();
        if label.is_empty() {
            return Err(AppError::BadRequest("镜像源名称不能为空".to_owned()));
        }
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return Err(AppError::BadRequest(format!(
                "镜像「{label}」链接必须以 http:// 或 https:// 开头"
            )));
        }
        let region = match m
            .region
            .as_deref()
            .unwrap_or("global")
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "global" | "cn" | "eu" | "us" | "custom" => m
                .region
                .as_deref()
                .unwrap_or("global")
                .trim()
                .to_ascii_lowercase(),
            _ => "custom".to_owned(),
        };
        let id = m
            .id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("m-{}", &uuid::Uuid::new_v4().simple().to_string()[..10]));
        out.push(ArtifactMirrorDto {
            id,
            label: label.to_owned(),
            region,
            url: url.to_owned(),
            priority: m.priority.unwrap_or((idx as i32 + 1) * 10),
            enabled: m.enabled.unwrap_or(true),
        });
    }
    out.sort_by_key(|m| m.priority);
    Ok(out)
}

#[derive(Deserialize)]
pub(super) struct CreateLinkArtifactRequest {
    os: String,
    arch: String,
    package_format: String,
    file_name: String,
    external_url: String,
    file_size: Option<i64>,
    sha256: Option<String>,
    is_recommended: Option<bool>,
    mirrors: Option<Vec<ArtifactMirrorInput>>,
}

pub(super) async fn create_link_artifact(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(release_id): Path<String>,
    Json(req): Json<CreateLinkArtifactRequest>,
) -> AppResult<Json<ReleaseArtifactDto>> {
    admin.require_write("artifacts:upload")?;
    if !req.external_url.starts_with("http://") && !req.external_url.starts_with("https://") {
        return Err(AppError::BadRequest("外部下载链接必须以 http:// 或 https:// 开头".to_owned()));
    }
    let mirrors = sanitize_mirrors(req.mirrors.unwrap_or_default())?;
    let mirrors_json =
        serde_json::to_string(&mirrors).map_err(|e| AppError::Internal(e.to_string()))?;

    let art_id = uuid::Uuid::new_v4().to_string();
    let now = Utc::now();
    let now_iso = now.to_rfc3339();
    let file_size = req.file_size.unwrap_or(0);
    let sha256 = req.sha256.unwrap_or_default();
    let recommended = req.is_recommended.unwrap_or(false);

    sqlx::query(
        r#"
        INSERT INTO release_artifacts
            (id, release_id, os, arch, package_format, source_type, file_name, storage_key, external_url, file_size, sha256, download_count, is_recommended, mirrors_json, created_at)
        VALUES (?, ?, ?, ?, ?, 'external_url', ?, NULL, ?, ?, ?, 0, ?, ?, ?)
        "#,
    )
    .bind(&art_id)
    .bind(&release_id)
    .bind(&req.os)
    .bind(&req.arch)
    .bind(&req.package_format)
    .bind(&req.file_name)
    .bind(&req.external_url)
    .bind(file_size)
    .bind(&sha256)
    .bind(i64::from(recommended))
    .bind(&mirrors_json)
    .bind(&now_iso)
    .execute(&state.pool)
    .await?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "create_artifact_link",
        "release_artifact",
        &art_id,
        &format!(
            "添加外链包体 {} ({}/{}, {} 个镜像)",
            req.file_name,
            req.os,
            req.arch,
            mirrors.len()
        ),
    )
    .await;

    let base = state.config.public_base_url.trim_end_matches('/');
    state.cache.invalidate_prefix("public:");
    state.cache.invalidate_prefix("analytics:");
    Ok(Json(ReleaseArtifactDto {
        id: art_id.clone(),
        release_id,
        os: req.os,
        arch: req.arch,
        package_format: req.package_format,
        source_type: "external_url".to_owned(),
        file_name: req.file_name,
        download_url: format!("{base}/dl/{art_id}"),
        external_url: Some(req.external_url),
        file_size,
        sha256,
        download_count: 0,
        is_recommended: recommended,
        mirrors,
        created_at: now,
    }))
}

pub(super) async fn upload_artifact(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(release_id): Path<String>,
    mut multipart: Multipart,
) -> AppResult<Json<ReleaseArtifactDto>> {
    admin.require_write("artifacts:upload")?;
    let mut os = "windows".to_owned();
    let mut arch = "x64".to_owned();
    let mut package_format = "zip".to_owned();
    let mut is_recommended = false;
    let mut uploaded_file: Option<(String, Vec<u8>)> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("解析上传表单失败: {e}")))?
    {
        let name = field.name().unwrap_or_default().to_owned();
        match name.as_str() {
            "os" => {
                if let Ok(v) = field.text().await
                    && !v.trim().is_empty()
                {
                    os = v.trim().to_owned();
                }
            }
            "arch" => {
                if let Ok(v) = field.text().await
                    && !v.trim().is_empty()
                {
                    arch = v.trim().to_owned();
                }
            }
            "package_format" => {
                if let Ok(v) = field.text().await
                    && !v.trim().is_empty()
                {
                    package_format = v.trim().to_owned();
                }
            }
            "is_recommended" => {
                if let Ok(v) = field.text().await {
                    is_recommended = v == "true" || v == "1";
                }
            }
            "file" => {
                let file_name = field
                    .file_name()
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| "package.bin".to_owned());
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|e| AppError::BadRequest(format!("读取上传文件失败: {e}")))?;
                uploaded_file = Some((file_name, bytes.to_vec()));
            }
            _ => {}
        }
    }

    let (file_name, bytes) =
        uploaded_file.ok_or_else(|| AppError::BadRequest("未检测到 file 文件字段".to_owned()))?;
    if bytes.is_empty() {
        return Err(AppError::BadRequest("上传文件不能为空".to_owned()));
    }

    let stored = state.storage.put_bytes(&file_name, &bytes).await?;
    let art_id = uuid::Uuid::new_v4().to_string();
    let now = Utc::now();
    let now_iso = now.to_rfc3339();

    sqlx::query(
        r#"
        INSERT INTO release_artifacts
            (id, release_id, os, arch, package_format, source_type, file_name, storage_key, external_url, file_size, sha256, download_count, is_recommended, created_at)
        VALUES (?, ?, ?, ?, ?, 'upload', ?, ?, NULL, ?, ?, 0, ?, ?)
        "#,
    )
    .bind(&art_id)
    .bind(&release_id)
    .bind(&os)
    .bind(&arch)
    .bind(&package_format)
    .bind(&file_name)
    .bind(&stored.storage_key)
    .bind(stored.file_size)
    .bind(&stored.sha256)
    .bind(i64::from(is_recommended))
    .bind(&now_iso)
    .execute(&state.pool)
    .await?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "upload_artifact",
        "release_artifact",
        &art_id,
        &format!("上传包体 {} ({} bytes)", file_name, stored.file_size),
    )
    .await;

    let base = state.config.public_base_url.trim_end_matches('/');
    state.cache.invalidate_prefix("public:");
    state.cache.invalidate_prefix("analytics:");
    Ok(Json(ReleaseArtifactDto {
        id: art_id.clone(),
        release_id,
        os,
        arch,
        package_format,
        source_type: "upload".to_owned(),
        file_name,
        download_url: format!("{base}/dl/{art_id}"),
        external_url: None,
        file_size: stored.file_size,
        sha256: stored.sha256,
        download_count: 0,
        is_recommended,
        mirrors: Vec::new(),
        created_at: now,
    }))
}

#[derive(Deserialize)]
pub(super) struct UpdateMirrorsRequest {
    mirrors: Vec<ArtifactMirrorInput>,
}

pub(super) async fn update_artifact_mirrors(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
    Json(req): Json<UpdateMirrorsRequest>,
) -> AppResult<Json<Vec<ArtifactMirrorDto>>> {
    admin.require_write("artifacts:upload")?;
    let mirrors = sanitize_mirrors(req.mirrors)?;
    let mirrors_json =
        serde_json::to_string(&mirrors).map_err(|e| AppError::Internal(e.to_string()))?;

    let res = sqlx::query("UPDATE release_artifacts SET mirrors_json = ? WHERE id = ?")
        .bind(&mirrors_json)
        .bind(&id)
        .execute(&state.pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("包体不存在".to_owned()));
    }

    write_audit_log(
        &state.pool,
        &admin.username,
        "update_artifact_mirrors",
        "release_artifact",
        &id,
        &format!("更新包体下载镜像源配置（共 {} 个镜像）", mirrors.len()),
    )
    .await;
    state.cache.invalidate_prefix("public:");
    state.cache.invalidate_prefix("analytics:");
    Ok(Json(mirrors))
}

fn is_disallowed_probe_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_multicast()
                || v4.is_broadcast()
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

fn parse_host_and_port(url: &str) -> Option<(String, u16)> {
    let (default_port, rest) = if let Some(s) = url.strip_prefix("https://") {
        (443u16, s)
    } else {
        let s = url.strip_prefix("http://")?;
        (80u16, s)
    };

    let authority = rest.split(['/', '?', '#']).next()?;
    let host_port = authority.rsplit('@').next()?;
    if host_port.is_empty() {
        return None;
    }

    if let Some(bracketed) = host_port.strip_prefix('[') {
        let (host, after) = bracketed.split_once(']')?;
        let port = if let Some(p) = after.strip_prefix(':') {
            p.parse().ok()?
        } else {
            default_port
        };
        return Some((host.to_owned(), port));
    }

    if let Some((host, p)) = host_port.rsplit_once(':')
        && !host.is_empty()
        && let Ok(port) = p.parse::<u16>()
    {
        return Some((host.to_owned(), port));
    }

    Some((host_port.to_owned(), default_port))
}

async fn probe_single_url(id: String, label: String, url: String) -> MirrorProbeResultDto {
    let Some((host, port)) = parse_host_and_port(&url) else {
        return MirrorProbeResultDto {
            id,
            label,
            url,
            reachable: false,
            latency_ms: None,
            message: "URL 格式无法解析".to_owned(),
        };
    };

    let started = Instant::now();
    let resolved = tokio::time::timeout(
        Duration::from_millis(3500),
        tokio::net::lookup_host((host.as_str(), port)),
    )
    .await;

    let addrs: Vec<std::net::SocketAddr> = match resolved {
        Ok(Ok(iter)) => iter.collect(),
        Ok(Err(e)) => {
            return MirrorProbeResultDto {
                id,
                label,
                url,
                reachable: false,
                latency_ms: None,
                message: format!("DNS 解析失败: {e}"),
            };
        }
        Err(_) => {
            return MirrorProbeResultDto {
                id,
                label,
                url,
                reachable: false,
                latency_ms: None,
                message: "DNS 解析超时".to_owned(),
            };
        }
    };

    let Some(safe_addr) = addrs
        .into_iter()
        .find(|a| !is_disallowed_probe_ip(a.ip()))
    else {
        return MirrorProbeResultDto {
            id,
            label,
            url,
            reachable: false,
            latency_ms: None,
            message: "已拦截内网或回环地址探测".to_owned(),
        };
    };

    match tokio::time::timeout(
        Duration::from_millis(3500),
        tokio::net::TcpStream::connect(safe_addr),
    )
    .await
    {
        Ok(Ok(_stream)) => MirrorProbeResultDto {
            id,
            label,
            url,
            reachable: true,
            latency_ms: Some(started.elapsed().as_millis() as u64),
            message: format!("TCP:{port} 连通正常"),
        },
        Ok(Err(e)) => MirrorProbeResultDto {
            id,
            label,
            url,
            reachable: false,
            latency_ms: None,
            message: format!("连接失败: {e}"),
        },
        Err(_) => MirrorProbeResultDto {
            id,
            label,
            url,
            reachable: false,
            latency_ms: None,
            message: "连接超时 (>3.5s)".to_owned(),
        },
    }
}

pub(super) async fn probe_artifact_mirrors(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
) -> AppResult<Json<Vec<MirrorProbeResultDto>>> {
    admin.require_read("releases:read")?;
    let row: Option<(Option<String>, String)> = sqlx::query_as(
        "SELECT external_url, mirrors_json FROM release_artifacts WHERE id = ? LIMIT 1",
    )
    .bind(&id)
    .fetch_optional(&state.pool)
    .await?;

    let (external_url, mirrors_json) =
        row.ok_or_else(|| AppError::NotFound("包体不存在".to_owned()))?;
    let mirrors: Vec<ArtifactMirrorDto> =
        serde_json::from_str(&mirrors_json).unwrap_or_default();

    let mut handles = Vec::new();
    if let Some(ext) = external_url
        && (ext.starts_with("http://") || ext.starts_with("https://"))
    {
        handles.push(tokio::spawn(probe_single_url(
            "primary".to_owned(),
            "主外部链接".to_owned(),
            ext,
        )));
    }
    for m in mirrors {
        handles.push(tokio::spawn(probe_single_url(m.id, m.label, m.url)));
    }

    let mut results = Vec::with_capacity(handles.len());
    for h in handles {
        if let Ok(item) = h.await {
            results.push(item);
        }
    }

    Ok(Json(results))
}

pub(super) async fn delete_artifact(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    admin.require_write("artifacts:upload")?;
    let row: Option<(Option<String>,)> =
        sqlx::query_as("SELECT storage_key FROM release_artifacts WHERE id = ?")
            .bind(&id)
            .fetch_optional(&state.pool)
            .await?;

    if let Some((Some(key),)) = row {
        let _ = state.storage.delete(&key).await;
    }

    sqlx::query("DELETE FROM release_artifacts WHERE id = ?")
        .bind(&id)
        .execute(&state.pool)
        .await?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "delete_artifact",
        "release_artifact",
        &id,
        "删除下载包体",
    )
    .await;
    state.cache.invalidate_prefix("public:");
    state.cache.invalidate_prefix("analytics:");
    Ok(StatusCode::NO_CONTENT)
}

