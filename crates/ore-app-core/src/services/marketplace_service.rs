//! Multi-provider content marketplace discovery, dynamic category taxonomy caching,
//! transitive dependency resolution, SQLite dependency persistence, and verified
//! installation orchestration (**L3**).

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;

use chrono::Utc;
use ore_domain::{
    EditionInstanceConfig, InstalledModDependencyEdge, InstalledModRecord, Instance, LocalizedText,
    MarketCategory, MarketContentKind, MarketDependencyKind, MarketInstallOutcome,
    MarketProjectDetail, MarketProjectVersion, MarketSearchQuery, MarketSearchResult,
    ModLoaderKind, ModpackInstallOutcome, OreError, OreResult, ResourceKind, StorageError,
    TaskStage, select_best_version, select_primary_file, validate_artifact_filename,
};
use ore_event::EventBus;
use ore_ports::{
    DownloadJob, DownloadPlan, InstanceRepository, MarketplaceProvider, MetaCacheEntry,
    MetaCacheRepository, ModDependencyRepository, ModpackFormatAdapter,
};
use parking_lot::RwLock;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};
use uuid::Uuid;

use crate::paths::AppPaths;
use crate::services::modpack_installer::{
    ModpackInstallContext, ModpackInstallRequest, install_modpack_as_instance,
};
use crate::services::{DownloadService, InstanceService, TaskService};

const MAX_TRANSITIVE_DEPENDENCIES: usize = 24;
const CATEGORY_CACHE_TTL_SECS: i64 = 86_400; // 24 hours

/// Orchestrates multi-platform marketplace discovery (Modrinth, CurseForge, custom mirrors),
/// dynamic category caching, dependency graph persistence, and verified downloads via [`DownloadService`].
pub struct MarketplaceService {
    providers: HashMap<String, Arc<dyn MarketplaceProvider>>,
    modpack_adapters: Vec<Arc<dyn ModpackFormatAdapter>>,
    default_provider: String,
    instances: Arc<dyn InstanceRepository>,
    instance_service: Arc<InstanceService>,
    mod_deps: Arc<dyn ModDependencyRepository>,
    meta_cache: Arc<dyn MetaCacheRepository>,
    downloads: Arc<DownloadService>,
    tasks: Arc<TaskService>,
    events: EventBus,
    paths: AppPaths,
    memory_categories: RwLock<HashMap<String, Vec<MarketCategory>>>,
    test_providers_override: RwLock<Option<Vec<Arc<dyn MarketplaceProvider>>>>,
}

