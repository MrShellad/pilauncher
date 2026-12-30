//! Pure, `execve`-free Android OpenJDK JRE layout inspector and validator.
//!
//! Android 10+ enforces W^X / SELinux restrictions that prevent executing `bin/java`
//! directly from app-writable `filesDir`. Instead, OreLauncher validates downloaded
//! Android OpenJDK installations by checking the presence of `libjli.so` and `libjvm.so`
//! and parsing `<jre_home>/release` (or fallback `<jre_home>/version`) purely via file IO.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use chrono::Utc;
use ore_domain::{CpuArch, JavaError, JavaRuntime, OreError, OreResult};
use uuid::Uuid;

use crate::core::parser::{extract_major_version, parse_release_file};

/// Candidate relative locations of `libjli.so` across Android OpenJDK 8, 17, 21, and 25 layouts.
const LIBJLI_CANDIDATES: &[&str] = &[
    "lib/jli/libjli.so",
    "lib/libjli.so",
    "lib/aarch64/jli/libjli.so",
    "jre/lib/aarch64/jli/libjli.so",
    "jre/lib/aarch64/libjli.so",
    "lib/amd64/jli/libjli.so",
    "jre/lib/amd64/jli/libjli.so",
];

/// Candidate relative locations of `libjvm.so` across Android OpenJDK 8, 17, 21, and 25 layouts.
const LIBJVM_CANDIDATES: &[&str] = &[
    "lib/server/libjvm.so",
    "lib/aarch64/server/libjvm.so",
    "jre/lib/aarch64/server/libjvm.so",
    "lib/amd64/server/libjvm.so",
    "jre/lib/amd64/server/libjvm.so",
    "lib/client/libjvm.so",
    "lib/aarch64/client/libjvm.so",
    "jre/lib/aarch64/client/libjvm.so",
    "lib/amd64/client/libjvm.so",
];

/// Validated Android OpenJDK directory layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AndroidJreLayout {
    /// Root JRE home directory (parent of `release`, `lib/`, `bin/`).
    pub home_dir: PathBuf,
    /// Canonical launch path exposed in [`JavaRuntime::path`] (`<home>/bin/java` if present, else `<home>`).
    pub launch_path: PathBuf,
    /// Verified path to `libjli.so`.
    pub libjli_path: PathBuf,
    /// Verified path to `libjvm.so`.
    pub libjvm_path: PathBuf,
}

/// Resolves a candidate path (`<home>`, `<home>/bin`, or `<home>/bin/java`) into a validated
/// [`AndroidJreLayout`] containing both `libjli.so` and `libjvm.so`.
pub fn resolve_android_jre_layout(input: &Path) -> Option<AndroidJreLayout> {
    let home = infer_jre_home(input)?;
    let libjli_path = LIBJLI_CANDIDATES
        .iter()
        .map(|rel| home.join(rel))
        .find(|p| p.is_file())?;
    let libjvm_path = LIBJVM_CANDIDATES
        .iter()
        .map(|rel| home.join(rel))
        .find(|p| p.is_file())?;

    let bin_java = home.join("bin").join("java");
    let launch_path = if bin_java.is_file() {
        bin_java
    } else {
        home.clone()
    };

    Some(AndroidJreLayout {
        home_dir: home,
        launch_path,
        libjli_path,
        libjvm_path,
    })
}

/// Validates and parses an Android OpenJDK installation purely from `release` / `version`
/// metadata and required `.so` libraries without ever invoking `execve`.
pub fn inspect_android_jre_without_execve(
    input: &Path,
    is_managed: bool,
) -> OreResult<JavaRuntime> {
    let layout = resolve_android_jre_layout(input).ok_or_else(|| {
        OreError::Java(JavaError::InvalidBinary {
            path: input.to_path_buf(),
            reason: "Android JRE directory is missing required libjli.so or libjvm.so".to_owned(),
        })
    })?;

    let release_path = layout.home_dir.join("release");
    let parsed = if release_path.is_file() {
        let content = std::fs::read_to_string(&release_path).map_err(|err| {
            OreError::Java(JavaError::InvalidBinary {
                path: release_path.clone(),
                reason: format!("failed to read Android JRE release file: {err}"),
            })
        })?;
        parse_release_file(&content)
    } else {
        read_minimal_version_file(&layout.home_dir)
    };

    let info = parsed.ok_or_else(|| {
        OreError::Java(JavaError::InvalidBinary {
            path: layout.home_dir.clone(),
            reason: "Android JRE directory is missing parseable `release` or `version` metadata"
                .to_owned(),
        })
    })?;

    let arch = if layout
        .libjvm_path
        .to_string_lossy()
        .to_ascii_lowercase()
        .contains("aarch64")
    {
        CpuArch::Aarch64
    } else {
        info.arch
    };

    let vendor = if info.vendor == "Unknown" {
        "Android OpenJDK".to_owned()
    } else {
        info.vendor
    };

    Ok(JavaRuntime {
        id: Uuid::new_v4(),
        path: layout.launch_path,
        major_version: info.major_version,
        full_version: info.full_version,
        vendor,
        arch,
        is_managed,
        is_valid: true,
        last_verified_at: Utc::now(),
    })
}

