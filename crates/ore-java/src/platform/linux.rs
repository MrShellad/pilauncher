//! Linux / SteamOS Java installation discovery (`/usr/lib/jvm`, SDKMAN, `.jdks`).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(crate) fn collect_candidates(out: &mut HashSet<PathBuf>) {
    for root in [
        "/usr/lib/jvm",
        "/usr/lib64/jvm",
        "/usr/java",
        "/opt/jdk",
        "/opt/jdks",
        "/app/jre",
    ] {
        let path = Path::new(root);
        out.insert(path.join("bin"));
        out.insert(path.join("jre").join("bin"));
        let Ok(entries) = std::fs::read_dir(path) else {
            continue;
        };
        for entry in entries.flatten() {
            let child = entry.path();
            if child.is_dir() {
                out.insert(child.join("bin"));
                out.insert(child.join("jre").join("bin"));
            }
        }
    }

    if let Ok(home) = std::env::var("HOME") {
        let home_dir = PathBuf::from(home);
        for sub in [".sdkman/candidates/java", ".jdks", ".gradle/jdks"] {
            let dir = home_dir.join(sub);
            let Ok(entries) = std::fs::read_dir(dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let child = entry.path();
                if child.is_dir() {
                    out.insert(child.join("bin"));
                }
            }
        }
    }
}
