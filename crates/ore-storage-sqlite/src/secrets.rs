//! Encrypted application secret persistence (`AppSecretStore`) backed by
//! ChaCha20-Poly1305 AEAD and the SQLite `app_secrets` table.
//!
//! Secrets (such as optional HTTP/SOCKS5 proxy passwords) are encrypted with a
//! per-installation 256-bit key stored outside `settings.json` (`<data_root>/.vault.key`
//! with restricted `0600` permissions on Unix) and a fresh 96-bit random nonce per write.

use std::path::Path;

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use chrono::{DateTime, Utc};
use ore_domain::{AccountTokens, OreError, OreResult, Redacted, StorageError};
use ore_ports::{AppSecretStore, SecretStore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::Row;
use uuid::Uuid;

use crate::SqliteDatabase;
use crate::convert::db_err;

const VAULT_DOMAIN_TAG: &[u8] = b"orelauncher:app_secrets:v1";

/// Loads or creates a 256-bit installation vault key next to the SQLite database file.
pub(crate) async fn load_or_create_vault_key(db_path: &Path) -> OreResult<[u8; 32]> {
    let key_path = db_path
        .parent()
        .map(|p| p.join(".vault.key"))
        .unwrap_or_else(|| db_path.with_extension("vault.key"));

    if tokio::fs::try_exists(&key_path).await.unwrap_or(false) {
        let raw = tokio::fs::read(&key_path).await.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: key_path.clone(),
                message: err.to_string(),
            })
        })?;
        if let Ok(bytes) = <[u8; 32]>::try_from(raw.as_slice()) {
            return Ok(derive_domain_key(&bytes));
        }
    }

    let raw_key = generate_random_32();
    if let Some(parent) = key_path.parent() {
        tokio::fs::create_dir_all(parent).await.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: parent.to_path_buf(),
                message: err.to_string(),
            })
        })?;
    }

    let tmp_path = key_path.with_file_name(format!(".vault.key.part.{}", Uuid::new_v4()));
    tokio::fs::write(&tmp_path, raw_key).await.map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: tmp_path.clone(),
            message: err.to_string(),
        })
    })?;
    let tmp_for_perm = tmp_path.clone();
    let _ = tokio::task::spawn_blocking(move || {
        crate::platform::restrict_key_permissions(&tmp_for_perm);
    })
    .await;
    if let Err(err) = tokio::fs::rename(&tmp_path, &key_path).await {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(OreError::Storage(StorageError::Io {
            path: key_path,
            message: err.to_string(),
        }));
    }
    let key_for_perm = key_path.clone();
    let _ = tokio::task::spawn_blocking(move || {
        crate::platform::restrict_key_permissions(&key_for_perm);
    })
    .await;

    Ok(derive_domain_key(&raw_key))
}

/// Generates an ephemeral 256-bit key for in-memory SQLite databases.
pub(crate) fn ephemeral_vault_key() -> [u8; 32] {
    derive_domain_key(&generate_random_32())
}

fn generate_random_32() -> [u8; 32] {
    // Uuid::new_v4() uses OS CSPRNG (`getrandom`) for 122 random bits per UUID.
    // Mixing three independent v4 UUIDs through SHA-256 produces 256 uniform random bits.
    let mut hasher = Sha256::new();
    hasher.update(Uuid::new_v4().as_bytes());
    hasher.update(Uuid::new_v4().as_bytes());
    hasher.update(Uuid::new_v4().as_bytes());
    hasher.finalize().into()
}

fn generate_nonce_12() -> [u8; 12] {
    let mut hasher = Sha256::new();
    hasher.update(Uuid::new_v4().as_bytes());
    hasher.update(Uuid::new_v4().as_bytes());
    let digest = hasher.finalize();
    let mut nonce = [0_u8; 12];
    nonce.copy_from_slice(&digest[..12]);
    nonce
}

fn derive_domain_key(seed: &[u8; 32]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(VAULT_DOMAIN_TAG);
    hasher.update(seed);
    hasher.finalize().into()
}

