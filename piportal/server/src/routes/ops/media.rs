use axum::{
    Json,
    body::Body,
    extract::{Multipart, Path as AxumPath, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::Response,
};
use chrono::Utc;
use serde::Deserialize;
use tokio_util::io::ReaderStream;

use crate::{
    auth::{AdminIdentity, write_audit_log},
    db::parse_dt,
    domain::MediaAssetDto,
    error::{AppError, AppResult},
    state::AppState,
};

use super::MAX_IMAGE_BYTES;

// ============================================================================
// 2. Official Website Media Asset Library (Verified Image Upload + Serving)
// ============================================================================

/// Detect safe raster image MIME type by inspecting magic bytes (blocks disguised HTML/SVG XSS).
fn detect_safe_image_mime(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.len() >= 8 && &bytes[..8] == b"\x89PNG\r\n\x1a\n" {
        return Some(("image/png", "png"));
    }
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Some(("image/jpeg", "jpg"));
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(("image/webp", "webp"));
    }
    if bytes.len() >= 6 && (&bytes[..6] == b"GIF87a" || &bytes[..6] == b"GIF89a") {
        return Some(("image/gif", "gif"));
    }
    None
}

#[derive(Deserialize)]
pub(super) struct MediaListQuery {
    category: Option<String>,
}

pub(super) async fn list_media_assets(
    State(state): State<AppState>,
    admin: AdminIdentity,
    Query(query): Query<MediaListQuery>,
) -> AppResult<Json<Vec<MediaAssetDto>>> {
    admin.require_session_admin()?;
    type MediaRow = (
        String,
        String,
        String,
        String,
        String,
        i64,
        String,
        String,
        String,
    );
    let rows: Vec<MediaRow> = sqlx::query_as(
        r#"
        SELECT id, title, category, file_name, content_type, file_size, sha256, uploaded_by, created_at
        FROM media_assets
        ORDER BY created_at DESC
        LIMIT 300
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    let cat_f = query
        .category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let items = rows
        .into_iter()
        .filter(|r| cat_f.is_none_or(|c| r.2.eq_ignore_ascii_case(c)))
        .map(
            |(id, title, category, file_name, content_type, file_size, sha256, uploaded_by, created_at)| {
                MediaAssetDto {
                    public_url: format!("/media/{id}"),
                    id,
                    title,
                    category,
                    file_name,
                    content_type,
                    file_size,
                    sha256,
                    uploaded_by,
                    created_at: parse_dt(&created_at),
                }
            },
        )
        .collect();

    Ok(Json(items))
}

pub(super) async fn upload_media_asset(
    State(state): State<AppState>,
    admin: AdminIdentity,
    mut multipart: Multipart,
) -> AppResult<Json<MediaAssetDto>> {
    admin.require_write("releases:write")?;
    let mut title = String::new();
    let mut category = "screenshot".to_owned();
    let mut uploaded: Option<(String, Vec<u8>)> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("解析图片上传表单失败: {e}")))?
    {
        let name = field.name().unwrap_or_default().to_owned();
        match name.as_str() {
            "title" => {
                if let Ok(v) = field.text().await {
                    title = v.trim().to_owned();
                }
            }
            "category" => {
                if let Ok(v) = field.text().await {
                    let clean = v.trim().to_ascii_lowercase();
                    if matches!(clean.as_str(), "screenshot" | "og_cover" | "banner" | "other") {
                        category = clean;
                    }
                }
            }
            "file" => {
                let fname = field
                    .file_name()
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| "image.png".to_owned());
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|e| AppError::BadRequest(format!("读取图片失败: {e}")))?;
                uploaded = Some((fname, bytes.to_vec()));
            }
            _ => {}
        }
    }

    let (orig_name, bytes) =
        uploaded.ok_or_else(|| AppError::BadRequest("请选择图片文件".to_owned()))?;
    if bytes.is_empty() || bytes.len() > MAX_IMAGE_BYTES {
        return Err(AppError::BadRequest("图片体积必须在 1B 到 15MB 之间".to_owned()));
    }

    let (mime, ext) = detect_safe_image_mime(&bytes).ok_or_else(|| {
        AppError::BadRequest("仅支持真实 PNG / JPEG / WebP / GIF 格式图片".to_owned())
    })?;

    let safe_name = if orig_name.contains('.') {
        orig_name.clone()
    } else {
        format!("{orig_name}.{ext}")
    };
    let display_title = if title.is_empty() {
        orig_name
    } else {
        title
    };

    let stored = state.storage.put_bytes(&safe_name, &bytes).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let now = Utc::now();

    sqlx::query(
        r#"
        INSERT INTO media_assets
            (id, title, category, file_name, content_type, storage_key, file_size, sha256, uploaded_by, created_at)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(&id)
    .bind(&display_title)
    .bind(&category)
    .bind(&safe_name)
    .bind(mime)
    .bind(&stored.storage_key)
    .bind(stored.file_size)
    .bind(&stored.sha256)
    .bind(&admin.username)
    .bind(now.to_rfc3339())
    .execute(&state.pool)
    .await?;

    write_audit_log(
        &state.pool,
        &admin.username,
        "upload_media",
        "media_asset",
        &id,
        &format!("上传素材图片「{display_title}」({category}, {} bytes)", stored.file_size),
    )
    .await;

    Ok(Json(MediaAssetDto {
        public_url: format!("/media/{id}"),
        id,
        title: display_title,
        category,
        file_name: safe_name,
        content_type: mime.to_owned(),
        file_size: stored.file_size,
        sha256: stored.sha256,
        uploaded_by: admin.username,
        created_at: now,
    }))
}

pub(super) async fn serve_media_asset(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> AppResult<Response> {
    let row: Option<(String, String)> =
        sqlx::query_as("SELECT content_type, storage_key FROM media_assets WHERE id = ? LIMIT 1")
            .bind(&id)
            .fetch_optional(&state.pool)
            .await?;
    let (content_type, storage_key) =
        row.ok_or_else(|| AppError::NotFound("图片素材不存在".to_owned()))?;

    let path = state.storage.resolve_local_path(&storage_key).await?;
    let file = tokio::fs::File::open(&path)
        .await
        .map_err(|e| AppError::Storage(e.to_string()))?;
    let body = Body::from_stream(ReaderStream::new(file));

    let mut resp = Response::new(body);
    *resp.status_mut() = StatusCode::OK;
    if let Ok(val) = HeaderValue::from_str(&content_type) {
        resp.headers_mut().insert(header::CONTENT_TYPE, val);
    }
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=31536000, immutable"),
    );
    resp.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    Ok(resp)
}

pub(super) async fn delete_media_asset(
    State(state): State<AppState>,
    admin: AdminIdentity,
    AxumPath(id): AxumPath<String>,
) -> AppResult<StatusCode> {
    admin.require_write("releases:write")?;
    let row: Option<(String,)> =
        sqlx::query_as("SELECT storage_key FROM media_assets WHERE id = ? LIMIT 1")
            .bind(&id)
            .fetch_optional(&state.pool)
            .await?;
    if let Some((key,)) = row {
        let _ = state.storage.delete(&key).await;
    }
    sqlx::query("DELETE FROM media_assets WHERE id = ?")
        .bind(&id)
        .execute(&state.pool)
        .await?;
    write_audit_log(
        &state.pool,
        &admin.username,
        "delete_media",
        "media_asset",
        &id,
        "删除官网媒体素材",
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

