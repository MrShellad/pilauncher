use std::sync::atomic::{AtomicBool, Ordering};

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream};
use tokio::sync::mpsc;

use super::*;

struct DuplexMockConnector {
    token: String,
    server_tx: mpsc::UnboundedSender<DuplexStream>,
}

#[async_trait]
impl AndroidBridgeConnector for DuplexMockConnector {
    async fn connect(&self) -> OreResult<BoxedBridgeStream> {
        let (client_end, server_end) = tokio::io::duplex(64 * 1024);
        self.server_tx.send(server_end).map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: PathBuf::from("mock-bridge"),
                message: format!("mock server closed: {err}"),
            })
        })?;
        Ok(BoxedBridgeStream::new(client_end))
    }

    fn auth_token(&self) -> OreResult<String> {
        Ok(self.token.clone())
    }
}

async fn send_server(writer: &mut tokio::io::WriteHalf<DuplexStream>, frame: BridgeServerFrame) {
    if let Ok(bytes) = encode_ndjson_line(&frame) {
        let _ = writer.write_all(&bytes).await;
        let _ = writer.flush().await;
    }
}

fn sample_launch_spec() -> LaunchCommandSpec {
    let mut env = BTreeMap::new();
    env.insert("ORE_ANDROID_RENDERER".to_owned(), "mobileglues".to_owned());
    env.insert(
        "ORE_ANDROID_RESOLUTION_SCALE_PCT".to_owned(),
        "85".to_owned(),
    );
    LaunchCommandSpec {
        program: PathBuf::from("/data/user/0/org.orelauncher.app/files/runtime/java/21/bin/java"),
        args: vec![
            "-Xmx2048M".to_owned(),
            "--accessToken".to_owned(),
            "SUPER_SECRET_TOKEN".to_owned(),
        ],
        redacted_args: vec![
            "-Xmx2048M".to_owned(),
            "--accessToken".to_owned(),
            "***REDACTED***".to_owned(),
        ],
        env,
        working_dir: PathBuf::from("/data/user/0/org.orelauncher.app/files/instances/demo"),
    }
}

#[tokio::test]
async fn rejects_invalid_handshake_token_cleanly() -> Result<(), Box<dyn std::error::Error>> {
    let (tx, mut rx) = mpsc::unbounded_channel::<DuplexStream>();
    let server_task = tokio::spawn(async move {
        if let Some(stream) = rx.recv().await {
            let (r, mut w) = tokio::io::split(stream);
            let mut lines = BufReader::new(r).lines();
            if let Ok(Some(line)) = lines.next_line().await
                && let Ok(BridgeClientFrame::Hello { token, .. }) = decode_ndjson_line(&line)
            {
                let ok = token == "expected-token";
                send_server(
                    &mut w,
                    BridgeServerFrame::HelloAck {
                        ok,
                        protocol_version: ANDROID_BRIDGE_PROTOCOL_VERSION,
                        error: (!ok).then(|| "invalid token".to_owned()),
                    },
                )
                .await;
            }
        }
    });

    let client = AndroidBridgeClient::new(Arc::new(DuplexMockConnector {
        token: "wrong-token".to_owned(),
        server_tx: tx,
    }));
    let err = client
        .spawn(Uuid::new_v4(), sample_launch_spec(), None)
        .await
        .err()
        .ok_or("expected auth error for wrong token")?;
    assert!(err.to_string().contains("invalid token"));
    let _ = server_task.await;
    Ok(())
}

