//! Pure security blacklist and whitelist filters shared by external launcher import
//! and instance modpack export (**L2 pure core**, zero IO).

use std::path::Path;

use ore_domain::ExternalCopyOptions;

/// Top-level directories always excluded from import & export (rebuilt by OreLauncher shared pools or ephemeral caches).
const BLACKLISTED_TOP_DIRS: &[&str] = &[
    "libraries",
    "assets",
    "versions",
    "natives",
    "runtime",
    "logs",
    "crash-reports",
    "webcache",
    "cache",
    "pcl",
    ".fabric",
    ".mixin.out",
    ".connector",
    "orelauncher",
];

/// Credential, token, session, and lock filenames strictly forbidden from ever being imported or exported.
const BLACKLISTED_FILE_PATTERNS: &[&str] = &[
    "accounts.json",
    "launcher_accounts.json",
    "launcher_accounts_microsoft_store.json",
    "launcher_msa_credentials.bin",
    "launcher_msa_credentials_microsoft_store.bin",
    "launcher_profiles.json",
    "launcher_settings.json",
    "usercache.json",
    "usernamecache.json",
    "authlib-injector.json",
    "oauth_tokens.json",
    "realms_persistence.json",
    "hmcl.json",
    "hmclversion.cfg",
    "instance.cfg",
    "mmc-pack.json",
    "minecraftinstance.json",
    "modrinth.index.json",
    "pipack.index.json",
    "profile.json",
];

/// Sensitive file extensions strictly forbidden from transfer.
const BLACKLISTED_EXTENSIONS: &[&str] =
    &["token", "key", "pem", "p12", "pfx", "lock", "lck", "part"];

/// Top-level user content directories allowed by default when migrating from an external launcher.
const IMPORT_WHITELIST_DIRS: &[&str] = &[
    "mods",
    "config",
    "defaultconfigs",
    "kubejs",
    "scripts",
    "saves",
    "resourcepacks",
    "shaderpacks",
    "datapacks",
    "screenshots",
    "schematics",
    "journeymap",
    "xaero",
    "local",
    "patchouli_books",
    "openloader",
    "global_packs",
];

/// Top-level user config files allowed when migrating from an external launcher.
const IMPORT_WHITELIST_FILES: &[&str] = &[
    "options.txt",
    "optionsof.txt",
    "optionsshaders.txt",
    "servers.dat",
    "servers.dat_old",
    "hotbar.nbt",
    "command_history.txt",
];

/// Top-level directories checked by default in the Export file selector (privacy-first: excludes `saves/` & `screenshots/`).
const EXPORT_DEFAULT_SELECTED_DIRS: &[&str] = &[
    "mods",
    "config",
    "defaultconfigs",
    "kubejs",
    "scripts",
    "resourcepacks",
    "shaderpacks",
    "datapacks",
    "patchouli_books",
    "openloader",
    "global_packs",
];

/// Top-level files checked by default in the Export file selector.
const EXPORT_DEFAULT_SELECTED_FILES: &[&str] =
    &["options.txt", "optionsof.txt", "optionsshaders.txt"];

/// Returns `true` if `rel_path` matches any credential, lock, cache, or runtime blacklist rule.
///
/// Blacklisted paths are **never** imported from third-party launchers and **never** exported into archives.
pub fn is_blacklisted_relative_path(rel_path: &Path) -> bool {
    let mut components = rel_path.components();
    let Some(first_comp) = components.next() else {
        return true;
    };
    let first_lower = first_comp
        .as_os_str()
        .to_string_lossy()
        .to_ascii_lowercase();
    if BLACKLISTED_TOP_DIRS.contains(&first_lower.as_str()) {
        return true;
    }

    // Reject hidden dotfiles/dotfolders (e.g., .git, .DS_Store, .part) and nested token/credential files.
    for comp in rel_path.components() {
        let seg = comp.as_os_str().to_string_lossy();
        let lower = seg.to_ascii_lowercase();
        if lower.starts_with('.') && lower != ".minecraft" {
            return true;
        }
        if lower.contains("authlib") || lower.contains("credentials") || lower.contains("secret") {
            return true;
        }
        if BLACKLISTED_FILE_PATTERNS.contains(&lower.as_str()) {
            return true;
        }
    }

    if let Some(file_name) = rel_path.file_name().and_then(|n| n.to_str()) {
        let lower = file_name.to_ascii_lowercase();
        if lower.starts_with("launcher_accounts")
            || lower.starts_with("launcher_msa")
            || lower.contains(".part.")
        {
            return true;
        }
        if let Some(ext) = rel_path.extension().and_then(|e| e.to_str()) {
            let ext_lower = ext.to_ascii_lowercase();
            if BLACKLISTED_EXTENSIONS.contains(&ext_lower.as_str()) {
                return true;
            }
        }
    }

    false
}

