//! Pure-safe Rust client & NDJSON protocol state machine for the private Android UDS bridge.
//!
//! This module is intentionally platform-independent (compiled and unit-tested on Windows,
//! Linux, macOS, and Android) with **zero `unsafe` code**. The concrete transport is injected
//! via [`AndroidBridgeConnector`] (`tokio::net::UnixStream` on Android; `tokio::io::duplex`
//! in deterministic desktop CI tests).

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use chrono::Utc;
use ore_domain::{
    ANDROID_RENDERER_MOBILEGLUES, DEFAULT_ANDROID_RESOLUTION_SCALE_PCT, LaunchError, LocalizedText,
    OreError, OreResult, StorageError, clamp_android_resolution_scale_pct, redact_sensitive_text,
};
use ore_ports::{
    AndroidRendererCatalog, AndroidRendererDescriptor, GameExitOutcome, GameLogCallback,
    GameLogLine, GameLogStream, HeadlessJavaOutcome, HeadlessJavaRequest, JavaHeadlessRunner,
    JavaProcessSpawner, LaunchCommandSpec, RunningGameHandle,
};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader, ReadBuf};
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;
use tracing::{debug, warn};
use uuid::Uuid;

use crate::core::crash::analyze_exit_localized;

/// Environment variable injected by Android's `LauncherActivity` holding the private UDS path.
pub const ENV_ANDROID_BRIDGE_SOCK: &str = "ORE_ANDROID_BRIDGE_SOCK";

/// Environment variable holding the per-launch 256-bit authentication token for the UDS bridge.
pub const ENV_ANDROID_BRIDGE_TOKEN: &str = "ORE_ANDROID_BRIDGE_TOKEN";

/// Wire protocol version negotiated during `hello` / `hello_ack`.
pub const ANDROID_BRIDGE_PROTOCOL_VERSION: u32 = 1;

/// Maximum NDJSON line size accepted from the bridge peer (2 MiB).
const MAX_BRIDGE_LINE_BYTES: usize = 2 * 1024 * 1024;

/// Maximum game log tail lines retained for post-exit crash analysis.
const TAIL_BUFFER_CAPACITY: usize = 160;

/// Default handshake timeout for connecting to the local Kotlin `AndroidBridgeServer`.
const BRIDGE_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

/// Default startup timeout awaiting `game_started` after submitting `spawn_game`.
const BRIDGE_SPAWN_TIMEOUT: Duration = Duration::from_secs(30);

/// Launch command payload transmitted exclusively over the private authenticated UDS channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeLaunchSpec {
    /// Target Java executable or runtime marker path.
    pub program: String,
    /// Full argument list (never logged by Kotlin; kept in memory only for `:game` handoff).
    pub args: Vec<String>,
    /// Guaranteed-redacted argument list safe for debug diagnostics.
    pub redacted_args: Vec<String>,
    /// Environment variables for the JVM / renderer process.
    pub env: BTreeMap<String, String>,
    /// Isolated instance working directory.
    pub working_dir: String,
}

impl From<&LaunchCommandSpec> for BridgeLaunchSpec {
    fn from(spec: &LaunchCommandSpec) -> Self {
        Self {
            program: spec.program.to_string_lossy().into_owned(),
            args: spec.args.clone(),
            redacted_args: spec.redacted_args.clone(),
            env: spec.env.clone(),
            working_dir: spec.working_dir.to_string_lossy().into_owned(),
        }
    }
}

