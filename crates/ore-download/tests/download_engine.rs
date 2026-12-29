//! Offline deterministic integration tests for `ore-download` backed by a local Tokio HTTP server.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use ore_domain::{
    DownloadSettings, MirrorSourceMode, OreError, ResourceKind, TaskRunState, TaskStage,
};
use ore_download::UniversalDownloader;
use ore_event::{EventBus, OreEvent};
use ore_ports::{DownloadJob, DownloadOptions, DownloadPlan, Downloader};
use sha1::{Digest as _, Sha1};
use sha2::{Sha256, Sha512};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[derive(Clone)]
struct MockFile {
    body: Arc<Vec<u8>>,
    support_range: bool,
    fail_first_n_with_500: usize,
    fail_first_n_with_403: usize,
    hits: Arc<AtomicUsize>,
}

async fn start_mock_server(
    routes: HashMap<String, MockFile>,
) -> Result<(String, tokio::task::JoinHandle<()>), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let routes = Arc::new(routes);

    let handle = tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let routes = routes.clone();
            tokio::spawn(async move {
                let mut req_buf = [0_u8; 4096];
                let Ok(n) = stream.read(&mut req_buf).await else {
                    return;
                };
                if n == 0 {
                    return;
                }
                let req_text = String::from_utf8_lossy(&req_buf[..n]);
                let mut lines = req_text.lines();
                let Some(first_line) = lines.next() else {
                    return;
                };
                let mut parts = first_line.split_whitespace();
                let method = parts.next().unwrap_or("GET");
                let path = parts.next().unwrap_or("/");

                let mut range_header: Option<(u64, Option<u64>)> = None;
                for line in lines {
                    if let Some((k, v)) = line.split_once(':')
                        && k.trim().eq_ignore_ascii_case("range")
                        && let Some(spec) = v.trim().strip_prefix("bytes=")
                        && let Some((s, e)) = spec.split_once('-')
                        && let Ok(start) = s.trim().parse::<u64>()
                    {
                        let end = if e.trim().is_empty() {
                            None
                        } else {
                            e.trim().parse::<u64>().ok()
                        };
                        range_header = Some((start, end));
                    }
                }

                let Some(file) = routes.get(path) else {
                    let _ = stream
                        .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                        .await;
                    return;
                };

                let hit = file.hits.fetch_add(1, Ordering::SeqCst);
                if method == "GET" && hit < file.fail_first_n_with_500 {
                    let _ = stream
                        .write_all(b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                        .await;
                    return;
                }
                if method == "GET"
                    && file.fail_first_n_with_403 > 0
                    && hit < file.fail_first_n_with_403
                {
                    let _ = stream
                        .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                        .await;
                    return;
                }

                let total_len = file.body.len() as u64;
                let accept_ranges = if file.support_range {
                    "Accept-Ranges: bytes\r\n"
                } else {
                    ""
                };

                if method == "HEAD" {
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {total_len}\r\n{accept_ranges}ETag: \"mock-v1\"\r\nConnection: close\r\n\r\n"
                    );
                    let _ = stream.write_all(header.as_bytes()).await;
                    return;
                }

                if file.support_range
                    && let Some((start, maybe_end)) = range_header
                {
                    let end = maybe_end
                        .unwrap_or_else(|| total_len.saturating_sub(1))
                        .min(total_len.saturating_sub(1));
                    if start > end || start >= total_len {
                        let _ = stream
                            .write_all(b"HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                            .await;
                        return;
                    }
                    let slice = &file.body[start as usize..=end as usize];
                    let header = format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {start}-{end}/{total_len}\r\nAccept-Ranges: bytes\r\nETag: \"mock-v1\"\r\nConnection: close\r\n\r\n",
                        slice.len()
                    );
                    let _ = stream.write_all(header.as_bytes()).await;
                    let _ = stream.write_all(slice).await;
                    return;
                }

                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {total_len}\r\n{accept_ranges}ETag: \"mock-v1\"\r\nConnection: close\r\n\r\n"
                );
                let _ = stream.write_all(header.as_bytes()).await;
                let _ = stream.write_all(&file.body).await;
            });
        }
    });

    Ok((format!("http://{addr}"), handle))
}

