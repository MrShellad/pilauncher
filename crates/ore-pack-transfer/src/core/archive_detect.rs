//! Pure ZIP entry-list format sniffing for local modpack archives (**L2 pure core**, zero IO).

use std::collections::HashSet;

use ore_domain::LocalPackFormat;

/// Detected local modpack format and optional single-folder wrapper prefix inside the ZIP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedArchiveFormat {
    /// Matched modpack format.
    pub format: LocalPackFormat,
    /// Optional leading directory prefix (e.g. `"MyPack/"` or `""` for root-level manifests).
    pub root_prefix: String,
}

/// Detects the modpack format from raw ZIP entry names (supports root manifests and 1-level wrapper folders).
pub fn detect_format_from_entries<I, S>(entry_names: I) -> Option<DetectedArchiveFormat>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let normalized: Vec<String> = entry_names
        .into_iter()
        .map(|s| {
            s.as_ref()
                .replace('\\', "/")
                .trim_start_matches("./")
                .to_owned()
        })
        .filter(|s| !s.is_empty())
        .collect();

    let name_set: HashSet<&str> = normalized.iter().map(String::as_str).collect();

    if let Some(fmt) = match_at_prefix(&name_set, "") {
        return Some(DetectedArchiveFormat {
            format: fmt,
            root_prefix: String::new(),
        });
    }

    // Check if all entries live inside a single top-level wrapper folder (common for MultiMC/Prism & MCBBS zips).
    let mut top_dirs: HashSet<&str> = HashSet::new();
    for entry in &normalized {
        if let Some((first, _)) = entry.split_once('/')
            && !first.is_empty()
            && first != "__MACOSX"
        {
            top_dirs.insert(first);
        }
    }
    if top_dirs.len() == 1
        && let Some(only_dir) = top_dirs.into_iter().next()
    {
        let prefix = format!("{only_dir}/");
        if let Some(fmt) = match_at_prefix(&name_set, &prefix) {
            return Some(DetectedArchiveFormat {
                format: fmt,
                root_prefix: prefix,
            });
        }
    }

    None
}

fn match_at_prefix(names: &HashSet<&str>, prefix: &str) -> Option<LocalPackFormat> {
    let has = |file: &str| -> bool {
        if prefix.is_empty() {
            names.contains(file)
        } else {
            let full = format!("{prefix}{file}");
            names.contains(full.as_str())
        }
    };

    if has("pipack.index.json") {
        return Some(LocalPackFormat::Pipack);
    }
    if has("modrinth.index.json") {
        return Some(LocalPackFormat::ModrinthMrpack);
    }
    if has("mcbbs.packmeta") {
        return Some(LocalPackFormat::McbbsZip);
    }
    if has("manifest.json") {
        return Some(LocalPackFormat::CurseForgeZip);
    }
    if has("mmc-pack.json") && has("instance.cfg") {
        return Some(LocalPackFormat::MultiMcZip);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_all_five_formats_including_wrapped_mmc() {
        assert_eq!(
            detect_format_from_entries(["pipack.index.json", "pipack/theme.json"]),
            Some(DetectedArchiveFormat {
                format: LocalPackFormat::Pipack,
                root_prefix: String::new(),
            })
        );
        assert_eq!(
            detect_format_from_entries(["modrinth.index.json", "overrides/options.txt"]),
            Some(DetectedArchiveFormat {
                format: LocalPackFormat::ModrinthMrpack,
                root_prefix: String::new(),
            })
        );
        assert_eq!(
            detect_format_from_entries(["manifest.json", "overrides/config/a.toml"]),
            Some(DetectedArchiveFormat {
                format: LocalPackFormat::CurseForgeZip,
                root_prefix: String::new(),
            })
        );
        assert_eq!(
            detect_format_from_entries([
                "MyPrismPack/mmc-pack.json",
                "MyPrismPack/instance.cfg",
                "MyPrismPack/.minecraft/options.txt",
            ]),
            Some(DetectedArchiveFormat {
                format: LocalPackFormat::MultiMcZip,
                root_prefix: "MyPrismPack/".to_owned(),
            })
        );
        assert_eq!(
            detect_format_from_entries(["mcbbs.packmeta", "overrides/mods/a.jar"]),
            Some(DetectedArchiveFormat {
                format: LocalPackFormat::McbbsZip,
                root_prefix: String::new(),
            })
        );
    }
}
