use std::path::{Path, PathBuf};

use rand::{Rng, distributions::Alphanumeric, rngs::OsRng};

/// Runtime configuration loaded from environment variables with deployment-safe defaults.
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub bind_addr: String,
    pub database_url: String,
    pub upload_dir: PathBuf,
    pub public_base_url: String,
    pub web_public_url: String,
    pub cors_origin: String,
    pub default_admin_username: String,
    pub default_admin_password: String,
    pub admin_entry_code: String,
    pub admin_entry_file: PathBuf,
    pub admin_entry_generated: bool,
    pub admin_entry_env_locked: bool,
    pub session_ttl_hours: i64,
    pub max_upload_bytes: usize,
    pub cookie_secure: bool,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let database_url = std::env::var("PIPORTAL_DATABASE_URL")
            .unwrap_or_else(|_| "sqlite://data/piportal.db?mode=rwc".to_owned());
        let upload_dir = PathBuf::from(
            std::env::var("PIPORTAL_UPLOAD_DIR").unwrap_or_else(|_| "data/uploads".to_owned()),
        );
        let entry_file = PathBuf::from(
            std::env::var("PIPORTAL_ADMIN_ENTRY_FILE")
                .unwrap_or_else(|_| "data/admin_entry_code.txt".to_owned()),
        );

        let (admin_entry_code, admin_entry_generated, admin_entry_env_locked) =
            resolve_or_generate_entry_code(&entry_file);

        Self {
            bind_addr: std::env::var("PIPORTAL_BIND")
                .unwrap_or_else(|_| "0.0.0.0:4100".to_owned()),
            database_url,
            upload_dir,
            public_base_url: std::env::var("PIPORTAL_PUBLIC_BASE_URL")
                .unwrap_or_else(|_| "http://127.0.0.1:4100".to_owned()),
            web_public_url: std::env::var("PIPORTAL_WEB_PUBLIC_URL")
                .unwrap_or_else(|_| "http://localhost:3000".to_owned()),
            cors_origin: std::env::var("PIPORTAL_CORS_ORIGIN")
                .unwrap_or_else(|_| "http://localhost:3000,http://127.0.0.1:3000".to_owned()),
            default_admin_username: std::env::var("PIPORTAL_ADMIN_USER")
                .unwrap_or_else(|_| "admin".to_owned()),
            default_admin_password: std::env::var("PIPORTAL_ADMIN_PASSWORD")
                .unwrap_or_else(|_| "PiPortalAdmin!2026".to_owned()),
            admin_entry_code,
            admin_entry_file: entry_file,
            admin_entry_generated,
            admin_entry_env_locked,
            session_ttl_hours: std::env::var("PIPORTAL_SESSION_TTL_HOURS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(72),
            max_upload_bytes: std::env::var("PIPORTAL_MAX_UPLOAD_MB")
                .ok()
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(512)
                * 1024
                * 1024,
            cookie_secure: std::env::var("PIPORTAL_COOKIE_SECURE")
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false),
        }
    }
}

/// Generate a cryptographically random URL-safe entry code (24 alphanumeric chars, ~142 bits).
pub fn generate_random_entry_code(len: usize) -> String {
    OsRng
        .sample_iter(&Alphanumeric)
        .take(len)
        .map(char::from)
        .collect()
}

/// Constant-time string comparison to avoid timing leaks on entry code checks.
pub fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn resolve_or_generate_entry_code(entry_file: &Path) -> (String, bool, bool) {
    if let Ok(env_code) = std::env::var("PIPORTAL_ADMIN_ENTRY_CODE") {
        let trimmed = env_code.trim();
        if trimmed.len() >= 8
            && trimmed
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        {
            return (trimmed.to_owned(), false, true);
        }
    }

    if let Ok(saved) = std::fs::read_to_string(entry_file) {
        let trimmed = saved.trim();
        if trimmed.len() >= 8
            && trimmed
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        {
            return (trimmed.to_owned(), false, false);
        }
    }

    let generated = generate_random_entry_code(24);
    persist_entry_code(entry_file, &generated);
    (generated, true, false)
}

pub fn persist_entry_code(entry_file: &Path, code: &str) {
    if let Some(parent) = entry_file.parent()
        && !parent.as_os_str().is_empty()
    {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Err(err) = std::fs::write(entry_file, format!("{code}\n")) {
        tracing::warn!(error = %err, path = %entry_file.display(), "failed to persist admin entry code");
    }
}
