use ore_domain::{ResourceKind, TaskKind, TaskPhase, TaskRunState, TaskStage, TaskStepState};
use ore_event::EventBus;

use super::{TaskService, TaskSpec, TaskStepSpec};

#[tokio::test]
async fn task_handle_tracks_multistep_pipeline_and_cleans_up_on_drop()
-> Result<(), Box<dyn std::error::Error>> {
    let events = EventBus::default();
    let svc = TaskService::new(events);

    let handle = svc.begin_task(TaskSpec::new(
        "安装 Java 21 (Adoptium)",
        TaskKind::InstallJava,
        ResourceKind::JavaRuntime,
        TaskStage::FetchingMetadata,
        vec![
            TaskStepSpec::new("resolve", "解析源", TaskPhase::Preparing),
            TaskStepSpec::new("download", "下载", TaskPhase::Downloading),
            TaskStepSpec::new("extract", "校验与解压", TaskPhase::Extracting),
            TaskStepSpec::new("register", "探测注册", TaskPhase::Installing),
        ],
    ));
    let tid = handle.task_id();

    let snap0 = svc.get_task(tid).ok_or("task registered")?;
    assert_eq!(snap0.phase, TaskPhase::Preparing);
    assert_eq!(snap0.steps.len(), 4);
    assert_eq!(snap0.steps[0].state, TaskStepState::Running);

    handle.start_step(
        1,
        TaskStage::DownloadingJava,
        Some("正在下载...".to_owned()),
    );
    let snap1 = svc.get_task(tid).ok_or("task present")?;
    assert_eq!(snap1.phase, TaskPhase::Downloading);
    assert_eq!(snap1.steps[0].state, TaskStepState::Completed);
    assert_eq!(snap1.steps[1].state, TaskStepState::Running);

    handle.start_step(
        2,
        TaskStage::ExtractingArchive,
        Some("下载完成，正在解压".to_owned()),
    );
    handle.update_step_units(
        2,
        184,
        420,
        Some("bin/server/jvm.dll".to_owned()),
        Some("下载完成，正在解压 (184 / 420)".to_owned()),
    );
    let snap2 = svc.get_task(tid).ok_or("task present")?;
    assert_eq!(snap2.phase, TaskPhase::Extracting);
    assert_eq!(snap2.speed_bytes_per_sec, 0);
    assert_eq!(snap2.steps[1].state, TaskStepState::Completed);
    assert_eq!(snap2.steps[2].state, TaskStepState::Running);
    assert_eq!(snap2.steps[2].completed_units, 184);
    assert_eq!(snap2.steps[2].total_units, 420);

    handle.start_step(
        3,
        TaskStage::RegisteringRuntime,
        Some("探测并注册 Java 21".to_owned()),
    );
    handle.complete(Some("Java 21 (Adoptium) 已就绪".to_owned()));

    let snap_done = svc.get_task(tid).ok_or("task present")?;
    assert_eq!(snap_done.state, TaskRunState::Completed);
    assert_eq!(snap_done.phase, TaskPhase::Completed);
    assert!(
        snap_done
            .steps
            .iter()
            .all(|s| s.state == TaskStepState::Completed)
    );

    // Dropping an unfinished handle must never leave a zombie running task.
    let leaked_id = {
        let h = svc.begin_task(TaskSpec::new(
            "中途异常任务",
            TaskKind::Download,
            ResourceKind::Generic,
            TaskStage::DownloadingResources,
            vec![TaskStepSpec::new(
                "download",
                "下载",
                TaskPhase::Downloading,
            )],
        ));
        h.task_id()
    };
    let after_drop = svc.get_task(leaked_id).ok_or("dropped task tracked")?;
    assert!(after_drop.state.is_terminal());
    assert_eq!(after_drop.phase, TaskPhase::Failed);

    // Dropping a cancelled handle must finalize cleanly as Cancelled.
    let cancelled_id = {
        let h = svc.begin_task(TaskSpec::new(
            "被用户取消的任务",
            TaskKind::InstallJava,
            ResourceKind::JavaRuntime,
            TaskStage::DownloadingJava,
            vec![TaskStepSpec::new(
                "download",
                "下载",
                TaskPhase::Downloading,
            )],
        ));
        let id = h.task_id();
        assert!(svc.cancel_task(id));
        id
    };
    let after_cancel = svc.get_task(cancelled_id).ok_or("cancelled task tracked")?;
    assert_eq!(after_cancel.state, TaskRunState::Cancelled);
    assert_eq!(after_cancel.phase, TaskPhase::Cancelled);
    Ok(())
}

