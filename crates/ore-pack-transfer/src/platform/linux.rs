//! Linux & SteamOS / Steam Deck (including Flatpak sandbox) external launcher discovery.

use std::path::PathBuf;

use ore_domain::ExternalLauncherKind;

use super::CandidateLauncherRoot;

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn xdg_data_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    home_dir().map(|h| h.join(".local").join("share"))
}

pub(super) fn candidate_roots(kind: ExternalLauncherKind) -> Vec<CandidateLauncherRoot> {
    let mut out = Vec::new();
    let home = home_dir();
    let data = xdg_data_dir();

    let push = |out: &mut Vec<CandidateLauncherRoot>, label: &str, path: PathBuf, flatpak: bool| {
        if !out.iter().any(|c| c.root_path == path) {
            out.push(CandidateLauncherRoot {
                label: label.to_owned(),
                root_path: path,
                is_flatpak: flatpak,
            });
        }
    };

    match kind {
        ExternalLauncherKind::PrismLauncher => {
            if let Some(ref h) = home {
                // Steam Deck / SteamOS primary install path (Discover Flatpak)
                push(
                    &mut out,
                    "Prism Launcher (Flatpak)",
                    h.join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher"),
                    true,
                );
            }
            if let Some(ref d) = data {
                push(&mut out, "Prism Launcher", d.join("PrismLauncher"), false);
            }
        }
        ExternalLauncherKind::MultiMc => {
            if let Some(ref d) = data {
                push(&mut out, "MultiMC", d.join("multimc"), false);
                push(&mut out, "MultiMC", d.join("MultiMC"), false);
            }
        }
        ExternalLauncherKind::ModrinthApp => {
            if let Some(ref h) = home {
                push(
                    &mut out,
                    "Modrinth App (Flatpak)",
                    h.join(".var/app/com.modrinth.ModrinthApp/data/ModrinthApp"),
                    true,
                );
            }
            if let Some(ref d) = data {
                push(&mut out, "Modrinth App", d.join("ModrinthApp"), false);
                push(
                    &mut out,
                    "Modrinth App",
                    d.join("com.modrinth.theseus"),
                    false,
                );
            }
        }
        ExternalLauncherKind::CurseForgeApp => {
            if let Some(ref h) = home {
                push(
                    &mut out,
                    "CurseForge App",
                    h.join("curseforge").join("minecraft"),
                    false,
                );
            }
        }
        // HMCL and PCL2 are portable launchers without a fixed directory;
        // users select their actual folder manually.
        ExternalLauncherKind::Hmcl | ExternalLauncherKind::Pcl2 => {}
        ExternalLauncherKind::OfficialMinecraft => {
            if let Some(ref h) = home {
                push(&mut out, "Minecraft Launcher", h.join(".minecraft"), false);
                push(
                    &mut out,
                    "Minecraft Launcher (Flatpak)",
                    h.join(".var/app/com.mojang.Minecraft/.minecraft"),
                    true,
                );
            }
        }
        ExternalLauncherKind::AtLauncher => {
            if let Some(ref h) = home {
                push(
                    &mut out,
                    "ATLauncher (Flatpak)",
                    h.join(".var/app/com.atlauncher.ATLauncher/data/ATLauncher"),
                    true,
                );
            }
            if let Some(ref d) = data {
                push(&mut out, "ATLauncher", d.join("ATLauncher"), false);
            }
        }
        ExternalLauncherKind::GdLauncher => {
            if let Some(ref d) = data {
                push(&mut out, "GDLauncher", d.join("gdlauncher_next"), false);
            }
        }
    }
    out
}
