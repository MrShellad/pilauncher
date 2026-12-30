use std::path::{Path, PathBuf};

use async_trait::async_trait;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use crate::error::{AppError, AppResult};

/// Stored artifact metadata returned after streaming persistence.
#[derive(Debug, Clone)]
pub struct StoredObject {
    pub storage_key: String,
    pub file_size: i64,
    pub sha256: String,
}

/// Pluggable artifact storage trait (LocalDisk out of the box; S3/R2 compatible extension point).
#[async_trait]
pub trait ArtifactStorage: Send + Sync {
    async fn put_bytes(&self, safe_filename: &str, bytes: &[u8]) -> AppResult<StoredObject>;
    async fn resolve_local_path(&self, storage_key: &str) -> AppResult<PathBuf>;
    async fn delete(&self, storage_key: &str) -> AppResult<()>;
}

/// Local filesystem storage with atomic `.part` writes and path-traversal guards.
#[derive(Debug, Clone)]
pub struct LocalDiskStorage {
    root: PathBuf,
}

impl LocalDiskStorage {
    pub fn new(root: PathBuf) -> AppResult<Self> {
        std::fs::create_dir_all(&root).map_err(|e| AppError::Storage(e.to_string()))?;
        Ok(Self { root })
    }

    pub fn sanitize_filename(raw: &str) -> String {
        let base = Path::new(raw)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("artifact.bin");
        let cleaned: String = base
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        if cleaned.is_empty() || cleaned.starts_with('.') {
            "artifact.bin".to_owned()
        } else {
            cleaned
        }
    }

    fn validate_key(storage_key: &str) -> AppResult<()> {
        if storage_key.is_empty()
            || storage_key.contains("..")
            || storage_key.contains('/')
            || storage_key.contains('\\')
        {
            return Err(AppError::BadRequest("非法的存储标识".to_owned()));
        }
        Ok(())
    }
}

#[async_trait]
impl ArtifactStorage for LocalDiskStorage {
    async fn put_bytes(&self, safe_filename: &str, bytes: &[u8]) -> AppResult<StoredObject> {
        let clean = Self::sanitize_filename(safe_filename);
        let key = format!("{}_{}", uuid::Uuid::new_v4().simple(), clean);
        let tmp_path = self.root.join(format!("{key}.part"));
        let final_path = self.root.join(&key);

        let mut hasher = Sha256::new();
        hasher.update(bytes);
        let sha256 = hex::encode(hasher.finalize());

        let mut file = tokio::fs::File::create(&tmp_path)
            .await
            .map_err(|e| AppError::Storage(e.to_string()))?;
        file.write_all(bytes)
            .await
            .map_err(|e| AppError::Storage(e.to_string()))?;
        file.flush()
            .await
            .map_err(|e| AppError::Storage(e.to_string()))?;
        drop(file);

        tokio::fs::rename(&tmp_path, &final_path)
            .await
            .map_err(|e| AppError::Storage(e.to_string()))?;

        let file_size = i64::try_from(bytes.len())
            .map_err(|_| AppError::Storage("文件体积超出限制".to_owned()))?;

        Ok(StoredObject {
            storage_key: key,
            file_size,
            sha256,
        })
    }

    async fn resolve_local_path(&self, storage_key: &str) -> AppResult<PathBuf> {
        Self::validate_key(storage_key)?;
        let path = self.root.join(storage_key);
        if !tokio::fs::try_exists(&path)
            .await
            .map_err(|e| AppError::Storage(e.to_string()))?
        {
            return Err(AppError::NotFound("包体文件不存在".to_owned()));
        }
        Ok(path)
    }

    async fn delete(&self, storage_key: &str) -> AppResult<()> {
        Self::validate_key(storage_key)?;
        let path = self.root.join(storage_key);
        if tokio::fs::try_exists(&path)
            .await
            .map_err(|e| AppError::Storage(e.to_string()))?
        {
            tokio::fs::remove_file(&path)
                .await
                .map_err(|e| AppError::Storage(e.to_string()))?;
        }
        Ok(())
    }
}
