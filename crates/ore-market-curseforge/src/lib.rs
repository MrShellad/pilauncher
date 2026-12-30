//! CurseForge Core API v1 marketplace adapter (**L2**) for OreLauncher.
//!
//! Connects to `https://api.curseforge.com/v1` via [`ore_ports::Downloader`] using
//! an injected API key (`ORE_CURSEFORGE_API_KEY`, wrapped in [`ore_domain::Redacted`]).
//! Never embeds third-party keys or bypasses author distribution restrictions.

mod cfpack;
mod client;
mod env_config;
mod models;
mod query;

pub use cfpack::{
    CfpackFileRef, CfpackManifest, CurseForgeModpackAdapter, extract_cfpack_overrides_blocking,
    parse_cfpack_file, parse_cfpack_manifest_json, resolve_cfpack_loader,
};
pub use client::{CURSEFORGE_API_V1_BASE, CurseForgeMarketClient};
pub use env_config::{parse_dotenv_api_key, resolve_curseforge_api_key};
pub use ore_domain::{
    CurseForgeMurmur2Hasher, compute_curseforge_fingerprint, sanitize_relative_path,
    select_best_version, select_primary_file, validate_artifact_filename,
};
pub use query::{
    CURSEFORGE_CLASS_MODPACKS, CURSEFORGE_CLASS_MODS, CURSEFORGE_CLASS_RESOURCE_PACKS,
    CURSEFORGE_CLASS_SHADERS, CURSEFORGE_MAX_PAGE_SIZE, CURSEFORGE_MAX_PAGINATION_WINDOW,
    CURSEFORGE_MINECRAFT_GAME_ID, build_search_url, cf_loader_id_to_slug, class_id_to_content_kind,
    content_kind_to_class_id, loader_slug_to_cf_id, sort_order_to_cf_field,
};
