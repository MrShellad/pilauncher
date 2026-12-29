//! Forge / NeoForge installer archive extraction and post-download Java processor runner.
//!
//! # Attribution & License
//! Processor `Main-Class` lookup from `META-INF/MANIFEST.MF`, `[maven:coord]` + `{KEY}`
//! variable substitution, and client-side processor execution semantics are informed by
//! Modrinth App (`packages/app-lib/src/launcher/mod.rs` & `packages/app-lib/src/launcher/args.rs`,
//! https://github.com/modrinth/code), licensed under GNU GPL v3.0-only
//! (Copyright © Rinth, Inc. and contributors).

mod resolve;
mod runner;

pub use resolve::{
    read_jar_main_class, resolve_maven_coord_path, resolve_processor_args,
    verify_processor_outputs_blocking,
};
pub use runner::{ProcessorRunContext, extract_installer_entries_blocking, run_loader_processors};
