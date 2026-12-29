//! Build script for `orelauncher-desktop`.
//!
//! 1. On Windows, compiles and links a Win32 `.res` resource containing the multi-resolution
//!    application icon (`assets/icon.ico` as resource ID `1`, used by Windows Explorer, taskbar,
//!    Alt+Tab, and `nsh-platform-windows`'s `LoadIconW(..., PCWSTR(1))`) plus `VERSIONINFO`.
//! 2. When built with `--features standalone`, compresses the pre-built release UI
//!    bundle (`embedded-nsh/bundle.js`) with DEFLATE into `OUT_DIR` so the runner
//!    compiles into a true single-file Windows executable with zero external files.

use std::error::Error;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use flate2::Compression;
use flate2::write::DeflateEncoder;

fn compress_bundle(src: &Path, dst: &Path) -> Result<(), Box<dyn Error>> {
    let mut input = File::open(src)?;
    let output = File::create(dst)?;
    let mut encoder = DeflateEncoder::new(output, Compression::best());
    io::copy(&mut input, &mut encoder)?;
    let mut finished = encoder.finish()?;
    finished.flush()?;
    Ok(())
}

fn find_windows_rc(target_arch: &str) -> Option<PathBuf> {
    if Command::new("rc.exe")
        .arg("/?")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok()
    {
        return Some(PathBuf::from("rc.exe"));
    }

    let sdk_arch = match target_arch {
        "aarch64" => "arm64",
        "x86" => "x86",
        _ => "x64",
    };

    if let (Ok(sdk_dir), Ok(sdk_ver)) = (
        std::env::var("WindowsSdkDir"),
        std::env::var("WindowsSDKVersion"),
    ) {
        let candidate = PathBuf::from(sdk_dir)
            .join("bin")
            .join(sdk_ver.trim_end_matches(['\\', '/']))
            .join(sdk_arch)
            .join("rc.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    for env_key in ["ProgramFiles(x86)", "ProgramFiles"] {
        let Ok(base) = std::env::var(env_key) else {
            continue;
        };
        let kits_bin = PathBuf::from(base)
            .join("Windows Kits")
            .join("10")
            .join("bin");
        let Ok(entries) = fs::read_dir(&kits_bin) else {
            continue;
        };
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        versions.reverse();
        for ver_dir in versions {
            let candidate = ver_dir.join(sdk_arch).join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        let fallback = kits_bin.join(sdk_arch).join("rc.exe");
        if fallback.is_file() {
            return Some(fallback);
        }
    }

    None
}

fn parse_numeric_version(raw: &str) -> (u16, u16, u16, u16) {
    let core = raw.split(['-', '+']).next().unwrap_or("0.1.0");
    let mut parts = core.split('.').map(|p| p.parse::<u16>().unwrap_or(0));
    let major = parts.next().unwrap_or(0);
    let minor = parts.next().unwrap_or(1);
    let patch = parts.next().unwrap_or(0);
    let build = parts.next().unwrap_or(0);
    (major, minor, patch, build)
}

fn escape_rc_string(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
}

fn embed_windows_icon_resource(manifest_dir: &Path, out_dir: &Path) -> Result<(), Box<dyn Error>> {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Ok(());
    }

    let icon_path = manifest_dir.join("assets").join("icon.ico");
    println!("cargo:rerun-if-changed={}", icon_path.display());

    if !icon_path.is_file() {
        return Err(format!("missing Windows application icon at {}", icon_path.display()).into());
    }

    let target_arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_else(|_| "x86_64".into());
    let rc_exe = find_windows_rc(&target_arch).ok_or_else(|| {
        "failed to locate Windows SDK `rc.exe` to embed application icon resource".to_owned()
    })?;

    let pkg_version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.1.0".into());
    let (v1, v2, v3, v4) = parse_numeric_version(&pkg_version);
    let escaped_icon = escape_rc_string(&icon_path);

    let rc_contents = format!(
        r#"#pragma code_page(65001)
1 ICON "{escaped_icon}"

1 VERSIONINFO
FILEVERSION {v1},{v2},{v3},{v4}
PRODUCTVERSION {v1},{v2},{v3},{v4}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "CompanyName", "OreLauncher"
            VALUE "FileDescription", "OreLauncher"
            VALUE "FileVersion", "{pkg_version}"
            VALUE "InternalName", "OreLauncher"
            VALUE "OriginalFilename", "OreLauncher.exe"
            VALUE "ProductName", "OreLauncher"
            VALUE "ProductVersion", "{pkg_version}"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#
    );

    let rc_path = out_dir.join("orelauncher.rc");
    let res_path = out_dir.join("orelauncher.res");
    fs::write(&rc_path, rc_contents)?;

    let output = Command::new(&rc_exe)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_path)
        .arg(&rc_path)
        .output()
        .map_err(|err| format!("failed to run {}: {err}", rc_exe.display()))?;

    if !output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "rc.exe failed with status {}: stdout={stdout} stderr={stderr}",
            output.status
        )
        .into());
    }

    println!("cargo:rustc-link-arg-bins={}", res_path.display());
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=build.rs");

    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);
    let out_dir = PathBuf::from(std::env::var("OUT_DIR")?);

    embed_windows_icon_resource(&manifest_dir, &out_dir)?;

    if std::env::var_os("CARGO_FEATURE_STANDALONE").is_none() {
        return Ok(());
    }

    let bundle_src = manifest_dir.join("embedded-nsh").join("bundle.js");
    println!("cargo:rerun-if-changed={}", bundle_src.display());

    if !bundle_src.is_file() {
        return Err(format!(
            "missing standalone UI bundle at {}; run `nsh build --release --out platforms/desktop-runner/embedded-nsh ui` first",
            bundle_src.display()
        )
        .into());
    }

    let bundle_dst = out_dir.join("bundle.js.deflate");
    let needs_rebuild = match (fs::metadata(&bundle_src), fs::metadata(&bundle_dst)) {
        (Ok(s), Ok(d)) if d.len() > 0 => match (s.modified(), d.modified()) {
            (Ok(st), Ok(dt)) => dt < st,
            _ => true,
        },
        _ => true,
    };

    if needs_rebuild {
        compress_bundle(&bundle_src, &bundle_dst)?;
    }

    Ok(())
}
