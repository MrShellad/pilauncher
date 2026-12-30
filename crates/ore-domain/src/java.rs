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
    /// Android bionic ARM64 OpenJDK builds (`PojavLauncherTeam/android-openjdk-build-multiarch`).
    AndroidOpenJdk,
}

impl JavaDownloadProvider {
    /// Parses a provider identifier or UI label into a [`JavaDownloadProvider`].
    pub fn parse_str(raw: &str) -> Option<Self> {
        let normalized = raw.trim().to_ascii_lowercase();
        match normalized.as_str() {
            "adoptium" | "temurin" | "adoptium (temurin)" => Some(Self::Adoptium),
            "mojang" | "mojang official" | "mojang 官方" => Some(Self::Mojang),
            "zulu" | "azul" | "azul zulu" => Some(Self::Zulu),
            "android_openjdk" | "android-openjdk" | "android openjdk" => Some(Self::AndroidOpenJdk),
            _ => None,
        }
    }

    /// Stable lowercase identifier used in directory layouts and settings.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Adoptium => "adoptium",
            Self::Mojang => "mojang",
            Self::Zulu => "zulu",
            Self::AndroidOpenJdk => "android_openjdk",
        }
    }

    /// Human-readable display label.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Adoptium => "Eclipse Adoptium",
            Self::Mojang => "Mojang Official",
            Self::Zulu => "Azul Zulu",
            Self::AndroidOpenJdk => "Android OpenJDK",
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

/// Selects the best valid runtime for `required_major` and `target_arch`.
///
/// Preference order:
/// 1. Valid runtime with exact `major_version == required_major` and `arch == target_arch`.
/// 2. Launcher-managed runtimes preferred slightly over unmanaged ones for predictable isolation.
/// 3. Newer `full_version` (lexicographical descending) as deterministic tie-breaker.
pub fn select_best_runtime(
    required_major: u32,
    target_arch: CpuArch,
    runtimes: &[JavaRuntime],
) -> Option<&JavaRuntime> {
    runtimes
        .iter()
        .filter(|rt| rt.is_valid && rt.major_version == required_major && rt.arch == target_arch)
        .max_by(|a, b| {
            a.is_managed
                .cmp(&b.is_managed)
                .then_with(|| a.full_version.cmp(&b.full_version))
        })
}

/// Deterministically sorts runtimes for UI display:
/// highest major version first, managed before system, newest version string, then path.
pub fn sort_runtimes(runtimes: &mut [JavaRuntime]) {
    runtimes.sort_by(|a, b| {
        b.major_version
            .cmp(&a.major_version)
            .then_with(|| b.is_managed.cmp(&a.is_managed))
            .then_with(|| b.full_version.cmp(&a.full_version))
            .then_with(|| a.path.cmp(&b.path))
    });
}

/// Compares whether a runtime's major version matches a slot's expected major version.
pub fn runtime_major_order(actual_major: u32, expected_major: u32) -> std::cmp::Ordering {
    actual_major.cmp(&expected_major)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_rt(
        major: u32,
        version: &str,
        arch: CpuArch,
        managed: bool,
        valid: bool,
    ) -> JavaRuntime {
        JavaRuntime {
            id: Uuid::new_v4(),
            path: PathBuf::from(format!("/jvm/{major}/{version}/bin/java")),
            major_version: major,
            full_version: version.to_owned(),
            vendor: "Eclipse Adoptium".to_owned(),
            arch,
            is_managed: managed,
            is_valid: valid,
            last_verified_at: Utc::now(),
        }
    }

    #[test]
    fn prefers_matching_arch_and_managed_runtime() -> Result<(), Box<dyn std::error::Error>> {
        let list = vec![
            fake_rt(21, "21.0.5+11", CpuArch::Aarch64, true, true),
            fake_rt(21, "21.0.4+7", CpuArch::X86_64, false, true),
            fake_rt(21, "21.0.5+11", CpuArch::X86_64, true, true),
            fake_rt(17, "17.0.13+11", CpuArch::X86_64, true, true),
        ];
        let picked =
            select_best_runtime(21, CpuArch::X86_64, &list).ok_or("expected matching Java 21")?;
        assert_eq!(picked.full_version, "21.0.5+11");
        assert!(picked.is_managed);
        assert_eq!(picked.arch, CpuArch::X86_64);
        Ok(())
    }

    #[test]
    fn ignores_invalid_runtimes() {
        let list = vec![fake_rt(21, "21.0.5", CpuArch::X86_64, true, false)];
        assert!(select_best_runtime(21, CpuArch::X86_64, &list).is_none());
    }
}