#[async_trait]
impl AppSecretStore for SqliteDatabase {
    async fn set_secret(&self, key: &str, value: &Redacted<String>) -> OreResult<()> {
        let cipher = ChaCha20Poly1305::new(&self.vault_key().into());
        let nonce_bytes = generate_nonce_12();
        let nonce = Nonce::from(nonce_bytes);
        let ciphertext = cipher
            .encrypt(&nonce, value.expose().as_bytes())
            .map_err(|_| {
                OreError::Storage(StorageError::Database {
                    operation: "app_secrets.encrypt",
                    message: "failed to encrypt application secret".to_owned(),
                })
            })?;

        let nonce_b64 = BASE64.encode(nonce_bytes);
        let ciphertext_b64 = BASE64.encode(ciphertext);
        let now = Utc::now().to_rfc3339();

        sqlx::query(
            "INSERT INTO app_secrets (secret_key, nonce_b64, ciphertext_b64, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(secret_key) DO UPDATE SET
               nonce_b64 = excluded.nonce_b64,
               ciphertext_b64 = excluded.ciphertext_b64,
               updated_at = excluded.updated_at",
        )
        .bind(key)
        .bind(&nonce_b64)
        .bind(&ciphertext_b64)
        .bind(&now)
        .execute(self.pool())
        .await
        .map_err(|err| db_err("app_secrets.set", err))?;

        Ok(())
    }

    async fn get_secret(&self, key: &str) -> OreResult<Option<Redacted<String>>> {
        let row =
            sqlx::query("SELECT nonce_b64, ciphertext_b64 FROM app_secrets WHERE secret_key = ?1")
                .bind(key)
                .fetch_optional(self.pool())
                .await
                .map_err(|err| db_err("app_secrets.get", err))?;

        let Some(row) = row else {
            return Ok(None);
        };

        let nonce_b64: String = row.get("nonce_b64");
        let ciphertext_b64: String = row.get("ciphertext_b64");

        let nonce_raw = BASE64.decode(nonce_b64.as_bytes()).map_err(|_| {
            OreError::Storage(StorageError::Database {
                operation: "app_secrets.decode_nonce",
                message: "corrupt secret nonce encoding".to_owned(),
            })
        })?;
        let nonce_bytes: [u8; 12] = nonce_raw.as_slice().try_into().map_err(|_| {
            OreError::Storage(StorageError::Database {
                operation: "app_secrets.nonce_len",
                message: "invalid secret nonce length".to_owned(),
            })
        })?;
        let ciphertext = BASE64.decode(ciphertext_b64.as_bytes()).map_err(|_| {
            OreError::Storage(StorageError::Database {
                operation: "app_secrets.decode_ciphertext",
                message: "corrupt secret ciphertext encoding".to_owned(),
            })
        })?;

        let cipher = ChaCha20Poly1305::new(&self.vault_key().into());
        let plaintext = cipher
            .decrypt(&Nonce::from(nonce_bytes), ciphertext.as_slice())
            .map_err(|_| {
                OreError::Storage(StorageError::Database {
                    operation: "app_secrets.decrypt",
                    message: "failed to decrypt application secret".to_owned(),
                })
            })?;

        let text = String::from_utf8(plaintext).map_err(|_| {
            OreError::Storage(StorageError::Database {
                operation: "app_secrets.utf8",
                message: "decrypted secret is not valid UTF-8".to_owned(),
            })
        })?;

        Ok(Some(Redacted::new(text)))
    }

    async fn delete_secret(&self, key: &str) -> OreResult<bool> {
        let res = sqlx::query("DELETE FROM app_secrets WHERE secret_key = ?1")
            .bind(key)
            .execute(self.pool())
            .await
            .map_err(|err| db_err("app_secrets.delete", err))?;
        Ok(res.rows_affected() > 0)
    }
}

#[derive(Serialize, Deserialize)]
struct StoredTokenPayload {
    msa_refresh_token: String,
    mc_access_token: String,
    expires_at: DateTime<Utc>,
}

