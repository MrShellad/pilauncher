//! NSH `#[module]` surfaces exposed under `"ore/launcher"`, organized by domain.

mod accounts;
mod app;
mod audio;
mod backdrop;
mod diagnostics;
mod downloads;
mod input;
mod instances;
mod java;
mod market;
mod mods;
mod pack_transfer;
mod packs;
mod screenshots;
mod settings;
mod storage;
mod tasks;
mod versions;

use uuid::Uuid;

use crate::platform::normalize_host_data_root;

pub use accounts::LauncherAccounts;
pub use app::LauncherApp;
pub use audio::LauncherAudio;
pub use backdrop::LauncherBackdrop;
pub use diagnostics::LauncherDiagnostics;
pub use downloads::LauncherDownloads;
pub use input::LauncherInput;
pub use instances::LauncherInstances;
pub use java::LauncherJava;
pub use market::LauncherMarket;
pub use mods::LauncherMods;
pub use pack_transfer::LauncherPackTransfer;
pub use packs::LauncherPacks;
pub use screenshots::LauncherScreenshots;
pub use settings::LauncherSettings;
pub use storage::LauncherStorage;
pub use tasks::LauncherTasks;
pub use versions::LauncherVersions;

fn host_data_root() -> Option<std::path::PathBuf> {
    nsh_core::data_dir().map(normalize_host_data_root)
}

fn parse_optional_instance_uuid(raw: Option<String>) -> Result<Option<Uuid>, String> {
    let Some(trimmed) = raw.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    Uuid::parse_str(trimmed)
        .map(Some)
        .map_err(|err| format!("invalid instance UUID `{trimmed}`: {err}"))
}
