//! NSH `#[module]` surface for `java`.

use nsh_core::prelude::*;
use ore_domain::JavaDownloadProvider;

use super::host_data_root;
use crate::dto::{JavaAutoMatchResultDto, JavaRuntimeDto, JavaTestResultDto, SettingsDto};
use crate::platform::apply_java_executable_filter;
use crate::runtime::{block_on_core, get_or_init_context, spawn_on_core};

/// Java runtime discovery, probing, managed downloads, and per-major bindings bridge module.
#[module]
pub struct LauncherJava;

#[module]
impl LauncherJava {
    /// Lists all cached system and launcher-managed Java runtimes from SQLite.
    pub fn list() -> Result<Vec<JavaRuntimeDto>, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx
                .java
                .list_cached()
                .await
                .map_err(|err| err.to_string())?;
            Ok(list.iter().map(JavaRuntimeDto::from).collect())
        })
    }

    /// Asynchronously scans the host system and launcher managed directory on Tokio,
    /// updates SQLite cache, and returns the fresh runtime list.
    pub async fn scan() -> Result<Vec<JavaRuntimeDto>, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx
                .java
                .scan_and_sync()
                .await
                .map_err(|err| err.to_string())?;
            Ok(list.iter().map(JavaRuntimeDto::from).collect())
        })
        .await
    }

    /// Asynchronously scans host & managed Java runtimes, auto-matches the best runtime
    /// for each default slot (`8`, `17`, `21`, `25`), persists the matched paths to
    /// `settings.json`, and returns both the runtime list and updated settings snapshot.
    pub async fn auto_match() -> Result<JavaAutoMatchResultDto, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let outcome = ctx
                .java
                .auto_match_slots()
                .await
                .map_err(|err| err.to_string())?;
            Ok(JavaAutoMatchResultDto::from(&outcome))
        })
        .await
    }

    /// Asynchronously probes a Java binary (explicit path, bound path, or auto-matched
    /// runtime for `expected_major`) and returns version/vendor/arch verification metadata.
    pub async fn inspect_slot(
        expected_major: u32,
        path: Option<String>,
    ) -> Result<JavaTestResultDto, String> {
        let explicit = path
            .map(|p| p.trim().to_owned())
            .filter(|p| !p.is_empty())
            .map(std::path::PathBuf::from);
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let outcome = ctx
                .java
                .test_slot(expected_major, explicit.as_deref())
                .await
                .map_err(|err| err.to_string())?;
            Ok(JavaTestResultDto::from(&outcome))
        })
        .await
    }

    /// Asynchronously downloads, verifies, extracts, and probes a launcher-managed JRE
    /// from the requested upstream `provider` (`"adoptium"` | `"mojang"` | `"zulu"`).
    pub async fn download_managed(major: u32, provider: String) -> Result<JavaRuntimeDto, String> {
        let parsed_provider = JavaDownloadProvider::parse_str(&provider)
            .ok_or_else(|| format!("unsupported Java download provider: {provider}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let runtime = ctx
                .java
                .download_managed(major, parsed_provider)
                .await
                .map_err(|err| err.to_string())?;
            Ok(JavaRuntimeDto::from(&runtime))
        })
        .await
    }

    /// Persists or clears a per-major Java path binding (`8`, `17`, `21`, `25`) in `settings.json`.
    pub fn set_major_path(major: u32, path: Option<String>) -> Result<SettingsDto, String> {
        let cleaned = path
            .map(|p| p.trim().to_owned())
            .filter(|p| !p.is_empty())
            .map(std::path::PathBuf::from);
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .java
                .set_major_binding(major, cleaned)
                .await
                .map_err(|err| err.to_string())?;
            Ok(SettingsDto::from(&updated))
        })
    }

    /// Opens the host OS native file chooser to pick a local `java` / `javaw.exe` binary.
    pub async fn pick_binary_file() -> Result<Option<String>, String> {
        let dialog = nsh_core::prelude::file_dialog()
            .title(nsh_core::i18n::translate(
                "dialogs.pick_java_title",
                None,
                &[],
            ))
            .button_label(nsh_core::i18n::translate(
                "dialogs.pick_select_btn",
                None,
                &[],
            ));
        let dialog = apply_java_executable_filter(dialog);
        let picked = dialog.open_file().await?;
        Ok(picked.map(|p| p.display().to_string()))
    }
}