#[tokio::test]
async fn universal_downloader_verifies_multi_hash_fallbacks_retries_and_skips_cache()
-> Result<(), Box<dyn std::error::Error>> {
    let payload_good = Arc::new(b"minecraft-client-and-mod-payload-verified".to_vec());
    let payload_bad = Arc::new(b"corrupted-mirror-bytes".to_vec());
    let payload_flaky = Arc::new(b"flaky-asset-recovered-after-retry".to_vec());

    let mut routes = HashMap::new();
    routes.insert(
        "/corrupt.jar".to_owned(),
        MockFile {
            body: payload_bad,
            support_range: false,
            fail_first_n_with_500: 0,
            fail_first_n_with_403: 0,
            hits: Arc::new(AtomicUsize::new(0)),
        },
    );
    routes.insert(
        "/official.jar".to_owned(),
        MockFile {
            body: payload_good.clone(),
            support_range: false,
            fail_first_n_with_500: 0,
            fail_first_n_with_403: 0,
            hits: Arc::new(AtomicUsize::new(0)),
        },
    );
    let flaky_hits = Arc::new(AtomicUsize::new(0));
    routes.insert(
        "/flaky.bin".to_owned(),
        MockFile {
            body: payload_flaky.clone(),
            support_range: false,
            fail_first_n_with_500: 1,
            fail_first_n_with_403: 0,
            hits: flaky_hits.clone(),
        },
    );

    let (base_url, server) = start_mock_server(routes).await?;
    let temp_root = std::env::temp_dir().join(format!("ore-dl-test-{}", Uuid::new_v4()));
    let downloader = UniversalDownloader::new(
        DownloadSettings::default(),
        temp_root.join("cache"),
        EventBus::default(),
    )?;

    let good_dest = temp_root.join("mods").join("example.jar");
    let flaky_dest = temp_root.join("assets").join("flaky.bin");

    let job_fallback = DownloadJob::new(
        "mod:example",
        ResourceKind::Mod,
        format!("{base_url}/corrupt.jar"),
        good_dest.clone(),
    )
    .with_fallbacks(vec![format!("{base_url}/official.jar")])
    .with_sha1(hex::encode(Sha1::digest(&*payload_good)))
    .with_sha256(hex::encode(Sha256::digest(&*payload_good)))
    .with_sha512(hex::encode(Sha512::digest(&*payload_good)))
    .with_size(payload_good.len() as u64);

    let job_flaky = DownloadJob::new(
        "asset:flaky",
        ResourceKind::MinecraftAsset,
        format!("{base_url}/flaky.bin"),
        flaky_dest.clone(),
    )
    .with_sha1(hex::encode(Sha1::digest(&*payload_flaky)))
    .with_size(payload_flaky.len() as u64);

    let opts = DownloadOptions {
        stage: TaskStage::DownloadingMods,
        ..DownloadOptions::default()
    };
    let report = downloader
        .download_batch(
            vec![job_fallback.clone(), job_flaky.clone()],
            opts.clone(),
            CancellationToken::new(),
            None,
        )
        .await?;

    assert!(report.is_complete_success());
    assert_eq!(report.downloaded_files, 2);
    assert_eq!(report.skipped_files, 0);
    assert_eq!(std::fs::read(&good_dest)?, *payload_good);
    assert_eq!(std::fs::read(&flaky_dest)?, *payload_flaky);
    assert!(flaky_hits.load(Ordering::SeqCst) >= 2);

    // Second run must skip both files from local cache with zero network bytes transferred.
    let second = downloader
        .download_batch(
            vec![job_fallback, job_flaky],
            opts,
            CancellationToken::new(),
            None,
        )
        .await?;
    assert!(second.is_complete_success());
    assert_eq!(second.downloaded_files, 0);
    assert_eq!(second.skipped_files, 2);
    assert_eq!(second.bytes_transferred, 0);

    server.abort();
    let _ = std::fs::remove_dir_all(&temp_root);
    Ok(())
}

