//! Zero-`unsafe` Android physical gamepad ingestion worker connecting to the host
//! `AndroidBridgeServer` over the app-private Unix Domain Socket.

use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ore_domain::{InputModality, InputRoutingMode};

use crate::config::InputConfig;
use crate::core::{AndroidGamepadProcessor, detect_glyph_style, parse_android_gamepad_frame};
use crate::service::SharedInputState;

const ENV_BRIDGE_SOCK: &str = "ORE_ANDROID_BRIDGE_SOCK";
const ENV_BRIDGE_TOKEN: &str = "ORE_ANDROID_BRIDGE_TOKEN";
const RECONNECT_BACKOFF: Duration = Duration::from_millis(500);

/// Spawns a lightweight background thread subscribing to `gamepad_event` frames from
/// `AndroidBridgeServer` (`LauncherActivity`).
pub(crate) fn spawn_android_gamepad_worker(
    state: Arc<SharedInputState>,
    initial_config: InputConfig,
) {
    state.set_config(initial_config);
    let builder = std::thread::Builder::new().name("ore-input-android".to_owned());
    if let Err(err) = builder.spawn(move || run_android_gamepad_loop(state)) {
        tracing::warn!(error = %err, "Failed to spawn ore-input Android gamepad subscriber");
    }
}

fn run_android_gamepad_loop(state: Arc<SharedInputState>) {
    let Ok(sock_path) = std::env::var(ENV_BRIDGE_SOCK) else {
        tracing::debug!("ORE_ANDROID_BRIDGE_SOCK unset; Android gamepad subscriber idle");
        return;
    };
    let Ok(token) = std::env::var(ENV_BRIDGE_TOKEN) else {
        tracing::debug!("ORE_ANDROID_BRIDGE_TOKEN unset; Android gamepad subscriber idle");
        return;
    };
    if sock_path.trim().is_empty() || token.trim().is_empty() {
        return;
    }

    let mut processor = AndroidGamepadProcessor::default();
    let mut last_reported_muted: Option<bool> = None;

    while !state.is_shutdown() {
        match connect_and_subscribe(
            &sock_path,
            &token,
            &state,
            &mut processor,
            &mut last_reported_muted,
        ) {
            Ok(()) => {}
            Err(err) => {
                tracing::debug!(error = %err, "Android gamepad bridge disconnected; retrying");
            }
        }
        processor.reset();
        if !state.is_shutdown() {
            std::thread::sleep(RECONNECT_BACKOFF);
        }
    }
}

fn sync_host_mute_state(
    sock_path: &str,
    token: &str,
    muted: bool,
    last_reported: &mut Option<bool>,
) {
    if *last_reported == Some(muted) {
        return;
    }
    if let Ok(mut stream) = UnixStream::connect(sock_path) {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
        let hello = serde_json::json!({
            "type": "hello",
            "protocol_version": 1,
            "token": token,
        });
        if writeln!(stream, "{hello}").is_ok() && stream.flush().is_ok() {
            let mut reader = BufReader::new(&stream);
            let mut ack_line = String::new();
            if reader.read_line(&mut ack_line).unwrap_or(0) > 0 {
                let mute_frame = serde_json::json!({
                    "type": "set_launcher_input_muted",
                    "muted": muted,
                });
                if writeln!(stream, "{mute_frame}").is_ok() && stream.flush().is_ok() {
                    *last_reported = Some(muted);
                }
            }
        }
    }
}

fn connect_and_subscribe(
    sock_path: &str,
    token: &str,
    state: &Arc<SharedInputState>,
    processor: &mut AndroidGamepadProcessor,
    last_reported_muted: &mut Option<bool>,
) -> std::io::Result<()> {
    let mut stream = UnixStream::connect(sock_path)?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.set_write_timeout(Some(Duration::from_secs(3)))?;

    let hello = serde_json::json!({
        "type": "hello",
        "protocol_version": 1,
        "token": token,
    });
    writeln!(stream, "{hello}")?;
    stream.flush()?;

    let mut reader = BufReader::new(stream.try_clone()?);
    let mut ack_line = String::new();
    let n = reader.read_line(&mut ack_line)?;
    if n == 0 {
        return Err(std::io::Error::new(
            ErrorKind::UnexpectedEof,
            "bridge closed before hello_ack",
        ));
    }
    let ack: serde_json::Value = serde_json::from_str(&ack_line)
        .map_err(|e| std::io::Error::new(ErrorKind::InvalidData, e))?;
    if !ack
        .get("ok")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
    {
        return Err(std::io::Error::new(
            ErrorKind::PermissionDenied,
            "bridge hello rejected",
        ));
    }

    writeln!(stream, r#"{{"type":"subscribe_gamepad"}}"#)?;
    stream.flush()?;

    let mut was_muted = false;
    let mut line_buf = String::new();

    while !state.is_shutdown() {
        let config = state.config();
        let _ = stream.set_read_timeout(Some(config.poll_interval));
        let muted =
            state.is_suspended() || state.routing_mode() == InputRoutingMode::KeyboardSteamInput;
        sync_host_mute_state(sock_path, token, muted, last_reported_muted);

        line_buf.clear();
        match reader.read_line(&mut line_buf) {
            Ok(0) => {
                return Err(std::io::Error::new(
                    ErrorKind::UnexpectedEof,
                    "gamepad subscription closed",
                ));
            }
            Ok(_) => {
                if muted {
                    if !was_muted {
                        processor.reset();
                        was_muted = true;
                    }
                    continue;
                }
                was_muted = false;
                if let Some(ev) = parse_android_gamepad_frame(&line_buf) {
                    let now = Instant::now();
                    let glyphs =
                        detect_glyph_style(Some(&ev.device_name), state.steam_os_environment());
                    state.set_connected_gamepad(Some(ev.device_name.clone()));
                    state.set_modality(InputModality::Gamepad(glyphs));
                    if let Some(action) = processor.process_event(&ev, now, &config) {
                        state.push_action(action, config.max_queued_actions);
                    }
                }
            }
            Err(err)
                if matches!(
                    err.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) =>
            {
                // Timeout tick: drive hold-to-repeat and right-stick scrolling smoothly.
            }
            Err(err) => return Err(err),
        }

        if muted {
            if !was_muted {
                processor.reset();
                was_muted = true;
            }
            continue;
        }
        was_muted = false;

        let now = Instant::now();
        for action in processor.tick(now, &config) {
            state.push_action(action, config.max_queued_actions);
        }
    }

    Ok(())
}
