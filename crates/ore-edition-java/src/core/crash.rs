//! Pure crash-exit analyzer turning trailing Minecraft stdout/stderr lines into
//! concise, actionable troubleshooting hints.

/// Analyzes a game process exit code and its trailing log lines.
///
/// Returns `None` on a clean exit (`exit_code == Some(0)`), or a concise sanitized
/// Chinese diagnostic summary with likely root cause hints on abnormal exit.
pub fn analyze_exit(exit_code: Option<i32>, tail_lines: &[String]) -> Option<String> {
    if exit_code == Some(0) {
        return None;
    }

    let combined = tail_lines.join("\n");
    let lower = combined.to_ascii_lowercase();

    let hint = if lower.contains("outofmemoryerror") || lower.contains("java heap space") {
        "JVM 堆内存不足（OutOfMemoryError），建议在「实例详情 → 环境」或「设置 → 默认游戏配置」中调高最大内存（-Xmx）。"
    } else if lower.contains("unsupportedclassversionerror")
        || lower.contains("has been compiled by a more recent version of the java runtime")
    {
        "Java 版本过低或不匹配（UnsupportedClassVersionError），请在「设置 → Java 运行时」安装或绑定对应主版本的 Java。"
    } else if lower.contains("glfw error")
        || lower.contains("pixel format not accelerated")
        || lower.contains("wgl:")
        || lower.contains("opengl")
    {
        "图形驱动 / OpenGL 上下文初始化失败（GLFW Error），请更新显卡驱动或检查窗口/显示设置。"
    } else if lower.contains("unsatisfiedlinkerror") {
        "缺少或无法加载原生动态库（UnsatisfiedLinkError），请点击「校验并修复原版」重新解压 Natives。"
    } else if lower.contains("could not find or load main class")
        || lower.contains("classnotfoundexception")
    {
        "核心 JAR 或依赖库缺失（ClassNotFound），请点击「校验并修复原版」补全文件。"
    } else if lower.contains("exception_access_violation") || lower.contains("sigsegv") {
        "JVM 底层发生本机崩溃（Access Violation / SIGSEGV），常见于显卡驱动不兼容或额外 JVM 参数异常。"
    } else {
        "游戏进程异常退出，请查看「运行日志」排查最后输出的错误堆栈。"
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
        .filter(|s| !s.is_empty());

    let code_text = match exit_code {
        Some(code) => format!("退出码 {code}"),
        None => "进程被系统终止".to_owned(),
    };

    match last_error_line {
        Some(line) => {
            let truncated: String = line.chars().take(180).collect();
            Some(format!("{code_text}：{hint}（最后报错：{truncated}）"))
        }
        None => Some(format!("{code_text}：{hint}")),
    }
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
