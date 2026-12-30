#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use piportal_server::{
    build_router,
    config::AppConfig,
    db::init_pool_and_migrate,
    domain::{ClientContext, PushTargetRules, bucket_ram_mb, normalize_gpu_vendor},
    push::PushHub,
    state::AppState,
    storage::LocalDiskStorage,
};
use serde_json::{Value, json};
use tower::ServiceExt;

async fn setup_test_app() -> (axum::Router, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("test.db");
    let upload_dir = dir.path().join("uploads");

    let config = AppConfig {
        bind_addr: "127.0.0.1:0".to_owned(),
        database_url: format!("sqlite://{}?mode=rwc", db_path.display()),
        upload_dir: upload_dir.clone(),
        public_base_url: "http://127.0.0.1:4100".to_owned(),
        cors_origin: "http://localhost:3000".to_owned(),
        default_admin_username: "admin".to_owned(),
        default_admin_password: "TestPassword!123".to_owned(),
        session_ttl_hours: 24,
        max_upload_bytes: 10 * 1024 * 1024,
        cookie_secure: false,
    };

    let pool = init_pool_and_migrate(&config).await.unwrap();
    let storage = Arc::new(LocalDiskStorage::new(upload_dir).unwrap());
    let state = AppState {
        config,
        pool,
        storage,
        push_hub: PushHub::new(64),
    };
    (build_router(state), dir)
}

