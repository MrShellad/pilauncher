//! Instance CRUD operations, filesystem-safe folder validation, and slug generation.

use std::path::PathBuf;

use chrono::Utc;
use ore_domain::{
    BedrockInstanceConfig, CreateInstanceSpec, EditionInstanceConfig, GameEdition, Instance,
    InstanceStatus, JavaInstanceConfig, OreError, OreResult, StorageError, UpdateInstanceSpec,
};
use ore_event::OreEvent;
use ore_ports::java_profile_id;
use uuid::Uuid;

use super::InstanceService;

impl InstanceService {
    /// Lists all persisted instances ordered by recent play time.
    pub async fn list(&self) -> OreResult<Vec<Instance>> {
        self.repo.list().await
    }

    /// Looks up a single instance by ID.
    pub async fn get(&self, id: Uuid) -> OreResult<Option<Instance>> {
        self.repo.get(id).await
    }

    /// Lists recent persisted play sessions for `id` (newest first, capped at `1000`).
    pub async fn list_play_sessions(
        &self,
        id: Uuid,
        limit: u32,
    ) -> OreResult<Vec<ore_ports::PlaySessionRecord>> {
        let _ = self.repo.get(id).await?.ok_or_else(|| OreError::NotFound {
            entity: "instance",
            id: id.to_string(),
        })?;
        self.sessions.list_recent(id, limit.clamp(1, 1000)).await
    }

    /// Test-only helper inserting a completed play session record into SQLite so headless
    /// UI tests can deterministically verify calendar heatmaps and play statistics.
    #[doc(hidden)]
    pub async fn seed_play_session_for_test(
        &self,
        session: ore_ports::PlaySessionRecord,
    ) -> OreResult<()> {
        self.sessions.record_start(&session).await?;
        self.sessions.record_finish(&session).await?;
        Ok(())
    }

    /// Creates a new draft instance with a filesystem-safe unique slug and edition-isolated config.
    pub async fn create(&self, spec: CreateInstanceSpec) -> OreResult<Instance> {
        let trimmed_name = spec.name.trim();
        if trimmed_name.is_empty() {
            return Err(OreError::Validation(
                "instance name cannot be empty".to_owned(),
            ));
        }
        let trimmed_version = spec.game_version.trim();
        if trimmed_version.is_empty() {
            return Err(OreError::Validation(
                "game version cannot be empty".to_owned(),
            ));
        }

        let id = Uuid::new_v4();
        let now = Utc::now();
        let slug = match spec
            .folder_name
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            Some(custom) => {
                let sanitized = validate_folder_name(custom)?;
                let existing = self.repo.list().await?;
                if existing
                    .iter()
                    .any(|inst| inst.slug.eq_ignore_ascii_case(&sanitized))
                {
                    return Err(OreError::Validation(format!(
                        "Folder name already exists: {sanitized}"
                    )));
                }
                sanitized
            }
            None => build_instance_slug(trimmed_name, id),
        };
        let edition_config = match spec.edition {
            GameEdition::Java => EditionInstanceConfig::Java(JavaInstanceConfig::default()),
            GameEdition::Bedrock => {
                EditionInstanceConfig::Bedrock(BedrockInstanceConfig::default())
            }
        };

        let instance = Instance {
            id,
            slug,
            name: trimmed_name.to_owned(),
            edition: spec.edition,
            game_version: trimmed_version.to_owned(),
            loader_kind: spec.loader_kind,
            loader_version: spec.loader_version,
            icon_ref: spec.icon_ref,
            status: InstanceStatus::Draft,
            edition_config,
            total_play_secs: 0,
            last_played_at: None,
            created_at: now,
            updated_at: now,
        };

