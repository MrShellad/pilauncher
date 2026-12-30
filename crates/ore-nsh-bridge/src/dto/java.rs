//! Type-safe `JsObject` DTOs for `java`.

use nsh_core::prelude::*;
use ore_app_core::{JavaAutoMatchOutcome, JavaSlotTestOutcome};
use ore_domain::JavaRuntime;

use super::SettingsDto;

/// Discovered or launcher-managed Java runtime entry exposed to TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct JavaRuntimeDto {
    /// Internal runtime UUID.
    pub id: String,
    /// Absolute path to the `java` / `javaw.exe` binary.
    pub path: String,
    /// Parsed major Java version (`8`, `17`, `21`, `25`, ...).
    pub major_version: u32,
    /// Full version string (e.g. `"21.0.5+11-LTS"`).
    pub full_version: String,
    /// Distribution vendor (e.g. `"Eclipse Adoptium"`).
    pub vendor: String,
    /// CPU architecture (`"x86_64"`, `"aarch64"`, ...).
    pub arch: String,
    /// Whether this runtime was downloaded and managed by OreLauncher.
    pub is_managed: bool,
    /// Whether this runtime passed its latest validation check.
    pub is_valid: bool,
}

impl From<&JavaRuntime> for JavaRuntimeDto {
    fn from(value: &JavaRuntime) -> Self {
        Self {
            id: value.id.to_string(),
            path: value.path.display().to_string(),
            major_version: value.major_version,
            full_version: value.full_version.clone(),
            vendor: value.vendor.clone(),
            arch: value.arch.as_str().to_owned(),
            is_managed: value.is_managed,
            is_valid: value.is_valid,
        }
    }
}

/// Result of inspecting/testing a Java runtime slot from Settings.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct JavaTestResultDto {
    /// Probed runtime metadata.
    pub runtime: JavaRuntimeDto,
    /// Slot's expected Java major version.
    pub expected_major: u32,
    /// Whether the probed major version matches `expected_major`.
    pub major_matches: bool,
    /// Resolution source (`"explicit"`, `"bound"`, or `"auto"`).
    pub source: String,
}

impl From<&JavaSlotTestOutcome> for JavaTestResultDto {
    fn from(value: &JavaSlotTestOutcome) -> Self {
        Self {
            runtime: JavaRuntimeDto::from(&value.runtime),
            expected_major: value.expected_major,
            major_matches: value.major_matches,
            source: value.source.to_owned(),
        }
    }
}

/// Result of scanning and auto-matching Java runtimes to default major slots (`8`, `17`, `21`, `25`).
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct JavaAutoMatchResultDto {
    /// Freshly discovered and cached Java runtimes.
    pub runtimes: Vec<JavaRuntimeDto>,
    /// Updated settings snapshot with auto-matched per-major Java paths.
    pub settings: SettingsDto,
    /// Major version slots (`8`, `17`, `21`, `25`) that received a matched path.
    pub matched_majors: Vec<u32>,
}

impl From<&JavaAutoMatchOutcome> for JavaAutoMatchResultDto {
    fn from(value: &JavaAutoMatchOutcome) -> Self {
        Self {
            runtimes: value.runtimes.iter().map(JavaRuntimeDto::from).collect(),
            settings: SettingsDto::from(&value.settings),
            matched_majors: value.matched_majors.clone(),
        }
    }
}
