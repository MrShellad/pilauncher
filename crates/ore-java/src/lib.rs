//! Cross-platform Java runtime discovery, inspection, matching, and managed JRE downloads.
//!
//! # Attribution & License
//! Platform search path conventions (Windows Registry / Program Files, macOS JavaVirtualMachines,
//! Linux `/usr/lib/jvm`) and Java major version parsing concepts are informed by
//! Modrinth App (`packages/app-lib/src/util/jre.rs`, https://github.com/modrinth/code),
//! licensed under GNU GPL v3.0-only (Copyright © Rinth, Inc. and contributors).
//!
//! # Modifications for OreLauncher
//! - Decoupled into a standalone L2 crate implementing `ore_ports::JavaManager` with zero global state.
//! - Replaced external helper-JAR probing with pure `<java_home>/release` +
//!   `java -XshowSettings:properties -version` inspection and table-driven parser tests.
//! - Added multi-provider managed JRE downloads (Eclipse Adoptium, Mojang Runtime Manifest, Azul Zulu)
//!   with cryptographic verification and safe archive extraction.

pub mod core;
mod download;
mod platform;
mod service;

pub use core::android_layout::{
    AndroidJreLayout, collect_android_jre_candidates, inspect_android_jre_without_execve,
    resolve_android_jre_layout,
};
pub use core::matcher::{select_best_runtime, sort_runtimes};
pub use core::parser::{
    ParsedJavaInfo, extract_major_version, parse_cpu_arch, parse_java_major_label,
    parse_java_properties_output, parse_java_version_banner, parse_release_file,
};
pub use service::DefaultJavaManager;
