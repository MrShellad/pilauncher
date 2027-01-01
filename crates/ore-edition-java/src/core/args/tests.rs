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
            r"-Dlog4j.configurationFile=\\?\H:\Ore\assets\log_configs\client-1.12.xml".to_owned(),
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

#[test]
fn builds_android_vanilla_121_mobileglues_and_filters_desktop_natives()
-> Result<(), Box<dyn std::error::Error>> {
    let mut meta = sample_metadata();
    meta.classpath_entries = vec![
        PathBuf::from(
            "/data/user/0/org.orelauncher.app/files/libraries/org/lwjgl/lwjgl-glfw/3.3.3/lwjgl-glfw-3.3.3.jar",
        ),
        PathBuf::from(
            "/data/user/0/org.orelauncher.app/files/libraries/org/lwjgl/lwjgl-glfw/3.3.3/lwjgl-glfw-3.3.3-natives-linux.jar",
        ),
        PathBuf::from(
            "/data/user/0/org.orelauncher.app/files/libraries/org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar",
        ),
        PathBuf::from("/data/user/0/org.orelauncher.app/files/versions/1.21.4/1.21.4.jar"),
    ];
    meta.jvm_arg_templates = vec![
        "-XstartOnFirstThread".to_owned(),
        "-XX:HeapDumpPath=MojangTricksIntelDriversForPerformance_javaw.exe_minecraft.exe.heapdump"
            .to_owned(),
        "-Dos.name=Windows 10".to_owned(),
        "-Djava.library.path=${natives_directory}".to_owned(),
        "-cp".to_owned(),
        "${classpath}".to_owned(),
    ];

    let now = Utc::now();
    let account = AccountSummary {
        id: Uuid::new_v4(),
        provider: AuthProviderKind::Microsoft,
        mc_uuid: Uuid::new_v4(),
        username: "AndroidSteve".to_owned(),
        avatar_url: None,
        is_active: true,
        token_expires_at: now,
        created_at: now,
        updated_at: now,
    };
    let tokens = AccountTokens {
        msa_refresh_token: Redacted::new("msa_refresh_secret".to_owned()),
        mc_access_token: Redacted::new("eyJhbGciOiJSUzI1NiJ9.ANDROID_SECRET_JWT".to_owned()),
        expires_at: now,
    };

    let spec = build_launch_command(&JavaLaunchBuildInput {
        java_binary: Path::new("/data/user/0/org.orelauncher.app/files/runtime/java/21/bin/java"),
        instance_dir: Path::new("/data/user/0/org.orelauncher.app/files/instances/vanilla-121"),
        metadata: &meta,
        instance_cfg: &JavaInstanceConfig {
            fullscreen: Some(true),
            wrapper_command: Some("gamemoderun".to_owned()),
            ..JavaInstanceConfig::default()
        },
        global_java: &JavaSettings::default(),
        account: &account,
        tokens: &tokens,
        target_os: LaunchTargetOs::Android,
        launcher_version: "0.1.0-alpha.1",
    })?;

    // Android never wraps with desktop `gamemoderun` or passes `--fullscreen`.
    assert_eq!(
        spec.program,
        PathBuf::from("/data/user/0/org.orelauncher.app/files/runtime/java/21/bin/java")
    );
    assert!(!spec.args.iter().any(|a| a == "--fullscreen"));
    assert!(!spec.args.iter().any(|a| a == "-XstartOnFirstThread"));
    assert!(!spec.args.iter().any(|a| a.starts_with("-Dos.name=Windows")));
    assert!(spec.args.contains(&"-Dos.name=Linux".to_owned()));
    assert!(
        spec.args
            .contains(&"-Dorg.lwjgl.glfw.libname=libpojavexec.so".to_owned())
    );
    assert!(
        spec.args
            .contains(&"-Dorg.lwjgl.opengl.libname=libmobileglues.so".to_owned())
    );
    assert!(
        spec.args
            .contains(&"-Dorg.lwjgl.openal.libname=libopenal.so".to_owned())
    );
    assert!(spec.args.contains(&format!(
        "-Djava.library.path={ANDROID_NATIVE_LIB_DIR_PLACEHOLDER}"
    )));

    let cp_idx = spec
        .args
        .iter()
        .position(|a| a == "-cp")
        .ok_or("missing -cp")?;
    let cp = &spec.args[cp_idx + 1];
    assert!(cp.starts_with(&format!("{ANDROID_LWJGL_BRIDGE_PLACEHOLDER}:")));
    assert!(!cp.contains("lwjgl-glfw-3.3.3.jar"));
    assert!(!cp.contains("-natives-linux.jar"));
    assert!(cp.contains("lwjgl-3.3.3.jar"));
    assert!(cp.contains("1.21.4.jar"));

    assert_eq!(
        spec.env.get("ORE_ANDROID_RENDERER").map(String::as_str),
        Some("mobileglues")
    );
    assert_eq!(
        spec.env.get("LIBGL_NAME").map(String::as_str),
        Some("libmobileglues.so")
    );
    assert_eq!(
        spec.env
            .get("ORE_ANDROID_RESOLUTION_SCALE_PCT")
            .map(String::as_str),
        Some("100")
    );
    assert!(
        !spec
            .redacted_args
            .iter()
            .any(|a| a.contains("ANDROID_SECRET_JWT"))
    );
    Ok(())
}