#[tokio::test]
async fn large_file_uses_multipart_range_acceleration_and_verifies_sha256()
-> Result<(), Box<dyn std::error::Error>> {
    // 5 MiB deterministic payload with threshold lowered to 4 MiB for fast CI execution.
    let size = 5 * 1024 * 1024_usize;
    let payload: Vec<u8> = (0..size).map(|i| ((i * 31) % 251) as u8).collect();
    let expected_sha256 = hex::encode(Sha256::digest(&payload));
    let payload_arc = Arc::new(payload);
    let hits = Arc::new(AtomicUsize::new(0));

    let mut routes = HashMap::new();
    routes.insert(
        "/large-jre.bin".to_owned(),
        MockFile {
            body: payload_arc.clone(),
            support_range: true,
            fail_first_n_with_500: 0,
            fail_first_n_with_403: 0,
            hits: hits.clone(),
        },
    );

    let (base_url, server) = start_mock_server(routes).await?;
    let temp_root = std::env::temp_dir().join(format!("ore-dl-mp-{}", Uuid::new_v4()));
    let downloader = UniversalDownloader::new(
        DownloadSettings::default(),
        temp_root.join("cache"),
        EventBus::default(),
    )?;

    let dest = temp_root.join("runtime").join("jre.bin");
    let job = DownloadJob::new(
        "jre:21",
        ResourceKind::JavaRuntime,
        format!("{base_url}/large-jre.bin"),
        dest.clone(),
    )
    .with_sha256(expected_sha256)
    .with_size(size as u64)
    .with_resume(true);

    let opts = DownloadOptions {
        stage: TaskStage::DownloadingJava,
        multipart_threshold_bytes: 4 * 1024 * 1024,
        multipart_chunks: 3,
        emit_terminal_state: true,
        ..DownloadOptions::default()
    };

    let terminal_seen = Arc::new(AtomicUsize::new(0));
    let seen_clone = terminal_seen.clone();
    let cb = Arc::new(move |snap: ore_domain::TaskProgressSnapshot| {
        if snap.state == TaskRunState::Completed {
            seen_clone.fetch_add(1, Ordering::SeqCst);
        }
    });

    let report = downloader
        .download_batch(vec![job], opts, CancellationToken::new(), Some(cb))
        .await?;

    assert!(report.is_complete_success());
    assert_eq!(report.downloaded_files, 1);
    assert_eq!(std::fs::read(&dest)?, *payload_arc);
    // 1 HEAD + at least 2 Range GET chunks
    assert!(hits.load(Ordering::SeqCst) >= 3);
    assert_eq!(terminal_seen.load(Ordering::SeqCst), 1);

    server.abort();
    let _ = std::fs::remove_dir_all(&temp_root);
    Ok(())
}

#[tokio::test]
async fn cancelled_batch_returns_cancelled_cleanly() -> Result<(), Box<dyn std::error::Error>> {
    let temp_root = std::env::temp_dir().join(format!("ore-dl-cancel-{}", Uuid::new_v4()));
    let downloader = UniversalDownloader::new(
        DownloadSettings::default(),
        temp_root.join("cache"),
        EventBus::default(),
    )?;

    let cancel = CancellationToken::new();
    cancel.cancel();

    let job = DownloadJob::new(
        "cancel:test",
        ResourceKind::Generic,
        "http://127.0.0.1:1/never",
        PathBuf::from(&temp_root).join("never.bin"),
    );

    let res = downloader
        .download_batch(vec![job], DownloadOptions::default(), cancel, None)
        .await;
    assert!(matches!(res, Err(OreError::Cancelled)));

    let _ = std::fs::remove_dir_all(&temp_root);
    Ok(())
}

