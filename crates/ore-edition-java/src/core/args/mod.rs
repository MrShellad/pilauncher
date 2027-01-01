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
    ANDROID_RENDERER_GL4ES, ANDROID_RENDERER_MOBILEGLUES, AccountSummary, AccountTokens,
    AuthProviderKind, JavaInstanceConfig, JavaSettings, OreError, OreResult,
    ResolvedAndroidLaunchConfig,
};
use ore_ports::{JavaLaunchMetadata, LaunchCommandSpec};

/// Placeholder classpath token replaced by Android's `JreLauncher` with the version-matched Android LWJGL3 JAR classpath (`3.3.3` or `3.4.1`).
pub const ANDROID_LWJGL_BRIDGE_PLACEHOLDER: &str = "${ore_android_lwjgl_jar}";

/// Placeholder LWJGL native library directory resolved by Android's `JreLauncher` (`app_runtime/lwjgl/<ver>/natives/arm64`).
pub const ANDROID_LWJGL_NATIVES_DIR_PLACEHOLDER: &str = "${ore_android_lwjgl_natives_dir}";

/// Placeholder native library directory resolved by Android's `JreLauncher` (`nativeLibraryDir`).
pub const ANDROID_NATIVE_LIB_DIR_PLACEHOLDER: &str = "${ore_android_native_lib_dir}";

