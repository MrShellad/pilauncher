//! Redacted instance log bundle exporter (**L3**).
//!
//! Packages live captured console logs, `logs/latest.log`, `logs/debug.log`,
//! recent `crash-reports/*.txt`, installed mod listing, and a sanitized instance
//! summary into a single `.zip` archive written atomically to the user's Desktop
//! (or an explicit target directory for deterministic tests).

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::Local;
use ore_diagnostics::redact_sensitive_text;
use ore_domain::{Instance, OreError, OreResult, StorageError};
use ore_ports::GameLogLine;
use uuid::Uuid;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::InstanceService;

const MAX_INCLUDED_LOG_FILE_BYTES: usize = 8 * 1024 * 1024;
const MAX_INCLUDED_CRASH_REPORTS: usize = 3;

/// Summary returned after atomically exporting a redacted instance log bundle ZIP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogBundleExportOutcome {
    /// Absolute path to the written `.zip` bundle on disk.
    pub archive_path: PathBuf,
    /// Archive basename (e.g. `"orelauncher-logs-minecraft-26.4.1-20261226-021000.zip"`).
    pub file_name: String,
    /// Number of entries packed into the archive.
    pub included_files: u32,
    /// Final compressed archive size in bytes.
    pub size_bytes: u64,
}

/// Resolves the host user's Desktop directory cross-platform without platform-specific crates.
pub fn resolve_user_desktop_dir(fallback_dir: &Path) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            let direct = PathBuf::from(&profile).join("Desktop");
            if direct.is_dir() {
                return direct;
            }
            let onedrive = PathBuf::from(&profile).join("OneDrive").join("Desktop");
            if onedrive.is_dir() {
                return onedrive;
            }
        }
        if let Ok(onedrive_root) = std::env::var("OneDrive") {
            let desktop = PathBuf::from(onedrive_root).join("Desktop");
            if desktop.is_dir() {
                return desktop;
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(xdg_desktop) = std::env::var("XDG_DESKTOP_DIR") {
            let trimmed = xdg_desktop.trim();
            if !trimmed.is_empty() {
                let p = PathBuf::from(trimmed);
                if p.is_dir() {
                    return p;
                }
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            let desktop = PathBuf::from(home).join("Desktop");
            if desktop.is_dir() {
                return desktop;
            }
        }
    }

    fallback_dir.to_path_buf()
}

impl InstanceService {
    /// Clears all in-memory captured live console log lines for `id`.
    pub fn clear_logs(&self, id: Uuid) -> bool {
        let mut map = self.instance_logs.write();
        if let Some(buf) = map.get_mut(&id) {
            let had_any = !buf.is_empty();
            buf.clear();
            return had_any;
        }
        false
    }

    /// Test-only helper appending raw log lines into the in-memory ring buffer.
    #[doc(hidden)]
    pub fn append_logs_for_test(&self, id: Uuid, lines: Vec<(ore_ports::GameLogStream, String)>) {
        let mut map = self.instance_logs.write();
        let buf = map
            .entry(id)
            .or_insert_with(|| std::collections::VecDeque::with_capacity(64));
        for (stream, line) in lines {
            if buf.len() >= super::MAX_INSTANCE_LOG_LINES {
                buf.pop_front();
            }
            buf.push_back(GameLogLine {
                timestamp: chrono::Utc::now(),
                stream,
                line,
            });
        }
    }

    /// Exports a guaranteed-redacted diagnostic `.zip` bundle for instance `id` to the user's
    /// Desktop (or `dest_dir_override` when specified).
    pub async fn export_log_bundle(
        &self,
        id: Uuid,
        dest_dir_override: Option<PathBuf>,
    ) -> OreResult<LogBundleExportOutcome> {
        let instance = self.repo.get(id).await?.ok_or_else(|| OreError::NotFound {
            entity: "instance",
            id: id.to_string(),
        })?;
        let captured_logs: Vec<GameLogLine> = {
            let map = self.instance_logs.read();
            map.get(&id)
                .map(|buf| buf.iter().cloned().collect())
                .unwrap_or_default()
        };
        let last_exit = self.last_exits.read().get(&id).cloned();
        let instance_dir = self.paths.instance_dir(&instance.slug);
        let target_dir =
            dest_dir_override.unwrap_or_else(|| resolve_user_desktop_dir(&self.paths.logs_dir));

        let err_dir = target_dir.clone();
        tokio::task::spawn_blocking(move || {
            write_log_bundle_blocking(
                &instance,
                &instance_dir,
                &captured_logs,
                last_exit.as_ref().and_then(|e| e.exit_code),
                last_exit.as_ref().and_then(|e| e.crash_summary.as_deref()),
                &target_dir,
            )
        })
        .await
        .map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: err_dir,
                message: format!("log export worker failed: {err}"),
            })
        })?
    }
}