/// Frames sent from Rust core → Kotlin `AndroidBridgeServer` (NDJSON, one JSON object per line).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BridgeClientFrame {
    /// Mandatory first frame authenticating the connection via `ORE_ANDROID_BRIDGE_TOKEN`.
    Hello {
        /// Per-launch random 256-bit hex/base64 token.
        token: String,
        /// Wire protocol version (`1`).
        protocol_version: u32,
    },
    /// Launches a Minecraft Java session in the isolated `:game` process (`GameActivity`).
    SpawnGame {
        /// Correlation ID matched by `GameStarted`.
        request_id: String,
        /// Instance UUID.
        instance_id: Uuid,
        /// JRE home directory derived from `spec.program`.
        runtime_dir: String,
        /// Selected renderer ID (`"mobileglues"`, `"gl4es"`, or plugin ID).
        renderer_id: String,
        /// Surface resolution scale percentage (`50..=100`).
        resolution_scale_pct: u8,
        /// Touch control mode (`"auto"` | `"virtual_overlay"` | `"touch_controller"`).
        control_mode: String,
        /// In-game physical gamepad mode (`"auto"` | `"keyboard_mouse_emulation"` | `"native_gamepad"`).
        gamepad_mode: String,
        /// Full launch specification (transmitted privately, never via Android `Intent`).
        spec: BridgeLaunchSpec,
    },
    /// Forcefully terminates the active `:game` process for `instance_id`.
    TerminateGame {
        /// Correlation ID matched by `TerminateAck`.
        request_id: String,
        /// Target instance UUID.
        instance_id: Uuid,
    },
    /// Executes a short-lived Forge / NeoForge installer processor in `:worker`.
    RunHeadlessJava {
        /// Correlation ID matched by `HeadlessExited`.
        request_id: String,
        /// JRE home directory derived from `java_binary`.
        runtime_dir: String,
        /// Joined `-cp` classpath string.
        classpath: String,
        /// Java `Main-Class` to invoke.
        main_class: String,
        /// Arguments passed to `main_class`.
        args: Vec<String>,
        /// Environment overrides.
        env: BTreeMap<String, String>,
        /// Working directory.
        working_dir: String,
        /// Optional timeout in seconds.
        timeout_secs: Option<u64>,
    },
    /// Queries built-in and installed external plugin renderers.
    ListRenderers {
        /// Correlation ID matched by `RenderersList`.
        request_id: String,
    },
    /// Mutes or unmutes launcher UI gamepad event forwarding while a game is active.
    SetLauncherInputMuted {
        /// `true` while a game is running.
        muted: bool,
    },
}

/// Frames sent from Kotlin `AndroidBridgeServer` → Rust core (NDJSON).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BridgeServerFrame {
    /// Result of the `hello` token handshake.
    HelloAck {
        /// `true` when authentication succeeded.
        ok: bool,
        /// Negotiated server protocol version.
        protocol_version: u32,
        /// Optional rejection reason when `ok == false`.
        #[serde(default)]
        error: Option<String>,
    },
    /// Confirmation that `:game` process started with OS `pid`.
    GameStarted {
        /// Matching `SpawnGame::request_id`.
        request_id: String,
        /// Launched instance UUID.
        instance_id: Uuid,
        /// OS process ID of `:game`, if known.
        #[serde(default)]
        pid: Option<u32>,
    },
    /// Live throttled log line forwarded from `:game` stdout/stderr/launcher wrapper.
    GameLog {
        /// Associated instance UUID.
        instance_id: Uuid,
        /// Stream name (`"stdout"` | `"stderr"` | `"launcher"`).
        stream: String,
        /// Log line text.
        line: String,
    },
    /// Terminal event emitted when `:game` exits or is killed by signal / Android LMK.
    GameExited {
        /// Associated instance UUID.
        instance_id: Uuid,
        /// Process exit code (`None` when terminated by signal/LMK).
        #[serde(default)]
        exit_code: Option<i32>,
        /// Optional POSIX signal number (e.g. `9` for SIGKILL).
        #[serde(default)]
        signal: Option<i32>,
        /// `true` when Android Low Memory Killer / OOM killed `:game`.
        #[serde(default)]
        oom_killed: bool,
    },
    /// Acknowledgement for `TerminateGame`.
    TerminateAck {
        /// Matching `TerminateGame::request_id`.
        request_id: String,
        /// Target instance UUID.
        instance_id: Uuid,
        /// Whether termination succeeded or process was already stopped.
        ok: bool,
        /// Optional diagnostic detail when `ok == false`.
        #[serde(default)]
        error: Option<String>,
    },
    /// Completion result for `RunHeadlessJava` from `:worker`.
    HeadlessExited {
        /// Matching `RunHeadlessJava::request_id`.
        request_id: String,
        /// Exit code (`Some(0)` indicates success).
        #[serde(default)]
        exit_code: Option<i32>,
        /// Captured stdout tail.
        #[serde(default)]
        stdout: String,
        /// Captured stderr tail.
        #[serde(default)]
        stderr: String,
        /// Optional transport/execution error message.
        #[serde(default)]
        error: Option<String>,
    },
    /// Available built-in and plugin renderers returned for `ListRenderers`.
    RenderersList {
        /// Matching `ListRenderers::request_id`.
        request_id: String,
        /// Discovered renderer descriptors.
        renderers: Vec<AndroidRendererDescriptor>,
    },
    /// Generic protocol or execution error frame.
    Error {
        /// Optional matching request ID.
        #[serde(default)]
        request_id: Option<String>,
        /// Sanitized error message.
        message: String,
    },
}

