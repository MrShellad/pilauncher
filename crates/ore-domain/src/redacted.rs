//! Redacted wrapper preventing sensitive secrets from leaking into logs or
//! diagnostic output.

use std::fmt;

/// Placeholder printed whenever a [`Redacted`] value is formatted.
pub const REDACTED_PLACEHOLDER: &str = "***REDACTED***";

/// Wraps a sensitive value (such as an OAuth refresh token or Minecraft access
/// token) so that [`fmt::Debug`] and [`fmt::Display`] never emit the raw value.
#[derive(Clone, PartialEq, Eq)]
pub struct Redacted<T>(T);

impl<T> Redacted<T> {
    /// Creates a new redacted wrapper around `value`.
    pub fn new(value: T) -> Self {
        Self(value)
    }

    /// Explicitly exposes the inner secret value for authorized protocol use.
    pub fn expose(&self) -> &T {
        &self.0
    }

    /// Consumes the wrapper and returns the inner secret value.
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T> fmt::Debug for Redacted<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED_PLACEHOLDER)
    }
}

impl<T> fmt::Display for Redacted<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED_PLACEHOLDER)
    }
}

impl From<String> for Redacted<String> {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl From<&str> for Redacted<String> {
    fn from(value: &str) -> Self {
        Self::new(value.to_owned())
    }
}

/// Redacts common Minecraft / Microsoft OAuth secrets from free-form text:
/// - CLI `--accessToken <token>` values
/// - HTTP `Bearer <token>` headers
/// - JSON `"access_token"`, `"refresh_token"`, `"Token"` string fields
pub fn redact_sensitive_text(input: &str) -> String {
    let step1 = redact_following_token(input, "--accessToken");
    let step2 = redact_following_token(&step1, "Bearer");
    let step3 = redact_json_field(&step2, "access_token");
    let step4 = redact_json_field(&step3, "refresh_token");
    redact_json_field(&step4, "Token")
}

fn redact_following_token(input: &str, marker: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(idx) = rest.find(marker) {
        let after_marker = idx + marker.len();
        out.push_str(&rest[..after_marker]);
        let tail = &rest[after_marker..];

        let ws_len = tail.bytes().take_while(u8::is_ascii_whitespace).count();
        if ws_len == 0 {
            rest = tail;
            continue;
        }
        out.push_str(&tail[..ws_len]);
        let value_part = &tail[ws_len..];
        let val_len = value_part
            .bytes()
            .take_while(|b| !b.is_ascii_whitespace() && *b != b'"' && *b != b'\'' && *b != b',')
            .count();

        if val_len > 0 {
            out.push_str(REDACTED_PLACEHOLDER);
            rest = &value_part[val_len..];
        } else {
            rest = value_part;
        }
    }
    out.push_str(rest);
    out
}

fn redact_json_field(input: &str, field_name: &str) -> String {
    let key_pattern = format!("\"{field_name}\"");
    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(idx) = rest.find(&key_pattern) {
        let after_key = idx + key_pattern.len();
        out.push_str(&rest[..after_key]);
        let mut tail = &rest[after_key..];

        let prefix_len = tail
            .bytes()
            .take_while(|b| b.is_ascii_whitespace() || *b == b':')
            .count();
        out.push_str(&tail[..prefix_len]);
        tail = &tail[prefix_len..];

        if let Some(after_quote) = tail.strip_prefix('"') {
            out.push('"');
            if let Some(end_quote) = after_quote.find('"') {
                out.push_str(REDACTED_PLACEHOLDER);
                out.push('"');
                rest = &after_quote[end_quote + 1..];
                continue;
            }
        }
        rest = tail;
    }

    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_and_display_never_expose_secret() {
        let secret = Redacted::from("eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.super-secret");
        let debug_str = format!("{secret:?}");
        let display_str = format!("{secret}");
        assert_eq!(debug_str, REDACTED_PLACEHOLDER);
        assert_eq!(display_str, REDACTED_PLACEHOLDER);
        assert!(!debug_str.contains("super-secret"));
        assert_eq!(
            secret.expose(),
            "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.super-secret"
        );
    }

    #[test]
    fn scrubs_cli_bearer_and_json_tokens() {
        let raw = concat!(
            "Launching java --username Steve --accessToken eyJ.secret.jwt --version 1.21.4\n",
            "Authorization: Bearer msa_live_999888\n",
            r#"{"access_token": "mc_tok_123", "refresh_token":"ref_tok_456", "Token": "xsts_789"}"#
        );

        let cleaned = redact_sensitive_text(raw);
        assert!(!cleaned.contains("eyJ.secret.jwt"));
        assert!(!cleaned.contains("msa_live_999888"));
        assert!(!cleaned.contains("mc_tok_123"));
        assert!(!cleaned.contains("ref_tok_456"));
        assert!(!cleaned.contains("xsts_789"));
        assert!(cleaned.contains("--username Steve"));
        assert!(cleaned.contains("--version 1.21.4"));
        assert!(cleaned.contains(REDACTED_PLACEHOLDER));
    }
}