#[tokio::test]
async fn batch_reports_live_completed_item_counts_before_all_files_finish()
-> Result<(), Box<dyn std::error::Error>> {
    let mut routes = HashMap::new();
    let payload_fast = Arc::new(b"fast-asset".to_vec());
    let payload_flaky = Arc::new(b"delayed-asset".to_vec());

    routes.insert(
        "/fast-1.bin".to_owned(),
        MockFile {
            body: payload_fast.clone(),
            support_range: false,
            fail_first_n_with_500: 0,
            fail_first_n_with_403: 0,
            hits: Arc::new(AtomicUsize::new(0)),
        },
    );
    routes.insert(
        "/fast-2.bin".to_owned(),
        MockFile {
            body: payload_fast.clone(),
            support_range: false,
            fail_first_n_with_500: 0,
            fail_first_n_with_403: 0,
            hits: Arc::new(AtomicUsize::new(0)),
        },
    );
    // Triggers one 500 backoff delay (~400ms+) so the 100ms progress ticker fires while
    // the two fast files are already complete and the third is still in flight.
    routes.insert(
        "/slow-3.bin".to_owned(),
        MockFile {
            body: payload_flaky.clone(),
            support_range: false,
            fail_first_n_with_500: 1,
            fail_first_n_with_403: 0,
            hits: Arc::new(AtomicUsize::new(0)),
        },
    );

    let (base_url, server) = start_mock_server(routes).await?;
    let temp_root = std::env::temp_dir().join(format!("ore-dl-livecount-{}", Uuid::new_v4()));
    let downloader = UniversalDownloader::new(
        DownloadSettings::default(),
        temp_root.join("cache"),
        EventBus::default(),
    )?;

    let jobs = vec![
        DownloadJob::new(
            "asset:1",
            ResourceKind::MinecraftAsset,
            format!("{base_url}/fast-1.bin"),
            temp_root.join("assets/1.bin"),
        )
        .with_size(payload_fast.len() as u64),
        DownloadJob::new(
            "asset:2",
            ResourceKind::MinecraftAsset,
            format!("{base_url}/fast-2.bin"),
            temp_root.join("assets/2.bin"),
        )
        .with_size(payload_fast.len() as u64),
        DownloadJob::new(
            "asset:3",
            ResourceKind::MinecraftAsset,
            format!("{base_url}/slow-3.bin"),
            temp_root.join("assets/3.bin"),
        )
        .with_size(payload_flaky.len() as u64),
    ];

    let saw_intermediate_count = Arc::new(AtomicUsize::new(0));
    let saw_clone = saw_intermediate_count.clone();
    let cb = Arc::new(move |snap: ore_domain::TaskProgressSnapshot| {
        if snap.state == TaskRunState::Running
            && snap.completed_items > 0
            && snap.completed_items < snap.total_items
        {
            saw_clone.fetch_add(1, Ordering::SeqCst);
        }
    });

    let opts = DownloadOptions {
        stage: TaskStage::DownloadingAssets,
        ..DownloadOptions::default()
    };
    let report = downloader
        .download_batch(jobs, opts, CancellationToken::new(), Some(cb))
        .await?;

    assert!(report.is_complete_success());
    assert_eq!(report.downloaded_files, 3);
    assert!(
        saw_intermediate_count.load(Ordering::SeqCst) > 0,
        "completed_items must increment incrementally while a batch is still running (never stuck at 0/N)"
    );

    server.abort();
    let _ = std::fs::remove_dir_all(&temp_root);
    Ok(())
}