/// Recursively collects candidate Android JRE homes under `root` (max depth 5).
pub fn collect_android_jre_candidates(root: &Path, out: &mut HashSet<PathBuf>) {
    fn walk(dir: &Path, depth: usize, out: &mut HashSet<PathBuf>) {
        if depth > 5 {
            return;
        }
        if let Some(layout) = resolve_android_jre_layout(dir) {
            out.insert(layout.launch_path);
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                walk(&p, depth + 1, out);
            }
        }
    }

    if root.is_dir() {
        walk(root, 0, out);
    }
}

fn infer_jre_home(input: &Path) -> Option<PathBuf> {
    if input.is_dir() {
        if input
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("bin"))
        {
            return input.parent().map(Path::to_path_buf);
        }
        return Some(input.to_path_buf());
    }
    let parent = input.parent()?;
    if parent
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("bin"))
    {
        return parent.parent().map(Path::to_path_buf);
    }
    Some(parent.to_path_buf())
}

fn read_minimal_version_file(home: &Path) -> Option<crate::core::parser::ParsedJavaInfo> {
    let version_file = home.join("version");
    let raw = std::fs::read_to_string(version_file).ok()?;
    let trimmed = raw.trim();
    let major = extract_major_version(trimmed)?;
    Some(crate::core::parser::ParsedJavaInfo {
        major_version: major,
        full_version: trimmed.to_owned(),
        vendor: "Android OpenJDK".to_owned(),
        arch: CpuArch::Aarch64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_dummy(path: &Path, content: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, content)?;
        Ok(())
    }

    #[test]
    fn inspects_modern_openjdk21_and_legacy_openjdk8_android_layouts_without_execve()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = std::env::temp_dir().join(format!("ore-android-jre-{}", Uuid::new_v4()));

        // Modern Java 21 ARM64 layout (`lib/jli/libjli.so` + `lib/server/libjvm.so` + `release`)
        let jre21 = root.join("21").join("aarch64").join("android_openjdk");
        write_dummy(&jre21.join("lib/jli/libjli.so"), b"ELF")?;
        write_dummy(&jre21.join("lib/server/libjvm.so"), b"ELF")?;
        write_dummy(&jre21.join("bin/java"), b"ELF")?;
        write_dummy(
            &jre21.join("release"),
            br#"JAVA_VERSION="21.0.5"
JAVA_RUNTIME_VERSION="21.0.5+11-android"
IMPLEMENTOR="Android OpenJDK"
OS_ARCH="aarch64"
"#,
        )?;

        let rt21 = inspect_android_jre_without_execve(&jre21, true)?;
        assert_eq!(rt21.major_version, 21);
        assert_eq!(rt21.full_version, "21.0.5+11-android");
        assert_eq!(rt21.arch, CpuArch::Aarch64);
        assert_eq!(rt21.path, jre21.join("bin/java"));
        assert!(rt21.is_managed);

        // Legacy Java 8 ARM64 layout (`jre/lib/aarch64/jli/libjli.so` + `jre/lib/aarch64/server/libjvm.so`, no bin/java)
        let jre8 = root.join("8").join("aarch64").join("android_openjdk");
        write_dummy(&jre8.join("jre/lib/aarch64/jli/libjli.so"), b"ELF")?;
        write_dummy(&jre8.join("jre/lib/aarch64/server/libjvm.so"), b"ELF")?;
        write_dummy(&jre8.join("version"), b"1.8.0_432-android\n")?;

        let rt8 = inspect_android_jre_without_execve(&jre8, true)?;
        assert_eq!(rt8.major_version, 8);
        assert_eq!(rt8.full_version, "1.8.0_432-android");
        assert_eq!(rt8.arch, CpuArch::Aarch64);
        assert_eq!(rt8.path, jre8);

        // Discovery finds both JREs cleanly
        let mut found = HashSet::new();
        collect_android_jre_candidates(&root, &mut found);
        assert_eq!(found.len(), 2);
        assert!(found.contains(&jre21.join("bin/java")));
        assert!(found.contains(&jre8));

        // Incomplete JRE missing libjvm.so is rejected cleanly
        let broken = root.join("17").join("broken");
        write_dummy(&broken.join("lib/jli/libjli.so"), b"ELF")?;
        write_dummy(&broken.join("release"), br#"JAVA_VERSION="17.0.13""#)?;
        assert!(inspect_android_jre_without_execve(&broken, true).is_err());

        let _ = std::fs::remove_dir_all(&root);
        Ok(())
    }
}
