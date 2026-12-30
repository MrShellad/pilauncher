//! macOS external launcher root discovery.

use std::path::PathBuf;

use ore_domain::ExternalLauncherKind;

use super::CandidateLauncherRoot;

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

pub(super) fn candidate_roots(kind: ExternalLauncherKind) -> Vec<CandidateLauncherRoot> {
    let mut out = Vec::new();
    let home = home_dir();
    let app_support = home
        .as_ref()
        .map(|h| h.join("Library").join("Application Support"));

    let push = |out: &mut Vec<CandidateLauncherRoot>, label: &str, path: PathBuf| {
        if !out.iter().any(|c| c.root_path == path) {
            out.push(CandidateLauncherRoot {
                label: label.to_owned(),
                root_path: path,
                is_flatpak: false,
            });
        }
    };

    match kind {
        ExternalLauncherKind::PrismLauncher => {
            if let Some(ref sup) = app_support {
                push(&mut out, "Prism Launcher", sup.join("PrismLauncher"));
            }
        }
        ExternalLauncherKind::MultiMc => {
            push(
                &mut out,
                "MultiMC",
                PathBuf::from("/Applications/MultiMC.app/Data"),
            );
            if let Some(ref h) = home {
                push(&mut out, "MultiMC", h.join("Applications/MultiMC.app/Data"));
            }
        }
        ExternalLauncherKind::ModrinthApp => {
            if let Some(ref sup) = app_support {
                push(&mut out, "Modrinth App", sup.join("ModrinthApp"));
                push(&mut out, "Modrinth App", sup.join("com.modrinth.theseus"));
            }
        }
        ExternalLauncherKind::CurseForgeApp => {
            if let Some(ref h) = home {
                push(
                    &mut out,
                    "CurseForge App",
                    h.join("curseforge").join("minecraft"),
                );
                push(
                    &mut out,
                    "CurseForge App",
                    h.join("Documents").join("curseforge").join("minecraft"),
                );
            }
        }
        // HMCL and PCL2 are portable launchers without a fixed directory;
        // users select their actual folder manually.
        ExternalLauncherKind::Hmcl | ExternalLauncherKind::Pcl2 => {}
        ExternalLauncherKind::OfficialMinecraft => {
            if let Some(ref sup) = app_support {
                push(&mut out, "Minecraft Launcher", sup.join("minecraft"));
            }
        }
        ExternalLauncherKind::AtLauncher => {
            if let Some(ref sup) = app_support {
                push(&mut out, "ATLauncher", sup.join("ATLauncher"));
            }
        }
        ExternalLauncherKind::GdLauncher => {
            if let Some(ref sup) = app_support {
                push(&mut out, "GDLauncher", sup.join("gdlauncher_next"));
            }
        }
    }
    out
}
