//! Minecraft: Java Edition deployment, Forge/NeoForge installer & processor execution,
//! native extraction, launch argument building, crash diagnostics, and process supervision (**L2**).
//!
//! All external dependencies (`JavaMetadataSource`, `Downloader`, `JavaProcessSpawner`,
//! `JavaBinaryResolver`) are injected via `ore-ports` traits so this crate stays completely
//! decoupled from sibling L2 crates.

pub mod core;
pub mod paths;
pub mod platform;
pub mod runtime;

pub use core::adapters::{JavaContentArchiveInspector, JavaInstanceFilesystemGuard};
pub use core::args::{
    JavaLaunchBuildInput, LaunchTargetOs, build_launch_command, redact_launch_args,
};
pub use core::crash::analyze_exit;
pub use core::deploy::{
    DEPLOYMENT_STAMP_FILE, InstanceDeploymentStamp, cleanup_incomplete_version_dir,
    instance_has_preserved_user_data, materialize_legacy_assets, remove_instance_dir_safely,
    scaffold_instance_dirs, verify_deployment_files,
};
pub use core::mods::{
    ParsedModDescriptor, cache_icon_bytes_to_dir, extract_mod_jar_icon_blocking,
    inspect_mod_jar_blocking, mod_filename_stem, parse_fabric_mod_json, parse_forge_mods_toml,
    parse_manifest_impl_version, parse_quilt_mod_json,
};
pub use core::natives::{extract_natives_blocking, should_extract_native_entry};
pub use core::packs::{
    ParsedPackMcmeta, extract_pack_icon_blocking, inspect_content_pack_blocking,
    pack_filename_stem, parse_pack_mcmeta, strip_mc_formatting_codes,
};
pub use core::panorama_catalog::{
    LocalPanoramaCatalog, inspect_asset_index_for_panorama, inspect_dir_for_panorama,
    inspect_zip_for_panorama, parse_active_resource_packs_from_options,
};
pub use core::processors::{
    ProcessorRunContext, extract_installer_entries_blocking, read_jar_main_class,
    resolve_maven_coord_path, resolve_processor_args, run_loader_processors,
    verify_processor_outputs_blocking,
};
pub use paths::JavaEditionPaths;
pub use platform::{default_headless_runner, default_process_spawner, default_renderer_catalog};
pub use runtime::JavaEditionRuntime;
