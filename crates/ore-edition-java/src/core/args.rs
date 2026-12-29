//! Pure, deterministic Minecraft: Java Edition JVM and game argument builder.
//!
//! # Attribution & License
//! Mojang placeholder substitution (`${natives_directory}`, `${classpath}`, `${auth_player_name}`,
//! `${assets_root}`, etc.), legacy `minecraftArguments` compatibility, and Log4j2 configuration
//! injection are informed by Modrinth App (`packages/app-lib/src/launcher/args.rs`,
//! https://github.com/modrinth/code), licensed under GNU GPL v3.0-only
//! (Copyright © Rinth, Inc. and contributors).
//!
//! # Modifications for OreLauncher
//! - Implemented as a zero-IO pure function over `ore_ports::VanillaLaunchMetadata`.
//! - Removed all Modrinth branding, IPC agents, and hardcoded client IDs.
//! - Added offline account (`user_type = "legacy"`) support, GC preset injection,
//!   Steam Deck / Linux `gamemoderun` + `mangohud` wrappers, Windows UNC stripping,
//!   and guaranteed `redacted_args` credential scrubbing.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ore_domain::{
    AccountSummary, AccountTokens, AuthProviderKind, JavaInstanceConfig, JavaSettings, OreError,
    OreResult,
};
use ore_ports::{JavaLaunchMetadata, LaunchCommandSpec};

/// Target OS family controlling classpath separator, macOS first-thread flag, and Linux wrappers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchTargetOs {
    /// Microsoft Windows (`;` classpath separator).
    Windows,
    /// Apple macOS (`:` classpath separator + `-XstartOnFirstThread`).
    MacOs,
    /// Desktop Linux / SteamOS (`:` classpath separator + optional `gamemoderun`/`mangohud`).
    Linux,
    /// Android target.
    Android,
}

impl LaunchTargetOs {
    /// Returns the compile-time host OS.
    pub const fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "android") {
            Self::Android
        } else {
            Self::Linux
        }
    }

    /// Returns the JVM `-cp` path separator (`";"` on Windows, `":"` on Unix).
    pub const fn classpath_separator(self) -> &'static str {
        match self {
            Self::Windows => ";",
            Self::MacOs | Self::Linux | Self::Android => ":",
        }
    }
}

/// Complete pure input required to build a [`LaunchCommandSpec`].
#[derive(Debug, Clone)]
pub struct JavaLaunchBuildInput<'a> {
    /// Resolved Java binary path (`javaw.exe` / `java`).
    pub java_binary: &'a Path,
    /// Isolated instance working directory (`instances/<slug>`).
    pub instance_dir: &'a Path,
    /// Pre-evaluated Mojang / Mod Loader launch metadata for the target profile.
    pub metadata: &'a JavaLaunchMetadata,
    /// Per-instance Java configuration overrides.
    pub instance_cfg: &'a JavaInstanceConfig,
    /// Global default Java settings.
    pub global_java: &'a JavaSettings,
    /// Active player account (Offline or Microsoft).
    pub account: &'a AccountSummary,
    /// Redacted runtime tokens (or offline placeholder).
    pub tokens: &'a AccountTokens,
    /// Target host OS.
    pub target_os: LaunchTargetOs,
    /// Launcher version string embedded into `${launcher_version}`.
    pub launcher_version: &'a str,
}

