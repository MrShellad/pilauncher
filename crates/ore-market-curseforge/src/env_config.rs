//! Runtime resolution of the CurseForge Core API v1 key from environment
//! variables or a root `.env` file (without mutating process env or logging secrets).

use std::path::{Path, PathBuf};

use ore_domain::Redacted;

/// Candidate environment keys accepted for the CurseForge Core API v1 key.
const CURSEFORGE_API_KEY_ENV_NAMES: [&str; 3] = [
    "ORE_CURSEFORGE_API_KEY",
    "VITE_CURSEFORGE_API_KEY",
    "CURSEFORGE_API_KEY",
];

/// Resolves the configured CurseForge Core API v1 key using strict priority order:
/// 1. Runtime environment variables (`ORE_CURSEFORGE_API_KEY`, `VITE_CURSEFORGE_API_KEY`, `CURSEFORGE_API_KEY`).
/// 2. `.env` file located in the current working directory or ancestor directories of the
///    working directory / executable (supports workspace root, `target/debug/`, or packaged desktop).
/// 3. Compile-time `option_env!` for the same candidate keys.
///
/// Returns `None` when unset or blank so OreLauncher boots cleanly in Modrinth-only mode.
pub fn resolve_curseforge_api_key() -> Option<Redacted<String>> {
    for key in CURSEFORGE_API_KEY_ENV_NAMES {
        if let Ok(val) = std::env::var(key) {
            let cleaned = normalize_api_key_value(&val);
            if !cleaned.is_empty() {
                return Some(Redacted::new(cleaned));
            }
        }
    }

    for candidate in candidate_dotenv_paths() {
        if let Ok(content) = std::fs::read_to_string(&candidate) {
            for key in CURSEFORGE_API_KEY_ENV_NAMES {
                if let Some(val) = parse_dotenv_api_key(&content, key) {
                    return Some(Redacted::new(val));
                }
            }
        }
    }

    for val in [
        option_env!("ORE_CURSEFORGE_API_KEY"),
        option_env!("VITE_CURSEFORGE_API_KEY"),
        option_env!("CURSEFORGE_API_KEY"),
    ]
    .into_iter()
    .flatten()
    {
        let cleaned = normalize_api_key_value(val);
        if !cleaned.is_empty() {
            return Some(Redacted::new(cleaned));
        }
    }

    None
}

/// Pure `.env` parser extracting a single non-empty CurseForge API key, ignoring comments,
/// stripping matching surrounding quotes, and unescaping `\$` sequences commonly written in
/// Vite/dotenv files for bcrypt-formatted keys (`$2a$10$...`).
pub fn parse_dotenv_api_key(content: &str, target_key: &str) -> Option<String> {
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let stripped = line.strip_prefix("export ").map(str::trim).unwrap_or(line);
        let Some((key, raw_value)) = stripped.split_once('=') else {
            continue;
        };
        if key.trim() != target_key {
            continue;
        }
        let val = unquote_dotenv_api_key(raw_value.trim());
        if !val.is_empty() {
            return Some(val);
        }
    }
    None
}

fn unquote_dotenv_api_key(raw: &str) -> String {
    if raw.len() >= 2 && raw.starts_with('\'') && raw.ends_with('\'') {
        // Single-quoted dotenv values are literal (never unescape `$`).
        return raw[1..raw.len() - 1].trim().to_owned();
    }
    if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
        return normalize_api_key_value(&raw[1..raw.len() - 1]);
    }
    let without_comment = raw.split(" #").next().unwrap_or(raw);
    normalize_api_key_value(without_comment)
}

fn normalize_api_key_value(raw: &str) -> String {
    raw.trim().replace(r"\$", "$")
}

fn candidate_dotenv_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let mut push_ancestors = |start: &Path| {
        let mut cursor = Some(start);
        for _ in 0..5 {
            let Some(dir) = cursor else {
                break;
            };
            let env_file = dir.join(".env");
            if env_file.is_file() && !paths.contains(&env_file) {
                paths.push(env_file);
            }
            cursor = dir.parent();
        }
    };

    if let Ok(cwd) = std::env::current_dir() {
        push_ancestors(&cwd);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        push_ancestors(exe_dir);
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vite_and_ore_curseforge_dotenv_keys_preserving_bcrypt_dollars() {
        let sample = r#"
# CurseForge keys
VITE_CURSEFORGE_API_KEY='$2a$10$abcDEF1234567890./xyz'
ORE_CURSEFORGE_API_KEY="\$2a\$10\$escapedKey123"
CURSEFORGE_API_KEY=$2a$10$unquotedKey456 # inline comment
EMPTY_KEY=""
"#;
        assert_eq!(
            parse_dotenv_api_key(sample, "VITE_CURSEFORGE_API_KEY").as_deref(),
            Some("$2a$10$abcDEF1234567890./xyz")
        );
        assert_eq!(
            parse_dotenv_api_key(sample, "ORE_CURSEFORGE_API_KEY").as_deref(),
            Some("$2a$10$escapedKey123")
        );
        assert_eq!(
            parse_dotenv_api_key(sample, "CURSEFORGE_API_KEY").as_deref(),
            Some("$2a$10$unquotedKey456")
        );
        assert_eq!(parse_dotenv_api_key(sample, "EMPTY_KEY"), None);
    }
}
