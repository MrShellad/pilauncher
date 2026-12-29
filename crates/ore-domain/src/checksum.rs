//! Multi-algorithm cryptographic checksum models for verified resource downloads.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Supported cryptographic hash algorithms across Minecraft, Java runtimes,
/// mod loaders, and mod distribution platforms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HashAlgorithm {
    /// SHA-1 (Mojang manifests/assets, Forge/Fabric Maven, Modrinth secondary).
    Sha1,
    /// SHA-256 (Eclipse Adoptium, Azul Zulu, NeoForge, GitHub Releases).
    Sha256,
    /// SHA-512 (Modrinth primary content integrity digest).
    Sha512,
}

impl HashAlgorithm {
    /// Returns the canonical lowercase identifier for logging and diagnostics.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sha1 => "sha1",
            Self::Sha256 => "sha256",
            Self::Sha512 => "sha512",
        }
    }

    /// Returns the expected lowercase hexadecimal digest length in characters.
    pub const fn hex_len(self) -> usize {
        match self {
            Self::Sha1 => 40,
            Self::Sha256 => 64,
            Self::Sha512 => 128,
        }
    }
}

impl fmt::Display for HashAlgorithm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Expected cryptographic digest attached to a downloadable artifact.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Checksum {
    /// Digest algorithm.
    pub algorithm: HashAlgorithm,
    /// Normalized lowercase hexadecimal digest string.
    pub hex: String,
}

impl Checksum {
    /// Creates a new [`Checksum`] with normalized lowercase hex text.
    pub fn new(algorithm: HashAlgorithm, hex: impl Into<String>) -> Self {
        Self {
            algorithm,
            hex: hex.into().trim().to_ascii_lowercase(),
        }
    }

    /// Convenience constructor for a SHA-1 digest.
    pub fn sha1(hex: impl Into<String>) -> Self {
        Self::new(HashAlgorithm::Sha1, hex)
    }

    /// Convenience constructor for a SHA-256 digest.
    pub fn sha256(hex: impl Into<String>) -> Self {
        Self::new(HashAlgorithm::Sha256, hex)
    }

    /// Convenience constructor for a SHA-512 digest.
    pub fn sha512(hex: impl Into<String>) -> Self {
        Self::new(HashAlgorithm::Sha512, hex)
    }

    /// Returns `true` when `observed_hex` matches this digest (ASCII case-insensitive).
    pub fn matches_hex(&self, observed_hex: &str) -> bool {
        self.hex.eq_ignore_ascii_case(observed_hex.trim())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_normalizes_and_matches_case_insensitively() {
        let sum = Checksum::sha256("  ABCDEF012345  ");
        assert_eq!(sum.algorithm, HashAlgorithm::Sha256);
        assert_eq!(sum.hex, "abcdef012345");
        assert!(sum.matches_hex("abcdef012345"));
        assert!(sum.matches_hex("ABCDEF012345"));
        assert!(!sum.matches_hex("000000"));
        assert_eq!(HashAlgorithm::Sha1.hex_len(), 40);
        assert_eq!(HashAlgorithm::Sha256.hex_len(), 64);
        assert_eq!(HashAlgorithm::Sha512.hex_len(), 128);
    }
}