#[tokio::test]
async fn mirror_403_retries_with_backoff_and_fast_switches_to_fallback()
-> Result<(), Box<dyn std::error::Error>> {
    let payload_recovered = Arc::new(b"recovered-from-second-openbmclapi-node".to_vec());
    let payload_fallback = Arc::new(b"served-from-official-fallback".to_vec());

    let recovered_hits = Arc::new(AtomicUsize::new(0));
    let persistent_403_hits = Arc::new(AtomicUsize::new(0));
    let fallback_hits = Arc::new(AtomicUsize::new(0));

    let mut routes = HashMap::new();
    // Mirror node returns 403 once, then 200 OK on retry (re-dispatched to healthy node).
    routes.insert(
        "/assets/23/23991e".to_owned(),
        MockFile {
            body: payload_recovered.clone(),
            support_range: false,
            fail_first_n_with_500: 0,
            fail_first_n_with_403: 1,
            hits: recovered_hits.clone(),
        },
    );
    // Mirror node always returns 403 -> should retry at most once (total 2 hits), then fast-switch to fallback.
    routes.insert(
        "/assets/77/777234".to_owned(),
        MockFile {
            body: Arc::new(b"never-served".to_vec()),
            support_range: false,
            fail_first_n_with_500: 0,
            fail_first_n_with_403: 99,
            hits: persistent_403_hits.clone(),
        },
    );
    routes.insert(
        "/official/777234".to_owned(),
        MockFile {
            body: payload_fallback.clone(),
            support_range: false,
            fail_first_n_with_500: 0,
            fail_first_n_with_403: 0,
            hits: fallback_hits.clone(),
        },
    );

    let (base_url, server) = start_mock_server(routes).await?;
    let temp_root = std::env::temp_dir().join(format!("ore-dl-403-{}", Uuid::new_v4()));

    let settings = DownloadSettings {
        mirror_mode: MirrorSourceMode::Custom,
        custom_mirror_url: Some(base_url.clone()),
        max_retries: 4,
        ..DownloadSettings::default()
    };
    let downloader =
        UniversalDownloader::new(settings, temp_root.join("cache"), EventBus::default())?;

    // Job 1: Transient mirror 403 recovers cleanly on retry #2 without touching official.
    let dest1 = temp_root.join("assets/23/23991e");
    let job1 = DownloadJob::new(
        "asset:23991e",
        ResourceKind::MinecraftAsset,
        "https://resources.download.minecraft.net/23/23991e",
        dest1.clone(),
    )
    .with_sha1(hex::encode(Sha1::digest(&*payload_recovered)))
    .with_size(payload_recovered.len() as u64);

    let report1 = downloader
        .download_batch(
            vec![job1],
            DownloadOptions {
                stage: TaskStage::DownloadingAssets,
                ..DownloadOptions::default()
            },
            CancellationToken::new(),
            None,
        )
        .await?;
    assert!(report1.is_complete_success());
    assert_eq!(std::fs::read(&dest1)?, *payload_recovered);
    assert_eq!(
        recovered_hits.load(Ordering::SeqCst),
        2,
        "transient mirror 403 must retry once and recover cleanly"
    );

    // Job 2: Persistent 403 fast-switches to fallback without burning all 4 retries.
    let dest2 = temp_root.join("assets/77/777234");
    let report2 = downloader
        .download_batch(
            vec![
                DownloadJob::new(
                    "asset:777234-fast",
                    ResourceKind::MinecraftAsset,
                    format!("{base_url}/assets/77/777234"),
                    dest2.clone(),
                )
                .with_fallbacks(vec![format!("{base_url}/official/777234")])
                .with_sha1(hex::encode(Sha1::digest(&*payload_fallback)))
                .with_size(payload_fallback.len() as u64),
            ],
            DownloadOptions {
                stage: TaskStage::DownloadingAssets,
                max_retries: Some(4),
                ..DownloadOptions::default()
            },
            CancellationToken::new(),
            None,
        )
        .await?;
    assert!(report2.is_complete_success());
    assert_eq!(std::fs::read(&dest2)?, *payload_fallback);
    assert_eq!(fallback_hits.load(Ordering::SeqCst), 1);
    assert!(
        persistent_403_hits.load(Ordering::SeqCst) <= 2,
        "persistent 403 must fast-switch to fallback without burning all 4 retries"
    );

    server.abort();
    let _ = std::fs::remove_dir_all(&temp_root);
    Ok(())
}

