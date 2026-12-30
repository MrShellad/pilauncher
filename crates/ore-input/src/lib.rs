//! Cross-platform native gamepad ingestion, analog filtering, and SteamOS detection (**L2**).
//!
//! All hardware polling stays isolated inside [`platform`], while deadzone hysteresis,
//! hold-to-repeat cadence, glyph detection, and SteamOS environment classification live
//! in pure, deterministic functions under [`core`].

pub mod config;
pub mod core;
pub mod platform;
pub mod service;

pub use config::InputConfig;
pub use core::{
    GyroParallaxFilter, GyroParallaxSample, detect_glyph_style, detect_steam_os_env,
    detect_steam_os_env_from,
};
pub use service::OreInputService;