/// Decides whether `rel_path` inside an external launcher's game directory should be copied.
pub fn should_copy_external_path(
    rel_path: &Path,
    is_version_isolated: bool,
    options: &ExternalCopyOptions,
) -> bool {
    if is_blacklisted_relative_path(rel_path) {
        return false;
    }
    let Some(first) = rel_path.components().next() else {
        return false;
    };
    let top = first.as_os_str().to_string_lossy().to_ascii_lowercase();
    let is_single_top_file = rel_path.components().count() == 1;

    if is_single_top_file {
        return IMPORT_WHITELIST_FILES.contains(&top.as_str());
    }

    if !IMPORT_WHITELIST_DIRS.contains(&top.as_str()) {
        return false;
    }

    if top == "saves" {
        return if is_version_isolated {
            options.include_saves
        } else {
            options.include_shared_saves
        };
    }

    if top == "mods" && !is_version_isolated {
        return options.include_shared_mods;
    }

    if top == "screenshots" {
        return options.include_screenshots;
    }

    true
}

/// Returns `true` if a top-level instance entry should be pre-checked in the Export tree UI.
pub fn is_default_export_selected(top_name: &str, is_dir: bool) -> bool {
    let lower = top_name.to_ascii_lowercase();
    if is_dir {
        EXPORT_DEFAULT_SELECTED_DIRS.contains(&lower.as_str())
    } else {
        EXPORT_DEFAULT_SELECTED_FILES.contains(&lower.as_str())
    }
}

/// Returns `true` if a top-level instance entry is eligible to appear in the Export file selector.
///
/// Note: `pipack/` is managed separately by the dedicated `.pipack` theme section so users never
/// accidentally duplicate theme assets into `overrides/pipack/`.
pub fn is_exportable_top_entry(top_name: &str) -> bool {
    let lower = top_name.to_ascii_lowercase();
    if lower == "pipack" {
        return false;
    }
    !is_blacklisted_relative_path(Path::new(top_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blacklist_blocks_credentials_tokens_and_runtime_caches() {
        assert!(is_blacklisted_relative_path(Path::new("accounts.json")));
        assert!(is_blacklisted_relative_path(Path::new(
            "launcher_accounts_microsoft_store.json"
        )));
        assert!(is_blacklisted_relative_path(Path::new(
            "config/secret.token"
        )));
        assert!(is_blacklisted_relative_path(Path::new("logs/latest.log")));
        assert!(is_blacklisted_relative_path(Path::new("libraries/foo.jar")));
        assert!(is_blacklisted_relative_path(Path::new("natives/lwjgl.dll")));
        assert!(is_blacklisted_relative_path(Path::new("usercache.json")));

        assert!(!is_blacklisted_relative_path(Path::new("mods/sodium.jar")));
        assert!(!is_blacklisted_relative_path(Path::new(
            "config/sodium-options.json"
        )));
        assert!(!is_blacklisted_relative_path(Path::new("options.txt")));
    }

    #[test]
    fn non_isolated_instances_protect_shared_mods_and_saves_by_default() {
        let defaults = ExternalCopyOptions::default();
        assert!(!should_copy_external_path(
            Path::new("mods/a.jar"),
            false,
            &defaults
        ));
        assert!(!should_copy_external_path(
            Path::new("saves/world1/level.dat"),
            false,
            &defaults
        ));
        assert!(should_copy_external_path(
            Path::new("options.txt"),
            false,
            &defaults
        ));

        assert!(should_copy_external_path(
            Path::new("mods/a.jar"),
            true,
            &defaults
        ));
        assert!(should_copy_external_path(
            Path::new("saves/world1/level.dat"),
            true,
            &defaults
        ));
    }

    #[test]
    fn export_defaults_exclude_private_saves_and_screenshots() {
        assert!(is_default_export_selected("mods", true));
        assert!(is_default_export_selected("config", true));
        assert!(is_default_export_selected("options.txt", false));
        assert!(!is_default_export_selected("saves", true));
        assert!(!is_default_export_selected("screenshots", true));
        assert!(!is_default_export_selected("servers.dat", false));
        assert!(!is_exportable_top_entry("pipack"));
        assert!(!is_exportable_top_entry("accounts.json"));
    }
}