/// Pure function assembling the full Java launch command, environment, and guaranteed-redacted
/// log copy (`redacted_args`) without performing any filesystem or network IO.
pub fn build_launch_command(input: &JavaLaunchBuildInput<'_>) -> OreResult<LaunchCommandSpec> {
    if input.java_binary.as_os_str().is_empty() {
        return Err(OreError::Validation(
            "Java binary path cannot be empty".to_owned(),
        ));
    }

    let cp_sep = input.target_os.classpath_separator();
    let classpath = input
        .metadata
        .classpath_entries
        .iter()
        .map(|p| clean_path_string(p))
        .collect::<Vec<_>>()
        .join(cp_sep);

    let natives_dir = clean_path_string(&input.metadata.natives_dir);
    let libraries_dir = clean_path_string(&input.metadata.libraries_dir);
    let game_dir = clean_path_string(input.instance_dir);
    let assets_dir = clean_path_string(&input.metadata.assets_dir_for_launch);

    let effective_max_mb = input
        .instance_cfg
        .memory_max_mb
        .unwrap_or(input.global_java.default_memory_max_mb)
        .max(512);
    let effective_min_mb = input
        .instance_cfg
        .memory_min_mb
        .unwrap_or(input.global_java.default_memory_min_mb)
        .min(effective_max_mb);

    let effective_fullscreen = input
        .instance_cfg
        .fullscreen
        .unwrap_or(input.global_java.default_fullscreen);
    let effective_width = input
        .instance_cfg
        .window_width
        .or(input.global_java.default_window_width)
        .filter(|&w| w > 0);
    let effective_height = input
        .instance_cfg
        .window_height
        .or(input.global_java.default_window_height)
        .filter(|&h| h > 0);

    let mut jvm_args: Vec<String> = Vec::new();

    // 1. Memory allocation (`-Xms` / `-Xmx`) and GC preset flags.
    if effective_min_mb > 0 {
        jvm_args.push(format!("-Xms{effective_min_mb}M"));
    }
    jvm_args.push(format!("-Xmx{effective_max_mb}M"));
    for flag in input.global_java.default_gc_preset.jvm_flags() {
        jvm_args.push((*flag).to_owned());
    }

    // 2. Mojang JVM argument templates (or legacy fallback `-Djava.library.path` + `-cp`).
    if !input.metadata.jvm_arg_templates.is_empty() {
        for tpl in &input.metadata.jvm_arg_templates {
            let resolved = tpl
                .replace("${natives_directory}", &natives_dir)
                .replace("${library_directory}", &libraries_dir)
                .replace("${classpath_separator}", cp_sep)
                .replace("${launcher_name}", "OreLauncher")
                .replace("${launcher_version}", input.launcher_version)
                .replace("${version_name}", &input.metadata.version_id)
                .replace("${classpath}", &classpath);
            if !resolved.is_empty() {
                jvm_args.push(resolved);
            }
        }
    } else {
        jvm_args.push(format!("-Djava.library.path={natives_dir}"));
        jvm_args.push("-Dminecraft.launcher.brand=OreLauncher".to_owned());
        jvm_args.push(format!(
            "-Dminecraft.launcher.version={}",
            input.launcher_version
        ));
        jvm_args.push("-cp".to_owned());
        jvm_args.push(classpath.clone());
    }

    // Ensure macOS always passes `-XstartOnFirstThread` (required by GLFW/LWJGL on AppKit).
    if input.target_os == LaunchTargetOs::MacOs
        && !jvm_args.iter().any(|a| a == "-XstartOnFirstThread")
    {
        jvm_args.push("-XstartOnFirstThread".to_owned());
    }

    // Ensure classpath is present even if a custom manifest omitted `${classpath}`.
    if !jvm_args.iter().any(|a| a == "-cp" || a == "-classpath") {
        jvm_args.push("-cp".to_owned());
        jvm_args.push(classpath);
    }

    // 3. Log4j2 XML configuration (prevents Log4Shell on older MC & formats logs cleanly).
    if let Some(ref log4j_arg) = input.metadata.log4j_argument {
        jvm_args.push(strip_unc_in_arg(log4j_arg));
    }

    // 4. Global + per-instance custom JVM args.
    let custom_jvm_args = if !input.instance_cfg.extra_jvm_args.is_empty() {
        &input.instance_cfg.extra_jvm_args
    } else {
        &input.global_java.default_jvm_args
    };
    for arg in custom_jvm_args {
        let trimmed = arg.trim();
        if !trimmed.is_empty() {
            jvm_args.push(trimmed.to_owned());
        }
    }

    // 5. Game arguments with Mojang template substitution.
    let user_type = match input.account.provider {
        AuthProviderKind::Offline => "legacy",
        AuthProviderKind::Microsoft => "msa",
    };
    let access_token = match input.account.provider {
        AuthProviderKind::Offline => "0",
        AuthProviderKind::Microsoft => input.tokens.mc_access_token.expose().as_str(),
    };
    let mc_uuid_simple = input.account.mc_uuid.simple().to_string();
    let res_w = effective_width.unwrap_or(854).to_string();
    let res_h = effective_height.unwrap_or(480).to_string();

    let mut game_args: Vec<String> = Vec::new();
    for tpl in &input.metadata.game_arg_templates {
        let resolved = tpl
            .replace("${auth_player_name}", &input.account.username)
            .replace("${version_name}", &input.metadata.profile_id)
            .replace("${game_directory}", &game_dir)
            .replace("${assets_root}", &assets_dir)
            .replace("${game_assets}", &assets_dir)
            .replace("${assets_index_name}", &input.metadata.asset_index_id)
            .replace("${auth_uuid}", &mc_uuid_simple)
            .replace("${uuid}", &mc_uuid_simple)
            .replace("${auth_access_token}", access_token)
            .replace("${accessToken}", access_token)
            .replace("${auth_session}", access_token)
            .replace("${clientid}", "0")
            .replace("${auth_xuid}", "0")
            .replace("${user_type}", user_type)
            .replace("${user_properties}", "{}")
            .replace("${version_type}", &input.metadata.release_type)
            .replace("${resolution_width}", &res_w)
            .replace("${resolution_height}", &res_h);
        if !resolved.is_empty() {
            game_args.push(resolved);
        }
    }

    // Append custom resolution flags if user configured explicit dimensions and template didn't emit them.
    if let (Some(w), Some(h)) = (effective_width, effective_height) {
        if !game_args.iter().any(|a| a == "--width") {
            game_args.push("--width".to_owned());
            game_args.push(w.to_string());
        }
        if !game_args.iter().any(|a| a == "--height") {
            game_args.push("--height".to_owned());
            game_args.push(h.to_string());
        }
    }

    if effective_fullscreen && !game_args.iter().any(|a| a == "--fullscreen") {
        game_args.push("--fullscreen".to_owned());
    }

    for extra in &input.instance_cfg.extra_game_args {
        let trimmed = extra.trim();
        if !trimmed.is_empty() {
            game_args.push(trimmed.to_owned());
        }
    }

    // Combine JVM args + Main Class + Game args.
    let mut java_args = Vec::with_capacity(jvm_args.len() + 1 + game_args.len());
    java_args.extend(jvm_args);
    java_args.push(input.metadata.main_class.clone());
    java_args.extend(game_args);

    // 6. Optional command wrappers (explicit instance/global wrapper, Linux GameMode / MangoHud).
    let mut wrapper_tokens: Vec<String> = Vec::new();
    let explicit_wrapper = input
        .instance_cfg
        .wrapper_command
        .as_deref()
        .or(input.global_java.default_hooks.wrapper.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(wrapper) = explicit_wrapper {
        wrapper_tokens.extend(wrapper.split_whitespace().map(str::to_owned));
    } else if input.target_os == LaunchTargetOs::Linux {
        if input.global_java.enable_gamemode {
            wrapper_tokens.push("gamemoderun".to_owned());
        }
        if input.global_java.enable_mangohud {
            wrapper_tokens.push("mangohud".to_owned());
        }
    }

    let java_bin_clean = PathBuf::from(clean_path_string(input.java_binary));
    let (program, args) = if let Some((first, rest)) = wrapper_tokens.split_first() {
        let mut wrapped_args = Vec::with_capacity(rest.len() + 1 + java_args.len());
        wrapped_args.extend(rest.iter().cloned());
        wrapped_args.push(java_bin_clean.to_string_lossy().into_owned());
        wrapped_args.extend(java_args);
        (PathBuf::from(first), wrapped_args)
    } else {
        (java_bin_clean, java_args)
    };

    // 7. Merge global + per-instance environment variables.
    let mut env: BTreeMap<String, String> =
        input.global_java.default_env_vars.iter().cloned().collect();
    for (k, v) in &input.instance_cfg.env_vars {
        env.insert(k.clone(), v.clone());
    }

    let redacted_args = redact_launch_args(&args);

    Ok(LaunchCommandSpec {
        program,
        args,
        redacted_args,
        env,
        working_dir: PathBuf::from(game_dir),
    })
}

/// Pure function replacing sensitive token values in launch CLI arguments with `***REDACTED***`.
pub fn redact_launch_args(args: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(args.len());
    let mut mask_next = false;
    for arg in args {
        if mask_next {
            out.push("***REDACTED***".to_owned());
            mask_next = false;
            continue;
        }
        if matches!(
            arg.as_str(),
            "--accessToken" | "--access_token" | "--auth_session" | "--session"
        ) {
            out.push(arg.clone());
            mask_next = true;
        } else if let Some((flag, _)) = arg.split_once('=')
            && matches!(flag, "--accessToken" | "--access_token" | "--auth_session")
        {
            out.push(format!("{flag}=***REDACTED***"));
        } else {
            out.push(arg.clone());
        }
    }
    out
}

fn clean_path_string(path: &Path) -> String {
    let raw = path.to_string_lossy();
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        stripped.to_owned()
    } else {
        raw.into_owned()
    }
}