#[async_trait]
impl SecretStore for SqliteDatabase {
    async fn save_tokens(&self, account_id: Uuid, tokens: &AccountTokens) -> OreResult<()> {
        let payload = StoredTokenPayload {
            msa_refresh_token: tokens.msa_refresh_token.expose().to_owned(),
            mc_access_token: tokens.mc_access_token.expose().to_owned(),
            expires_at: tokens.expires_at,
        };
        let plaintext = serde_json::to_vec(&payload).map_err(|err| {
            OreError::Storage(StorageError::Serialization {
                context: "secret_vault_fallback.encode",
                message: err.to_string(),
            })
        })?;

        let cipher = ChaCha20Poly1305::new(&self.vault_key().into());
        let nonce_bytes = generate_nonce_12();
        let ciphertext = cipher
            .encrypt(&Nonce::from(nonce_bytes), plaintext.as_slice())
            .map_err(|_| {
                OreError::Storage(StorageError::Database {
                    operation: "secret_vault_fallback.encrypt",
                    message: "failed to encrypt account tokens".to_owned(),
                })
            })?;

        let nonce_b64 = BASE64.encode(nonce_bytes);
        let ciphertext_b64 = BASE64.encode(ciphertext);
        let now = Utc::now().to_rfc3339();

        sqlx::query(
            "INSERT INTO secret_vault_fallback (account_id, nonce_b64, ciphertext_b64, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(account_id) DO UPDATE SET
               nonce_b64 = excluded.nonce_b64,
               ciphertext_b64 = excluded.ciphertext_b64,
               updated_at = excluded.updated_at",
        )
        .bind(account_id.to_string())
        .bind(&nonce_b64)
        .bind(&ciphertext_b64)
        .bind(&now)
        .execute(self.pool())
        .await
        .map_err(|err| db_err("secret_vault_fallback.save", err))?;

        Ok(())
    }

    async fn load_tokens(&self, account_id: Uuid) -> OreResult<Option<AccountTokens>> {
        let row = sqlx::query(
            "SELECT nonce_b64, ciphertext_b64 FROM secret_vault_fallback WHERE account_id = ?1",
        )
        .bind(account_id.to_string())
        .fetch_optional(self.pool())
        .await
        .map_err(|err| db_err("secret_vault_fallback.load", err))?;

        let Some(row) = row else {
            return Ok(None);
        };

        let nonce_b64: String = row.get("nonce_b64");
        let ciphertext_b64: String = row.get("ciphertext_b64");

        let nonce_raw = BASE64.decode(nonce_b64.as_bytes()).map_err(|_| {
            OreError::Storage(StorageError::Database {
                operation: "secret_vault_fallback.decode_nonce",
                message: "corrupt token nonce encoding".to_owned(),
            })
        })?;
        let nonce_bytes: [u8; 12] = nonce_raw.as_slice().try_into().map_err(|_| {
            OreError::Storage(StorageError::Database {
                operation: "secret_vault_fallback.nonce_len",
                message: "invalid token nonce length".to_owned(),
            })
        })?;
        let ciphertext = BASE64.decode(ciphertext_b64.as_bytes()).map_err(|_| {
            OreError::Storage(StorageError::Database {
                operation: "secret_vault_fallback.decode_ciphertext",
                message: "corrupt token ciphertext encoding".to_owned(),
            })
        })?;

        let cipher = ChaCha20Poly1305::new(&self.vault_key().into());
        let plaintext = cipher
            .decrypt(&Nonce::from(nonce_bytes), ciphertext.as_slice())
            .map_err(|_| {
                OreError::Storage(StorageError::Database {
                    operation: "secret_vault_fallback.decrypt",
                    message: "failed to decrypt account tokens".to_owned(),
                })
            })?;

        let parsed: StoredTokenPayload = serde_json::from_slice(&plaintext).map_err(|err| {
            OreError::Storage(StorageError::Serialization {
                context: "secret_vault_fallback.decode",
                message: err.to_string(),
            })
        })?;

        Ok(Some(AccountTokens {
            msa_refresh_token: Redacted::new(parsed.msa_refresh_token),
            mc_access_token: Redacted::new(parsed.mc_access_token),
            expires_at: parsed.expires_at,
        }))
    }

    async fn delete_tokens(&self, account_id: Uuid) -> OreResult<()> {
        sqlx::query("DELETE FROM secret_vault_fallback WHERE account_id = ?1")
            .bind(account_id.to_string())
            .execute(self.pool())
            .await
            .map_err(|err| db_err("secret_vault_fallback.delete", err))?;
        Ok(())
    }
}