#[test]
fn builds_android_legacy_1165_and_189_with_gl4es_and_plugin_renderer_overrides()
-> Result<(), Box<dyn std::error::Error>> {
    let now = Utc::now();
    let account = AccountSummary {
        id: Uuid::new_v4(),
        provider: AuthProviderKind::Offline,
        mc_uuid: offline_player_uuid("Retro"),
        username: "Retro".to_owned(),
        avatar_url: None,
        is_active: true,
        token_expires_at: now,
        created_at: now,
        updated_at: now,
    };

    // 1.16.5 with GL4ES override and 75% resolution scale
    let mut meta_116 = sample_metadata();
    meta_116.profile_id = "1.16.5".to_owned();
    meta_116.version_id = "1.16.5".to_owned();
    meta_116.required_java_major = 8;
    meta_116.jvm_arg_templates.clear(); // legacy path

    let spec_116 = build_launch_command(&JavaLaunchBuildInput {
        java_binary: Path::new("/data/runtime/java/8/bin/java"),
        instance_dir: Path::new("/data/instances/retro-116"),
        metadata: &meta_116,
        instance_cfg: &JavaInstanceConfig {
            android_override: Some(ore_domain::AndroidInstanceOverride {
                renderer_id: Some(ore_domain::AndroidRendererId::gl4es()),
                resolution_scale_pct: Some(75),
                touch_control_mode: Some(ore_domain::AndroidTouchControlMode::VirtualOverlay),
                gamepad_in_game_mode: Some(
                    ore_domain::AndroidGamepadInGameMode::KeyboardMouseEmulation,
                ),
            }),
            ..JavaInstanceConfig::default()
        },
        global_java: &JavaSettings::default(),
        account: &account,
        tokens: &AccountTokens::offline_placeholder(),
        target_os: LaunchTargetOs::Android,
        launcher_version: "0.1.0-alpha.1",
    })?;
    assert!(
        spec_116
            .args
            .contains(&"-Dorg.lwjgl.opengl.libname=libgl4es_114.so".to_owned())
    );
    assert_eq!(spec_116.env.get("LIBGL_ES").map(String::as_str), Some("2"));
    assert_eq!(
        spec_116
            .env
            .get("ORE_ANDROID_RESOLUTION_SCALE_PCT")
            .map(String::as_str),
        Some("75")
    );

    // 1.8.9 with external plugin renderer
    let mut meta_189 = meta_116;
    meta_189.profile_id = "1.8.9".to_owned();
    meta_189.version_id = "1.8.9".to_owned();
    let plugin_id = ore_domain::AndroidRendererId::parse_str("plugin:org.example.zink")
        .ok_or("expected valid plugin renderer id")?;
    let spec_189 = build_launch_command(&JavaLaunchBuildInput {
        java_binary: Path::new("/data/runtime/java/8/bin/java"),
        instance_dir: Path::new("/data/instances/pvp-189"),
        metadata: &meta_189,
        instance_cfg: &JavaInstanceConfig {
            android_override: Some(ore_domain::AndroidInstanceOverride {
                renderer_id: Some(plugin_id),
                resolution_scale_pct: Some(25), // clamped to 50
                touch_control_mode: None,
                gamepad_in_game_mode: None,
            }),
            ..JavaInstanceConfig::default()
        },
        global_java: &JavaSettings::default(),
        account: &account,
        tokens: &AccountTokens::offline_placeholder(),
        target_os: LaunchTargetOs::Android,
        launcher_version: "0.1.0-alpha.1",
    })?;
    assert!(spec_189.args.contains(&format!(
        "-Dorg.lwjgl.opengl.libname={ANDROID_PLUGIN_RENDERER_LIB_PLACEHOLDER}"
    )));
    assert_eq!(
        spec_189.env.get("ORE_ANDROID_RENDERER").map(String::as_str),
        Some("plugin:org.example.zink")
    );
    assert_eq!(
        spec_189
            .env
            .get("ORE_ANDROID_RESOLUTION_SCALE_PCT")
            .map(String::as_str),
        Some("50")
    );
    Ok(())
}

