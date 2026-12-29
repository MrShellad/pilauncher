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
}
