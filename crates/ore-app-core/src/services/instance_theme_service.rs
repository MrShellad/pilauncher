//! Instance-scoped `.pipack` visual theme loader, validator, and FileStamp cache (**L3**).
//!
//! Resolves `instances/<slug>/pipack/theme.json` for the currently selected Home instance while
//! strictly honoring user sovereignty settings (`allow_instance_pack_theme`, `backdrop.mode`,
//! `show_home_skin_3d`, and `reduced_motion`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use ore_domain::{
    BackdropMode, MAX_PIPACK_HOME_LINKS, MIN_PIPACK_PARALLAX_LAYERS, OreResult,
    PIPACK_THEME_SCHEMA_VERSION, PipackBackdropKind, PipackHeroAlign, PipackHomeLayoutPreset,
    PipackThemeManifest, ResolvedInstanceBackdrop, ResolvedInstanceHero,
    ResolvedInstanceHomeLayout, ResolvedInstanceTheme, ResolvedParallaxLayer, ResolvedThemeLink,
    sanitize_relative_path,
};
use ore_ports::InstanceRepository;
use parking_lot::Mutex;
use uuid::Uuid;

use crate::paths::AppPaths;
use crate::services::SettingsService;
use crate::services::backdrop_service::PANORAMA_FACE_NAMES;
use crate::services::screenshot_service::{local_path_to_file_uri, parse_image_dimensions};

#[derive(Debug, Clone, PartialEq, Eq)]
struct ThemeFileStamp {
    len: u64,
    modified: Option<SystemTime>,
}

type ThemeCacheMap =
    HashMap<(Uuid, String), (Option<ThemeFileStamp>, Option<ResolvedInstanceTheme>)>;

/// Resolves and caches declarative `.pipack` themes stored in `instances/<slug>/pipack/`.
pub struct InstanceThemeService {
    instances: Arc<dyn InstanceRepository>,
    settings: Arc<SettingsService>,
    paths: AppPaths,
    cache: Mutex<ThemeCacheMap>,
}

