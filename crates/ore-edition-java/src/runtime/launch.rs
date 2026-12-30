//! Offline readiness verification and Java Edition process launch orchestration.

use chrono::Utc;
use ore_domain::{
    EditionInstanceConfig, GameEdition, Instance, JavaError, LaunchError, OreError, OreResult,
    StorageError,
};
use ore_ports::{
    GameLogLine, GameLogStream, InstanceReadinessReport, LaunchRequest, RunningGameHandle,
    java_profile_id,
};
use tracing::info;

use crate::core::args::{JavaLaunchBuildInput, LaunchTargetOs, build_launch_command};
use crate::core::deploy::{scaffold_instance_dirs, verify_deployment_files};

use super::{JavaEditionRuntime, format_loader_display};

pub(super) async fn verify_instance_impl(
    rt: &JavaEditionRuntime,
    instance: &Instance,
) -> OreResult<InstanceReadinessReport> {
    let instance_dir = rt.paths.instance_dir(&instance.slug);
    let profile_id = java_profile_id(
        &instance.game_version,
        instance.loader_kind,
        instance.loader_version.as_deref(),
    );
    let Some(plan) = rt
        .metadata
        .load_cached_deployment(
            &instance.game_version,
            instance.loader_kind,
            instance.loader_version.as_deref(),
            &instance_dir,
        )
        .await?
    else {
        return Ok(InstanceReadinessReport {
            instance_id: instance.id,
            version_id: instance.game_version.clone(),
            is_ready: false,
            required_java_major: default_java_major_fallback(&instance.game_version),
            java_ready: false,
            resolved_java_path: None,
            resolved_java_version: None,
            version_json_ok: false,
            client_jar_ok: false,
            asset_index_ok: false,
            libraries_ok: 0,
            libraries_total: 0,
            assets_ok: 0,
            assets_total: 0,
            natives_ready: false,
            missing_files: vec![format!("version-json:{profile_id}")],
            total_missing_files: 1,
        });
    };

    let inst_clone = instance.clone();
    tokio::task::spawn_blocking(move || verify_deployment_files(&inst_clone, &plan, &instance_dir))
        .await
        .map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: rt.paths.instance_dir(&instance.slug),
                message: format!("verification join error: {err}"),
            })
        })
}

pub(super) async fn launch_instance_impl(
    rt: &JavaEditionRuntime,
    req: LaunchRequest,
) -> OreResult<Box<dyn RunningGameHandle>> {
    if req.instance.edition != GameEdition::Java {
        return Err(OreError::Validation(format!(
            "JavaEditionRuntime cannot launch `{}` instance",
            req.instance.edition.as_str()
        )));
    }

    let EditionInstanceConfig::Java(ref instance_cfg) = req.instance.edition_config else {
        return Err(OreError::Validation(
            "Java instance is missing Java configuration payload".to_owned(),
        ));
    };

    let instance_dir = rt.paths.instance_dir(&req.instance.slug);
    scaffold_instance_dirs(&instance_dir).await?;

    let has_custom_resolution = instance_cfg
        .window_width
        .or(req.global_settings.java.default_window_width)
        .is_some_and(|w| w > 0)
        && instance_cfg
            .window_height
            .or(req.global_settings.java.default_window_height)
            .is_some_and(|h| h > 0);

    let metadata = rt
        .metadata
        .load_launch_metadata(
            &req.instance.game_version,
            req.instance.loader_kind,
            req.instance.loader_version.as_deref(),
            &instance_dir,
            has_custom_resolution,
        )
        .await?;

    let Some(ref java_rt) = req.resolved_java else {
        return Err(OreError::Java(JavaError::NoCompatibleRuntime {
            required_major: metadata.required_java_major,
            arch: ore_domain::CpuArch::current().as_str().to_owned(),
        }));
    };

    if !tokio::fs::try_exists(&metadata.client_jar_path)
        .await
        .unwrap_or(false)
    {
        return Err(OreError::Launch(LaunchError::MissingRequiredFiles {
            instance_id: req.instance.id,
            detail: format!("client JAR missing: {}", metadata.client_jar_path.display()),
        }));
    }

    let spec = build_launch_command(&JavaLaunchBuildInput {
        java_binary: &java_rt.path,
        instance_dir: &instance_dir,
        metadata: &metadata,
        instance_cfg,
        global_java: &req.global_settings.java,
        account: &req.account,
        tokens: &req.tokens,
        target_os: LaunchTargetOs::current(),
        launcher_version: env!("CARGO_PKG_VERSION"),
    })?;

    let loader_label = format_loader_display(
        req.instance.loader_kind,
        req.instance.loader_version.as_deref(),
    );

    info!(
        instance_id = %req.instance.id,
        profile = %metadata.profile_id,
        version = %req.instance.game_version,
        loader = req.instance.loader_kind.as_str(),
        player = %req.account.username,
        provider = req.account.provider.as_str(),
        program = %spec.program.display(),
        args_count = spec.redacted_args.len(),
        "Spawning Minecraft Java Edition process"
    );

    if let Some(ref sink) = req.log_sink {
        sink(GameLogLine {
            timestamp: Utc::now(),
            stream: GameLogStream::Launcher,
            line: format!(
                "Starting Minecraft {} [{}] (Account: {} / {}, Java {}: {})",
                req.instance.game_version,
                loader_label,
                req.account.username,
                if req.account.provider == ore_domain::AuthProviderKind::Offline {
                    "Offline"
                } else {
                    "Microsoft"
                },
                java_rt.major_version,
                java_rt.path.display()
            ),
        });
        sink(GameLogLine {
            timestamp: Utc::now(),
            stream: GameLogStream::Launcher,
            line: format!(
                "Working directory: {} · Main class: {} · Libraries: {}",
                spec.working_dir.display(),
                metadata.main_class,
                metadata.classpath_entries.len()
            ),
        });
    }

    rt.spawner.spawn(req.instance.id, spec, req.log_sink).await
}

fn default_java_major_fallback(version_id: &str) -> u32 {
    let core = version_id.split('-').next().unwrap_or(version_id);
    let mut parts = core.split('.').filter_map(|p| p.parse::<u32>().ok());
    let major = parts.next().unwrap_or(1);
    let minor = parts.next().unwrap_or(21);
    let patch = parts.next().unwrap_or(0);
    if major >= 26 {
        25
    } else if major == 1 {
        if minor < 17 {
            8
        } else if minor == 17 {
            16
        } else if minor < 20 || (minor == 20 && patch < 5) {
            17
        } else {
            21
        }
    } else {
        21
    }
}