fn write_log_bundle_blocking(
    instance: &Instance,
    instance_dir: &Path,
    captured_logs: &[GameLogLine],
    last_exit_code: Option<i32>,
    last_crash_summary: Option<&str>,
    target_dir: &Path,
) -> OreResult<LogBundleExportOutcome> {
    std::fs::create_dir_all(target_dir).map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: target_dir.to_path_buf(),
            message: err.to_string(),
        })
    })?;

    let stamp = Local::now().format("%Y%m%d-%H%M%S");
    let safe_slug: String = instance
        .slug
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let file_name = format!("orelauncher-logs-{safe_slug}-{stamp}.zip");
    let archive_path = target_dir.join(&file_name);
    let tmp_path = target_dir.join(format!("{file_name}.part.{}", Uuid::new_v4()));

    let file = File::create(&tmp_path).map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: tmp_path.clone(),
            message: err.to_string(),
        })
    })?;

    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut included_files = 0_u32;

    // 1. Instance & runtime summary (redacted).
    let summary_text = build_summary_txt(
        instance,
        captured_logs.len(),
        last_exit_code,
        last_crash_summary,
    );
    write_zip_text_entry(&mut zip, opts, "summary.txt", &summary_text, &tmp_path)?;
    included_files += 1;

    // 2. Live captured OreLauncher console buffer (redacted).
    let mut console_buf = String::new();
    for entry in captured_logs {
        let line = redact_sensitive_text(&entry.line);
        console_buf.push_str(&format!(
            "[{}] [{}] {}\n",
            entry.timestamp.format("%Y-%m-%d %H:%M:%S"),
            entry.stream.as_str().to_ascii_uppercase(),
            line
        ));
    }
    if console_buf.is_empty() {
        console_buf.push_str("# 当前会话暂未捕获实时控制台输出。\n");
    }
    write_zip_text_entry(&mut zip, opts, "console-live.log", &console_buf, &tmp_path)?;
    included_files += 1;

    // 3. Instance game logs (`logs/latest.log`, `logs/debug.log`) if present.
    for rel in ["logs/latest.log", "logs/debug.log"] {
        let src = instance_dir.join(rel);
        if let Some(content) = read_redacted_text_capped(&src, MAX_INCLUDED_LOG_FILE_BYTES) {
            write_zip_text_entry(&mut zip, opts, rel, &content, &tmp_path)?;
            included_files += 1;
        }
    }

    // 4. Most recent crash reports (`crash-reports/*.txt`), newest first.
    let crash_dir = instance_dir.join("crash-reports");
    if crash_dir.is_dir()
        && let Ok(entries) = std::fs::read_dir(&crash_dir)
    {
        let mut reports: Vec<(std::time::SystemTime, String, PathBuf)> = entries
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                if !p.is_file() {
                    return None;
                }
                let name = p.file_name()?.to_str()?.to_owned();
                if !name.ends_with(".txt") {
                    return None;
                }
                let modified = e
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .unwrap_or(std::time::UNIX_EPOCH);
                Some((modified, name, p))
            })
            .collect();
        reports.sort_by_key(|b| std::cmp::Reverse(b.0));
        for (_, name, path) in reports.into_iter().take(MAX_INCLUDED_CRASH_REPORTS) {
            if let Some(content) = read_redacted_text_capped(&path, MAX_INCLUDED_LOG_FILE_BYTES) {
                let zip_name = format!("crash-reports/{name}");
                write_zip_text_entry(&mut zip, opts, &zip_name, &content, &tmp_path)?;
                included_files += 1;
            }
        }
    }

    // 5. Installed mods inventory (`mods-list.txt`) if `mods/` exists.
    let mods_dir = instance_dir.join("mods");
    if mods_dir.is_dir()
        && let Ok(entries) = std::fs::read_dir(&mods_dir)
    {
        let mut names: Vec<String> = entries
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                p.is_file()
                    .then(|| {
                        p.file_name()
                            .and_then(|n| n.to_str())
                            .map(ToOwned::to_owned)
                    })
                    .flatten()
            })
            .collect();
        names.sort();
        if !names.is_empty() {
            let body = names.join("\n") + "\n";
            write_zip_text_entry(&mut zip, opts, "mods-list.txt", &body, &tmp_path)?;
            included_files += 1;
        }
    }

    zip.finish().map_err(|err| {
        let _ = std::fs::remove_file(&tmp_path);
        OreError::Storage(StorageError::Io {
            path: tmp_path.clone(),
            message: format!("failed to finalize log bundle ZIP: {err}"),
        })
    })?;

    std::fs::rename(&tmp_path, &archive_path).map_err(|err| {
        let _ = std::fs::remove_file(&tmp_path);
        OreError::Storage(StorageError::Io {
            path: archive_path.clone(),
            message: err.to_string(),
        })
    })?;

    let size_bytes = std::fs::metadata(&archive_path)
        .map(|m| m.len())
        .unwrap_or(0);

    Ok(LogBundleExportOutcome {
        archive_path,
        file_name,
        included_files,
        size_bytes,
    })
}