impl InstanceThemeService {
    /// Creates a new [`InstanceThemeService`].
    pub fn new(
        instances: Arc<dyn InstanceRepository>,
        settings: Arc<SettingsService>,
        paths: AppPaths,
    ) -> Self {
        Self {
            instances,
            settings,
            paths,
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// Invalidates cached theme resolution for `instance_id` (or all instances if `None`).
    pub fn invalidate(&self, instance_id: Option<Uuid>) {
        let mut guard = self.cache.lock();
        match instance_id {
            Some(id) => guard.retain(|(k_id, _), _| *k_id != id),
            None => guard.clear(),
        }
    }

    /// Resolves the active `.pipack` visual theme for `instance_id` and `locale`.
    ///
    /// Returns `Ok(None)` when:
    /// - The user disabled `allow_instance_pack_theme` in Appearance settings;
    /// - The instance does not exist or has no `instances/<slug>/pipack/theme.json`;
    /// - The theme manifest is invalid (graceful fallback to default OreLauncher visuals).
    pub async fn resolve_for_instance(
        &self,
        instance_id: Uuid,
        locale: &str,
    ) -> OreResult<Option<ResolvedInstanceTheme>> {
        let app_settings = self.settings.load().await?;
        if !app_settings.appearance.allow_instance_pack_theme {
            return Ok(None);
        }
        let backdrop_allowed = !matches!(app_settings.appearance.backdrop.mode, BackdropMode::Off);

        let Some(inst) = self.instances.get(instance_id).await? else {
            return Ok(None);
        };

        let pipack_dir = self.paths.instance_dir(&inst.slug).join("pipack");
        let locale_key = locale.trim().to_owned();
        let cache_key = (instance_id, locale_key.clone());

        let theme_file = pipack_dir.join("theme.json");
        let current_stamp = tokio::fs::metadata(&theme_file)
            .await
            .ok()
            .map(|m| ThemeFileStamp {
                len: m.len(),
                modified: m.modified().ok(),
            });

        if let Some((cached_stamp, cached_theme)) = self.cache.lock().get(&cache_key).cloned()
            && cached_stamp == current_stamp
        {
            return Ok(apply_backdrop_gate(cached_theme, backdrop_allowed));
        }

        if current_stamp.is_none() {
            self.cache.lock().insert(cache_key, (None, None));
            return Ok(None);
        }

        let dir_clone = pipack_dir.clone();
        let loc_clone = locale_key.clone();
        let resolved = tokio::task::spawn_blocking(move || {
            resolve_theme_blocking(instance_id, &dir_clone, &loc_clone)
        })
        .await
        .unwrap_or(None);

        self.cache
            .lock()
            .insert(cache_key, (current_stamp, resolved.clone()));

        Ok(apply_backdrop_gate(resolved, backdrop_allowed))
    }
}

fn apply_backdrop_gate(
    theme: Option<ResolvedInstanceTheme>,
    backdrop_allowed: bool,
) -> Option<ResolvedInstanceTheme> {
    let mut t = theme?;
    if !backdrop_allowed {
        t.backdrop = None;
    }
    Some(t)
}

fn resolve_theme_blocking(
    instance_id: Uuid,
    pipack_dir: &Path,
    locale: &str,
) -> Option<ResolvedInstanceTheme> {
    let raw = std::fs::read_to_string(pipack_dir.join("theme.json")).ok()?;
    let mut manifest: PipackThemeManifest =
        serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()?;
    if manifest.schema_version != PIPACK_THEME_SCHEMA_VERSION {
        return None;
    }
    manifest.sanitize_bounds();

    let backdrop = manifest
        .backdrop
        .as_ref()
        .and_then(|bd| resolve_backdrop(pipack_dir, bd));
    let hero = manifest
        .hero
        .as_ref()
        .and_then(|h| resolve_hero(pipack_dir, h, locale));
    let home_layout = manifest
        .home_layout
        .as_ref()
        .map(|l| resolve_home_layout(pipack_dir, l, locale));

    let (bgm_file_path, bgm_default_gain) = match manifest.audio.as_ref() {
        Some(audio) => {
            let p = safe_child_file(pipack_dir, &audio.bgm_file);
            if p.is_some() {
                (p, Some(audio.default_gain))
            } else {
                (None, None)
            }
        }
        None => (None, None),
    };

    if backdrop.is_none() && hero.is_none() && home_layout.is_none() && bgm_file_path.is_none() {
        return None;
    }

    Some(ResolvedInstanceTheme {
        instance_id,
        theme_id: manifest.theme_id,
        backdrop,
        hero,
        home_layout,
        bgm_file_path,
        bgm_default_gain,
    })
}

fn safe_child_file(pipack_dir: &Path, rel: &str) -> Option<PathBuf> {
    let clean = sanitize_relative_path(rel).ok()?;
    let candidate = pipack_dir.join(clean);
    let meta = std::fs::symlink_metadata(&candidate).ok()?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return None;
    }
    Some(candidate)
}

fn safe_child_dir(pipack_dir: &Path, rel: &str) -> Option<PathBuf> {
    let clean = sanitize_relative_path(rel).ok()?;
    let candidate = pipack_dir.join(clean);
    let meta = std::fs::symlink_metadata(&candidate).ok()?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return None;
    }
    Some(candidate)
}

fn resolve_backdrop(
    pipack_dir: &Path,
    bd: &ore_domain::PipackBackdropConfig,
) -> Option<ResolvedInstanceBackdrop> {
    match bd.kind {
        PipackBackdropKind::LayeredParallax => {
            let px = bd.parallax.as_ref()?;
            let mut layers = Vec::new();
            for layer in &px.layers {
                let Some(path) = safe_child_file(pipack_dir, &layer.file) else {
                    continue;
                };
                layers.push(ResolvedParallaxLayer {
                    id: layer.id.clone(),
                    file_uri: local_path_to_file_uri(&path),
                    depth: layer.depth,
                    opacity: layer.opacity,
                });
            }
            if layers.len() < MIN_PIPACK_PARALLAX_LAYERS {
                return None;
            }
            Some(ResolvedInstanceBackdrop {
                kind: PipackBackdropKind::LayeredParallax,
                fallback_color: bd.fallback_color.clone(),
                scrim_strength: bd.scrim_strength,
                max_shift_px: px.max_shift_px,
                vertical_ratio: px.vertical_ratio,
                overscan_px: px.overscan_px,
                overscan_y_px: px.overscan_y_px,
                parallax_layers: layers,
                panorama_dir_path: None,
                panorama_rotation_speed: 1.0,
                panorama_blur: 0.20,
                static_image_uri: None,
                static_parallax_depth: 0.0,
            })
        }
        PipackBackdropKind::Panorama => {
            let pano = bd.panorama.as_ref()?;
            let dir = safe_child_dir(pipack_dir, &pano.panorama_dir)?;
            let complete = PANORAMA_FACE_NAMES
                .iter()
                .all(|face| dir.join(face).is_file());
            if !complete {
                return None;
            }
            Some(ResolvedInstanceBackdrop {
                kind: PipackBackdropKind::Panorama,
                fallback_color: bd.fallback_color.clone(),
                scrim_strength: bd.scrim_strength,
                max_shift_px: 0,
                vertical_ratio: 0.0,
                overscan_px: 0,
                overscan_y_px: 0,
                parallax_layers: Vec::new(),
                panorama_dir_path: Some(dir),
                panorama_rotation_speed: pano.rotation_speed,
                panorama_blur: pano.blur,
                static_image_uri: None,
                static_parallax_depth: 0.0,
            })
        }
        PipackBackdropKind::StaticImage => {
            let img = bd.static_image.as_ref()?;
            let path = safe_child_file(pipack_dir, &img.image_file)?;
            Some(ResolvedInstanceBackdrop {
                kind: PipackBackdropKind::StaticImage,
                fallback_color: bd.fallback_color.clone(),
                scrim_strength: bd.scrim_strength,
                max_shift_px: 26,
                vertical_ratio: 0.5,
                overscan_px: 30,
                overscan_y_px: 16,
                parallax_layers: Vec::new(),
                panorama_dir_path: None,
                panorama_rotation_speed: 1.0,
                panorama_blur: 0.20,
                static_image_uri: Some(local_path_to_file_uri(&path)),
                static_parallax_depth: img.parallax_depth,
            })
        }
    }
}

