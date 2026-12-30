//! Strict domain bounds validation executed before persisting [`AppSettings`].

use ore_domain::{
    AppSettings, DiagnosticsSettings, MAX_CONCURRENT_WRITES, MAX_DOWNLOAD_CONCURRENCY,
    MAX_PANORAMA_ROTATION_SPEED, MAX_STICK_DEADZONE_PCT, MIN_CONCURRENT_WRITES,
    MIN_DOWNLOAD_CONCURRENCY, MIN_PANORAMA_ROTATION_SPEED, MIN_STICK_DEADZONE_PCT, OreError,
    OreResult,
};

pub(super) fn validate_settings(settings: &AppSettings) -> OreResult<()> {
    if !DiagnosticsSettings::is_valid_retention_days(settings.diagnostics.log_retention_days) {
        return Err(OreError::Validation(format!(
            "log_retention_days must be one of 3, 7, or 30: {}",
            settings.diagnostics.log_retention_days
        )));
    }
    if !(MIN_STICK_DEADZONE_PCT..=MAX_STICK_DEADZONE_PCT)
        .contains(&settings.input.stick_deadzone_pct)
    {
        return Err(OreError::Validation(format!(
            "stick_deadzone_pct must be within {MIN_STICK_DEADZONE_PCT}..={MAX_STICK_DEADZONE_PCT}: {}",
            settings.input.stick_deadzone_pct
        )));
    }
    if !(0.5..=4.0).contains(&settings.appearance.ui_scale) {
        return Err(OreError::Validation(format!(
            "ui_scale out of allowed range 0.5..=4.0: {}",
            settings.appearance.ui_scale
        )));
    }
    let bd = &settings.appearance.backdrop;
    if !bd.panorama_rotation_speed.is_finite()
        || !(MIN_PANORAMA_ROTATION_SPEED..=MAX_PANORAMA_ROTATION_SPEED)
            .contains(&bd.panorama_rotation_speed)
    {
        return Err(OreError::Validation(format!(
            "panorama_rotation_speed out of allowed range {MIN_PANORAMA_ROTATION_SPEED}..={MAX_PANORAMA_ROTATION_SPEED}: {}",
            bd.panorama_rotation_speed
        )));
    }
    if !bd.panorama_blur.is_finite() || !(0.0..=1.0).contains(&bd.panorama_blur) {
        return Err(OreError::Validation(format!(
            "panorama_blur out of allowed range 0.0..=1.0: {}",
            bd.panorama_blur
        )));
    }
    if !bd.parallax_strength.is_finite() || !(0.0..=1.0).contains(&bd.parallax_strength) {
        return Err(OreError::Validation(format!(
            "parallax_strength out of allowed range 0.0..=1.0: {}",
            bd.parallax_strength
        )));
    }
    if !(MIN_DOWNLOAD_CONCURRENCY..=MAX_DOWNLOAD_CONCURRENCY)
        .contains(&settings.download.max_concurrency)
    {
        return Err(OreError::Validation(format!(
            "max_concurrency must be within {MIN_DOWNLOAD_CONCURRENCY}..={MAX_DOWNLOAD_CONCURRENCY}: {}",
            settings.download.max_concurrency
        )));
    }
    if !(MIN_CONCURRENT_WRITES..=MAX_CONCURRENT_WRITES)
        .contains(&settings.download.max_concurrent_writes)
    {
        return Err(OreError::Validation(format!(
            "max_concurrent_writes must be within {MIN_CONCURRENT_WRITES}..={MAX_CONCURRENT_WRITES}: {}",
            settings.download.max_concurrent_writes
        )));
    }
    if settings.download.max_retries == 0 || settings.download.max_retries > 10 {
        return Err(OreError::Validation(format!(
            "max_retries must be within 1..=10: {}",
            settings.download.max_retries
        )));
    }
    if let Some(ref custom_url) = settings.download.custom_mirror_url
        && !custom_url.starts_with("http://")
        && !custom_url.starts_with("https://")
    {
        return Err(OreError::Validation(format!(
            "custom_mirror_url must start with http:// or https://: {custom_url}"
        )));
    }
    if let Some(port) = settings.download.proxy_port
        && port == 0
    {
        return Err(OreError::Validation(
            "proxy_port must be within 1..=65535".to_owned(),
        ));
    }
    if !(512..=65536).contains(&settings.java.default_memory_max_mb) {
        return Err(OreError::Validation(format!(
            "default_memory_max_mb must be within 512..=65536: {}",
            settings.java.default_memory_max_mb
        )));
    }
    if settings.java.default_memory_min_mb < 128
        || settings.java.default_memory_min_mb > settings.java.default_memory_max_mb
    {
        return Err(OreError::Validation(format!(
            "default_memory_min_mb ({}) must be within 128..={}",
            settings.java.default_memory_min_mb, settings.java.default_memory_max_mb
        )));
    }
    if let Some(width) = settings.java.default_window_width
        && !(320..=7680).contains(&width)
    {
        return Err(OreError::Validation(format!(
            "default_window_width must be within 320..=7680: {width}"
        )));
    }
    if let Some(height) = settings.java.default_window_height
        && !(240..=4320).contains(&height)
    {
        return Err(OreError::Validation(format!(
            "default_window_height must be within 240..=4320: {height}"
        )));
    }
    Ok(())
}