impl MarketplaceService {
    /// Creates a new [`MarketplaceService`] backed by one or more registered [`MarketplaceProvider`]s
    /// and [`ModpackFormatAdapter`]s.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        providers: Vec<Arc<dyn MarketplaceProvider>>,
        modpack_adapters: Vec<Arc<dyn ModpackFormatAdapter>>,
        default_provider: impl Into<String>,
        instances: Arc<dyn InstanceRepository>,
        instance_service: Arc<InstanceService>,
        mod_deps: Arc<dyn ModDependencyRepository>,
        meta_cache: Arc<dyn MetaCacheRepository>,
        downloads: Arc<DownloadService>,
        tasks: Arc<TaskService>,
        events: EventBus,
        paths: AppPaths,
    ) -> Self {
        let mut map = HashMap::new();
        for provider in providers {
            map.insert(provider.provider_id().to_ascii_lowercase(), provider);
        }
        Self {
            providers: map,
            modpack_adapters,
            default_provider: default_provider.into().to_ascii_lowercase(),
            instances,
            instance_service,
            mod_deps,
            meta_cache,
            downloads,
            tasks,
            events,
            paths,
            memory_categories: RwLock::new(HashMap::new()),
            test_providers_override: RwLock::new(None),
        }
    }

    /// Test-only hook replacing the active marketplace provider with a single deterministic stub
    /// so headless UI suites run offline with zero external network traffic.
    #[doc(hidden)]
    pub fn set_provider_override_for_test(&self, provider: Option<Arc<dyn MarketplaceProvider>>) {
        *self.test_providers_override.write() = provider.map(|p| vec![p]);
        self.memory_categories.write().clear();
    }

    /// Test-only hook replacing all registered marketplace providers (e.g. Modrinth + CurseForge)
    /// for multi-provider headless UI regression suites.
    #[doc(hidden)]
    pub fn set_providers_override_for_test(
        &self,
        providers: Option<Vec<Arc<dyn MarketplaceProvider>>>,
    ) {
        *self.test_providers_override.write() = providers;
        self.memory_categories.write().clear();
    }

    /// Lists all registered provider IDs in deterministic display order
    /// (default provider first, e.g. `["modrinth", "curseforge"]`).
    pub fn registered_providers(&self) -> Vec<String> {
        if let Some(overrides) = self.test_providers_override.read().as_ref() {
            return overrides
                .iter()
                .map(|p| p.provider_id().to_ascii_lowercase())
                .collect();
        }
        let mut ids: Vec<String> = self.providers.keys().cloned().collect();
        ids.sort_by(|a, b| {
            let a_default = a == &self.default_provider;
            let b_default = b == &self.default_provider;
            b_default.cmp(&a_default).then_with(|| a.cmp(b))
        });
        ids
    }

    fn resolve_provider(
        &self,
        provider_id: Option<&str>,
    ) -> OreResult<Arc<dyn MarketplaceProvider>> {
        if let Some(overrides) = self.test_providers_override.read().as_ref() {
            let requested = provider_id
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_ascii_lowercase);
            if let Some(ref key) = requested
                && let Some(matched) = overrides
                    .iter()
                    .find(|p| p.provider_id().eq_ignore_ascii_case(key))
            {
                return Ok(matched.clone());
            }
            if let Some(first) = overrides.first() {
                return Ok(first.clone());
            }
        }
        let key = provider_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_lowercase)
            .unwrap_or_else(|| self.default_provider.clone());
        self.providers.get(&key).cloned().ok_or_else(|| {
            OreError::Validation(format!("Unregistered marketplace provider: {key}"))
        })
    }

    /// Returns dynamic categories for the requested provider (and optional content kind),
    /// backed by in-memory + SQLite `meta_cache` with a 24h TTL and graceful offline fallback.
    pub async fn list_categories(
        &self,
        provider_id: Option<&str>,
        kind: Option<MarketContentKind>,
        force_refresh: bool,
    ) -> OreResult<Vec<MarketCategory>> {
        let provider = self.resolve_provider(provider_id)?;
        let pid = provider.provider_id();

        if !force_refresh && let Some(cached) = self.memory_categories.read().get(pid).cloned() {
            return Ok(filter_categories_by_kind(cached, kind));
        }

        let cache_key = format!("market_categories_v2:{pid}");
        let stale_cached: Option<Vec<MarketCategory>> = if let Ok(Some(entry)) =
            self.meta_cache.get(&cache_key).await
        {
            if let Ok(parsed) = serde_json::from_str::<Vec<MarketCategory>>(&entry.payload_json) {
                let age = Utc::now()
                    .signed_duration_since(entry.fetched_at)
                    .num_seconds();
                if !force_refresh && age < CATEGORY_CACHE_TTL_SECS && !parsed.is_empty() {
                    self.memory_categories
                        .write()
                        .insert(pid.to_owned(), parsed.clone());
                    return Ok(filter_categories_by_kind(parsed, kind));
                }
                Some(parsed)
            } else {
                None
            }
        } else {
            None
        };

        match provider.list_categories(CancellationToken::new()).await {
            Ok(fresh) => {
                if let Ok(payload_json) = serde_json::to_string(&fresh) {
                    let _ = self
                        .meta_cache
                        .put(&MetaCacheEntry {
                            cache_key,
                            etag: None,
                            payload_json,
                            fetched_at: Utc::now(),
                        })
                        .await;
                }
                self.memory_categories
                    .write()
                    .insert(pid.to_owned(), fresh.clone());
                Ok(filter_categories_by_kind(fresh, kind))
            }
            Err(err) => {
                if let Some(stale) = stale_cached {
                    warn!(
                        provider = pid,
                        error = %err,
                        "Failed to refresh live marketplace categories; serving stale SQLite cache"
                    );
                    self.memory_categories
                        .write()
                        .insert(pid.to_owned(), stale.clone());
                    Ok(filter_categories_by_kind(stale, kind))
                } else {
                    Err(err)
                }
            }
        }
    }

    /// Searches the remote marketplace catalog on the selected provider.
    pub async fn search(
        &self,
        provider_id: Option<&str>,
        query: &MarketSearchQuery,
    ) -> OreResult<MarketSearchResult> {
        let provider = self.resolve_provider(provider_id)?;
        provider.search(query, CancellationToken::new()).await
    }

    /// Fetches full project detail plus all published versions, hydrating required/optional
    /// dependency project titles in one batch lookup.
    pub async fn get_project_detail(
        &self,
        provider_id: Option<&str>,
        id_or_slug: &str,
    ) -> OreResult<(MarketProjectDetail, Vec<MarketProjectVersion>)> {
        let provider = self.resolve_provider(provider_id)?;
        let cancel = CancellationToken::new();
        let (detail, mut versions) = tokio::try_join!(
            provider.get_project(id_or_slug, cancel.clone()),
            provider.list_versions(id_or_slug, &[], &[], cancel.clone()),
        )?;

        let mut dep_ids = Vec::new();
        let mut seen = HashSet::new();
        for ver in versions.iter().take(25) {
            for dep in &ver.dependencies {
                if let Some(ref pid) = dep.project_id
                    && !pid.trim().is_empty()
                    && seen.insert(pid.clone())
                {
                    dep_ids.push(pid.clone());
                    if dep_ids.len() >= 40 {
                        break;
                    }
                }
            }
            if dep_ids.len() >= 40 {
                break;
            }
        }

        if !dep_ids.is_empty() {
            match provider.get_projects_batch(&dep_ids, cancel).await {
                Ok(summaries) => {
                    let titles: HashMap<String, String> =
                        summaries.into_iter().map(|s| (s.id, s.title)).collect();
                    for ver in &mut versions {
                        for dep in &mut ver.dependencies {
                            if let Some(ref pid) = dep.project_id
                                && let Some(title) = titles.get(pid)
                            {
                                dep.project_title = Some(title.clone());
                            }
                        }
                    }
                }
                Err(err) => {
                    warn!(
                        project = %id_or_slug,
                        error = %err,
                        "Failed to hydrate dependency project titles; proceeding with raw IDs"
                    );
                }
            }
        }

        Ok((detail, versions))
    }

    /// Resolves the latest compatible artifact plus all transitive required mod dependencies
    /// for `instance_id`, persists mod records & directed dependency edges into SQLite, and
    /// enqueues verified downloads into the instance directory via [`DownloadService`].
    pub async fn install_to_instance(
        &self,
        provider_id: Option<&str>,
        project_id: &str,
        instance_id: Uuid,
        explicit_version_id: Option<&str>,
        preferred_game_version: Option<&str>,
    ) -> OreResult<MarketInstallOutcome> {
        let provider = self.resolve_provider(provider_id)?;
        let provider_key = provider.provider_id().to_owned();

        let instance =
            self.instances
                .get(instance_id)
                .await?
                .ok_or_else(|| OreError::NotFound {
                    entity: "instance",
                    id: instance_id.to_string(),
                })?;

        let (loader_kind, instance_game_version) = extract_instance_runtime(&instance)?;
        let cancel = CancellationToken::new();
        let detail = provider.get_project(project_id, cancel.clone()).await?;

        let require_loader = matches!(
            detail.kind,
            MarketContentKind::Mod | MarketContentKind::Modpack
        );
        if require_loader && loader_kind == ModLoaderKind::Vanilla {
            return Err(OreError::Validation(format!(
                "Instance \"{}\" is Vanilla and cannot install \"{}\" which requires a mod loader.",
                instance.name, detail.title
            )));
        }

        let loader_slug = if require_loader {
            Some(loader_kind.as_str().to_owned())
        } else {
            None
        };
        let loader_filter_vec: Vec<String> = loader_slug.iter().cloned().collect();
        let versions = provider
            .list_versions(&detail.id, &loader_filter_vec, &[], cancel.clone())
            .await?;

        let target_mc = preferred_game_version
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&instance_game_version);

        let chosen =
            if let Some(ver_id) = explicit_version_id.map(str::trim).filter(|s| !s.is_empty()) {
                versions
                    .iter()
                    .find(|v| v.id == ver_id)
                    .ok_or_else(|| OreError::NotFound {
                        entity: "market_version",
                        id: ver_id.to_owned(),
                    })?
                    .clone()
            } else {
                select_best_version(
                    &versions,
                    loader_slug.as_deref(),
                    Some(target_mc),
                    require_loader,
                )
                .ok_or_else(|| {
                    let loader_desc = loader_slug.as_deref().unwrap_or("any");
                    OreError::Validation(format!(
                        "No downloadable version of \"{}\" found for {} (MC {}).",
                        detail.title, loader_desc, target_mc
                    ))
                })?
                .clone()
            };

        let primary_file = select_primary_file(&chosen).ok_or_else(|| {
            OreError::Validation(format!(
                "Version {} does not contain a downloadable file.",
                chosen.version_number
            ))
        })?;
        if primary_file.url.trim().is_empty() {
            let link_hint = primary_file
                .fallback_webpage_url
                .as_deref()
                .map(|url| format!("Please download it manually and import into the instance: {url}"))
                .unwrap_or_else(|| {
                    "Please download it manually from the platform website and import into the instance."
                        .to_owned()
                });
            return Err(OreError::Validation(format!(
                "The author of \"{}\" ({}) disabled third-party downloads. {link_hint}",
                detail.title, chosen.version_number
            )));
        }
        let safe_filename = validate_artifact_filename(&primary_file.filename)?;

        let (dest_dir, resource_kind, stage) =
            resolve_target_dir_and_kind(&self.paths, &instance.slug, detail.kind);
        tokio::fs::create_dir_all(&dest_dir).await.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: dest_dir.clone(),
                message: err.to_string(),
            })
        })?;

        let installed_at = Utc::now().to_rfc3339();
        let mut jobs = Vec::new();
        let mut installed_files = Vec::new();
        jobs.push(build_download_job(
            format!("{}:{}", detail.slug, chosen.version_number),
            resource_kind,
            primary_file,
            dest_dir.join(&safe_filename),
        ));
        installed_files.push(safe_filename.clone());

        let main_record = InstalledModRecord {
            instance_id: instance.id,
            provider: provider_key.clone(),
            project_id: detail.id.clone(),
            project_slug: detail.slug.clone(),
            project_title: detail.title.clone(),
            content_kind: detail.kind,
            version_id: chosen.id.clone(),
            version_number: chosen.version_number.clone(),
            file_name: safe_filename.clone(),
            file_sha1: primary_file.sha1.clone(),
            file_sha512: primary_file.sha512.clone(),
            installed_as_dep: false,
            installed_at: installed_at.clone(),
        };

        let mut resolved_dep_records: Vec<(
            InstalledModRecord,
            Vec<ore_domain::MarketVersionDependency>,
        )> = Vec::new();
        let mut resolved_dep_meta: HashMap<String, (String, String)> = HashMap::new();
        let mut resolved_dependency_names = Vec::new();

        if detail.kind == MarketContentKind::Mod {
            let mut visited = HashSet::new();
            visited.insert(detail.id.clone());

            let mut queue: VecDeque<(String, Option<String>)> = VecDeque::new();
            for dep in &chosen.dependencies {
                if dep.dependency_type == MarketDependencyKind::Required
                    && let Some(ref pid) = dep.project_id
                    && visited.insert(pid.clone())
                {
                    queue.push_back((pid.clone(), dep.version_id.clone()));
                }
            }

            while let Some((dep_project_id, pinned_ver_id)) = queue.pop_front() {
                if resolved_dep_records.len() >= MAX_TRANSITIVE_DEPENDENCIES {
                    break;
                }

                let (dep_detail_res, dep_versions_res) = tokio::join!(
                    provider.get_project(&dep_project_id, cancel.clone()),
                    provider.list_versions(
                        &dep_project_id,
                        &loader_filter_vec,
                        &[],
                        cancel.clone()
                    ),
                );

                let dep_versions = match dep_versions_res {
                    Ok(v) => v,
                    Err(err) => {
                        warn!(
                            project = %detail.id,
                            dep_project = %dep_project_id,
                            error = %err,
                            "Skipping required dependency resolution after upstream error"
                        );
                        continue;
                    }
                };

                let dep_chosen = pinned_ver_id
                    .as_deref()
                    .and_then(|vid| dep_versions.iter().find(|v| v.id == vid))
                    .or_else(|| {
                        select_best_version(
                            &dep_versions,
                            loader_slug.as_deref(),
                            Some(target_mc),
                            true,
                        )
                    });

                let Some(dep_ver) = dep_chosen else {
                    warn!(
                        project = %detail.id,
                        dep_project = %dep_project_id,
                        "No compatible version found for required dependency"
                    );
                    continue;
                };

                let Some(dep_file) = select_primary_file(dep_ver) else {
                    continue;
                };
                if dep_file.url.trim().is_empty() {
                    warn!(
                        project = %detail.id,
                        dep_project = %dep_project_id,
                        webpage = ?dep_file.fallback_webpage_url,
                        "Skipping required dependency restricted from third-party distribution"
                    );
                    continue;
                }
                let Ok(dep_name) = validate_artifact_filename(&dep_file.filename) else {
                    continue;
                };

                let (dep_slug, dep_title) = match dep_detail_res {
                    Ok(d) => (d.slug, d.title),
                    Err(_) => (dep_project_id.clone(), dep_project_id.clone()),
                };

                if !installed_files.contains(&dep_name) {
                    jobs.push(build_download_job(
                        format!("dep:{dep_project_id}:{}", dep_ver.version_number),
                        ResourceKind::Mod,
                        dep_file,
                        dest_dir.join(&dep_name),
                    ));
                    installed_files.push(dep_name.clone());
                }

                resolved_dep_meta.insert(
                    dep_project_id.clone(),
                    (dep_title.clone(), dep_name.clone()),
                );
                if !resolved_dependency_names.contains(&dep_title) {
                    resolved_dependency_names.push(dep_title.clone());
                }

                for sub_dep in &dep_ver.dependencies {
                    if sub_dep.dependency_type == MarketDependencyKind::Required
                        && let Some(ref sub_pid) = sub_dep.project_id
                        && visited.insert(sub_pid.clone())
                    {
                        queue.push_back((sub_pid.clone(), sub_dep.version_id.clone()));
                    }
                }

                resolved_dep_records.push((
                    InstalledModRecord {
                        instance_id: instance.id,
                        provider: provider_key.clone(),
                        project_id: dep_project_id,
                        project_slug: dep_slug,
                        project_title: dep_title,
                        content_kind: MarketContentKind::Mod,
                        version_id: dep_ver.id.clone(),
                        version_number: dep_ver.version_number.clone(),
                        file_name: dep_name,
                        file_sha1: dep_file.sha1.clone(),
                        file_sha512: dep_file.sha512.clone(),
                        installed_as_dep: true,
                        installed_at: installed_at.clone(),
                    },
                    dep_ver.dependencies.clone(),
                ));
            }
        }

        let build_edges = |parent_project_id: &str,
                           raw_deps: &[ore_domain::MarketVersionDependency]|
         -> Vec<InstalledModDependencyEdge> {
            let mut edges = Vec::new();
            let mut seen_edge = HashSet::new();
            for dep in raw_deps {
                let Some(ref dep_pid) = dep.project_id else {
                    continue;
                };
                if dep_pid.trim().is_empty() || !seen_edge.insert(dep_pid.clone()) {
                    continue;
                }
                let meta = resolved_dep_meta.get(dep_pid);
                edges.push(InstalledModDependencyEdge {
                    instance_id: instance.id,
                    provider: provider_key.clone(),
                    project_id: parent_project_id.to_owned(),
                    dep_project_id: dep_pid.clone(),
                    dep_version_id: dep.version_id.clone(),
                    dep_project_title: meta
                        .map(|(t, _)| t.clone())
                        .or_else(|| dep.project_title.clone()),
                    dep_file_name: meta.map(|(_, f)| f.clone()),
                    dependency_type: dep.dependency_type,
                });
            }
            edges
        };

        for (dep_rec, dep_raw_deps) in &resolved_dep_records {
            let dep_edges = build_edges(&dep_rec.project_id, dep_raw_deps);
            self.mod_deps
                .upsert_mod_with_dependencies(dep_rec, &dep_edges)
                .await?;
        }
        let main_edges = build_edges(&main_record.project_id, &chosen.dependencies);
        self.mod_deps
            .upsert_mod_with_dependencies(&main_record, &main_edges)
            .await?;

        let resolved_dependencies = resolved_dep_records.len() as u32;
        let plan_title_loc = if resolved_dependencies > 0 {
            LocalizedText::new(
                "tasks.title.install_content_with_deps",
                format!(
                    "Install {} ({}) + {} dep(s) -> {}",
                    detail.title, chosen.version_number, resolved_dependencies, instance.name
                ),
            )
            .with_param("title", detail.title.clone())
            .with_param("version", chosen.version_number.clone())
            .with_param("deps", resolved_dependencies)
            .with_param("instance", instance.name.clone())
        } else {
            LocalizedText::new(
                "tasks.title.install_content",
                format!(
                    "Install {} ({}) -> {}",
                    detail.title, chosen.version_number, instance.name
                ),
            )
            .with_param("title", detail.title.clone())
            .with_param("version", chosen.version_number.clone())
            .with_param("instance", instance.name.clone())
        };

        let plan = DownloadPlan::new_localized(plan_title_loc, resource_kind)
            .with_instance_id(instance.id)
            .add_stage(stage, jobs);

        let task_id = self.downloads.submit_plan(plan)?;
        info!(
            task_id = %task_id,
            provider = %provider_key,
            project = %detail.slug,
            version = %chosen.version_number,
            instance = %instance.name,
            files = installed_files.len(),
            deps = resolved_dependencies,
            "Enqueued marketplace content download plan & persisted dependency graph to SQLite"
        );

        Ok(MarketInstallOutcome {
            task_id,
            project_id: detail.id,
            project_title: detail.title,
            version_id: chosen.id,
            version_number: chosen.version_number,
            instance_id: instance.id,
            instance_name: instance.name,
            installed_files,
            resolved_dependencies,
            resolved_dependency_names,
        })
    }

    /// Downloads & parses a `.mrpack` modpack from the active provider, creates a brand-new
    /// Minecraft Java instance matching the pack's declared game version & mod loader, and
    /// enqueues background override extraction, mod downloads, and core runtime deployment.
    pub async fn install_modpack_as_instance(
        &self,
        provider_id: Option<&str>,
        project_id: &str,
        explicit_version_id: Option<&str>,
        instance_name: Option<&str>,
        folder_name: Option<&str>,
    ) -> OreResult<ModpackInstallOutcome> {
        let provider = self.resolve_provider(provider_id)?;
        install_modpack_as_instance(
            ModpackInstallContext {
                provider,
                modpack_adapters: self.modpack_adapters.clone(),
                instance_repo: self.instances.clone(),
                instance_service: self.instance_service.clone(),
                downloads: self.downloads.clone(),
                tasks: self.tasks.clone(),
                events: self.events.clone(),
                paths: &self.paths,
            },
            ModpackInstallRequest {
                project_id,
                explicit_version_id,
                instance_name,
                folder_name,
            },
        )
        .await
    }
}

