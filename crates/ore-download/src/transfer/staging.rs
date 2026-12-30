//! Atomic `.part` installation, deterministic resume part keys, and staging cleanup.

use std::path::{Path, PathBuf};

use ore_domain::OreResult;
use sha2::{Digest as _, Sha256};
use uuid::Uuid;

use crate::core::checksum::io_storage_err;

pub(super) async fn atomic_install_part(part_path: &Path, dest_path: &Path) -> OreResult<()> {
    match tokio::fs::rename(part_path, dest_path).await {
        Ok(()) => Ok(()),
        Err(rename_err) => {
            let staging = ephemeral_part_path(dest_path);
            if let Err(copy_err) = tokio::fs::copy(part_path, &staging).await {
                let _ = tokio::fs::remove_file(&staging).await;
                return Err(io_storage_err(
                    dest_path,
                    std::io::Error::other(format!(
                        "rename failed ({rename_err}) and cross-device copy failed ({copy_err})"
                    )),
                ));
            }
            if let Err(final_err) = tokio::fs::rename(&staging, dest_path).await {
                let _ = tokio::fs::remove_file(&staging).await;
                return Err(io_storage_err(dest_path, final_err));
            }
            let _ = tokio::fs::remove_file(part_path).await;
            Ok(())
        }
    }
}

pub(super) fn ephemeral_part_path(dest: &Path) -> PathBuf {
    let name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("artifact");
    dest.with_file_name(format!("{name}.part.{}", Uuid::new_v4()))
}

pub(super) fn deterministic_part_key(dest: &Path) -> String {
    let digest = Sha256::digest(dest.to_string_lossy().as_bytes());
    hex::encode(&digest[..12])
}

pub(super) async fn cleanup_resume_artifacts(parts_dir: &Path, dest: &Path) {
    let key = deterministic_part_key(dest);
    let _ = tokio::fs::remove_file(parts_dir.join(format!("{key}.part"))).await;
    let _ = tokio::fs::remove_file(parts_dir.join(format!("{key}.meta.json"))).await;
}

pub(super) async fn cleanup_multipart_artifacts(parts_dir: &Path, dest: &Path) {
    let key = deterministic_part_key(dest);
    let _ = tokio::fs::remove_dir_all(parts_dir.join(format!("{key}.chunks"))).await;
}
