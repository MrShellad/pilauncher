//! Windows external launcher root discovery.

use std::path::PathBuf;

use ore_domain::ExternalLauncherKind;

use super::CandidateLauncherRoot;

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

pub(super) fn candidate_roots(kind: ExternalLauncherKind) -> Vec<CandidateLauncherRoot> {
    let mut out = Vec::new();
    let roaming = env_path("APPDATA");
    let local = env_path("LOCALAPPDATA");
    let profile = env_path("USERPROFILE");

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
            if let Some(ref app) = roaming {
                push(&mut out, "Prism Launcher", app.join("PrismLauncher"));
            }
            if let Some(ref loc) = local {
                push(
                    &mut out,
                    "Prism Launcher",
                    loc.join("Programs").join("PrismLauncher"),
                );
            }
        }
        ExternalLauncherKind::MultiMc => {
            if let Some(ref app) = roaming {
                push(&mut out, "MultiMC", app.join("MultiMC"));
            }
        }
        ExternalLauncherKind::ModrinthApp => {
            if let Some(ref app) = roaming {
                push(&mut out, "Modrinth App", app.join("ModrinthApp"));
                push(&mut out, "Modrinth App", app.join("com.modrinth.theseus"));
            }
        }
        ExternalLauncherKind::CurseForgeApp => {
            if let Some(ref home) = profile {
                push(
                    &mut out,
                    "CurseForge App",
                    home.join("curseforge").join("minecraft"),
                );
                push(
                    &mut out,
                    "CurseForge App",
                    home.join("Documents").join("curseforge").join("minecraft"),
                );
            }
        }
        // HMCL and PCL2 are portable (non-installed) launchers without a fixed directory;
        // users select their actual folder manually instead of guessing `%APPDATA%\.minecraft`.
        ExternalLauncherKind::Hmcl | ExternalLauncherKind::Pcl2 => {}
        ExternalLauncherKind::OfficialMinecraft => {
            if let Some(ref app) = roaming {
                push(&mut out, "Minecraft Launcher", app.join(".minecraft"));
            }
        }
        ExternalLauncherKind::AtLauncher => {
            if let Some(ref app) = roaming {
                push(&mut out, "ATLauncher", app.join("ATLauncher"));
            }
        }
        ExternalLauncherKind::GdLauncher => {
            if let Some(ref app) = roaming {
                push(&mut out, "GDLauncher", app.join("gdlauncher_next"));
                push(&mut out, "GDLauncher", app.join("gdlauncher_carbon"));
            }
        }
    }
    out
}