/// Encodes a serializable bridge frame as a single newline-terminated NDJSON byte vector.
pub fn encode_ndjson_line<T: Serialize>(frame: &T) -> OreResult<Vec<u8>> {
    let mut bytes = serde_json::to_vec(frame).map_err(|err| {
        OreError::Storage(StorageError::Serialization {
            context: "android_bridge_encode",
            message: err.to_string(),
        })
    })?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// Decodes a single NDJSON line into a typed bridge frame.
pub fn decode_ndjson_line<T: for<'de> Deserialize<'de>>(line: &str) -> OreResult<T> {
    let trimmed = line.trim();
    if trimmed.len() > MAX_BRIDGE_LINE_BYTES {
        return Err(OreError::Validation(format!(
            "android bridge frame exceeded maximum size ({MAX_BRIDGE_LINE_BYTES} bytes)"
        )));
    }
    serde_json::from_str(trimmed).map_err(|err| {
        OreError::Storage(StorageError::Serialization {
            context: "android_bridge_decode",
            message: err.to_string(),
        })
    })
}

/// Object-safe bidirectional async byte stream used by [`AndroidBridgeConnector`].
pub trait AsyncBridgeStream: AsyncRead + AsyncWrite + Unpin + Send + 'static {}

impl<T> AsyncBridgeStream for T where T: AsyncRead + AsyncWrite + Unpin + Send + 'static {}

/// Boxed bidirectional bridge stream wrapper implementing `AsyncRead` + `AsyncWrite`.
pub struct BoxedBridgeStream(Box<dyn AsyncBridgeStream>);

impl BoxedBridgeStream {
    /// Wraps any `AsyncRead + AsyncWrite + Unpin + Send + 'static` stream.
    pub fn new<S: AsyncBridgeStream>(stream: S) -> Self {
        Self(Box::new(stream))
    }
}

impl AsyncRead for BoxedBridgeStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut *self.0).poll_read(cx, buf)
    }
}

impl AsyncWrite for BoxedBridgeStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut *self.0).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut *self.0).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut *self.0).poll_shutdown(cx)
    }
}

/// Transport factory creating fresh authenticated connections to `AndroidBridgeServer`.
#[async_trait]
pub trait AndroidBridgeConnector: Send + Sync {
    /// Opens a fresh stream to the local Android bridge server.
    async fn connect(&self) -> OreResult<BoxedBridgeStream>;

    /// Returns the per-launch bridge authentication token.
    fn auth_token(&self) -> OreResult<String>;
}

/// Pure-safe Rust client implementing [`JavaProcessSpawner`], [`JavaHeadlessRunner`],
/// and [`AndroidRendererCatalog`] over any [`AndroidBridgeConnector`].
pub struct AndroidBridgeClient<C: AndroidBridgeConnector> {
    connector: Arc<C>,
}

impl<C: AndroidBridgeConnector> Clone for AndroidBridgeClient<C> {
    fn clone(&self) -> Self {
        Self {
            connector: Arc::clone(&self.connector),
        }
    }
}

impl<C: AndroidBridgeConnector> AndroidBridgeClient<C> {
    /// Creates a new bridge client backed by `connector`.
    pub fn new(connector: Arc<C>) -> Self {
        Self { connector }
    }

