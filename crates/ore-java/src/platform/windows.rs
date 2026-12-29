//! Windows Java installation discovery (standard directories + HKLM registry query).
//!
//! # Attribution
//! Common Windows JDK/JRE search paths and registry hives are informed by
//! Modrinth App (`packages/app-lib/src/util/jre.rs`, GNU GPL v3.0-only).

use std::collections::HashSet;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub(crate) fn collect_candidates(out: &mut HashSet<PathBuf>) {
    let program_roots = [
        r"C:\Program Files\Java",
        r"C:\Program Files (x86)\Java",
        r"C:\Program Files\Eclipse Adoptium",
        r"C:\Program Files (x86)\Eclipse Adoptium",
        r"C:\Program Files\AdoptOpenJDK",
        r"C:\Program Files\Microsoft",
        r"C:\Program Files\Zulu",
        r"C:\Program Files\BellSoft",
        r"C:\Program Files\Amazon Corretto",
        r"C:\Program Files\Semeru",
        r"C:\Program Files\GraalVM",
    ];
    for root in program_roots {
        collect_child_bins(Path::new(root), out);
    }

    if let Ok(profile) = std::env::var("USERPROFILE") {
        let user_root = PathBuf::from(profile);
        collect_child_bins(&user_root.join(".jdks"), out);
        collect_child_bins(&user_root.join(".gradle").join("jdks"), out);
        collect_scoop_java(&user_root.join("scoop").join("apps"), out);
    }

    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let packages = PathBuf::from(local_app_data)
            .join("Packages")
            .join("Microsoft.4297127D64EC6_8wekyb3d8bbwe")
            .join("LocalCache")
            .join("Local")
            .join("runtime");
        super::collect_managed_candidates(&packages, out);
    }

    collect_registry_candidates(out);
}

fn collect_child_bins(dir: &Path, out: &mut HashSet<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.insert(path.join("bin"));
            out.insert(path.join("jre").join("bin"));
        }
    }
}

fn collect_scoop_java(apps_dir: &Path, out: &mut HashSet<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(apps_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if name.contains("jdk")
            || name.contains("jre")
            || name.contains("temurin")
            || name.contains("zulu")
        {
            out.insert(path.join("current").join("bin"));
        }
    }
}

fn collect_registry_candidates(out: &mut HashSet<PathBuf>) {
    let hives = [
        r"HKLM\SOFTWARE\JavaSoft\JDK",
        r"HKLM\SOFTWARE\JavaSoft\JRE",
        r"HKLM\SOFTWARE\JavaSoft\Java Development Kit",
        r"HKLM\SOFTWARE\JavaSoft\Java Runtime Environment",
        r"HKLM\SOFTWARE\Eclipse Adoptium\JDK",
        r"HKLM\SOFTWARE\Eclipse Adoptium\JRE",
        r"HKLM\SOFTWARE\Eclipse Foundation\JDK",
        r"HKLM\SOFTWARE\Microsoft\JDK",
        r"HKLM\SOFTWARE\Azul Systems\Zulu",
    ];
    for hive in hives {
        for flag in ["/reg:64", "/reg:32"] {
            let Ok(output) = Command::new("reg")
                .args(["query", hive, "/s", flag])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
            else {
                continue;
            };
            if !output.status.success() {
                continue;
            }
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                let trimmed = line.trim();
                if !(trimmed.starts_with("JavaHome")
                    || trimmed.starts_with("InstallationPath")
                    || trimmed.starts_with("Path"))
                {
                    continue;
                }
                if let Some((_, rhs)) = trimmed.split_once("REG_SZ") {
                    let path_str = rhs.trim();
                    if !path_str.is_empty() {
                        out.insert(PathBuf::from(path_str).join("bin"));
                    }
                }
            }
        }
    }
}