fn filter_categories_by_kind(
    categories: Vec<MarketCategory>,
    kind: Option<MarketContentKind>,
) -> Vec<MarketCategory> {
    let Some(target) = kind else {
        return categories;
    };
    categories
        .into_iter()
        .filter(|cat| cat.kind == target)
        .collect()
}

fn extract_instance_runtime(instance: &Instance) -> OreResult<(ModLoaderKind, String)> {
    match &instance.edition_config {
        EditionInstanceConfig::Java(_) => Ok((instance.loader_kind, instance.game_version.clone())),
        EditionInstanceConfig::Bedrock(_) => Err(OreError::Validation(format!(
            "Instance \"{}\" is a Bedrock instance and does not support Java marketplace content.",
            instance.name
        ))),
    }
}

fn resolve_target_dir_and_kind(
    paths: &AppPaths,
    instance_slug: &str,
    kind: MarketContentKind,
) -> (PathBuf, ResourceKind, TaskStage) {
    let base = paths.instance_dir(instance_slug);
    match kind {
        MarketContentKind::Mod => (
            base.join("mods"),
            ResourceKind::Mod,
            TaskStage::DownloadingMods,
        ),
        MarketContentKind::Shader => (
            base.join("shaderpacks"),
            ResourceKind::ShaderPack,
            TaskStage::DownloadingResources,
        ),
        MarketContentKind::ResourcePack => (
            base.join("resourcepacks"),
            ResourceKind::ResourcePack,
            TaskStage::DownloadingResources,
        ),
        MarketContentKind::Modpack => (
            base.join("modpacks"),
            ResourceKind::Modpack,
            TaskStage::DownloadingResources,
        ),
    }
}

fn build_download_job(
    id: String,
    resource_kind: ResourceKind,
    file: &ore_domain::MarketVersionFile,
    dest_path: PathBuf,
) -> DownloadJob {
    let mut job = DownloadJob::new(id, resource_kind, file.url.clone(), dest_path);
    if file.size > 0 {
        job = job.with_size(file.size);
    }
    if let Some(ref sha512) = file.sha512
        && !sha512.trim().is_empty()
    {
        job = job.with_sha512(sha512.clone());
    }
    if let Some(ref sha1) = file.sha1
        && !sha1.trim().is_empty()
    {
        job = job.with_sha1(sha1.clone());
    }
    job
}
