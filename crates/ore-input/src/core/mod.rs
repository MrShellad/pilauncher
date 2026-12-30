//! Pure, IO-free input filtering, glyph detection, gyro parallax, and SteamOS environment logic.

pub mod android_gamepad;
pub mod glyph_detect;
pub mod gyro;
pub mod steamos;
pub mod stick_filter;

pub use android_gamepad::{
    AndroidGamepadEvent, AndroidGamepadEventKind, AndroidGamepadProcessor,
    parse_android_gamepad_frame,
};
pub use glyph_detect::detect_glyph_style;
pub use gyro::{GyroParallaxFilter, GyroParallaxSample};
pub use steamos::{detect_steam_os_env, detect_steam_os_env_from};
pub use stick_filter::{DirectionFilterState, RightStickScrollState};
