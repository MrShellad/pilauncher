//! Pure / blocking helpers for Forge / NeoForge processors: Maven coordinate path resolution,
//! `[coord]` + `{KEY}` argument substitution, RFC-unfolded `MANIFEST.MF` `Main-Class` reading,
//! and SHA-1 output verification for idempotent caching.

use std::collections::BTreeMap;
use std::io::{BufRead as _, BufReader, Read as _};
use std::path::{Path, PathBuf};

use ore_domain::{OreError, OreResult, StorageError};
use sha1::{Digest as _, Sha1};

/// Pure function resolving Forge / NeoForge processor argument templates (`[maven:coord]`
/// and `{KEY}` placeholders) into concrete CLI arguments.
pub fn resolve_processor_args(
    args: &[String],
    libraries_dir: &Path,
    data: &BTreeMap<String, String>,
) -> OreResult<Vec<String>> {
    let mut out = Vec::with_capacity(args.len());
    for raw in args {
        out.push(resolve_single_token(raw, libraries_dir, data)?);
    }
    Ok(out)
}

pub(super) fn resolve_single_token(
    raw: &str,
    libraries_dir: &Path,
    data: &BTreeMap<String, String>,
) -> OreResult<String> {
    if let Some(inner) = raw.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let path = resolve_maven_coord_path(libraries_dir, inner).ok_or_else(|| {
            OreError::Validation(format!("invalid Maven coordinate in processor arg: {raw}"))
        })?;
        return Ok(clean_path(&path));
    }

    let mut resolved = raw.to_owned();
    for (key, val) in data {
        let placeholder = format!("{{{key}}}");
        if !resolved.contains(&placeholder) {
            continue;
        }
        let replacement =
            if let Some(inner) = val.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                let path = resolve_maven_coord_path(libraries_dir, inner).ok_or_else(|| {
                    OreError::Validation(format!("invalid Maven coordinate in data[{key}]: {val}"))
                })?;
                clean_path(&path)
            } else {
                strip_single_quotes(val).to_owned()
            };
        resolved = resolved.replace(&placeholder, &replacement);
    }

    Ok(strip_single_quotes(&resolved).to_owned())
}

/// Verifies all `(path_template -> sha1_template)` entries in a processor's `outputs` map.
pub fn verify_processor_outputs_blocking(
    outputs: &BTreeMap<String, String>,
    libraries_dir: &Path,
    data: &BTreeMap<String, String>,
) -> bool {
    if outputs.is_empty() {
        return false;
    }
    for (raw_path, raw_sha1) in outputs {
        let Ok(resolved_path) = resolve_single_token(raw_path, libraries_dir, data) else {
            return false;
        };
        let Ok(resolved_sha1) = resolve_single_token(raw_sha1, libraries_dir, data) else {
            return false;
        };
        let path = Path::new(&resolved_path);
        if !path.is_file() {
            return false;
        }
        let expected = strip_single_quotes(resolved_sha1.trim()).to_ascii_lowercase();
        if !expected.is_empty() {
            let Ok(actual) = file_sha1_hex(path) else {
                return false;
            };
            if actual != expected {
                return false;
            }
        }
    }
    true
}

/// Reads `Main-Class` from a JAR's `META-INF/MANIFEST.MF`, handling multi-line RFC continuations.
pub fn read_jar_main_class(jar_path: &Path) -> OreResult<Option<String>> {
    let file = std::fs::File::open(jar_path).map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: jar_path.to_path_buf(),
            message: format!("failed opening processor JAR: {err}"),
        })
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|err| {
        OreError::Storage(StorageError::Serialization {
            context: "processor_jar_zip",
            message: err.to_string(),
        })
    })?;
    let manifest = archive.by_name("META-INF/MANIFEST.MF").map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: jar_path.to_path_buf(),
            message: format!("processor JAR missing META-INF/MANIFEST.MF: {err}"),
        })
    })?;

    let mut logical_lines: Vec<String> = Vec::new();
    for line_res in BufReader::new(manifest).lines() {
        let line = line_res.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: jar_path.to_path_buf(),
                message: err.to_string(),
            })
        })?;
        let trimmed_end = line.trim_end_matches('\r');
        if let Some(cont) = trimmed_end.strip_prefix(' ') {
            if let Some(last) = logical_lines.last_mut() {
                last.push_str(cont);
            }
        } else {
            logical_lines.push(trimmed_end.to_owned());
        }
    }

    for line in logical_lines {
        if let Some((k, v)) = line.split_once(':')
            && k.trim().eq_ignore_ascii_case("Main-Class")
        {
            let cls = v.trim();
            if !cls.is_empty() {
                return Ok(Some(cls.to_owned()));
            }
        }
    }

    Ok(None)
}

