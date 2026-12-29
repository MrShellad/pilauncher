//! Pure Java runtime selection and deterministic sorting rules.

use std::cmp::Ordering;

use ore_domain::{CpuArch, JavaRuntime};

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
pub fn runtime_major_order(actual_major: u32, expected_major: u32) -> Ordering {
    actual_major.cmp(&expected_major)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use chrono::Utc;
    use uuid::Uuid;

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
