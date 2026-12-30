//! Structured localization payload shared between Rust backend services and the NSH frontend.
//!
//! Rust crates remain dictionary-free: they emit canonical i18n keys, named parameters,
//! and clean English fallbacks, while `ui/locales/{zh-CN,en}.json` acts as the Single
//! Source of Truth for rendered copy.

use serde::{Deserialize, Serialize};

/// Structured localization payload carrying a dictionary key, named parameters,
/// and a human-readable English fallback for logs and headless diagnostics.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LocalizedText {
    /// Canonical translation key inside `ui/locales/*.json` (e.g., `"tasks.msg.cancelled"`).
    pub key: String,
    /// Ordered `(name, value)` interpolation parameters matching `%{name}` placeholders.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<(String, String)>,
    /// Human-readable English fallback used in logs, tests, or when a key is unmapped.
    #[serde(default)]
    pub fallback: String,
}

impl LocalizedText {
    /// Creates a new [`LocalizedText`] with a dictionary key and English fallback string.
    pub fn new(key: impl Into<String>, fallback: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            params: Vec::new(),
            fallback: fallback.into(),
        }
    }

    /// Appends a named interpolation parameter (accepting any [`ToString`] value).
    pub fn with_param(mut self, name: impl Into<String>, value: impl ToString) -> Self {
        self.params.push((name.into(), value.to_string()));
        self
    }

    /// Returns `true` when this payload carries a non-empty translation key.
    pub fn has_key(&self) -> bool {
        !self.key.trim().is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::LocalizedText;

    #[test]
    fn localized_text_builder_stores_key_params_and_fallback() {
        let loc = LocalizedText::new("tasks.title.deploy_instance", "Deploy Survival 1.21.4")
            .with_param("name", "Survival 1.21.4")
            .with_param("count", 3_u32);

        assert!(loc.has_key());
        assert_eq!(loc.key, "tasks.title.deploy_instance");
        assert_eq!(loc.fallback, "Deploy Survival 1.21.4");
        assert_eq!(loc.params.len(), 2);
        assert_eq!(
            loc.params[0],
            ("name".to_owned(), "Survival 1.21.4".to_owned())
        );
        assert_eq!(loc.params[1], ("count".to_owned(), "3".to_owned()));
        assert!(!LocalizedText::default().has_key());
    }
}
