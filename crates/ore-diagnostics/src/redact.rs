//! Pure-function text scrubber guaranteeing secrets never appear in logs or diagnostic dumps.

use ore_domain::redacted::REDACTED_PLACEHOLDER;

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
