//! Java runtime metadata and CPU architecture descriptors.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Target CPU architecture for runtime and native library matching.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CpuArch {
    /// 64-bit x86 (Windows/Linux/macOS Intel/Steam Deck).
    X86_64,
    /// 64-bit ARM (Apple Silicon, Windows ARM64, Linux ARM64, Android arm64-v8a).
    Aarch64,
    /// 32-bit x86.
    X86,
    /// 32-bit ARM.
    Arm,
}

impl CpuArch {
    /// Returns the CPU architecture of the current compiled binary.
    pub fn current() -> Self {
        match std::env::consts::ARCH {
            "aarch64" => Self::Aarch64,
            "x86" => Self::X86,
            "arm" => Self::Arm,
            _ => Self::X86_64,
        }
    }

    /// Stable lowercase identifier for persistence.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64",
            Self::Aarch64 => "aarch64",
            Self::X86 => "x86",
            Self::Arm => "arm",
        }
    }
}

/// Upstream distribution source for launcher-managed Java runtime downloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum JavaDownloadProvider {
    /// Eclipse Adoptium (Temurin) OpenJDK builds.
    #[default]
    Adoptium,
    /// Official Mojang launcher Java runtime manifest.
    Mojang,
    /// Azul Zulu OpenJDK builds.
    Zulu,
}

impl JavaDownloadProvider {
    /// Parses a provider identifier or UI label into a [`JavaDownloadProvider`].
    pub fn parse_str(raw: &str) -> Option<Self> {
        let normalized = raw.trim().to_ascii_lowercase();
        match normalized.as_str() {
            "adoptium" | "temurin" | "adoptium (temurin)" => Some(Self::Adoptium),
            "mojang" | "mojang official" | "mojang 官方" => Some(Self::Mojang),
            "zulu" | "azul" | "azul zulu" => Some(Self::Zulu),
            _ => None,
        }
    }

    /// Stable lowercase identifier used in directory layouts and settings.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Adoptium => "adoptium",
            Self::Mojang => "mojang",
            Self::Zulu => "zulu",
        }
    }

    /// Human-readable display label.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Adoptium => "Eclipse Adoptium",
            Self::Mojang => "Mojang Official",
            Self::Zulu => "Azul Zulu",
        }
    }
}

/// Discovered or launcher-managed Java runtime installation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JavaRuntime {
    /// Internal runtime record ID.
    pub id: Uuid,
    /// Absolute path to the `java` / `javaw.exe` executable.
    pub path: PathBuf,
    /// Parsed major Java version (e.g., `8`, `17`, `21`).
    pub major_version: u32,
    /// Full version string (e.g., `"21.0.5+11-LTS"`).
    pub full_version: String,
    /// Distribution vendor (e.g., `"Eclipse Adoptium"`, `"Mojang"`).
    pub vendor: String,
    /// Executable CPU architecture.
    pub arch: CpuArch,
    /// Whether this runtime was downloaded and managed by OreLauncher.
    pub is_managed: bool,
    /// Whether the executable passed its latest validation probe.
    pub is_valid: bool,
    /// Last verification timestamp (UTC).
    pub last_verified_at: DateTime<Utc>,
}