#[tokio::test]
async fn default_download_plan_stays_silent_on_event_bus_unless_standalone()
-> Result<(), Box<dyn std::error::Error>> {
    let payload = Arc::new(b"modpack-resource-payload".to_vec());
    let mut routes = HashMap::new();
    routes.insert(
        "/pack-mod.jar".to_owned(),
        MockFile {
            body: payload.clone(),
            support_range: false,
            fail_first_n_with_500: 0,
            fail_first_n_with_403: 0,
            hits: Arc::new(AtomicUsize::new(0)),
        },
    );

    let (base_url, server) = start_mock_server(routes).await?;
    let temp_root = std::env::temp_dir().join(format!("ore-dl-events-{}", Uuid::new_v4()));
    let events = EventBus::default();
    let mut rx = events.subscribe();
    let downloader =
        UniversalDownloader::new(DownloadSettings::default(), temp_root.join("cache"), events)?;

    // 1. Default DownloadPlan is silent on EventBus (safe for outer TaskHandle bridging),
    //    while still invoking the explicit `on_progress` callback.
    let cb_hits = Arc::new(AtomicUsize::new(0));
    let cb_hits_clone = cb_hits.clone();
    let cb = Arc::new(move |_snap: ore_domain::TaskProgressSnapshot| {
        cb_hits_clone.fetch_add(1, Ordering::SeqCst);
    });
    let silent_plan = DownloadPlan::new("子步骤下载", ResourceKind::Modpack).add_stage(
        TaskStage::DownloadingMods,
        vec![
            DownloadJob::new(
                "pack:mod-1",
                ResourceKind::Mod,
                format!("{base_url}/pack-mod.jar"),
                temp_root.join("mods/silent.jar"),
            )
            .with_size(payload.len() as u64),
        ],
    );
    let silent_report = downloader
        .download_plan(silent_plan, CancellationToken::new(), Some(cb))
        .await?;
    assert!(silent_report.is_complete_success());
    assert!(cb_hits.load(Ordering::SeqCst) > 0);
    assert!(
        rx.try_recv().is_err(),
        "default DownloadPlan must not broadcast global TaskProgress events"
    );

    // 2. Opting into `with_standalone_events()` publishes progress and terminal Completed state.
    let standalone_plan = DownloadPlan::new("独立下载任务", ResourceKind::Mod)
        .with_standalone_events()
        .add_stage(
            TaskStage::DownloadingMods,
            vec![
                DownloadJob::new(
                    "standalone:mod-1",
                    ResourceKind::Mod,
                    format!("{base_url}/pack-mod.jar"),
                    temp_root.join("mods/standalone.jar"),
                )
                .with_size(payload.len() as u64),
            ],
        );
    let standalone_id = standalone_plan.options.task_id;
    let standalone_report = downloader
        .download_plan(standalone_plan, CancellationToken::new(), None)
        .await?;
    assert!(standalone_report.is_complete_success());

    let mut saw_completed = false;
    while let Ok(ev) = rx.try_recv() {
        if let OreEvent::TaskProgress(snap) = ev
            && snap.task_id == standalone_id
            && snap.state == TaskRunState::Completed
        {
            saw_completed = true;
        }
    }
    assert!(
        saw_completed,
        "standalone DownloadPlan must publish a Completed TaskProgress event on EventBus"
    );

    server.abort();
    let _ = std::fs::remove_dir_all(&temp_root);
    Ok(())
}