fn strip_unc_in_arg(arg: &str) -> String {
    arg.replace(r"\\?\", "")
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use ore_domain::{GcPreset, Redacted, offline_player_uuid};
    use uuid::Uuid;

    use super::*;

    fn sample_metadata() -> JavaLaunchMetadata {
        JavaLaunchMetadata {
            profile_id: "1.21.4".to_owned(),
            version_id: "1.21.4".to_owned(),
            loader_kind: ore_domain::ModLoaderKind::Vanilla,
            loader_version: None,
            release_type: "release".to_owned(),
            main_class: "net.minecraft.client.main.Main".to_owned(),
            required_java_major: 21,
            asset_index_id: "19".to_owned(),
            assets_dir_for_launch: PathBuf::from(r"\\?\H:\Ore\assets"),
            client_jar_path: PathBuf::from(r"H:\Ore\versions\1.21.4\1.21.4.jar"),
            classpath_entries: vec![
                PathBuf::from(r"H:\Ore\libraries\org\lwjgl\lwjgl\3.3.3\lwjgl-3.3.3.jar"),
                PathBuf::from(r"H:\Ore\versions\1.21.4\1.21.4.jar"),
            ],
            natives_dir: PathBuf::from(r"H:\Ore\instances\vanilla\natives"),
            libraries_dir: PathBuf::from(r"H:\Ore\libraries"),
            log4j_argument: Some(
                r"-Dlog4j.configurationFile=\\?\H:\Ore\assets\log_configs\client-1.12.xml"
                    .to_owned(),
            ),
            jvm_arg_templates: vec![
                "-Djava.library.path=${natives_directory}".to_owned(),
                "-Dminecraft.launcher.brand=${launcher_name}".to_owned(),
                "-cp".to_owned(),
                "${classpath}".to_owned(),
            ],
            game_arg_templates: vec![
                "--username".to_owned(),
                "${auth_player_name}".to_owned(),
                "--version".to_owned(),
                "${version_name}".to_owned(),
                "--gameDir".to_owned(),
                "${game_directory}".to_owned(),
                "--assetsDir".to_owned(),
                "${assets_root}".to_owned(),
                "--assetIndex".to_owned(),
                "${assets_index_name}".to_owned(),
                "--uuid".to_owned(),
                "${auth_uuid}".to_owned(),
                "--accessToken".to_owned(),
                "${auth_access_token}".to_owned(),
                "--userType".to_owned(),
                "${user_type}".to_owned(),
            ],
        }
    }

    #[test]
    fn builds_offline_windows_launch_command_and_redacts_tokens()
    -> Result<(), Box<dyn std::error::Error>> {
        let meta = sample_metadata();
        let now = Utc::now();
        let account = AccountSummary {
            id: Uuid::new_v4(),
            provider: AuthProviderKind::Offline,
            mc_uuid: offline_player_uuid("Steve"),
            username: "Steve".to_owned(),
            avatar_url: None,
            is_active: true,
            token_expires_at: now,
            created_at: now,
            updated_at: now,
        };
        let global_java = JavaSettings {
            default_memory_min_mb: 1024,
            default_memory_max_mb: 4096,
            default_gc_preset: GcPreset::G1gc,
            ..JavaSettings::default()
        };
        let inst_cfg = JavaInstanceConfig {
            window_width: Some(1280),
            window_height: Some(800),
            fullscreen: Some(true),
            ..JavaInstanceConfig::default()
        };

        let spec = build_launch_command(&JavaLaunchBuildInput {
            java_binary: Path::new(r"\\?\C:\Java21\bin\javaw.exe"),
            instance_dir: Path::new(r"H:\Ore\instances\vanilla"),
            metadata: &meta,
            instance_cfg: &inst_cfg,
            global_java: &global_java,
            account: &account,
            tokens: &AccountTokens::offline_placeholder(),
            target_os: LaunchTargetOs::Windows,
            launcher_version: "0.1.0-alpha.1",
        })?;

        assert_eq!(spec.program, PathBuf::from(r"C:\Java21\bin\javaw.exe"));
        assert!(spec.args.contains(&"-Xms1024M".to_owned()));
        assert!(spec.args.contains(&"-Xmx4096M".to_owned()));
        assert!(spec.args.contains(&"-XX:+UseG1GC".to_owned()));
        assert!(spec.args.contains(
            &r"-Dlog4j.configurationFile=H:\Ore\assets\log_configs\client-1.12.xml".to_owned()
        ));
        assert!(spec.args.contains(&"Steve".to_owned()));
        assert!(spec.args.contains(&"legacy".to_owned()));
        assert!(spec.args.contains(&"--fullscreen".to_owned()));
        assert!(spec.args.contains(&"--width".to_owned()));
        assert!(spec.args.contains(&"1280".to_owned()));

        // Verify classpath uses `;` on Windows.
        let cp_idx = spec
            .args
            .iter()
            .position(|a| a == "-cp")
            .ok_or("missing -cp")?;
        assert!(spec.args[cp_idx + 1].contains(';'));

        // Verify accessToken is redacted in redacted_args.
        let tok_idx = spec
            .redacted_args
            .iter()
            .position(|a| a == "--accessToken")
            .ok_or("missing --accessToken")?;
        assert_eq!(spec.redacted_args[tok_idx + 1], "***REDACTED***");
        Ok(())
    }

    #[test]
    fn builds_macos_first_thread_and_linux_gamemode_wrapper_and_redacts_msa_token()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut meta = sample_metadata();
        meta.jvm_arg_templates.clear(); // legacy fallback path
        let now = Utc::now();
        let account = AccountSummary {
            id: Uuid::new_v4(),
            provider: AuthProviderKind::Microsoft,
            mc_uuid: Uuid::new_v4(),
            username: "Alex".to_owned(),
            avatar_url: None,
            is_active: true,
            token_expires_at: now,
            created_at: now,
            updated_at: now,
        };
        let tokens = AccountTokens {
            msa_refresh_token: Redacted::new("refresh_secret".to_owned()),
            mc_access_token: Redacted::new("eyJhbGciOiJSUzI1NiJ9.SECRET_JWT".to_owned()),
            expires_at: now,
        };
        let global_java = JavaSettings {
            enable_gamemode: true,
            enable_mangohud: true,
            ..JavaSettings::default()
        };

        let mac_spec = build_launch_command(&JavaLaunchBuildInput {
            java_binary: Path::new("/opt/jdk21/bin/java"),
            instance_dir: Path::new("/tmp/inst"),
            metadata: &meta,
            instance_cfg: &JavaInstanceConfig::default(),
            global_java: &JavaSettings::default(),
            account: &account,
            tokens: &tokens,
            target_os: LaunchTargetOs::MacOs,
            launcher_version: "0.1.0",
        })?;
        assert!(mac_spec.args.contains(&"-XstartOnFirstThread".to_owned()));
        assert!(
            !mac_spec
                .redacted_args
                .iter()
                .any(|a| a.contains("SECRET_JWT"))
        );

        let linux_spec = build_launch_command(&JavaLaunchBuildInput {
            java_binary: Path::new("/usr/bin/java"),
            instance_dir: Path::new("/home/deck/inst"),
            metadata: &meta,
            instance_cfg: &JavaInstanceConfig::default(),
            global_java: &global_java,
            account: &account,
            tokens: &tokens,
            target_os: LaunchTargetOs::Linux,
            launcher_version: "0.1.0",
        })?;
        assert_eq!(linux_spec.program, PathBuf::from("gamemoderun"));
        assert_eq!(linux_spec.args[0], "mangohud");
        assert_eq!(linux_spec.args[1], "/usr/bin/java");
        Ok(())
    }
}
