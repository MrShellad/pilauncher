//! Pure crash-exit analyzer turning trailing Minecraft stdout/stderr lines into
//! concise, structured, actionable troubleshooting hints.

use ore_domain::LocalizedText;

/// Analyzes a game process exit code and its trailing log lines into a structured
/// [`LocalizedText`] carrying a canonical diagnostic rule key, parameters, and English fallback.
///
/// Returns `None` on a clean exit (`exit_code == Some(0)`).
pub fn analyze_exit_localized(
    exit_code: Option<i32>,
    tail_lines: &[String],
) -> Option<LocalizedText> {
    if exit_code == Some(0) {
        return None;
    }

    let combined = tail_lines.join("\n");
    let lower = combined.to_ascii_lowercase();

    let (rule_key, hint_en) = if lower.contains("outofmemoryerror")
        || lower.contains("java heap space")
    {
        (
            "oom",
            "JVM heap out of memory (OutOfMemoryError). Increase maximum memory (-Xmx) in Instance Detail -> Environment or Settings -> Game Defaults.",
        )
    } else if lower.contains("unsupportedclassversionerror")
        || lower.contains("has been compiled by a more recent version of the java runtime")
    {
        (
            "java_version",
            "Java version is too old or mismatched (UnsupportedClassVersionError). Install or bind the matching Java major version in Settings -> Java Runtime.",
        )
    } else if lower.contains("glfw error")
        || lower.contains("pixel format not accelerated")
        || lower.contains("wgl:")
        || lower.contains("opengl")
    {
        (
            "graphics_driver",
            "Graphics driver / OpenGL context initialization failed (GLFW Error). Update your GPU drivers or check display settings.",
        )
    } else if lower.contains("unsatisfiedlinkerror") {
        (
            "missing_natives",
            "Missing or unloadable native library (UnsatisfiedLinkError). Run Verify & Repair to re-extract natives.",
        )
    } else if lower.contains("could not find or load main class")
        || lower.contains("classnotfoundexception")
    {
        (
            "missing_classes",
            "Core JAR or library dependency missing (ClassNotFound). Run Verify & Repair to restore missing files.",
        )
    } else if lower.contains("exception_access_violation") || lower.contains("sigsegv") {
        (
            "native_jvm_crash",
            "Native JVM crash (Access Violation / SIGSEGV), commonly caused by incompatible GPU drivers or invalid extra JVM arguments.",
        )
    } else {
        (
            "generic_exit",
            "Game process exited abnormally. Check Live Logs for the trailing error stack trace.",
        )
    };

    let last_error_line = tail_lines
        .iter()
        .rev()
        .find(|line| {
            let l = line.to_ascii_lowercase();
            l.contains("error")
                || l.contains("exception")
                || l.contains("fatal")
                || l.contains("caused by")
        })
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(180).collect::<String>());

    let code_text = match exit_code {
        Some(code) => format!("Exit code {code}"),
        None => "Process terminated by OS".to_owned(),
    };

    let fallback = match &last_error_line {
        Some(err) => format!("{code_text}: {hint_en} (Last error: {err})"),
        None => format!("{code_text}: {hint_en}"),
    };

    let mut loc = LocalizedText::new(format!("crash.hints.{rule_key}"), fallback);
    if let Some(code) = exit_code {
        loc = loc.with_param("code", code);
    }
    if let Some(err) = last_error_line {
        loc = loc.with_param("error", err);
    }
    Some(loc)
}

/// Analyzes a game process exit code and its trailing log lines.
///
/// Returns `None` on a clean exit (`exit_code == Some(0)`), or a concise sanitized
/// English diagnostic summary with likely root cause hints on abnormal exit.
pub fn analyze_exit(exit_code: Option<i32>, tail_lines: &[String]) -> Option<String> {
    analyze_exit_localized(exit_code, tail_lines).map(|loc| loc.fallback)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_none_on_clean_zero_exit() {
        assert_eq!(analyze_exit(Some(0), &["Stopping!".to_owned()]), None);
    }

    #[test]
    fn identifies_oom_java_mismatch_and_glfw_crashes() {
        let oom = analyze_exit(
            Some(1),
            &["java.lang.OutOfMemoryError: Java heap space".to_owned()],
        );
        assert!(
            oom.as_deref()
                .is_some_and(|s| s.contains("OutOfMemoryError"))
        );

        let java_ver = analyze_exit(
            Some(1),
            &["java.lang.UnsupportedClassVersionError: net/minecraft/client/main/Main has been compiled by a more recent version".to_owned()],
        );
        assert!(
            java_ver
                .as_deref()
                .is_some_and(|s| s.contains("UnsupportedClassVersionError"))
        );

        let glfw = analyze_exit(
            Some(-1),
            &["[Render thread/ERROR]: GLFW error 65542: WGL: The driver does not appear to support OpenGL".to_owned()],
        );
        assert!(glfw.as_deref().is_some_and(|s| s.contains("GLFW")));
    }
}