async fn json_body(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[test]
fn hardware_normalizers_and_push_targeting_work() {
    assert_eq!(bucket_ram_mb(16384), "16 GB");
    assert_eq!(bucket_ram_mb(32768), "32 GB");
    assert_eq!(normalize_gpu_vendor("AMD", "AMD Custom GPU 0405 (vangogh)"), "AMD");
    assert_eq!(normalize_gpu_vendor("NVIDIA Corporation", "RTX 4070"), "NVIDIA");

    let rules = PushTargetRules {
        os: vec!["linux".to_owned()],
        arch: vec!["x64".to_owned()],
        channels: vec!["alpha".to_owned()],
        locales: vec!["zh".to_owned()],
        version_req: Some("<0.2.0".to_owned()),
        is_steam_deck: Some(true),
    };

    let matching = ClientContext {
        install_id: Some("deck-0001".to_owned()),
        app_version: "0.1.0-alpha.1".to_owned(),
        channel: "alpha".to_owned(),
        os: "linux".to_owned(),
        arch: "x64".to_owned(),
        locale: "zh-CN".to_owned(),
        is_steam_deck: true,
    };
    assert!(rules.matches(&matching));

    let non_matching = ClientContext {
        is_steam_deck: false,
        ..matching
    };
    assert!(!rules.matches(&non_matching));
}

#[tokio::test]
async fn full_portal_api_lifecycle() {
    let (app, _tmp) = setup_test_app().await;

    // 1. Unauthenticated admin access must fail
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/admin/dashboard")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    // 2. Admin login
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/admin/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"username": "admin", "password": "TestPassword!123"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let login_json = json_body(res).await;
    let token = login_json["token"].as_str().unwrap().to_owned();
    let auth_header = format!("Bearer {token}");

    // 3. Create release + add external link + upload binary artifact
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/admin/releases")
                .header(header::AUTHORIZATION, &auth_header)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "version": "0.2.0",
                        "channel": "stable",
                        "status": "published",
                        "title": "PiLauncher 0.2.0 稳定版",
                        "changelog_md": "- 新增硬件统计与客户端 Push",
                        "min_supported_version": "0.1.0",
                        "is_latest": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let rel = json_body(res).await;
    let rel_id = rel["id"].as_str().unwrap().to_owned();

    // Multipart upload artifact
    let boundary = "----PiPortalBoundary7MA4YWxkTrZu0gW";
    let payload = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"os\"\r\n\r\nwindows\r\n\
         --{b}\r\nContent-Disposition: form-data; name=\"arch\"\r\n\r\nx64\r\n\
         --{b}\r\nContent-Disposition: form-data; name=\"package_format\"\r\n\r\nzip\r\n\
         --{b}\r\nContent-Disposition: form-data; name=\"is_recommended\"\r\n\r\ntrue\r\n\
         --{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"PiLauncher-0.2.0.zip\"\r\nContent-Type: application/zip\r\n\r\nPK-DEMO-BINARY-CONTENT\r\n\
         --{b}--\r\n",
        b = boundary
    );

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/admin/releases/{rel_id}/artifacts/upload"))
                .header(header::AUTHORIZATION, &auth_header)
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .body(Body::from(payload))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let art = json_body(res).await;
    let art_id = art["id"].as_str().unwrap().to_owned();
    assert_eq!(art["source_type"], "upload");
    assert_eq!(art["sha256"].as_str().unwrap().len(), 64);

    // Download artifact and verify bytes + counter increment
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/dl/{art_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let dl_bytes = res.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&dl_bytes[..], b"PK-DEMO-BINARY-CONTENT");

    // 4. Client activation + duplicate idempotency + heartbeat
    for _ in 0..2 {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/telemetry/activate")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({
                            "install_id": "install-deck-10001",
                            "app_version": "0.2.0",
                            "channel": "stable",
                            "os": "linux",
                            "os_version": "SteamOS 3.6",
                            "arch": "x64",
                            "device_form_factor": "steam_deck",
                            "locale": "zh-CN"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
    }

    // 5. Sync client -> receive survey invitation -> submit hardware survey
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/client/sync?install_id=install-deck-10001&app_version=0.2.0&channel=stable&os=linux&arch=x64&locale=zh-CN&is_steam_deck=true")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let sync = json_body(res).await;
    let campaign_id = sync["survey_invitation"]["id"].as_str().unwrap().to_owned();

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/survey/submit")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "campaign_id": campaign_id,
                        "install_id": "install-deck-10001",
                        "os": "linux",
                        "os_version": "SteamOS 3.6",
                        "arch": "x64",
                        "device_form_factor": "steam_deck",
                        "is_steam_deck": true,
                        "cpu_vendor": "AMD",
                        "cpu_model": "AMD Custom APU 0405",
                        "cpu_cores_logical": 8,
                        "ram_total_mb": 16384,
                        "gpu_vendor": "AMD",
                        "gpu_model": "Radeon VanGogh",
                        "gpu_backend": "Vulkan",
                        "display_width": 1280,
                        "display_height": 800,
                        "ui_scale": 1.15,
                        "gamepad_type": "SteamDeck",
                        "java_major": 21,
                        "preferred_loader": "Fabric",
                        "jvm_max_mem_mb": 4096,
                        "locale": "zh-CN"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 6. Create targeted Push message & verify dashboard metrics
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/admin/push")
                .header(header::AUTHORIZATION, &auth_header)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "title": "Steam Deck 专属优化上线",
                        "body": "升级至 0.2.0 即可体验自适应 UI 缩放。",
                        "kind": "toast",
                        "priority": "high",
                        "action_label": "去更新",
                        "action_url": "/download",
                        "dismissible": true,
                        "status": "active",
                        "target_rules": {
                            "os": ["linux"],
                            "is_steam_deck": true
                        },
                        "broadcast_immediately": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let push_msg = json_body(res).await;
    let push_id = push_msg["id"].as_str().unwrap().to_owned();

    // Ack push impression
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/client/messages/{push_id}/ack"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"install_id": "install-deck-10001", "event_type": "impression"})
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // Verify admin dashboard aggregates
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/admin/dashboard")
                .header(header::AUTHORIZATION, &auth_header)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let dash = json_body(res).await;
    assert_eq!(dash["telemetry"]["total_activations"], 1);
    assert_eq!(dash["telemetry"]["total_downloads"], 1);
    assert_eq!(dash["telemetry"]["steam_deck_count"], 1);
    assert_eq!(dash["total_hardware_submissions"], 1);
}
