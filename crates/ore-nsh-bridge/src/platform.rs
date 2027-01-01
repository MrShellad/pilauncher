//! Platform-isolated host data-root normalization and OS file-dialog filters (**L4**).

use std::path::PathBuf;

#[cfg(not(target_os = "android"))]
const APP_DATA_DIR_NAME: &str = "com.pilauncher";

/// Rewrites NSH's default bundle/generic directory suffix to `com.pilauncher` on desktop platforms.
pub(crate) fn normalize_host_data_root(path: PathBuf) -> PathBuf {
    #[cfg(not(target_os = "android"))]
    if let Some(name) = path.file_name().and_then(|n| n.to_str())
        && (name.eq_ignore_ascii_case("default")
            || name.eq_ignore_ascii_case("org.orelauncher.app")
            || name.eq_ignore_ascii_case("com.pilauncher.PiLauncher")
            || name.eq_ignore_ascii_case("OreLauncher")
            || name.eq_ignore_ascii_case("PiLauncher"))
    {
        return path.with_file_name(APP_DATA_DIR_NAME);
    }
    path
}

/// Applies the Windows `.exe` extension filter when picking a Java executable (no-op on Unix).
pub(crate) fn apply_java_executable_filter(
    dialog: nsh_core::file_dialog::FileDialog,
) -> nsh_core::file_dialog::FileDialog {
    #[cfg(target_os = "windows")]
    {
        dialog.filter(nsh_core::file_dialog::FileFilter::new(
            "Java Executable",
            ["exe"],
        ))
    }
    #[cfg(not(target_os = "windows"))]
    {
        dialog
    }
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use std::path::PathBuf;

    use super::normalize_host_data_root;

    #[test]
    fn rewrites_default_and_bundle_id_data_dirs_to_com_pilauncher() {
        assert_eq!(
            normalize_host_data_root(PathBuf::from(r"C:\Users\Alice\AppData\Roaming\default")),
            PathBuf::from(r"C:\Users\Alice\AppData\Roaming\com.pilauncher")
        );
        assert_eq!(
            normalize_host_data_root(PathBuf::from(
                r"C:\Users\Alice\AppData\Roaming\org.orelauncher.app"
            )),
            PathBuf::from(r"C:\Users\Alice\AppData\Roaming\com.pilauncher")
        );
        assert_eq!(
            normalize_host_data_root(PathBuf::from(r"C:\Users\Alice\AppData\Roaming\OreLauncher")),
            PathBuf::from(r"C:\Users\Alice\AppData\Roaming\com.pilauncher")
        );
        assert_eq!(
            normalize_host_data_root(PathBuf::from(r"C:\Users\Alice\AppData\Roaming\PiLauncher")),
            PathBuf::from(r"C:\Users\Alice\AppData\Roaming\com.pilauncher")
        );
        assert_eq!(
            normalize_host_data_root(PathBuf::from(r"D:\Games\MyMcData")),
            PathBuf::from(r"D:\Games\MyMcData")
        );
    }
}