#[tokio::test]
async fn streams_redacted_logs_and_reports_clean_and_oom_exits()
-> Result<(), Box<dyn std::error::Error>> {
    let (tx, mut rx) = mpsc::unbounded_channel::<DuplexStream>();
    let server_task = tokio::spawn(async move {
        let mut run_index = 0u32;
        while let Some(stream) = rx.recv().await {
            let idx = run_index;
            run_index += 1;
            tokio::spawn(async move {
                let (r, mut w) = tokio::io::split(stream);
                let mut lines = BufReader::new(r).lines();
                let Some(Ok(hello_line)) = lines.next_line().await.transpose() else {
                    return;
                };
                let Ok(BridgeClientFrame::Hello { token, .. }) = decode_ndjson_line(&hello_line)
                else {
                    return;
                };
                assert_eq!(token, "secret-session-token");
                send_server(
                    &mut w,
                    BridgeServerFrame::HelloAck {
                        ok: true,
                        protocol_version: ANDROID_BRIDGE_PROTOCOL_VERSION,
                        error: None,
                    },
                )
                .await;

                if let Ok(Some(req_line)) = lines.next_line().await
                    && let Ok(BridgeClientFrame::SpawnGame {
                        request_id,
                        instance_id,
                        runtime_dir,
                        renderer_id,
                        resolution_scale_pct,
                        ..
                    }) = decode_ndjson_line(&req_line)
                {
                    assert_eq!(
                        runtime_dir,
                        "/data/user/0/org.orelauncher.app/files/runtime/java/21"
                    );
                    assert_eq!(renderer_id, "mobileglues");
                    assert_eq!(resolution_scale_pct, 85);

                    send_server(
                        &mut w,
                        BridgeServerFrame::GameStarted {
                            request_id,
                            instance_id,
                            pid: Some(4200 + idx),
                        },
                    )
                    .await;
                    send_server(
                        &mut w,
                        BridgeServerFrame::GameLog {
                            instance_id,
                            stream: "stdout".to_owned(),
                            line: "Logged in with Bearer eyJhbGciOiJSUzI1NiJ9.secret.sig"
                                .to_owned(),
                        },
                    )
                    .await;
                    if idx == 0 {
                        send_server(
                            &mut w,
                            BridgeServerFrame::GameExited {
                                instance_id,
                                exit_code: Some(0),
                                signal: None,
                                oom_killed: false,
                            },
                        )
                        .await;
                    } else {
                        send_server(
                            &mut w,
                            BridgeServerFrame::GameExited {
                                instance_id,
                                exit_code: None,
                                signal: Some(9),
                                oom_killed: true,
                            },
                        )
                        .await;
                    }
                }
            });
        }
    });

    let client = AndroidBridgeClient::new(Arc::new(DuplexMockConnector {
        token: "secret-session-token".to_owned(),
        server_tx: tx,
    }));

    // Run 1: clean exit + redacted log line
    let captured_logs = Arc::new(Mutex::new(Vec::<String>::new()));
    let logs_sink_vec = Arc::clone(&captured_logs);
    let sink: GameLogCallback = Arc::new(move |entry| {
        logs_sink_vec.lock().push(entry.line);
    });
    let mut handle = client
        .spawn(Uuid::new_v4(), sample_launch_spec(), Some(sink))
        .await?;
    assert_eq!(handle.pid(), Some(4200));
    let exit = handle.wait_exit().await?;
    assert_eq!(exit.exit_code, Some(0));
    assert!(exit.crash_summary.is_none());
    let logs = captured_logs.lock().clone();
    assert_eq!(logs.len(), 1);
    assert!(!logs[0].contains("secret.sig"));

    // Run 2: OOM killed exit
    let mut handle2 = client
        .spawn(Uuid::new_v4(), sample_launch_spec(), None)
        .await?;
    assert_eq!(handle2.pid(), Some(4201));
    let oom_exit = handle2.wait_exit().await?;
    assert_eq!(oom_exit.exit_code, Some(137));
    assert!(
        oom_exit
            .crash_summary
            .as_deref()
            .is_some_and(|s| s.contains("LMK/OOM"))
    );

    server_task.abort();
    Ok(())
}