    async fn connect_and_authenticate(
        &self,
    ) -> OreResult<(
        BufReader<tokio::io::ReadHalf<BoxedBridgeStream>>,
        tokio::io::WriteHalf<BoxedBridgeStream>,
    )> {
        let token = self.connector.auth_token()?;
        let stream = self.connector.connect().await?;
        let (read_half, mut write_half) = tokio::io::split(stream);
        let mut reader = BufReader::new(read_half);

        write_frame(
            &mut write_half,
            &BridgeClientFrame::Hello {
                token,
                protocol_version: ANDROID_BRIDGE_PROTOCOL_VERSION,
            },
        )
        .await?;

        let ack = tokio::time::timeout(BRIDGE_HANDSHAKE_TIMEOUT, read_server_frame(&mut reader))
            .await
            .map_err(|_| {
                OreError::Storage(StorageError::Io {
                    path: PathBuf::from("android-bridge.sock"),
                    message: "timed out waiting for Android bridge handshake acknowledgement"
                        .to_owned(),
                })
            })??;

        match ack {
            Some(BridgeServerFrame::HelloAck { ok: true, .. }) => Ok((reader, write_half)),
            Some(BridgeServerFrame::HelloAck {
                ok: false, error, ..
            }) => Err(OreError::Validation(format!(
                "Android bridge rejected authentication token: {}",
                error.unwrap_or_else(|| "unauthorized".to_owned())
            ))),
            Some(BridgeServerFrame::Error { message, .. }) => Err(OreError::Validation(format!(
                "Android bridge handshake error: {message}"
            ))),
            other => Err(OreError::Validation(format!(
                "unexpected Android bridge handshake frame: {other:?}"
            ))),
        }
    }

    /// Sends a fire-and-forget mute toggle for launcher UI gamepad forwarding.
    pub async fn set_launcher_input_muted(&self, muted: bool) -> OreResult<()> {
        let (_reader, mut writer) = self.connect_and_authenticate().await?;
        write_frame(
            &mut writer,
            &BridgeClientFrame::SetLauncherInputMuted { muted },
        )
        .await?;
        let _ = writer.shutdown().await;
        Ok(())
    }

    async fn send_terminate_game(&self, instance_id: Uuid) -> OreResult<()> {
        let (mut reader, mut writer) = self.connect_and_authenticate().await?;
        let request_id = Uuid::new_v4().to_string();
        write_frame(
            &mut writer,
            &BridgeClientFrame::TerminateGame {
                request_id: request_id.clone(),
                instance_id,
            },
        )
        .await?;

        if let Ok(Ok(Some(BridgeServerFrame::TerminateAck {
            ok: false, error, ..
        }))) = tokio::time::timeout(Duration::from_secs(5), read_server_frame(&mut reader)).await
        {
            warn!(
                %instance_id,
                error = ?error,
                "Android bridge reported non-ok TerminateAck"
            );
        }
        let _ = writer.shutdown().await;
        Ok(())
    }
}