        self.repo.upsert(&instance).await?;
        self.events.publish(OreEvent::InstancesChanged);
        Ok(instance)
    }

    /// Updates mutable display name and per-instance Java runtime overrides in SQLite.
    pub async fn update(&self, id: Uuid, spec: UpdateInstanceSpec) -> OreResult<Instance> {
        let mut instance = self.repo.get(id).await?.ok_or_else(|| OreError::NotFound {
            entity: "instance",
            id: id.to_string(),
        })?;

        if let Some(raw_name) = spec.name {
            let trimmed = raw_name.trim();
            if trimmed.is_empty() {
                return Err(OreError::Validation(
                    "Instance name cannot be empty.".to_owned(),
                ));
            }
            instance.name = trimmed.to_owned();
        }

        if let EditionInstanceConfig::Java(ref mut java_cfg) = instance.edition_config {
            if let Some(mem) = spec.memory_max_mb {
                if let Some(mb) = mem
                    && !(512..=65536).contains(&mb)
                {
                    return Err(OreError::Validation(
                        "Maximum memory must be between 512 MB and 65536 MB.".to_owned(),
                    ));
                }
                java_cfg.memory_max_mb = mem;
            }
            if let Some(java_path) = spec.java_override_path {
                java_cfg.java_override_path = java_path;
            }
            if let Some(args) = spec.extra_jvm_args {
                java_cfg.extra_jvm_args = args;
            }
            if let Some(w) = spec.window_width {
                java_cfg.window_width = w;
            }
            if let Some(h) = spec.window_height {
                java_cfg.window_height = h;
            }
            if let Some(fs) = spec.fullscreen {
                java_cfg.fullscreen = fs;
            }
            if let Some(wrapper) = spec.wrapper_command {
                java_cfg.wrapper_command = wrapper;
            }
            if let Some(android_ov) = spec.android_override {
                java_cfg.android_override = android_ov.map(|mut ov| {
                    ov.resolution_scale_pct = ov
                        .resolution_scale_pct
                        .map(ore_domain::clamp_android_resolution_scale_pct);
                    ov
                });
            }
        }

        instance.updated_at = Utc::now();
        self.repo.upsert(&instance).await?;
        self.events.publish(OreEvent::InstancesChanged);
        Ok(instance)
    }

    /// Ensures the isolated directory `instances/<slug>/` exists on disk and returns its path.
    pub async fn ensure_instance_dir(&self, id: Uuid) -> OreResult<PathBuf> {
        let instance = self.repo.get(id).await?.ok_or_else(|| OreError::NotFound {
            entity: "instance",
            id: id.to_string(),
        })?;
        let dir = self.paths.instance_dir(&instance.slug);
        tokio::fs::create_dir_all(&dir).await.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: dir.clone(),
                message: err.to_string(),
            })
        })?;
        Ok(dir)
    }

    /// Deletes an instance record by ID (cancelling any active deployment and cleaning up
    /// incomplete undeployed instance directories if present) and broadcasts a refresh event.
    pub async fn delete(&self, id: Uuid) -> OreResult<bool> {
        let existing = self.repo.get(id).await?;
        let _ = self.cancel_deploy(id);
        let deleted = self.repo.delete(id).await?;
        if deleted {
            if let Some(inst) = existing {
                let instance_dir = self.paths.instance_dir(&inst.slug);
                if matches!(
                    inst.status,
                    InstanceStatus::Draft | InstanceStatus::Installing
                ) || (inst.status == InstanceStatus::Broken
                    && !self
                        .fs_guard
                        .instance_has_preserved_user_data(&instance_dir)
                        .await)
                {
                    let _ = self
                        .fs_guard
                        .remove_instance_dir_safely(&self.paths.instances_dir, &instance_dir)
                        .await;
                    let profile_id = java_profile_id(
                        &inst.game_version,
                        inst.loader_kind,
                        inst.loader_version.as_deref(),
                    );
                    let _ = self
                        .fs_guard
                        .cleanup_incomplete_version_dir(&self.paths.versions_dir, &profile_id)
                        .await;
                    if profile_id != inst.game_version {
                        let _ = self
                            .fs_guard
                            .cleanup_incomplete_version_dir(
                                &self.paths.versions_dir,
                                &inst.game_version,
                            )
                            .await;
                    }
                }
            }
            self.events.publish(OreEvent::InstancesChanged);
        }
        Ok(deleted)
    }
}

/// Validates a user-supplied instance directory name across Windows/Linux/macOS/Android.
pub fn validate_folder_name(raw: &str) -> OreResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(OreError::Validation(
            "Folder name cannot be empty.".to_owned(),
        ));
    }
    if trimmed.chars().count() > 64 {
        return Err(OreError::Validation(
            "Folder name cannot exceed 64 characters.".to_owned(),
        ));
    }
    if trimmed == "." || trimmed == ".." || trimmed.starts_with('.') || trimmed.ends_with('.') {
        return Err(OreError::Validation(
            "Folder name cannot start or end with a dot.".to_owned(),
        ));
    }
    if trimmed.contains("..") {
        return Err(OreError::Validation(
            "Folder name cannot contain consecutive dots `..`.".to_owned(),
        ));
    }
    const FORBIDDEN: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
    if trimmed
        .chars()
        .any(|c| c.is_control() || FORBIDDEN.contains(&c))
    {
        return Err(OreError::Validation(
            "Folder name contains invalid path characters (/ \\ : * ? \" < > |).".to_owned(),
        ));
    }

    let stem = trimmed
        .split('.')
        .next()
        .unwrap_or(trimmed)
        .to_ascii_uppercase();
    const WINDOWS_RESERVED: &[&str] = &[
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    if WINDOWS_RESERVED.contains(&stem.as_str()) {
        return Err(OreError::Validation(format!(
            "Folder name cannot use a reserved system name: {trimmed}"
        )));
    }

    Ok(trimmed.to_owned())
}

/// Pure function turning a user display name + UUID suffix into a cross-platform safe directory slug.
pub fn build_instance_slug(name: &str, id: Uuid) -> String {
    let mut base = String::new();
    let mut prev_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            base.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !base.is_empty() {
            base.push('-');
            prev_dash = true;
        }
    }
    let cleaned = base.trim_matches('-');
    let short_id = &id.simple().to_string()[..8];
    if cleaned.is_empty() {
        format!("instance-{short_id}")
    } else {
        let prefix: String = cleaned.chars().take(32).collect();
        format!("{prefix}-{short_id}")
    }
}
