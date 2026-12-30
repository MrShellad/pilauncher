//! Desktop (Windows / Linux / macOS) child process spawner with async stdout/stderr log
//! streaming, crash tail capture, and clean termination.

use std::collections::VecDeque;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Instant;

use async_trait::async_trait;
use chrono::Utc;
use ore_domain::{OreError, OreResult, StorageError};
use ore_ports::{
    GameExitOutcome, GameLogCallback, GameLogLine, GameLogStream, HeadlessJavaOutcome,
    HeadlessJavaRequest, JavaHeadlessRunner, JavaProcessSpawner, LaunchCommandSpec,
    RunningGameHandle,
};
use parking_lot::Mutex;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{Mutex as AsyncMutex, oneshot};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::core::crash::analyze_exit_localized;

const TAIL_BUFFER_CAPACITY: usize = 160;

/// Spawns Minecraft Java processes natively on Windows, Linux (including Steam Deck), and macOS.
#[derive(Debug, Default)]
pub(crate) struct DesktopProcessSpawner;

#[async_trait]
impl JavaProcessSpawner for DesktopProcessSpawner {
    async fn spawn(
        &self,
        instance_id: Uuid,
        spec: LaunchCommandSpec,
        log_sink: Option<GameLogCallback>,
    ) -> OreResult<Box<dyn RunningGameHandle>> {
        let mut cmd = Command::new(&spec.program);
        cmd.args(&spec.args)
            .current_dir(&spec.working_dir)
            .envs(&spec.env)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(target_os = "windows")]
        {
            // Prevent spawning an empty CMD console window when launching `java.exe` on Windows;
            // Minecraft's own GLFW/LWJGL game window renders normally.
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd.spawn().map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: spec.program.clone(),
                message: format!("failed to spawn Java game process: {err}"),
            })
        })?;

        let pid = child.id();
        let started_at = Instant::now();
        let tail = Arc::new(Mutex::new(VecDeque::<String>::with_capacity(
            TAIL_BUFFER_CAPACITY,
        )));

        if let Some(stdout) = child.stdout.take() {
            spawn_log_reader(
                stdout,
                GameLogStream::Stdout,
                tail.clone(),
                log_sink.clone(),
            );
        }
        if let Some(stderr) = child.stderr.take() {
            spawn_log_reader(stderr, GameLogStream::Stderr, tail.clone(), log_sink);
        }

        let (kill_tx, kill_rx) = oneshot::channel::<()>();

        Ok(Box::new(DesktopRunningGameHandle {
            instance_id,
            pid,
            started_at,
            tail,
            child: Arc::new(AsyncMutex::new(child)),
            kill_tx: Mutex::new(Some(kill_tx)),
            kill_rx: Some(kill_rx),
        }))
    }
}

struct DesktopRunningGameHandle {
    instance_id: Uuid,
    pid: Option<u32>,
    started_at: Instant,
    tail: Arc<Mutex<VecDeque<String>>>,
    child: Arc<AsyncMutex<Child>>,
    kill_tx: Mutex<Option<oneshot::Sender<()>>>,
    kill_rx: Option<oneshot::Receiver<()>>,
}

#[async_trait]
impl RunningGameHandle for DesktopRunningGameHandle {
    fn instance_id(&self) -> Uuid {
        self.instance_id
    }

    fn pid(&self) -> Option<u32> {
        self.pid
    }

    async fn wait_exit(&mut self) -> OreResult<GameExitOutcome> {
        let mut kill_rx = self.kill_rx.take();
        let status = {
            let mut guard = self.child.lock().await;
            if let Some(ref mut rx) = kill_rx {
                tokio::select! {
                    res = guard.wait() => res,
                    _ = rx => {
                        let _ = guard.kill().await;
                        guard.wait().await
                    }
                }
            } else {
                guard.wait().await
            }
        }
        .map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: std::path::PathBuf::from("java"),
                message: format!("failed waiting on Minecraft process: {err}"),
            })
        })?;

        let duration_secs = self.started_at.elapsed().as_secs();
        let exit_code = status.code();
        let tail_snapshot: Vec<String> = self.tail.lock().iter().cloned().collect();
        let crash_summary_i18n = analyze_exit_localized(exit_code, &tail_snapshot);
        let crash_summary = crash_summary_i18n.as_ref().map(|loc| loc.fallback.clone());

        Ok(GameExitOutcome {
            exit_code,
            duration_secs,
            crash_summary,
            crash_summary_i18n,
        })
    }

    async fn terminate(&self) -> OreResult<()> {
        if let Some(tx) = self.kill_tx.lock().take()
            && tx.send(()).is_ok()
        {
            return Ok(());
        }
        let mut guard = self.child.lock().await;
        let _ = guard.kill().await;
        Ok(())
    }
}