fn resolve_hero(
    pipack_dir: &Path,
    hero: &ore_domain::PipackHeroConfig,
    locale: &str,
) -> Option<ResolvedInstanceHero> {
    let logo_path = safe_child_file(pipack_dir, &hero.logo_file)?;
    let (intrinsic_width, intrinsic_height) =
        parse_image_dimensions(&logo_path).unwrap_or((2100, 351));

    let (compact_logo_uri, compact_intrinsic_width, compact_intrinsic_height) =
        if let Some(ref compact_rel) = hero.compact_logo_file
            && let Some(compact_path) = safe_child_file(pipack_dir, compact_rel)
        {
            let dims = parse_image_dimensions(&compact_path);
            (
                Some(local_path_to_file_uri(&compact_path)),
                dims.map(|(w, _)| w),
                dims.map(|(_, h)| h),
            )
        } else {
            (None, None, None)
        };

    let tagline = hero
        .tagline
        .as_ref()
        .and_then(|t| t.resolve(locale))
        .map(|s| s.chars().take(64).collect::<String>());

    Some(ResolvedInstanceHero {
        logo_uri: local_path_to_file_uri(&logo_path),
        intrinsic_width: intrinsic_width.max(1),
        intrinsic_height: intrinsic_height.max(1),
        compact_logo_uri,
        compact_intrinsic_width,
        compact_intrinsic_height,
        max_width: hero.max_width,
        optical_left_trim_ratio: hero.optical_left_trim_ratio,
        tagline,
        show_version_badge: hero.show_version_badge,
    })
}

fn resolve_home_layout(
    pipack_dir: &Path,
    layout: &ore_domain::PipackHomeLayoutConfig,
    locale: &str,
) -> ResolvedInstanceHomeLayout {
    let default_align = match layout.preset {
        PipackHomeLayoutPreset::EditorialLeft => PipackHeroAlign::Left,
        PipackHomeLayoutPreset::ShowcaseRight => PipackHeroAlign::Right,
        PipackHomeLayoutPreset::ClassicBedrock | PipackHomeLayoutPreset::CinematicBottom => {
            PipackHeroAlign::Center
        }
    };
    let hero_align = layout.hero_align.unwrap_or(default_align);

    let notes_markdown = layout
        .notes_doc
        .as_ref()
        .and_then(|doc| doc.resolve(locale))
        .and_then(|rel| safe_child_file(pipack_dir, rel))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|s| s.chars().take(32_000).collect::<String>());

    let links = layout
        .links
        .iter()
        .filter(|item| {
            let u = item.url.trim();
            u.starts_with("https://") && !u.chars().any(|c| c.is_whitespace() || c.is_control())
        })
        .take(MAX_PIPACK_HOME_LINKS)
        .filter_map(|item| {
            let label = item.label.resolve(locale)?.chars().take(32).collect();
            Some(ResolvedThemeLink {
                label,
                url: item.url.trim().to_owned(),
                icon: item
                    .icon
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| "external-link".to_owned()),
            })
        })
        .collect();

    ResolvedInstanceHomeLayout {
        preset: layout.preset,
        hero_align,
        stats_visibility: layout.stats_visibility,
        skin_3d_visibility: layout.skin_3d_visibility,
        notes_markdown,
        links,
    }
}