#[tokio::test]
async fn bridged_download_plan_never_spawns_duplicate_task_entry()
-> Result<(), Box<dyn std::error::Error>> {
    use ore_domain::DownloadSettings;
    use ore_download::UniversalDownloader;
    use ore_ports::{DownloadJob, DownloadPlan, Downloader};
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio_util::sync::CancellationToken;
    use uuid::Uuid;

    let payload = b"modpack-single-task-regression-bytes".to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let body_clone = payload.clone();
    let server = tokio::spawn(async move {
        if let Ok((mut stream, _)) = listener.accept().await {
            let mut req_buf = [0_u8; 1024];
            let _ = stream.read(&mut req_buf).await;
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body_clone.len()
            );
            let _ = stream.write_all(header.as_bytes()).await;
            let _ = stream.write_all(&body_clone).await;
        }
    });

    let temp_root = std::env::temp_dir().join(format!("ore-task-bridge-{}", Uuid::new_v4()));
    let events = EventBus::default();
    let svc = Arc::new(TaskService::new(events.clone()));
    let downloader =
        UniversalDownloader::new(DownloadSettings::default(), temp_root.join("cache"), events)?;

    let handle = svc.begin_task(TaskSpec::new(
        "安装整合包：Additive (1.0.0)",
        TaskKind::InstallInstance,
        ResourceKind::Modpack,
        TaskStage::ExtractingArchive,
        vec![
            TaskStepSpec::new("extract", "解压配置与覆写文件", TaskPhase::Extracting),
            TaskStepSpec::new("download", "下载整合包模组与资源", TaskPhase::Downloading),
            TaskStepSpec::new("deploy", "启动游戏核心部署", TaskPhase::Installing),
        ],
    ));
    let outer_id = handle.task_id();
    handle.start_step(
        1,
        TaskStage::DownloadingMods,
        Some("下载模组中...".to_owned()),
    );

    let plan = DownloadPlan::new("下载整合包资源：Additive", ResourceKind::Modpack).add_stage(
        TaskStage::DownloadingMods,
        vec![
            DownloadJob::new(
                "pack:mod-a",
                ResourceKind::Mod,
                format!("http://{addr}/mod-a.jar"),
                temp_root.join("mods/mod-a.jar"),
            )
            .with_size(payload.len() as u64),
        ],
    );

    let progress_cb = handle.bridge_download_progress(1, None, None);
    let report = downloader
        .download_plan(plan, CancellationToken::new(), Some(progress_cb))
        .await?;
    assert!(report.is_complete_success());

    // Give TaskService's background EventBus listener a chance to process any leaked event.
    tokio::task::yield_now().await;
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;

    let all_tasks = svc.list_tasks();
    assert_eq!(
        all_tasks.len(),
        1,
        "bridged DownloadPlan must never create a duplicate shadow task in TaskService"
    );
    assert_eq!(all_tasks[0].task_id, outer_id);
    assert_eq!(all_tasks[0].completed_items, 1);
    assert_eq!(all_tasks[0].total_items, 1);

    handle.complete(Some("完成".to_owned()));
    server.abort();
    let _ = std::fs::remove_dir_all(&temp_root);
    Ok(())
}
