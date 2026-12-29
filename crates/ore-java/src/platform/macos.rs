//! macOS Java installation discovery (`/Library/Java/JavaVirtualMachines`, Homebrew, SDKMAN).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(crate) fn collect_candidates(out: &mut HashSet<PathBuf>) {
    collect_jvm_bundles(Path::new("/Library/Java/JavaVirtualMachines"), out);

    if let Ok(home) = std::env::var("HOME") {
        let home_dir = PathBuf::from(home);
        collect_jvm_bundles(&home_dir.join("Library/Java/JavaVirtualMachines"), out);
        collect_child_bins(&home_dir.join(".sdkman/candidates/java"), out);
        collect_child_bins(&home_dir.join(".jdks"), out);
    }

    for brew_root in ["/opt/homebrew/opt", "/usr/local/opt"] {
        let Ok(entries) = std::fs::read_dir(brew_root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            if name.starts_with("openjdk") {
                out.insert(path.join("bin"));
                out.insert(path.join("libexec/openjdk.jdk/Contents/Home/bin"));
            }
        }
    }
}

fn collect_jvm_bundles(dir: &Path, out: &mut HashSet<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.insert(path.join("Contents/Home/bin"));
            out.insert(path.join("bin"));
        }
    }
}

fn collect_child_bins(dir: &Path, out: &mut HashSet<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.insert(path.join("bin"));
            out.insert(path.join("Contents/Home/bin"));
        }
    }
}