#[tokio::test]
async fn supports_terminate_headless_processor_cancellation_and_renderer_listing()
-> Result<(), Box<dyn std::error::Error>> {
    let (tx, mut rx) = mpsc::unbounded_channel::<DuplexStream>();
    let terminated_flag = Arc::new(AtomicBool::new(false));
    let term_flag_srv = Arc::clone(&terminated_flag);
    let (exit_trigger_tx, exit_trigger_rx) = mpsc::unbounded_channel::<Uuid>();

    let server_task = tokio::spawn(async move {
        let exit_tx_shared = Arc::new(exit_trigger_tx);
        let exit_rx_shared = Arc::new(tokio::sync::Mutex::new(Some(exit_trigger_rx)));
        while let Some(stream) = rx.recv().await {
            let term_flag = Arc::clone(&term_flag_srv);
            let exit_tx = Arc::clone(&exit_tx_shared);
            let exit_rx_holder = Arc::clone(&exit_rx_shared);
            tokio::spawn(async move {
                let (r, mut w) = tokio::io::split(stream);
                let mut lines = BufReader::new(r).lines();
                let Some(Ok(hello_line)) = lines.next_line().await.transpose() else {
                    return;
                };
                if decode_ndjson_line::<BridgeClientFrame>(&hello_line).is_err() {
                    return;
                }
                send_server(
                    &mut w,
                    BridgeServerFrame::HelloAck {
                        ok: true,
                        protocol_version: ANDROID_BRIDGE_PROTOCOL_VERSION,
                        error: None,
                    },
                )
                .await;

                let Some(Ok(req_line)) = lines.next_line().await.transpose() else {
                    return;
                };
                let Ok(req) = decode_ndjson_line::<BridgeClientFrame>(&req_line) else {
                    return;
                };
                match req {
                    BridgeClientFrame::SpawnGame {
                        request_id,
                        instance_id,
                        ..
                    } => {
                        send_server(
                            &mut w,
                            BridgeServerFrame::GameStarted {
                                request_id,
                                instance_id,
                                pid: Some(9001),
                            },
                        )
                        .await;
                        let mut maybe_rx = exit_rx_holder.lock().await.take();
                        if let Some(ref mut rx_wait) = maybe_rx {
                            let _ = rx_wait.recv().await;
                        }
                        send_server(
                            &mut w,
                            BridgeServerFrame::GameExited {
                                instance_id,
                                exit_code: None,
                                signal: Some(15),
                                oom_killed: false,
                            },
                        )
                        .await;
                    }
                    BridgeClientFrame::TerminateGame {
                        request_id,
                        instance_id,
                    } => {
                        term_flag.store(true, Ordering::SeqCst);
                        let _ = exit_tx.send(instance_id);
                        send_server(
                            &mut w,
                            BridgeServerFrame::TerminateAck {
                                request_id,
                                instance_id,
                                ok: true,
                                error: None,
                            },
                        )
                        .await;
                    }
                    BridgeClientFrame::RunHeadlessJava {
                        request_id,
                        main_class,
                        ..
                    } => {
                        if main_class.contains("Slow") {
                            tokio::time::sleep(Duration::from_secs(30)).await;
                        } else {
                            send_server(
                                &mut w,
                                BridgeServerFrame::HeadlessExited {
                                    request_id,
                                    exit_code: Some(0),
                                    stdout: "processor ok".to_owned(),
                                    stderr: String::new(),
                                    error: None,
                                },
                            )
                            .await;
                        }
                    }
                    BridgeClientFrame::ListRenderers { request_id } => {
                        send_server(
                            &mut w,
                            BridgeServerFrame::RenderersList {
                                request_id,
                                renderers: default_builtin_renderers(),
                            },
                        )
                        .await;
                    }
                    _ => {}
                }
            });
        }
    });

    let client = AndroidBridgeClient::new(Arc::new(DuplexMockConnector {
        token: "tok".to_owned(),
        server_tx: tx,
    }));

    // 1. Terminate active game cleanly
    let mut handle = client
        .spawn(Uuid::new_v4(), sample_launch_spec(), None)
        .await?;
    handle.terminate().await?;
    let exit = handle.wait_exit().await?;
    assert!(terminated_flag.load(Ordering::SeqCst));
    assert_eq!(exit.exit_code, Some(143));

    // 2. Run headless Forge/NeoForge processor cleanly
    let ok_out = client
        .run(
            HeadlessJavaRequest {
                java_binary: PathBuf::from("/data/runtime/java/21/bin/java"),
                classpath: "/data/libs/tool.jar".to_owned(),
                main_class: "net.neoforged.installertools.ConsoleTool".to_owned(),
                args: vec!["--task".to_owned(), "MERGE_JARS".to_owned()],
                env: BTreeMap::new(),
                working_dir: PathBuf::from("/data/instances/nf"),
                timeout_secs: Some(60),
            },
            CancellationToken::new(),
        )
        .await?;
    assert!(ok_out.is_success());
    assert_eq!(ok_out.stdout, "processor ok");

    // 3. Cancellation aborts slow processor cleanly
    let cancel = CancellationToken::new();
    let cancel_clone = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(30)).await;
        cancel_clone.cancel();
    });
    let cancelled = client
        .run(
            HeadlessJavaRequest {
                java_binary: PathBuf::from("/data/runtime/java/21/bin/java"),
                classpath: "/data/libs/slow.jar".to_owned(),
                main_class: "SlowProcessor".to_owned(),
                args: Vec::new(),
                env: BTreeMap::new(),
                working_dir: PathBuf::from("/data/instances/nf"),
                timeout_secs: None,
            },
            cancel,
        )
        .await;
    assert!(matches!(cancelled, Err(OreError::Cancelled)));

    // 4. Renderer catalog listing
    let renderers = client.list_renderers().await?;
    assert_eq!(renderers.len(), 2);
    assert_eq!(renderers[0].id, "mobileglues");
    assert_eq!(renderers[1].id, "gl4es");

    server_task.abort();
    Ok(())
}