fn spawn_log_reader<R>(
    reader: R,
    stream: GameLogStream,
    tail: Arc<Mutex<VecDeque<String>>>,
    log_sink: Option<GameLogCallback>,
) where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut lines = BufReader::new(reader).lines();
        while let Ok(Some(raw_line)) = lines.next_line().await {
            let sanitized = sanitize_log_line(&raw_line);
            {
                let mut guard = tail.lock();
                if guard.len() >= TAIL_BUFFER_CAPACITY {
                    guard.pop_front();
                }
                guard.push_back(sanitized.clone());
            }
            if let Some(ref sink) = log_sink {
                sink(GameLogLine {
                    timestamp: Utc::now(),
                    stream,
                    line: sanitized,
                });
            }
        }
    });
}

fn sanitize_log_line(line: &str) -> String {
    if !line.contains("accessToken") && !line.contains("Bearer ") {
        return line.to_owned();
    }
    let mut words: Vec<&str> = line.split_whitespace().collect();
    let mut redact_next = false;
    for word in &mut words {
        if redact_next {
            *word = "***REDACTED***";
            redact_next = false;
        } else if *word == "--accessToken" || *word == "Bearer" {
            redact_next = true;
        }
    }
    words.join(" ")
}

/// Desktop implementation of [`JavaHeadlessRunner`] executing Forge / NeoForge installer
/// processors directly via `tokio::process::Command` without flashing Windows console windows.
#[derive(Debug, Default)]
pub(crate) struct DesktopHeadlessJavaRunner;

#[async_trait]
impl JavaHeadlessRunner for DesktopHeadlessJavaRunner {
    async fn run(
        &self,
        request: HeadlessJavaRequest,
        cancel: CancellationToken,
    ) -> OreResult<HeadlessJavaOutcome> {
        if cancel.is_cancelled() {
            return Err(OreError::Cancelled);
        }

        let mut cmd = Command::new(&request.java_binary);
        cmd.arg("-cp")
            .arg(&request.classpath)
            .arg(&request.main_class)
            .args(&request.args)
            .current_dir(&request.working_dir)
            .envs(&request.env)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env_remove("_JAVA_OPTIONS");

        super::configure_hidden_command(&mut cmd);

        let mut child = cmd.spawn().map_err(|err| {
            OreError::Launch(ore_domain::LaunchError::LoaderProcessorFailed {
                processor: request.main_class.clone(),
                detail: format!(
                    "failed to spawn via {}: {err}",
                    request.java_binary.display()
                ),
            })
        })?;

        let mut stdout_pipe = child.stdout.take();
        let mut stderr_pipe = child.stderr.take();
        let stdout_task = tokio::spawn(async move {
            let mut buf = Vec::new();
            if let Some(ref mut out) = stdout_pipe {
                let _ = out.read_to_end(&mut buf).await;
            }
            buf
        });
        let stderr_task = tokio::spawn(async move {
            let mut buf = Vec::new();
            if let Some(ref mut err) = stderr_pipe {
                let _ = err.read_to_end(&mut buf).await;
            }
            buf
        });

        let status = tokio::select! {
            wait_res = child.wait() => {
                wait_res.map_err(|err| {
                    OreError::Launch(ore_domain::LaunchError::LoaderProcessorFailed {
                        processor: request.main_class.clone(),
                        detail: format!("process wait error: {err}"),
                    })
                })?
            }
            _ = cancel.cancelled() => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                return Err(OreError::Cancelled);
            }
        };

        let stdout_bytes = stdout_task.await.unwrap_or_default();
        let stderr_bytes = stderr_task.await.unwrap_or_default();

        Ok(HeadlessJavaOutcome {
            exit_code: status.code(),
            stdout: String::from_utf8_lossy(&stdout_bytes).into_owned(),
            stderr: String::from_utf8_lossy(&stderr_bytes).into_owned(),
        })
    }
}
