//! Runtime resolution of the Azure App Registration Client ID from environment
//! variables or a root `.env` file (without mutating global process env or logging secrets).

use std::path::{Path, PathBuf};

/// Candidate environment keys accepted for the launcher's Azure App Registration Client ID.
const MSA_CLIENT_ID_KEYS: [&str; 2] = ["ORE_MSA_CLIENT_ID", "MICROSOFT_CLIENT_ID"];

/// Resolves the configured Microsoft Azure App Client ID using strict priority order:
/// 1. Runtime environment variables (`ORE_MSA_CLIENT_ID`, `MICROSOFT_CLIENT_ID`).
/// 2. `.env` file located in the current working directory or ancestor directories of the
///    working directory / executable (supports running from workspace root, `target/debug/`,
///    or packaged desktop layouts).
/// 3. Compile-time `option_env!("ORE_MSA_CLIENT_ID")` / `option_env!("MICROSOFT_CLIENT_ID")`.
pub fn resolve_msa_client_id() -> Option<String> {
    for key in MSA_CLIENT_ID_KEYS {
        if let Ok(val) = std::env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        }
    }

    for candidate in candidate_dotenv_paths() {
        if let Ok(content) = std::fs::read_to_string(&candidate) {
            for key in MSA_CLIENT_ID_KEYS {
                if let Some(val) = parse_dotenv_key(&content, key) {
                    return Some(val);
                }
            }
        }
    }

    if let Some(val) = option_env!("ORE_MSA_CLIENT_ID")
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(val.to_owned());
    }
    if let Some(val) = option_env!("MICROSOFT_CLIENT_ID")
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(val.to_owned());
    }

    None
}

/// Pure `.env` parser extracting a single non-empty key value, ignoring comments and
/// stripping matching surrounding single/double quotes.
pub fn parse_dotenv_key(content: &str, target_key: &str) -> Option<String> {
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
        let val = unquote_dotenv_value(raw_value.trim());
        if !val.is_empty() {
            return Some(val);
        }
    }
    None
}

fn unquote_dotenv_value(raw: &str) -> String {
    if raw.len() >= 2
        && ((raw.starts_with('"') && raw.ends_with('"'))
            || (raw.starts_with('\'') && raw.ends_with('\'')))
    {
        return raw[1..raw.len() - 1].trim().to_owned();
    }
    // Strip inline `# comment` for unquoted values.
    let without_comment = raw.split(" #").next().unwrap_or(raw);
    without_comment.trim().to_owned()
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
    fn parses_quoted_and_unquoted_dotenv_keys() {
        let sample = r#"
# comment line
MICROSOFT_CLIENT_ID="11111111-2222-3333-4444-555555555555"
export ORE_MSA_CLIENT_ID='aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee'
OTHER_KEY=plain_value # trailing comment
EMPTY_KEY=""
"#;
        assert_eq!(
            parse_dotenv_key(sample, "MICROSOFT_CLIENT_ID").as_deref(),
            Some("11111111-2222-3333-4444-555555555555")
        );
        assert_eq!(
            parse_dotenv_key(sample, "ORE_MSA_CLIENT_ID").as_deref(),
            Some("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee")
        );
        assert_eq!(
            parse_dotenv_key(sample, "OTHER_KEY").as_deref(),
            Some("plain_value")
        );
        assert_eq!(parse_dotenv_key(sample, "EMPTY_KEY"), None);
        assert_eq!(parse_dotenv_key(sample, "MISSING"), None);
    }
}