#[async_trait]
impl<C: AndroidBridgeConnector + 'static> JavaProcessSpawner for AndroidBridgeClient<C> {
    async fn spawn(
        &self,
        instance_id: Uuid,
        spec: LaunchCommandSpec,
        log_sink: Option<GameLogCallback>,
    ) -> OreResult<Box<dyn RunningGameHandle>> {
        let (mut reader, mut writer) = self.connect_and_authenticate().await?;
        let request_id = Uuid::new_v4().to_string();
        let runtime_dir = derive_jre_home_dir(&spec.program);
        let renderer_id = spec
            .env
            .get("ORE_ANDROID_RENDERER")
            .cloned()
            .unwrap_or_else(|| ANDROID_RENDERER_MOBILEGLUES.to_owned());
        let resolution_scale_pct = spec
            .env
            .get("ORE_ANDROID_RESOLUTION_SCALE_PCT")
            .and_then(|raw| raw.parse::<u8>().ok())
            .map(clamp_android_resolution_scale_pct)
            .unwrap_or(DEFAULT_ANDROID_RESOLUTION_SCALE_PCT);
        let control_mode = spec
            .env
            .get("ORE_ANDROID_TOUCH_CONTROL_MODE")
            .cloned()
            .unwrap_or_else(|| "auto".to_owned());
        let gamepad_mode = spec
            .env
            .get("ORE_ANDROID_GAMEPAD_MODE")
            .cloned()
            .unwrap_or_else(|| "auto".to_owned());

        write_frame(
            &mut writer,
            &BridgeClientFrame::SpawnGame {
                request_id: request_id.clone(),
                instance_id,
                runtime_dir,
                renderer_id,
                resolution_scale_pct,
                control_mode,
                gamepad_mode,
                spec: BridgeLaunchSpec::from(&spec),
            },
        )
        .await?;

        let started_at = Instant::now();
        let tail = Arc::new(Mutex::new(VecDeque::<String>::with_capacity(
            TAIL_BUFFER_CAPACITY,
        )));

        let pid = tokio::time::timeout(BRIDGE_SPAWN_TIMEOUT, async {
            loop {
                let Some(frame) = read_server_frame(&mut reader).await? else {
                    return Err(OreError::Storage(StorageError::Io {
                        path: PathBuf::from("android-bridge.sock"),
                        message: "Android bridge closed connection before game_started".to_owned(),
                    }));
                };
                match frame {
                    BridgeServerFrame::GameStarted {
                        request_id: rid,
                        instance_id: id,
                        pid,
                    } if rid == request_id && id == instance_id => return Ok(pid),
                    BridgeServerFrame::GameLog {
                        instance_id: id,
                        stream,
                        line,
                    } if id == instance_id => {
                        record_and_emit_log(&stream, &line, &tail, &log_sink);
                    }
                    BridgeServerFrame::Error { message, .. } => {
                        return Err(OreError::Launch(LaunchError::ProcessStartFailed {
                            instance_id,
                            detail: message,
                        }));
                    }
                    other => {
                        debug!(
                            ?other,
                            "Ignoring unrelated Android bridge frame during spawn"
                        );
                    }
                }
            }
        })
        .await
        .map_err(|_| {
            OreError::Launch(LaunchError::ProcessStartFailed {
                instance_id,
                detail: "timed out waiting for Android :game process to start".to_owned(),
            })
        })??;

        let (exit_tx, exit_rx) = oneshot::channel::<GameExitOutcome>();
        let tail_bg = Arc::clone(&tail);
        let log_sink_bg = log_sink.clone();

        tokio::spawn(async move {
            // Keep write_half alive until the `:game` stream closes.
            let _keep_writer = writer;
            let outcome = loop {
                match read_server_frame(&mut reader).await {
                    Ok(Some(BridgeServerFrame::GameLog {
                        instance_id: id,
                        stream,
                        line,
                    })) if id == instance_id => {
                        record_and_emit_log(&stream, &line, &tail_bg, &log_sink_bg);
                    }
                    Ok(Some(BridgeServerFrame::GameExited {
                        instance_id: id,
                        exit_code,
                        signal,
                        oom_killed,
                    })) if id == instance_id => {
                        let tail_snapshot: Vec<String> = tail_bg.lock().iter().cloned().collect();
                        break build_android_exit_outcome(
                            started_at.elapsed().as_secs(),
                            exit_code,
                            signal,
                            oom_killed,
                            &tail_snapshot,
                        );
                    }
                    Ok(Some(_)) => {}
                    Ok(None) | Err(_) => {
                        let tail_snapshot: Vec<String> = tail_bg.lock().iter().cloned().collect();
                        break build_android_exit_outcome(
                            started_at.elapsed().as_secs(),
                            None,
                            None,
                            false,
                            &tail_snapshot,
                        );
                    }
                }
            };
            let _ = exit_tx.send(outcome);
        });

        Ok(Box::new(AndroidRunningGameHandle {
            instance_id,
            pid,
            client: self.clone(),
            exit_rx: Some(exit_rx),
        }))
    }
}

struct AndroidRunningGameHandle<C: AndroidBridgeConnector + 'static> {
    instance_id: Uuid,
    pid: Option<u32>,
    client: AndroidBridgeClient<C>,
    exit_rx: Option<oneshot::Receiver<GameExitOutcome>>,
}