fn build_summary_txt(
    instance: &Instance,
    captured_lines: usize,
    last_exit_code: Option<i32>,
    last_crash_summary: Option<&str>,
) -> String {
    let loader_line = match &instance.loader_version {
        Some(ver) => format!("{} {ver}", instance.loader_kind.as_str()),
        None => instance.loader_kind.as_str().to_owned(),
    };
    let raw = format!(
        concat!(
            "OreLauncher Diagnostic Log Bundle (Redacted)\n",
            "============================================\n",
            "Exported At   : {}\n",
            "Host OS / Arch: {} / {}\n",
            "Instance Name : {}\n",
            "Instance Slug : {}\n",
            "Edition       : {}\n",
            "Game Version  : {}\n",
            "Mod Loader    : {}\n",
            "Status        : {}\n",
            "Captured Lines: {}\n",
            "Last Exit Code: {:?}\n",
            "Crash Summary : {}\n"
        ),
        Local::now().format("%Y-%m-%d %H:%M:%S %z"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        instance.name,
        instance.slug,
        instance.edition.as_str(),
        instance.game_version,
        loader_line,
        instance.status.as_str(),
        captured_lines,
        last_exit_code,
        last_crash_summary.unwrap_or("None"),
    );
    redact_sensitive_text(&raw)
}

fn read_redacted_text_capped(path: &Path, max_bytes: usize) -> Option<String> {
    if !path.is_file() {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let slice = if bytes.len() > max_bytes {
        &bytes[bytes.len() - max_bytes..]
    } else {
        &bytes[..]
    };
    let text = String::from_utf8_lossy(slice);
    Some(redact_sensitive_text(&text))
}

fn write_zip_text_entry(
    zip: &mut ZipWriter<File>,
    opts: SimpleFileOptions,
    entry_name: &str,
    content: &str,
    tmp_path: &Path,
) -> OreResult<()> {
    zip.start_file(entry_name, opts).map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: tmp_path.to_path_buf(),
            message: err.to_string(),
        })
    })?;
    zip.write_all(content.as_bytes()).map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: tmp_path.to_path_buf(),
            message: err.to_string(),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use ore_domain::{
        EditionInstanceConfig, GameEdition, InstanceStatus, JavaInstanceConfig, ModLoaderKind,
    };
    use ore_ports::GameLogStream;
    use std::io::Read;

    #[test]
    fn exports_redacted_zip_bundle_with_console_latest_log_crash_and_mods()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = std::env::temp_dir().join(format!("ore-log-export-test-{}", Uuid::new_v4()));
        let inst_dir = root.join("instance");
        let desktop_dir = root.join("desktop");
        std::fs::create_dir_all(inst_dir.join("logs"))?;
        std::fs::create_dir_all(inst_dir.join("crash-reports"))?;
        std::fs::create_dir_all(inst_dir.join("mods"))?;

        std::fs::write(
            inst_dir.join("logs/latest.log"),
            "[12:00:01] [main/INFO]: Launching --accessToken secret_jwt_token_999\n",
        )?;
        std::fs::write(
            inst_dir.join("crash-reports/crash-2026-12-26-client.txt"),
            "---- Minecraft Crash Report ----\nAuthorization: Bearer top_secret_bearer\n",
        )?;
        std::fs::write(inst_dir.join("mods/sodium-0.9.4.jar"), b"fake")?;

        let instance = Instance {
            id: Uuid::new_v4(),
            slug: "minecraft-26.4.1-neoforge".to_owned(),
            name: "Minecraft 26.4.1 NeoForge".to_owned(),
            edition: GameEdition::Java,
            game_version: "26.4.1".to_owned(),
            loader_kind: ModLoaderKind::NeoForge,
            loader_version: Some("26.4.1.5-beta".to_owned()),
            edition_config: EditionInstanceConfig::Java(JavaInstanceConfig::default()),
            icon_ref: None,
            status: InstanceStatus::Ready,
            total_play_secs: 0,
            last_played_at: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let logs = vec![GameLogLine {
            timestamp: Utc::now(),
            stream: GameLogStream::Stdout,
            line: "[12:00:02] [Render thread/ERROR]: OutOfMemoryError --accessToken live_token_abc"
                .to_owned(),
        }];

        let outcome = write_log_bundle_blocking(
            &instance,
            &inst_dir,
            &logs,
            Some(1),
            Some("JVM 内存不足"),
            &desktop_dir,
        )?;
        assert!(outcome.archive_path.is_file());
        assert_eq!(outcome.included_files, 5);
        assert!(outcome.size_bytes > 0);

        let mut archive = zip::ZipArchive::new(File::open(&outcome.archive_path)?)?;
        let mut console_text = String::new();
        archive
            .by_name("console-live.log")?
            .read_to_string(&mut console_text)?;
        assert!(!console_text.contains("live_token_abc"));
        assert!(console_text.contains("OutOfMemoryError"));

        let mut latest_text = String::new();
        archive
            .by_name("logs/latest.log")?
            .read_to_string(&mut latest_text)?;
        assert!(!latest_text.contains("secret_jwt_token_999"));

        let mut crash_text = String::new();
        archive
            .by_name("crash-reports/crash-2026-12-26-client.txt")?
            .read_to_string(&mut crash_text)?;
        assert!(!crash_text.contains("top_secret_bearer"));

        let mut mods_text = String::new();
        archive
            .by_name("mods-list.txt")?
            .read_to_string(&mut mods_text)?;
        assert!(mods_text.contains("sodium-0.9.4.jar"));

        let _ = std::fs::remove_dir_all(&root);
        Ok(())
    }
}
