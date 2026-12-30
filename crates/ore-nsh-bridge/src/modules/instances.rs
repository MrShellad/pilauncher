//! NSH `#[module]` surface for `instances`.

use nsh_core::prelude::*;
use ore_domain::{CreateInstanceSpec, GameEdition, ModLoaderKind, UpdateInstanceSpec};
use uuid::Uuid;

use super::host_data_root;
use crate::dto::{
    CreateInstanceInputDto, InstanceDto, InstanceReadinessDto, InstanceRuntimeStateDto,
    LaunchResultDto, LogBundleExportDto, PlaySessionDto, UpdateInstanceInputDto,
};
use crate::runtime::{
    block_on_core, current_host_memory_budget, get_or_init_context, spawn_on_core,
};

/// Instance CRUD and lifecycle bridge module.
#[module]
pub struct LauncherInstances;

#[module]
impl LauncherInstances {
    /// Lists all persisted instances from SQLite.
    pub fn list() -> Result<Vec<InstanceDto>, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx.instances.list().await.map_err(|err| err.to_string())?;
            Ok(list.iter().map(InstanceDto::from).collect())
        })
    }

    /// Creates a new Java Edition draft instance (Vanilla or Mod Loader slot) and persists it to SQLite.
    pub fn create_java(input: CreateInstanceInputDto) -> Result<InstanceDto, String> {
        let loader_kind = match input.loader_kind.as_deref() {
            None | Some("") => ModLoaderKind::Vanilla,
            Some(raw) => ModLoaderKind::parse_str(raw)
                .ok_or_else(|| format!("unsupported mod loader: {raw}"))?,
        };
        let loader_version = if loader_kind == ModLoaderKind::Vanilla {
            None
        } else {
            input
                .loader_version
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let created = ctx
                .instances
                .create(CreateInstanceSpec {
                    name: input.name,
                    folder_name: input.folder_name,
                    edition: GameEdition::Java,
                    game_version: input.game_version,
                    loader_kind,
                    loader_version,
                    icon_ref: None,
                })
                .await
                .map_err(|err| err.to_string())?;
            Ok(InstanceDto::from(&created))
        })
    }

    /// Updates an existing Java Edition instance's display name or environment settings in SQLite.
    pub fn update_java(input: UpdateInstanceInputDto) -> Result<InstanceDto, String> {
        let uuid =
            Uuid::parse_str(&input.id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let java_patch = input.java_config.unwrap_or_default();
        let mem_budget = current_host_memory_budget();
        let clamped_mem = java_patch
            .memory_max_mb
            .map(|mb| mem_budget.clamp_max_mb(mb));
        let memory_max_mb = match java_patch.use_global_memory {
            Some(true) => Some(None),
            Some(false) => Some(clamped_mem),
            None => clamped_mem.map(Some),
        };
        let (java_override_path, extra_jvm_args, wrapper_command) =
            match java_patch.use_global_java_env {
                Some(true) => (Some(None), Some(Vec::new()), Some(None)),
                _ => (
                    java_patch.java_override_path.map(|raw| {
                        let trimmed = raw.trim();
                        if trimmed.is_empty() {
                            None
                        } else {
                            Some(std::path::PathBuf::from(trimmed))
                        }
                    }),
                    java_patch.extra_jvm_args.map(|raw| {
                        raw.split_whitespace()
                            .map(str::to_owned)
                            .collect::<Vec<String>>()
                    }),
                    java_patch.wrapper_command.map(|raw| {
                        let trimmed = raw.trim();
                        if trimmed.is_empty() {
                            None
                        } else {
                            Some(trimmed.to_owned())
                        }
                    }),
                ),
            };
        let (window_width, window_height, fullscreen) = match java_patch.use_global_window {
            Some(true) => (Some(None), Some(None), Some(None)),
            _ => (
                java_patch.window_width.map(|w| (w > 0).then_some(w)),
                java_patch.window_height.map(|h| (h > 0).then_some(h)),
                java_patch.fullscreen.map(Some),
            ),
        };
        let android_override = if java_patch.use_global_android_runtime == Some(true) {
            Some(None)
        } else if java_patch.android_renderer_id.is_some()
            || java_patch.android_resolution_scale_pct.is_some()
            || java_patch.android_touch_control_mode.is_some()
            || java_patch.android_gamepad_in_game_mode.is_some()
        {
            let renderer_id = match java_patch.android_renderer_id {
                Some(raw) if !raw.trim().is_empty() => Some(
                    ore_domain::AndroidRendererId::parse_str(&raw)
                        .ok_or_else(|| format!("invalid android_renderer_id: {raw}"))?,
                ),
                _ => None,
            };
            let resolution_scale_pct = match java_patch.android_resolution_scale_pct {
                Some(0) | None => None,
                Some(pct) => Some(ore_domain::clamp_android_resolution_scale_pct(
                    u8::try_from(pct).unwrap_or(100),
                )),
            };
            let touch_control_mode = match java_patch.android_touch_control_mode {
                Some(raw) if !raw.trim().is_empty() => {
                    Some(
                        ore_domain::AndroidTouchControlMode::parse_str(&raw).ok_or_else(|| {
                            format!("unsupported android_touch_control_mode: {raw}")
                        })?,
                    )
                }
                _ => None,
            };
            let gamepad_in_game_mode = match java_patch.android_gamepad_in_game_mode {
                Some(raw) if !raw.trim().is_empty() => Some(
                    ore_domain::AndroidGamepadInGameMode::parse_str(&raw).ok_or_else(|| {
                        format!("unsupported android_gamepad_in_game_mode: {raw}")
                    })?,
                ),
                _ => None,
            };
            let ov = ore_domain::AndroidInstanceOverride {
                renderer_id,
                resolution_scale_pct,
                touch_control_mode,
                gamepad_in_game_mode,
            };
            if ov.is_empty() {
                Some(None)
            } else {
                Some(Some(ov))
            }
        } else {
            None
        };

        let spec = UpdateInstanceSpec {
            name: input.name,
            memory_max_mb,
            java_override_path,
            extra_jvm_args,
            window_width,
            window_height,
            fullscreen,
            wrapper_command,
            android_override,
        };
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .instances
                .update(uuid, spec)
                .await
                .map_err(|err| err.to_string())?;
            Ok(InstanceDto::from(&updated))
        })
    }

    /// Deletes an instance by UUID string.
    pub fn remove(id: String) -> Result<bool, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.instances
                .delete(uuid)
                .await
                .map_err(|err| err.to_string())
        })
    }

    /// Starts asynchronous Vanilla download & deployment (or integrity repair) for `id`,
    /// returning the managed Task Manager UUID immediately.
    pub async fn deploy(id: String, auto_install_java: Option<bool>) -> Result<String, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let auto_java = auto_install_java.unwrap_or(true);
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let task_id = ctx
                .instances
                .deploy(uuid, auto_java)
                .await
                .map_err(|err| err.to_string())?;
            Ok(task_id.to_string())
        })
        .await
    }

    /// Requests cancellation of an active deployment for `id`.
    /// For newly created instances that have never completed deployment, cancelling safely
    /// deletes the incomplete instance directory, uncommitted version files, `.part` files,
    /// and SQLite record so zero unusable residue remains.
    pub fn cancel_deploy(id: String) -> Result<bool, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            Ok(ctx.instances.cancel_deploy(uuid))
        })
    }

    /// Performs fast offline file & Java readiness verification for `id`.
    pub async fn verify(id: String) -> Result<InstanceReadinessDto, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let report = ctx
                .instances
                .verify(uuid)
                .await
                .map_err(|err| err.to_string())?;
            Ok(InstanceReadinessDto::from(&report))
        })
        .await
    }

    /// Ensures the isolated instance folder `instances/<slug>/` exists and opens it in the host OS file manager.
    pub async fn open_dir(id: String) -> Result<String, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        let target = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.instances
                .ensure_instance_dir(uuid)
                .await
                .map_err(|err| err.to_string())
        })
        .await?;

        nsh_core::element::open_path(target.clone())
            .await
            .map_err(|err| {
                format!(
                    "Failed to open instance directory {}: {err}",
                    target.display()
                )
            })?;

        Ok(target.display().to_string())
    }

    /// Launches a deployed Java Vanilla instance using the currently active signed-in account
    /// (Microsoft Official with silent token refresh), with process supervision and live logs.
    pub async fn launch(id: String) -> Result<LaunchResultDto, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let launched = ctx
                .instances
                .launch(uuid)
                .await
                .map_err(|err| err.to_string())?;
            Ok(LaunchResultDto::from(&launched))
        })
        .await
    }

    /// Requests termination of a currently running game instance.
    pub fn stop(id: String) -> Result<bool, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.instances
                .stop_running(uuid)
                .map_err(|err| err.to_string())
        })
    }

    /// Returns the live status, PID, recent sanitized logs, and latest exit/crash diagnostics.
    pub fn runtime_state(
        id: String,
        limit: Option<u32>,
    ) -> Result<InstanceRuntimeStateDto, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let max_lines = limit.unwrap_or(500) as usize;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .instances
                .runtime_snapshot(uuid, max_lines)
                .await
                .map_err(|err| err.to_string())?;
            Ok(InstanceRuntimeStateDto::from(&snap))
        })
    }

    /// Lists recent persisted play sessions for `id` (newest first, default up to `365`).
    pub fn play_sessions(id: String, limit: Option<u32>) -> Result<Vec<PlaySessionDto>, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let max_rows = limit.unwrap_or(365);
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let sessions = ctx
                .instances
                .list_play_sessions(uuid, max_rows)
                .await
                .map_err(|err| err.to_string())?;
            Ok(sessions.iter().map(PlaySessionDto::from).collect())
        })
    }

    /// Clears the in-memory live console log ring buffer for `id`.
    pub fn clear_logs(id: String) -> Result<bool, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            Ok(ctx.instances.clear_logs(uuid))
        })
    }

    /// Exports a guaranteed-redacted diagnostic `.zip` bundle (console logs, `latest.log`,
    /// recent crash reports, mod list, and instance summary) directly to the user's Desktop.
    pub async fn export_log_bundle(id: String) -> Result<LogBundleExportDto, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let dest_override = if ctx.storage.path_summary().is_ephemeral {
                Some(ctx.paths.root.join("desktop-export"))
            } else {
                None
            };
            let outcome = ctx
                .instances
                .export_log_bundle(uuid, dest_override)
                .await
                .map_err(|err| err.to_string())?;
            Ok(LogBundleExportDto::from(&outcome))
        })
        .await
    }
}