#[async_trait]
impl<C: AndroidBridgeConnector + 'static> RunningGameHandle for AndroidRunningGameHandle<C> {
    fn instance_id(&self) -> Uuid {
        self.instance_id
    }

    fn pid(&self) -> Option<u32> {
        self.pid
    }

    async fn wait_exit(&mut self) -> OreResult<GameExitOutcome> {
        let Some(rx) = self.exit_rx.take() else {
            return Ok(GameExitOutcome {
                exit_code: None,
                duration_secs: 0,
                crash_summary: None,
                crash_summary_i18n: None,
            });
        };
        rx.await.map_err(|_| {
            OreError::Storage(StorageError::Io {
                path: PathBuf::from("android-bridge.sock"),
                message: "Android game monitor task terminated unexpectedly".to_owned(),
            })
        })
    }

    async fn terminate(&self) -> OreResult<()> {
        self.client.send_terminate_game(self.instance_id).await
    }
}

#[async_trait]
impl<C: AndroidBridgeConnector + 'static> JavaHeadlessRunner for AndroidBridgeClient<C> {
    async fn run(
        &self,
        request: HeadlessJavaRequest,
        cancel: CancellationToken,
    ) -> OreResult<HeadlessJavaOutcome> {
        if cancel.is_cancelled() {
            return Err(OreError::Cancelled);
        }

        let (mut reader, mut writer) = self.connect_and_authenticate().await?;
        let request_id = Uuid::new_v4().to_string();
        let runtime_dir = derive_jre_home_dir(&request.java_binary);

        write_frame(
            &mut writer,
            &BridgeClientFrame::RunHeadlessJava {
                request_id: request_id.clone(),
                runtime_dir,
                classpath: request.classpath,
                main_class: request.main_class.clone(),
                args: request.args,
                env: request.env,
                working_dir: request.working_dir.to_string_lossy().into_owned(),
                timeout_secs: request.timeout_secs,
            },
        )
        .await?;

        let outcome = tokio::select! {
            _ = cancel.cancelled() => {
                let _ = writer.shutdown().await;
                return Err(OreError::Cancelled);
            }
            res = async {
                loop {
                    let Some(frame) = read_server_frame(&mut reader).await? else {
                        return Err(OreError::Launch(LaunchError::LoaderProcessorFailed {
                            processor: request.main_class.clone(),
                            detail: "Android :worker bridge closed before headless_exited".to_owned(),
                        }));
                    };
                    match frame {
                        BridgeServerFrame::HeadlessExited {
                            request_id: rid,
                            exit_code,
                            stdout,
                            stderr,
                            error,
                        } if rid == request_id => {
                            if let Some(err_msg) = error {
                                return Err(OreError::Launch(LaunchError::LoaderProcessorFailed {
                                    processor: request.main_class.clone(),
                                    detail: err_msg,
                                }));
                            }
                            return Ok(HeadlessJavaOutcome {
                                exit_code,
                                stdout,
                                stderr,
                            });
                        }
                        BridgeServerFrame::Error { message, .. } => {
                            return Err(OreError::Launch(LaunchError::LoaderProcessorFailed {
                                processor: request.main_class.clone(),
                                detail: message,
                            }));
                        }
                        _ => {}
                    }
                }
            } => res?,
        };

        let _ = writer.shutdown().await;
        Ok(outcome)
    }
}

#[async_trait]
impl<C: AndroidBridgeConnector + 'static> AndroidRendererCatalog for AndroidBridgeClient<C> {
    async fn list_renderers(&self) -> OreResult<Vec<AndroidRendererDescriptor>> {
        let (mut reader, mut writer) = self.connect_and_authenticate().await?;
        let request_id = Uuid::new_v4().to_string();
        write_frame(
            &mut writer,
            &BridgeClientFrame::ListRenderers {
                request_id: request_id.clone(),
            },
        )
        .await?;

        let result = tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let Some(frame) = read_server_frame(&mut reader).await? else {
                    return Ok(default_builtin_renderers());
                };
                match frame {
                    BridgeServerFrame::RenderersList {
                        request_id: rid,
                        renderers,
                    } if rid == request_id => return Ok(renderers),
                    BridgeServerFrame::Error { message, .. } => {
                        return Err(OreError::Validation(message));
                    }
                    _ => {}
                }
            }
        })
        .await
        .map_err(|_| {
            OreError::Storage(StorageError::Io {
                path: PathBuf::from("android-bridge.sock"),
                message: "timed out querying Android renderer list".to_owned(),
            })
        })??;

        let _ = writer.shutdown().await;
        Ok(result)
    }
}