#[test]
fn builds_android_fabric_and_neoforge_preserving_loader_module_flags()
-> Result<(), Box<dyn std::error::Error>> {
    let now = Utc::now();
    let account = AccountSummary {
        id: Uuid::new_v4(),
        provider: AuthProviderKind::Offline,
        mc_uuid: offline_player_uuid("Modder"),
        username: "Modder".to_owned(),
        avatar_url: None,
        is_active: true,
        token_expires_at: now,
        created_at: now,
        updated_at: now,
    };

    // Fabric 1.21.4
    let mut fabric = sample_metadata();
    fabric.profile_id = "1.21.4-fabric-0.16.10".to_owned();
    fabric.loader_kind = ore_domain::ModLoaderKind::Fabric;
    fabric.loader_version = Some("0.16.10".to_owned());
    fabric.main_class = "net.fabricmc.loader.impl.launch.knot.KnotClient".to_owned();

    let fabric_spec = build_launch_command(&JavaLaunchBuildInput {
        java_binary: Path::new("/data/runtime/java/21/bin/java"),
        instance_dir: Path::new("/data/instances/fabric-121"),
        metadata: &fabric,
        instance_cfg: &JavaInstanceConfig::default(),
        global_java: &JavaSettings::default(),
        account: &account,
        tokens: &AccountTokens::offline_placeholder(),
        target_os: LaunchTargetOs::Android,
        launcher_version: "0.1.0-alpha.1",
    })?;
    assert!(
        fabric_spec
            .args
            .contains(&"net.fabricmc.loader.impl.launch.knot.KnotClient".to_owned())
    );
    assert_eq!(
        fabric_spec
            .env
            .get("ORE_ANDROID_LOADER_KIND")
            .map(String::as_str),
        Some("fabric")
    );

    // NeoForge 1.21.4 with JPMS module flags (`-p`, `--add-opens`, `--add-exports`)
    let mut neoforge = sample_metadata();
    neoforge.profile_id = "1.21.4-neoforge-21.4.123".to_owned();
    neoforge.loader_kind = ore_domain::ModLoaderKind::NeoForge;
    neoforge.loader_version = Some("21.4.123".to_owned());
    neoforge.main_class = "cpw.mods.bootstraplauncher.BootstrapLauncher".to_owned();
    neoforge.jvm_arg_templates = vec![
        "-DignoreList=bootstraplauncher,securejarhandler".to_owned(),
        "-DlibraryDirectory=${library_directory}".to_owned(),
        "-p".to_owned(),
        "${library_directory}/cpw/mods/bootstraplauncher/2.0.2/bootstraplauncher-2.0.2.jar"
            .to_owned(),
        "--add-opens".to_owned(),
        "java.base/java.util.jar=cpw.mods.securejarhandler".to_owned(),
        "-cp".to_owned(),
        "${classpath}".to_owned(),
    ];

    let nf_spec = build_launch_command(&JavaLaunchBuildInput {
        java_binary: Path::new("/data/runtime/java/21/bin/java"),
        instance_dir: Path::new("/data/instances/neoforge-121"),
        metadata: &neoforge,
        instance_cfg: &JavaInstanceConfig::default(),
        global_java: &JavaSettings::default(),
        account: &account,
        tokens: &AccountTokens::offline_placeholder(),
        target_os: LaunchTargetOs::Android,
        launcher_version: "0.1.0-alpha.1",
    })?;
    assert!(nf_spec.args.contains(&"--add-opens".to_owned()));
    assert!(
        nf_spec
            .args
            .contains(&"java.base/java.util.jar=cpw.mods.securejarhandler".to_owned())
    );
    assert!(
        nf_spec
            .args
            .contains(&"cpw.mods.bootstraplauncher.BootstrapLauncher".to_owned())
    );
    assert_eq!(
        nf_spec
            .env
            .get("ORE_ANDROID_LOADER_KIND")
            .map(String::as_str),
        Some("neoforge")
    );
    Ok(())
}

