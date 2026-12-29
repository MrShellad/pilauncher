//! End-to-end headless NSH verification for Instance Detail -> `运行日志`:
//! - Compact single-row header (`控制台` on left, equal-width `导出日志包` / `刷新日志` / `暂停缓冲` on top-right)
//! - 100% full-height layout flush to the bottom of the viewport with zero dead bottom gap
//! - Log4j2 plain-text, Log4j2 XML (`<log4j:Event>`), JVM `WARNING:` & stack-trace formatting
//! - Pixel-aligned console columns (`#` / `时间` / `级别` / `来源` / `日志内容`)
//! - Windowed render buffer (`120` latest lines + `加载更早`) & live pause/resume buffering
//! - Severity filtering (`错误` / `警告` / `全部`)
//! - Redacted `.zip` log bundle export to Desktop (ephemeral `desktop-export/` in tests)

use std::fs::File;
use std::io::Read;
use std::path::Path;

use ore_app_core::GameLogStream;

use crate::harness::{
    TestResult, acquire_session, button_rect, seed_vanilla_instance, start_desktop_app, tick_ms,
    wait_for_text_contains,
};

#[test]
fn logs_console_formats_highlights_buffers_and_exports_redacted_zip_bundle() -> TestResult {
    let _session = acquire_session()?;
    let created = seed_vanilla_instance("日志控制台测试", "1.21.4")?;
    let instance_uuid = uuid::Uuid::parse_str(&created.id)?;

    let mut seeded_lines = Vec::with_capacity(145);
    seeded_lines.push((
        GameLogStream::Launcher,
        "正在启动 Minecraft 1.21.4 (--accessToken secret_live_jwt_12345)".to_owned(),
    ));
    for i in 1..=129 {
        seeded_lines.push((
            GameLogStream::Stdout,
            format!(
                "[12:00:{:02}] [Render thread/INFO]: Loaded texture chunk #{i}",
                i % 60
            ),
        ));
    }
    // Modern Minecraft Log4j2 XML event block (3 raw lines -> 1 clean formatted row).
    seeded_lines.push((
        GameLogStream::Stdout,
        r#"<log4j:Event logger="com.mojang.renderpearl.backend.vulkan.VulkanBackend" timestamp="1798225081728" level="INFO" thread="Render thread">"#.to_owned(),
    ));
    seeded_lines.push((
        GameLogStream::Stdout,
        "  <log4j:Message><![CDATA[Optional FeatureSet [Wireframe] enabled]]></log4j:Message>"
            .to_owned(),
    ));
    seeded_lines.push((GameLogStream::Stdout, "</log4j:Event>".to_owned()));
    // Java 25 restricted-method warning on stderr + blank line (blank line must be dropped).
    seeded_lines.push((
        GameLogStream::Stderr,
        "WARNING: A restricted method in java.lang.System has been called".to_owned(),
    ));
    seeded_lines.push((GameLogStream::Stderr, "   ".to_owned()));
    seeded_lines.push((
        GameLogStream::Stdout,
        "[12:01:02] [main/WARN] [mixin]: Mixin target mismatch detected".to_owned(),
    ));
    seeded_lines.push((
        GameLogStream::Stderr,
        "[12:01:03] [Render thread/ERROR]: java.lang.OutOfMemoryError: Java heap space".to_owned(),
    ));
    seeded_lines.push((
        GameLogStream::Stderr,
        "    at net.minecraft.client.Minecraft.run(Minecraft.java:512)".to_owned(),
    ));
    ore_nsh_bridge::seed_instance_logs_for_test(instance_uuid, seeded_lines)?;

    let mut app = start_desktop_app()?;
    app.press("text:实例")?;
    app.settle();
    app.press("label:日志控制台测试")?;
    app.settle();
    app.press("label:运行日志")?;
    app.settle();

    // Compact header: `控制台` on left, equal-width buttons on top-right in the same header row.
    let title_box = app
        .screen()
        .layout("text:控制台")?
        .ok_or("Logs header must render simplified `控制台` title")?;
    let (export_x, export_y, export_w) = button_rect(&app, "导出日志包")?;
    let (_, _, refresh_w) = button_rect(&app, "刷新日志")?;
    let (_, _, pause_w) = button_rect(&app, "暂停缓冲")?;
    assert!(
        (export_w - refresh_w).abs() <= 0.5 && (refresh_w - pause_w).abs() <= 0.5,
        "Logs action buttons must share equal width: export={export_w:.1}, refresh={refresh_w:.1}, pause={pause_w:.1}"
    );
    assert!(
        export_x > title_box.bounds.origin.x.0 + 60.0
            && (export_y + 25.0
                - (title_box.bounds.origin.y.0 + title_box.bounds.size.height.0 * 0.5))
                .abs()
                <= 18.0,
        "Action buttons must sit on the top-right of the `控制台` header row: title={title_box:?}, export=({export_x:.1}, {export_y:.1})"
    );
    assert!(
        !app.screen().texts().iter().any(|t| t.contains("已捕获")),
        "Removed `已捕获...` subtitle must not appear"
    );

    // 100% height check: bottom telemetry tag (`实时缓冲中`) must reach the bottom of the 800pt window.
    let status_tag_box = app
        .screen()
        .layout("text:实时缓冲中")?
        .ok_or("Bottom ring-buffer telemetry strip must render `实时缓冲中`")?;
    let bottom_gap =
        800.0 - (status_tag_box.bounds.origin.y.0 + status_tag_box.bounds.size.height.0);
    assert!(
        bottom_gap <= 44.0,
        "Logs console must fill 100% height down to the window bottom; bottom_gap={bottom_gap:.1}, tag={status_tag_box:?}"
    );

    // Total formatted rows = 1 launcher + 129 info + 1 XML info + 2 warn + 2 error = 135.
    // Raw `<log4j:` XML tags must never leak into rendered text.
    assert!(
        !app.screen().texts().iter().any(|t| t.contains("<log4j:")),
        "Log4j2 XML tags must be parsed into clean structured rows"
    );
    for expected in [
        "控制台",
        "时间",
        "级别",
        "来源",
        "日志内容",
        "全部 (135)",
        "错误 (2)",
        "警告 (2)",
        "启动器 (1)",
        "显示 120 / 135 行",
        "缓冲窗口已折叠更早的 15 行日志",
        "Render/VulkanBackend",
        "Optional FeatureSet [Wireframe] enabled",
        "Mixin target mismatch detected",
        "java.lang.OutOfMemoryError: Java heap space",
    ] {
        assert!(
            app.screen().texts().iter().any(|t| t.contains(expected)),
            "Logs console must display `{expected}`; texts={:?}",
            app.screen().texts()
        );
    }

    // Expand windowed render buffer (`加载更早 (+15)` -> shows all 135 rows).
    app.press("text:加载更早 (+15)")?;
    app.settle();
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("显示 135 / 135 行")),
        "Clicking `加载更早` must expand render window to all 135 buffered lines"
    );

    // Severity filtering (`错误 (2)` shows errors & hides warnings, `全部 (135)` restores).
    app.press("text:错误 (2)")?;
    app.settle();
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("OutOfMemoryError"))
            && !app
                .screen()
                .texts()
                .iter()
                .any(|t| t.contains("Mixin target mismatch")),
        "Filtering by `错误 (2)` must isolate error entries"
    );
    app.press("text:全部 (135)")?;
    app.settle();

    // Pause live stream buffering, inject 2 new log lines, verify pending count, then resume.
    app.press("text:暂停缓冲")?;
    app.settle();
    ore_nsh_bridge::seed_instance_logs_for_test(
        instance_uuid,
        vec![
            (
                GameLogStream::Stdout,
                "[12:02:01] [Render thread/INFO]: Buffered live line A".to_owned(),
            ),
            (
                GameLogStream::Stdout,
                "[12:02:02] [Render thread/INFO]: Buffered live line B".to_owned(),
            ),
        ],
    )?;
    tick_ms(&mut app, 450)?;
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("缓冲 +2 行")),
        "Paused log console must queue incoming lines without mutating visible list; texts={:?}",
        app.screen().texts()
    );
    app.press("text:恢复 (+2)")?;
    app.settle();
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("全部 (137)")),
        "Resuming from paused buffer must flush pending lines cleanly"
    );

    // Export redacted ZIP log bundle and verify actual archive contents on disk.
    app.press("text:导出日志包")?;
    assert!(
        wait_for_text_contains(&mut app, "已导出脱敏日志包到桌面", 30, 20),
        "Clicking `导出日志包` must export archive and show feedback banner; texts={:?}",
        app.screen().texts()
    );
    let zip_path_text = app
        .screen()
        .texts()
        .into_iter()
        .find(|t| t.ends_with(".zip"))
        .ok_or("Export banner must display exported .zip path")?
        .to_owned();
    let zip_path = Path::new(&zip_path_text);
    assert!(
        zip_path.is_file(),
        "Exported log bundle archive must exist on disk at {zip_path_text}"
    );
    let mut archive = zip::ZipArchive::new(File::open(zip_path)?)?;
    let mut console_txt = String::new();
    archive
        .by_name("console-live.log")?
        .read_to_string(&mut console_txt)?;
    assert!(
        console_txt.contains("OutOfMemoryError") && !console_txt.contains("secret_live_jwt_12345"),
        "Exported console-live.log must preserve logs while redacting tokens"
    );

    Ok(())
}
