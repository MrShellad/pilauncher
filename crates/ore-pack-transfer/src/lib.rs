//! Bidirectional modpack archive transfer (`.pipack`, `.mrpack`, CurseForge `.zip`,
//! MultiMC/Prism `.zip`, MCBBS `.zip`) and read-only external launcher migration (**L2**).

pub mod archive;
pub mod core;
pub mod launchers;
pub mod platform;

pub use archive::DefaultPackArchiveCodec;
pub use core::copy_filter::{
    is_blacklisted_relative_path, is_default_export_selected, is_exportable_top_entry,
    should_copy_external_path,
};
pub use core::path_guard::{
    is_safe_https_url, probe_image_dimensions_bytes, probe_image_dimensions_file,
};
pub use core::pipack_codec::{parse_and_validate_pipack_theme, summarize_pipack_theme};
pub use launchers::{
    AtGdLauncherAdapter, CurseForgeAppAdapter, DotMinecraftAdapter, ModrinthAppAdapter,
    PrismMmcAdapter, default_external_launcher_adapters,
};