#[test]
fn builds_android_2641_java25_with_lwjgl341_and_mobileglues()
-> Result<(), Box<dyn std::error::Error>> {
    let now = Utc::now();
    let account = AccountSummary {
        id: Uuid::new_v4(),
        provider: AuthProviderKind::Offline,
        mc_uuid: offline_player_uuid("NextGen"),
        username: "NextGen".to_owned(),
        avatar_url: None,
        is_active: true,
        token_expires_at: now,
        created_at: now,
        updated_at: now,
    };

    let mut meta = sample_metadata();
    meta.profile_id = "26.4.1".to_owned();
    meta.version_id = "26.4.1".to_owned();
    meta.required_java_major = 25;
    meta.classpath_entries = vec![
        PathBuf::from("/data/libraries/org/lwjgl/lwjgl/3.4.1/lwjgl-3.4.1.jar"),
        PathBuf::from("/data/libraries/org/lwjgl/lwjgl-glfw/3.4.1/lwjgl-glfw-3.4.1.jar"),
        PathBuf::from("/data/versions/26.4.1/26.4.1.jar"),
    ];
    meta.jvm_arg_templates = vec![
        "-Djava.library.path=/some/desktop/natives".to_owned(),
        "-Dorg.lwjgl.system.SharedLibraryExtractPath=/tmp/lwjgl".to_owned(),
        "-cp".to_owned(),
        "${classpath}".to_owned(),
    ];

    let spec = build_launch_command(&JavaLaunchBuildInput {
        java_binary: Path::new("/data/runtime/java/25/aarch64/android_openjdk/bin/java"),
        instance_dir: Path::new("/data/instances/mc-2641"),
        metadata: &meta,
        instance_cfg: &JavaInstanceConfig::default(),
        global_java: &JavaSettings::default(),
        account: &account,
        tokens: &AccountTokens::offline_placeholder(),
        target_os: LaunchTargetOs::Android,
        launcher_version: "0.1.0-alpha.1",
    })?;

    assert_eq!(
        spec.env
            .get("ORE_ANDROID_LWJGL_VERSION")
            .map(String::as_str),
        Some("3.4.1")
    );
    assert_eq!(
        spec.env.get("POJAV_RENDERER").map(String::as_str),
        Some("opengles3_mobileglues")
    );
    assert_eq!(
        spec.env.get("LIBGL_EGL").map(String::as_str),
        Some("libmobileglues.so")
    );
    assert_eq!(spec.env.get("LIBGL_ES").map(String::as_str), Some("3"));
    assert_eq!(
        spec.env.get("ALSOFT_DRIVERS").map(String::as_str),
        Some("opensl")
    );
    assert!(spec.args.contains(&format!(
        "-Djava.library.path={ANDROID_NATIVE_LIB_DIR_PLACEHOLDER}"
    )));
    assert!(spec.args.contains(&format!(
        "-Dorg.lwjgl.librarypath={ANDROID_LWJGL_NATIVES_DIR_PLACEHOLDER}"
    )));
    assert!(
        !spec
            .args
            .iter()
            .any(|a| a.starts_with("-Dorg.lwjgl.system.SharedLibraryExtractPath"))
    );
    Ok(())
}
