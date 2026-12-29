//! In-memory SQLite integration tests verifying all repository traits and FK cascades.

use std::path::PathBuf;

use chrono::Utc;
use ore_domain::{
    AccountSummary, AccountTokens, AppSettings, AuthProviderKind, CpuArch, EditionInstanceConfig,
    GameEdition, InstalledModDependencyEdge, InstalledModRecord, Instance, InstanceStatus,
    JavaInstanceConfig, JavaRuntime, MarketContentKind, MarketDependencyKind, ModLoaderKind,
    Redacted, ThemeMode,
};
use ore_ports::{
    AccountRepository, AppSecretStore, InstanceRepository, JavaRepository, MetaCacheEntry,
    MetaCacheRepository, ModDependencyRepository, PlaySessionRecord, PlaySessionRepository,
    SecretStore, SettingsRepository,
};
use ore_storage_sqlite::SqliteDatabase;
use uuid::Uuid;

#[tokio::test]
async fn sqlite_repositories_roundtrip_and_cascade() -> Result<(), Box<dyn std::error::Error>> {
    let db = SqliteDatabase::open_in_memory().await?;
    let now = Utc::now();

    // 1. Accounts: upsert two accounts, switch active atomically.
    let acc1 = AccountSummary {
        id: Uuid::new_v4(),
        provider: AuthProviderKind::Microsoft,
        mc_uuid: Uuid::new_v4(),
        username: "Steve".to_owned(),
        avatar_url: None,
        is_active: true,
        token_expires_at: now,
        created_at: now,
        updated_at: now,
    };
    let acc2 = AccountSummary {
        id: Uuid::new_v4(),
        provider: AuthProviderKind::Microsoft,
        mc_uuid: Uuid::new_v4(),
        username: "Alex".to_owned(),
        avatar_url: Some("https://example.invalid/alex.png".to_owned()),
        is_active: false,
        token_expires_at: now,
        created_at: now,
        updated_at: now,
    };
    AccountRepository::upsert(&db, &acc1).await?;
    AccountRepository::upsert(&db, &acc2).await?;
    assert_eq!(
        db.get_active().await?.map(|a| a.username),
        Some("Steve".to_owned())
    );

    db.set_active(acc2.id).await?;
    assert_eq!(
        db.get_active().await?.map(|a| a.username),
        Some("Alex".to_owned())
    );

    // 2. Instances + PlaySessions + Cascade Delete.
    let instance = Instance {
        id: Uuid::new_v4(),
        slug: "vanilla-1-21-4".to_owned(),
        name: "Minecraft 1.21.4".to_owned(),
        edition: GameEdition::Java,
        game_version: "1.21.4".to_owned(),
        loader_kind: ModLoaderKind::Vanilla,
        loader_version: None,
        icon_ref: None,
        status: InstanceStatus::Ready,
        edition_config: EditionInstanceConfig::Java(JavaInstanceConfig {
            memory_max_mb: Some(4096),
            wrapper_command: Some("gamemoderun".to_owned()),
            ..JavaInstanceConfig::default()
        }),
        total_play_secs: 0,
        last_played_at: None,
        created_at: now,
        updated_at: now,
    };
    InstanceRepository::upsert(&db, &instance).await?;
    db.add_play_time(instance.id, 120, now).await?;
    let loaded = InstanceRepository::get(&db, instance.id)
        .await?
        .ok_or("missing instance")?;
    assert_eq!(loaded.total_play_secs, 120);

    let session = PlaySessionRecord {
        id: Uuid::new_v4(),
        instance_id: instance.id,
        account_id: Some(acc2.id),
        started_at: now,
        ended_at: Some(now),
        duration_secs: 120,
        exit_code: Some(0),
        crash_summary: None,
    };
    db.record_start(&session).await?;
    db.record_finish(&session).await?;
    assert_eq!(db.list_recent(instance.id, 10).await?.len(), 1);

    // Deleting instance cascades to play_sessions via foreign key.
    assert!(InstanceRepository::delete(&db, instance.id).await?);
    assert!(db.list_recent(instance.id, 10).await?.is_empty());

    // 3. Java runtimes + Settings + Meta cache.
    let java = JavaRuntime {
        id: Uuid::new_v4(),
        path: PathBuf::from("/usr/lib/jvm/temurin-21/bin/java"),
        major_version: 21,
        full_version: "21.0.5+11-LTS".to_owned(),
        vendor: "Eclipse Adoptium".to_owned(),
        arch: CpuArch::X86_64,
        is_managed: true,
        is_valid: true,
        last_verified_at: now,
    };
    JavaRepository::upsert(&db, &java).await?;
    assert_eq!(JavaRepository::list(&db).await?.len(), 1);

    let mut settings = AppSettings::default();
    settings.appearance.ui_scale = 1.25;
    settings.appearance.theme = ThemeMode::Light;
    db.save(&settings).await?;
    let reloaded_settings = db.load().await?;
    assert!((reloaded_settings.appearance.ui_scale - 1.25).abs() < f32::EPSILON);
    assert_eq!(reloaded_settings.appearance.theme, ThemeMode::Light);

    db.put(&MetaCacheEntry {
        cache_key: "mojang:version_manifest_v2".to_owned(),
        etag: Some("\"abc\"".to_owned()),
        payload_json: "{\"latest\":{\"release\":\"1.21.4\"}}".to_owned(),
        fetched_at: now,
    })
    .await?;
    assert!(
        MetaCacheRepository::get(&db, "mojang:version_manifest_v2")
            .await?
            .is_some()
    );
    assert_eq!(MetaCacheRepository::count(&db).await?, 1);
    assert_eq!(MetaCacheRepository::clear(&db).await?, 1);
    assert_eq!(MetaCacheRepository::count(&db).await?, 0);

    // 4. Encrypted AppSecretStore & Account SecretStore (ChaCha20-Poly1305 AEAD).
    db.set_secret(
        "download.proxy_password",
        &Redacted::new("s3cr3t-pass!".to_owned()),
    )
    .await?;
    let decrypted = db
        .get_secret("download.proxy_password")
        .await?
        .ok_or("missing encrypted secret")?;
    assert_eq!(decrypted.expose(), "s3cr3t-pass!");
    assert_eq!(format!("{decrypted:?}"), "***REDACTED***");
    assert!(db.delete_secret("download.proxy_password").await?);
    assert!(db.get_secret("download.proxy_password").await?.is_none());

    let tokens = AccountTokens {
        msa_refresh_token: Redacted::new("msa-refresh-xyz".to_owned()),
        mc_access_token: Redacted::new("mc-access-abc".to_owned()),
        expires_at: now,
    };
    db.save_tokens(acc1.id, &tokens).await?;
    let loaded_tokens = db
        .load_tokens(acc1.id)
        .await?
        .ok_or("missing encrypted account tokens")?;
    assert_eq!(loaded_tokens.msa_refresh_token.expose(), "msa-refresh-xyz");
    assert_eq!(loaded_tokens.mc_access_token.expose(), "mc-access-abc");
    assert!(AccountRepository::delete(&db, acc1.id).await?);
    assert!(
        db.load_tokens(acc1.id).await?.is_none(),
        "deleting account must cascade-delete encrypted tokens"
    );

    // 5. Mod records + directed dependency edges + rename + FK cascade.
    let modded = Instance {
        id: Uuid::new_v4(),
        slug: "fabric-1-21-4".to_owned(),
        name: "Fabric 1.21.4".to_owned(),
        edition: GameEdition::Java,
        game_version: "1.21.4".to_owned(),
        loader_kind: ModLoaderKind::Fabric,
        loader_version: Some("0.16.10".to_owned()),
        icon_ref: None,
        status: InstanceStatus::Ready,
        edition_config: EditionInstanceConfig::Java(JavaInstanceConfig::default()),
        total_play_secs: 0,
        last_played_at: None,
        created_at: now,
        updated_at: now,
    };
    InstanceRepository::upsert(&db, &modded).await?;

    let sodium_rec = InstalledModRecord {
        instance_id: modded.id,
        provider: "modrinth".to_owned(),
        project_id: "AANobbMI".to_owned(),
        project_slug: "sodium".to_owned(),
        project_title: "Sodium".to_owned(),
        content_kind: MarketContentKind::Mod,
        version_id: "ver-sodium".to_owned(),
        version_number: "0.6.9".to_owned(),
        file_name: "sodium-0.6.9.jar".to_owned(),
        file_sha1: Some("aaaa".to_owned()),
        file_sha512: None,
        installed_as_dep: true,
        installed_at: now.to_rfc3339(),
    };
    let iris_rec = InstalledModRecord {
        instance_id: modded.id,
        provider: "modrinth".to_owned(),
        project_id: "YL57xq9U".to_owned(),
        project_slug: "iris".to_owned(),
        project_title: "Iris Shaders".to_owned(),
        content_kind: MarketContentKind::Mod,
        version_id: "ver-iris".to_owned(),
        version_number: "1.8.8".to_owned(),
        file_name: "iris-1.8.8.jar".to_owned(),
        file_sha1: Some("bbbb".to_owned()),
        file_sha512: None,
        installed_as_dep: false,
        installed_at: now.to_rfc3339(),
    };
    let iris_edge = InstalledModDependencyEdge {
        instance_id: modded.id,
        provider: "modrinth".to_owned(),
        project_id: "YL57xq9U".to_owned(),
        dep_project_id: "AANobbMI".to_owned(),
        dep_version_id: Some("ver-sodium".to_owned()),
        dep_project_title: Some("Sodium".to_owned()),
        dep_file_name: Some("sodium-0.6.9.jar".to_owned()),
        dependency_type: MarketDependencyKind::Required,
    };

    db.upsert_mod_with_dependencies(&sodium_rec, &[]).await?;
    db.upsert_mod_with_dependencies(&iris_rec, &[iris_edge])
        .await?;
    assert_eq!(
        ModDependencyRepository::list_mods(&db, modded.id)
            .await?
            .len(),
        2
    );
    let edges = ModDependencyRepository::list_dependencies(&db, modded.id).await?;
    assert_eq!(edges.len(), 1);
    assert_eq!(edges[0].dep_project_id, "AANobbMI");

    // Toggling file updates both record and edge dep_file_name.
    db.rename_mod_file(modded.id, "sodium-0.6.9.jar", "sodium-0.6.9.jar.disabled")
        .await?;
    let edges_after_rename = ModDependencyRepository::list_dependencies(&db, modded.id).await?;
    assert_eq!(
        edges_after_rename[0].dep_file_name.as_deref(),
        Some("sodium-0.6.9.jar.disabled")
    );

    // Deleting Iris cascades its outgoing dependency edge.
    assert!(db.delete_by_file_name(modded.id, "iris-1.8.8.jar").await?);
    assert!(
        ModDependencyRepository::list_dependencies(&db, modded.id)
            .await?
            .is_empty()
    );

    // Deleting instance cascades remaining mod records.
    assert!(InstanceRepository::delete(&db, modded.id).await?);
    assert!(
        ModDependencyRepository::list_mods(&db, modded.id)
            .await?
            .is_empty()
    );

    Ok(())
}
