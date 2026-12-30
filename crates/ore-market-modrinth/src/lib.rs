//! Modrinth Labrinth v2 marketplace adapter (**L2**) for OreLauncher.
//!
//! Connects to the public Modrinth v2 REST API (`https://api.modrinth.com/v2`) via
//! [`ore_ports::Downloader`] without embedding any Modrinth brand assets or private
//! client identifiers.

mod client;
mod models;
mod mrpack;
mod query;

pub use client::{MODRINTH_API_V2_BASE, ModrinthMarketClient};
pub use mrpack::{
    MrpackFileEntry, MrpackManifest, MrpackModpackAdapter, extract_mrpack_overrides_blocking,
    parse_mrpack_file, parse_mrpack_index_json, resolve_mrpack_loader,
};
pub use ore_domain::{
    sanitize_relative_path, select_best_version, select_primary_file, validate_artifact_filename,
};
pub use query::{build_search_url, split_loaders_and_categories};