/// Returns the static built-in Android renderer descriptors (MobileGlues + GL4ES).
pub fn default_builtin_renderers() -> Vec<AndroidRendererDescriptor> {
    vec![
        AndroidRendererDescriptor {
            id: ANDROID_RENDERER_MOBILEGLUES.to_owned(),
            display_name: "MobileGlues (GLES 3.2)".to_owned(),
            is_builtin: true,
            min_gles_major: 3,
            notes: Some("Recommended for Minecraft 1.17–1.21+ and modern shaders".to_owned()),
        },
        AndroidRendererDescriptor {
            id: ore_domain::ANDROID_RENDERER_GL4ES.to_owned(),
            display_name: "GL4ES (Legacy OpenGL)".to_owned(),
            is_builtin: true,
            min_gles_major: 2,
            notes: Some("Compatibility fallback for Minecraft 1.7.10–1.16.5".to_owned()),
        },
    ]
}

fn derive_jre_home_dir(java_binary: &std::path::Path) -> String {
    if let Some(bin_dir) = java_binary.parent()
        && bin_dir.file_name().and_then(|n| n.to_str()) == Some("bin")
        && let Some(home) = bin_dir.parent()
    {
        return home.to_string_lossy().into_owned();
    }
    java_binary.to_string_lossy().into_owned()
}

async fn write_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    frame: &BridgeClientFrame,
) -> OreResult<()> {
    let encoded = encode_ndjson_line(frame)?;
    writer.write_all(&encoded).await.map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: PathBuf::from("android-bridge.sock"),
            message: format!("failed writing Android bridge frame: {err}"),
        })
    })?;
    writer.flush().await.map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: PathBuf::from("android-bridge.sock"),
            message: format!("failed flushing Android bridge frame: {err}"),
        })
    })
}

async fn read_server_frame<R: AsyncRead + Unpin>(
    reader: &mut BufReader<R>,
) -> OreResult<Option<BridgeServerFrame>> {
    let mut line = String::new();
    let n = reader.read_line(&mut line).await.map_err(|err| {
        OreError::Storage(StorageError::Io {
            path: PathBuf::from("android-bridge.sock"),
            message: format!("failed reading Android bridge frame: {err}"),
        })
    })?;
    if n == 0 {
        return Ok(None);
    }
    decode_ndjson_line(&line).map(Some)
}

fn record_and_emit_log(
    stream_name: &str,
    raw_line: &str,
    tail: &Arc<Mutex<VecDeque<String>>>,
    log_sink: &Option<GameLogCallback>,
) {
    let stream = match stream_name {
        "stderr" => GameLogStream::Stderr,
        "launcher" => GameLogStream::Launcher,
        _ => GameLogStream::Stdout,
    };
    let sanitized = redact_sensitive_text(raw_line);
    {
        let mut guard = tail.lock();
        if guard.len() >= TAIL_BUFFER_CAPACITY {
            guard.pop_front();
        }
        guard.push_back(sanitized.clone());
    }
    if let Some(sink) = log_sink {
        sink(GameLogLine {
            timestamp: Utc::now(),
            stream,
            line: sanitized,
        });
    }
}

fn build_android_exit_outcome(
    duration_secs: u64,
    exit_code: Option<i32>,
    signal: Option<i32>,
    oom_killed: bool,
    tail_snapshot: &[String],
) -> GameExitOutcome {
    if oom_killed {
        let loc = LocalizedText::new(
            "crash.android_oom_killed",
            "Android terminated the game process due to low memory (LMK/OOM). Lower JVM maximum memory or render resolution scale and retry.",
        );
        return GameExitOutcome {
            exit_code: exit_code.or(signal.map(|s| 128 + s)),
            duration_secs,
            crash_summary: Some(loc.fallback.clone()),
            crash_summary_i18n: Some(loc),
        };
    }

    let effective_code = exit_code.or(signal.map(|s| 128 + s));
    let crash_summary_i18n = analyze_exit_localized(effective_code, tail_snapshot);
    let crash_summary = crash_summary_i18n.as_ref().map(|loc| loc.fallback.clone());
    GameExitOutcome {
        exit_code: effective_code,
        duration_secs,
        crash_summary,
        crash_summary_i18n,
    }
}

#[cfg(test)]
mod tests;
