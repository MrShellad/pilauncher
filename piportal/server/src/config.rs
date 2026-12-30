use std::path::PathBuf;

/// Runtime configuration loaded from environment variables with safe development defaults.
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub bind_addr: String,
    pub database_url: String,
    pub upload_dir: PathBuf,
    pub public_base_url: String,
    pub cors_origin: String,
    pub default_admin_username: String,
    pub default_admin_password: String,
    pub session_ttl_hours: i64,
    pub max_upload_bytes: usize,
    pub cookie_secure: bool,
}

impl AppConfig {
    pub fn from_env() -> Self {
        Self {
            bind_addr: std::env::var("PIPORTAL_BIND")
                .unwrap_or_else(|_| "0.0.0.0:4100".to_owned()),
            database_url: std::env::var("PIPORTAL_DATABASE_URL")
                .unwrap_or_else(|_| "sqlite://data/piportal.db?mode=rwc".to_owned()),
            upload_dir: PathBuf::from(
                std::env::var("PIPORTAL_UPLOAD_DIR").unwrap_or_else(|_| "data/uploads".to_owned()),
            ),
            public_base_url: std::env::var("PIPORTAL_PUBLIC_BASE_URL")
                .unwrap_or_else(|_| "http://127.0.0.1:4100".to_owned()),
            cors_origin: std::env::var("PIPORTAL_CORS_ORIGIN")
                .unwrap_or_else(|_| "http://localhost:3000,http://127.0.0.1:3000".to_owned()),
            default_admin_username: std::env::var("PIPORTAL_ADMIN_USER")
                .unwrap_or_else(|_| "admin".to_owned()),
            default_admin_password: std::env::var("PIPORTAL_ADMIN_PASSWORD")
                .unwrap_or_else(|_| "PiPortalAdmin!2026".to_owned()),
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