/// Placeholder OpenGL library name resolved dynamically by Android's `RendererRegistry` for external plugins.
pub const ANDROID_PLUGIN_RENDERER_LIB_PLACEHOLDER: &str = "${ore_android_renderer_lib}";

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
    let classpath =
        build_classpath_string(&input.metadata.classpath_entries, input.target_os, cp_sep);

    let natives_dir = if input.target_os == LaunchTargetOs::Android {
        ANDROID_NATIVE_LIB_DIR_PLACEHOLDER.to_owned()
    } else {
        clean_path_string(&input.metadata.natives_dir)
    };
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
                .replace("${launcher_name}", "PiLauncher")
                .replace("${launcher_version}", input.launcher_version)
                .replace("${version_name}", &input.metadata.version_id)
                .replace("${classpath}", &classpath);
            if resolved.is_empty() {
                continue;
            }
            if input.target_os == LaunchTargetOs::Android {
                if is_desktop_only_jvm_arg_for_android(&resolved) {
                    continue;
                }
                // MC 26.2+ emits an absolute `-Djava.library.path=...` pointing to desktop natives;
                // redirect it to Android's resolved native library directory placeholder.
                if resolved.starts_with("-Djava.library.path=") {
                    jvm_args.push(format!(
                        "-Djava.library.path={ANDROID_NATIVE_LIB_DIR_PLACEHOLDER}"
                    ));
                    continue;
                }
            }
            jvm_args.push(resolved);
        }
    } else {
        jvm_args.push(format!("-Djava.library.path={natives_dir}"));
        jvm_args.push("-Dminecraft.launcher.brand=PiLauncher".to_owned());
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

    let resolved_android = (input.target_os == LaunchTargetOs::Android).then(|| {
        ResolvedAndroidLaunchConfig::resolve(
            &input.global_java.android,
            input.instance_cfg.android_override.as_ref(),
        )
    });

    // Inject required Android OpenJDK / LWJGL3 / renderer JVM properties.
    if let Some(ref android_cfg) = resolved_android {
        inject_android_jvm_properties(&mut jvm_args, android_cfg);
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

    if effective_fullscreen
        && input.target_os != LaunchTargetOs::Android
        && !game_args.iter().any(|a| a == "--fullscreen")
    {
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

    // 6. Optional command wrappers (never applied on Android `:game` JNI host).
    let mut wrapper_tokens: Vec<String> = Vec::new();
    if input.target_os != LaunchTargetOs::Android {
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

    // 7. Merge Android standardized runtime env + global + per-instance environment variables.
    let mut env: BTreeMap<String, String> = BTreeMap::new();
    if let Some(ref android_cfg) = resolved_android {
        populate_android_env(&mut env, android_cfg, input.metadata);
    }
    for (k, v) in &input.global_java.default_env_vars {
        env.insert(k.clone(), v.clone());
    }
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

fn build_classpath_string(entries: &[PathBuf], target_os: LaunchTargetOs, cp_sep: &str) -> String {
    if target_os != LaunchTargetOs::Android {
        return entries
            .iter()
            .map(|p| clean_path_string(p))
            .collect::<Vec<_>>()
            .join(cp_sep);
    }

    let mut resolved = Vec::with_capacity(entries.len() + 1);
    resolved.push(ANDROID_LWJGL_BRIDGE_PLACEHOLDER.to_owned());
    for entry in entries {
        if is_desktop_lwjgl_entry_for_android(entry) {
            continue;
        }
        resolved.push(clean_path_string(entry));
    }
    resolved.join(cp_sep)
}

fn is_desktop_lwjgl_entry_for_android(path: &Path) -> bool {
    let lower = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !lower.contains("lwjgl") {
        return false;
    }
    if lower.contains("-natives-windows")
        || lower.contains("-natives-linux")
        || lower.contains("-natives-macos")
        || lower.contains("-natives-osx")
    {
        return true;
    }
    lower.starts_with("lwjgl-glfw-") && !lower.contains("classes")
}

fn is_desktop_only_jvm_arg_for_android(arg: &str) -> bool {
    arg == "-XstartOnFirstThread"
        || arg.starts_with("-XX:HeapDumpPath=MojangTricksIntelDriversForPerformance")
        || arg.starts_with("-Dos.name=Windows")
        || arg.starts_with("-Dos.version=")
        || arg.starts_with("-Dorg.lwjgl.librarypath=")
        || arg.starts_with("-Dorg.lwjgl.system.SharedLibraryExtractPath")
        || arg.starts_with("-Dorg.lwjgl.glfw.libname=")
        || arg.starts_with("-Dorg.lwjgl.opengl.libname=")
        || arg.starts_with("-Dorg.lwjgl.openal.libname=")
}

fn detect_android_lwjgl_bundle_version(metadata: &JavaLaunchMetadata) -> &'static str {
    let has_lwjgl_34 = metadata.classpath_entries.iter().any(|p| {
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        name.starts_with("lwjgl-3.4.") || name.starts_with("lwjgl-glfw-3.4.")
    });
    if has_lwjgl_34 {
        return "3.4.1";
    }
    let major = metadata
        .version_id
        .split('.')
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(1);
    if major >= 26 { "3.4.1" } else { "3.3.3" }
}

fn android_renderer_gl_lib(renderer_id: &str) -> &'static str {
    match renderer_id {
        ANDROID_RENDERER_MOBILEGLUES => "libmobileglues.so",
        ANDROID_RENDERER_GL4ES => "libgl4es_114.so",
        _ => ANDROID_PLUGIN_RENDERER_LIB_PLACEHOLDER,
    }
}

fn inject_android_jvm_properties(
    jvm_args: &mut Vec<String>,
    android_cfg: &ResolvedAndroidLaunchConfig,
) {
    let gl_lib = android_renderer_gl_lib(android_cfg.renderer_id.as_str());
    let required = [
        ("-Dos.name=", "-Dos.name=Linux".to_owned()),
        (
            "-Dorg.lwjgl.glfw.libname=",
            "-Dorg.lwjgl.glfw.libname=libpojavexec.so".to_owned(),
        ),
        (
            "-Dorg.lwjgl.opengl.libname=",
            format!("-Dorg.lwjgl.opengl.libname={gl_lib}"),
        ),
        (
            "-Dorg.lwjgl.openal.libname=",
            "-Dorg.lwjgl.openal.libname=libopenal.so".to_owned(),
        ),
        (
            "-Dorg.lwjgl.vulkan.libname=",
            "-Dorg.lwjgl.vulkan.libname=libvulkan.so".to_owned(),
        ),
        (
            "-Dorg.lwjgl.librarypath=",
            format!("-Dorg.lwjgl.librarypath={ANDROID_LWJGL_NATIVES_DIR_PLACEHOLDER}"),
        ),
        (
            "-Djna.boot.library.path=",
            format!("-Djna.boot.library.path={ANDROID_NATIVE_LIB_DIR_PLACEHOLDER}"),
        ),
        ("-Dglfwstub.initEgl=", "-Dglfwstub.initEgl=false".to_owned()),
        (
            "-Dfml.earlyprogresswindow=",
            "-Dfml.earlyprogresswindow=false".to_owned(),
        ),
        (
            "-Dloader.disable_forked_guis=",
            "-Dloader.disable_forked_guis=true".to_owned(),
        ),
        (
            "-Djdk.lang.Process.launchMechanism=",
            "-Djdk.lang.Process.launchMechanism=FORK".to_owned(),
        ),
        (
            "-Dsodium.checks.issue2561=",
            "-Dsodium.checks.issue2561=false".to_owned(),
        ),
        (
            "-Djava.awt.headless=",
            "-Djava.awt.headless=true".to_owned(),
        ),
    ];
    for (prefix, full_arg) in required {
        if !jvm_args.iter().any(|existing| existing.starts_with(prefix)) {
            jvm_args.push(full_arg);
        }
    }
}

fn populate_android_env(
    env: &mut BTreeMap<String, String>,
    android_cfg: &ResolvedAndroidLaunchConfig,
    metadata: &JavaLaunchMetadata,
) {
    let renderer_id = android_cfg.renderer_id.as_str();
    let gl_lib = android_renderer_gl_lib(renderer_id);
    let lwjgl_ver = detect_android_lwjgl_bundle_version(metadata);
    env.insert("ORE_ANDROID_RENDERER".to_owned(), renderer_id.to_owned());
    env.insert("ORE_ANDROID_LWJGL_VERSION".to_owned(), lwjgl_ver.to_owned());
    env.insert(
        "ORE_ANDROID_RESOLUTION_SCALE_PCT".to_owned(),
        android_cfg.resolution_scale_pct.to_string(),
    );
    env.insert(
        "ORE_ANDROID_TOUCH_CONTROL_MODE".to_owned(),
        android_cfg.touch_control_mode.as_str().to_owned(),
    );
    env.insert(
        "ORE_ANDROID_GAMEPAD_MODE".to_owned(),
        android_cfg.gamepad_in_game_mode.as_str().to_owned(),
    );
    env.insert(
        "ORE_ANDROID_MC_VERSION".to_owned(),
        metadata.version_id.clone(),
    );
    env.insert(
        "ORE_ANDROID_LOADER_KIND".to_owned(),
        metadata.loader_kind.as_str().to_owned(),
    );
    env.insert("LIBGL_NAME".to_owned(), gl_lib.to_owned());
    env.insert("ALSOFT_DRIVERS".to_owned(), "opensl".to_owned());

    match renderer_id {
        ANDROID_RENDERER_MOBILEGLUES => {
            env.insert(
                "POJAV_RENDERER".to_owned(),
                "opengles3_mobileglues".to_owned(),
            );
            env.insert("LIBGL_ES".to_owned(), "3".to_owned());
            env.insert("LIBGL_EGL".to_owned(), "libmobileglues.so".to_owned());
            env.insert("MG_COUNT_LAUNCH".to_owned(), "1".to_owned());
        }
        ANDROID_RENDERER_GL4ES => {
            env.insert("POJAV_RENDERER".to_owned(), "opengles2".to_owned());
            env.insert("LIBGL_ES".to_owned(), "2".to_owned());
            env.insert("LIBGL_MIPMAP".to_owned(), "3".to_owned());
            env.insert("LIBGL_NORMALIZE".to_owned(), "1".to_owned());
            env.insert("LIBGL_NOINTOVLHACK".to_owned(), "1".to_owned());
            env.insert("LIBGL_NOERROR".to_owned(), "1".to_owned());
        }
        _ => {
            env.insert("POJAV_RENDERER".to_owned(), "opengles3".to_owned());
        }
    }
}

#[cfg(test)]
mod tests;