/// Converts a Maven coordinate (`group:artifact:version[:classifier][@ext]`) to an absolute path
/// beneath `libraries_dir`.
pub fn resolve_maven_coord_path(libraries_dir: &Path, coord: &str) -> Option<PathBuf> {
    let (base, ext) = match coord.split_once('@') {
        Some((b, e)) if !e.trim().is_empty() => (b, e.trim()),
        _ => (coord, "jar"),
    };
    let parts: Vec<&str> = base.split(':').collect();
    if parts.len() < 3 || parts.len() > 4 {
        return None;
    }
    let group = parts[0].trim();
    let artifact = parts[1].trim();
    let version = parts[2].trim();
    if group.is_empty() || artifact.is_empty() || version.is_empty() {
        return None;
    }
    let mut path = libraries_dir.to_path_buf();
    for seg in group.split('.') {
        if !seg.is_empty() {
            path.push(seg);
        }
    }
    path.push(artifact);
    path.push(version);
    let filename =
        if let Some(classifier) = parts.get(3).map(|c| c.trim()).filter(|c| !c.is_empty()) {
            format!("{artifact}-{version}-{classifier}.{ext}")
        } else {
            format!("{artifact}-{version}.{ext}")
        };
    path.push(filename);
    Some(path)
}

pub(super) fn processor_short_label(coord: &str) -> String {
    coord.split(':').nth(1).unwrap_or(coord).to_owned()
}

pub(super) fn clean_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        stripped.to_owned()
    } else {
        raw.into_owned()
    }
}

fn strip_single_quotes(s: &str) -> &str {
    s.strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''))
        .unwrap_or(s)
}

fn file_sha1_hex(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha1::new();
    let mut buf = [0_u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use uuid::Uuid;

    use super::*;

    #[test]
    fn resolves_processor_bracket_coords_data_vars_and_quoted_sha1()
    -> Result<(), Box<dyn std::error::Error>> {
        let libs = Path::new("/data/libraries");
        let mut data = BTreeMap::new();
        data.insert(
            "MINECRAFT_JAR".to_owned(),
            "/data/versions/1.21.4/1.21.4.jar".to_owned(),
        );
        data.insert(
            "PATCHED".to_owned(),
            "[net.neoforged:neoforge:21.4.123-beta:client]".to_owned(),
        );
        data.insert("PATCHED_SHA".to_owned(), "'abcdef123456'".to_owned());

        let args = vec![
            "--input".to_owned(),
            "{MINECRAFT_JAR}".to_owned(),
            "--mappings".to_owned(),
            "[net.neoforged:neoform:1.21.4-20241203:mappings@tsrg.lzma]".to_owned(),
            "--output".to_owned(),
            "{PATCHED}".to_owned(),
            "--sha".to_owned(),
            "{PATCHED_SHA}".to_owned(),
        ];

        let resolved = resolve_processor_args(&args, libs, &data)?;
        assert_eq!(resolved[1], "/data/versions/1.21.4/1.21.4.jar");
        assert!(resolved[3].ends_with("neoform-1.21.4-20241203-mappings.tsrg.lzma"));
        assert!(resolved[5].ends_with("neoforge-21.4.123-beta-client.jar"));
        assert_eq!(resolved[7], "abcdef123456");
        Ok(())
    }

    #[test]
    fn unfolds_multiline_manifest_main_class_and_verifies_cached_outputs()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = std::env::temp_dir().join(format!("ore-proc-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&tmp)?;
        let jar = tmp.join("tool.jar");

        {
            let f = std::fs::File::create(&jar)?;
            let mut zip = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            zip.start_file("META-INF/MANIFEST.MF", opts)?;
            zip.write_all(
                b"Manifest-Version: 1.0\r\nMain-Class: net.neoforged.installertools.\r\n ConsoleTool\r\n",
            )?;
            zip.finish()?;
        }

        let main_cls = read_jar_main_class(&jar)?;
        assert_eq!(
            main_cls.as_deref(),
            Some("net.neoforged.installertools.ConsoleTool")
        );

        let out_file = tmp.join("net/neoforged/out/1.0/out-1.0.jar");
        std::fs::create_dir_all(out_file.parent().ok_or("missing parent")?)?;
        std::fs::write(&out_file, b"patched-client-bytes")?;
        let sha = file_sha1_hex(&out_file)?;

        let mut data = BTreeMap::new();
        data.insert("OUT".to_owned(), "[net.neoforged:out:1.0]".to_owned());
        data.insert("OUT_SHA".to_owned(), format!("'{sha}'"));

        let mut outputs = BTreeMap::new();
        outputs.insert("{OUT}".to_owned(), "{OUT_SHA}".to_owned());

        assert!(verify_processor_outputs_blocking(&outputs, &tmp, &data));

        std::fs::write(&out_file, b"corrupted")?;
        assert!(!verify_processor_outputs_blocking(&outputs, &tmp, &data));

        let _ = std::fs::remove_dir_all(&tmp);
        Ok(())
    }
}
