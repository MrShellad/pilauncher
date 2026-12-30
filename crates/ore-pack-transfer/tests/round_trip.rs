//! Integration & Round-Trip regression tests for `ore-pack-transfer`.
#![allow(clippy::expect_used)]

use std::path::PathBuf;

use ore_domain::{
    EditionInstanceConfig, ExportPackFormat, ExternalCopyOptions, ExternalLauncherKind,
    GameEdition, JavaInstanceConfig, LocalPackFormat, ModLoaderKind, PackExtractSpec,
    PipackBackdropConfig, PipackBackdropKind, PipackHeroConfig, PipackHomeLayoutConfig,
    PipackHomeLayoutPreset, PipackParallaxConfig, PipackParallaxLayer, PipackThemeManifest,
    PortableCurseForgeRef, PortableOverrideEntry, PortableOverrideSource, PortablePackSpec,
    PortableRemoteFile, PortableThemeAsset,
};
use ore_pack_transfer::{DefaultPackArchiveCodec, DotMinecraftAdapter, PrismMmcAdapter};
use ore_ports::{ExternalLauncherAdapter, PackArchiveReader, PackArchiveWriter};
use tokio_util::sync::CancellationToken;

fn temp_test_dir(prefix: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("{prefix}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn minimal_png_bytes(width: u32, height: u32) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut enc = png::Encoder::new(&mut buf, width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().expect("png header");
    let pixels = vec![255u8; (width * height * 4) as usize];
    writer.write_image_data(&pixels).expect("png pixels");
    drop(writer);
    buf
}

#[tokio::test]
async fn pipack_round_trip_preserves_theme_and_strips_credentials() {
    let root = temp_test_dir("ore-pipack-rt");
    let assets_src = root.join("src_assets");
    std::fs::create_dir_all(&assets_src).expect("assets src");

    let layer1 = assets_src.join("sky.png");
    let layer2 = assets_src.join("fg.png");
    let logo = assets_src.join("logo.png");
    std::fs::write(&layer1, minimal_png_bytes(32, 18)).expect("write layer1");
    std::fs::write(&layer2, minimal_png_bytes(32, 18)).expect("write layer2");
    std::fs::write(&logo, minimal_png_bytes(64, 16)).expect("write logo");

    let theme = PipackThemeManifest {
        schema_version: 1,
        theme_id: Some("arctic-v1".to_owned()),
        backdrop: Some(PipackBackdropConfig {
            kind: PipackBackdropKind::LayeredParallax,
            fallback_color: Some("#141B26".to_owned()),
            scrim_strength: 0.45,
            parallax: Some(PipackParallaxConfig {
                layers: vec![
                    PipackParallaxLayer {
                        id: "sky".to_owned(),
                        file: "backdrop/layers/sky.png".to_owned(),
                        depth: 0.1,
                        opacity: 1.0,
                    },
                    PipackParallaxLayer {
                        id: "fg".to_owned(),
                        file: "backdrop/layers/fg.png".to_owned(),
                        depth: 0.9,
                        opacity: 1.0,
                    },
                ],
                ..PipackParallaxConfig::default()
            }),
            panorama: None,
            static_image: None,
        }),
        hero: Some(PipackHeroConfig {
            logo_file: "hero/logo.png".to_owned(),
            compact_logo_file: None,
            max_width: 560,
            optical_left_trim_ratio: 0.0,
            tagline: None,
            show_version_badge: true,
        }),
        home_layout: Some(PipackHomeLayoutConfig {
            preset: PipackHomeLayoutPreset::EditorialLeft,
            ..PipackHomeLayoutConfig::default()
        }),
        audio: None,
    };

    let spec = PortablePackSpec {
        name: "Winter Frontier".to_owned(),
        version: "1.0.0".to_owned(),
        summary: Some("Snowy adventure".to_owned()),
        authors: vec!["OreAuthor".to_owned()],
        edition: GameEdition::Java,
        game_version: "1.21.1".to_owned(),
        loader_kind: ModLoaderKind::NeoForge,
        loader_version: Some("21.1.148".to_owned()),
        edition_hints: Some(EditionInstanceConfig::Java(JavaInstanceConfig {
            memory_max_mb: Some(6144),
            ..JavaInstanceConfig::default()
        })),
        remote_files: vec![PortableRemoteFile {
            relative_path: PathBuf::from("mods/sodium.jar"),
            downloads: vec!["https://cdn.modrinth.com/sodium.jar".to_owned()],
            file_size: 1234,
            sha1: Some("deadbeef".to_owned()),
            sha512: None,
            curseforge: Some(PortableCurseForgeRef {
                project_id: 394468,
                file_id: 6123456,
            }),
            required: true,
        }],
        override_entries: vec![
            PortableOverrideEntry {
                relative_path: PathBuf::from("config/sodium-options.json"),
                source: PortableOverrideSource::InlineBytes(b"{}".to_vec()),
            },
            // Buried credentials MUST be stripped on export!
            PortableOverrideEntry {
                relative_path: PathBuf::from("accounts.json"),
                source: PortableOverrideSource::InlineBytes(b"SECRET_TOKEN".to_vec()),
            },
            PortableOverrideEntry {
                relative_path: PathBuf::from("config/my.token"),
                source: PortableOverrideSource::InlineBytes(b"SECRET_TOKEN_2".to_vec()),
            },
        ],
        pipack_theme: Some(theme),
        pipack_assets: vec![
            PortableThemeAsset {
                relative_path: PathBuf::from("backdrop/layers/sky.png"),
                source_path: layer1,
            },
            PortableThemeAsset {
                relative_path: PathBuf::from("backdrop/layers/fg.png"),
                source_path: layer2,
            },
            PortableThemeAsset {
                relative_path: PathBuf::from("hero/logo.png"),
                source_path: logo,
            },
        ],
    };

    let codec = DefaultPackArchiveCodec;
    let out_pack = root.join("winter.pipack");
    let export_summary = codec
        .write_archive(
            ExportPackFormat::Pipack,
            &spec,
            &out_pack,
            CancellationToken::new(),
            None,
        )
        .await
        .expect("export pipack");

    assert_eq!(export_summary.override_file_count, 1);
    assert_eq!(export_summary.theme_file_count, 4);

    let inspected = codec.inspect(&out_pack).await.expect("inspect pipack");
    assert_eq!(inspected.format, LocalPackFormat::Pipack);
    assert_eq!(inspected.name, "Winter Frontier");
    assert_eq!(inspected.game_version, "1.21.1");
    assert_eq!(inspected.loader_kind, ModLoaderKind::NeoForge);
    let summary = inspected
        .pipack_theme_summary
        .as_ref()
        .expect("theme summary");
    assert_eq!(
        summary.backdrop_kind,
        Some(PipackBackdropKind::LayeredParallax)
    );
    assert_eq!(summary.parallax_layer_count, 2);
    assert!(summary.has_hero_logo);
    assert_eq!(
        summary.home_layout_preset,
        Some(PipackHomeLayoutPreset::EditorialLeft)
    );

    let dest_instance = root.join("imported_instance");
    let extracted = codec
        .extract_payload(
            &out_pack,
            &PackExtractSpec {
                format: inspected.format,
                archive_root_prefix: inspected.archive_root_prefix,
                overrides_dir: inspected.overrides_dir,
                include_pipack_theme: true,
            },
            &dest_instance,
            CancellationToken::new(),
            None,
        )
        .await
        .expect("extract");

    assert_eq!(extracted.override_files_extracted, 1);
    assert_eq!(extracted.theme_files_extracted, 4);
    assert!(dest_instance.join("config/sodium-options.json").is_file());
    assert!(dest_instance.join("pipack/theme.json").is_file());
    assert!(dest_instance.join("pipack/hero/logo.png").is_file());
    assert!(!dest_instance.join("accounts.json").exists());
    assert!(!dest_instance.join("config/my.token").exists());

    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn cross_launcher_formats_round_trip_cleanly() {
    let root = temp_test_dir("ore-cross-rt");
    let codec = DefaultPackArchiveCodec;

    let base_spec = PortablePackSpec {
        name: "Cross Pack".to_owned(),
        version: "2.0.0".to_owned(),
        summary: Some("Portable".to_owned()),
        authors: vec!["Author".to_owned()],
        edition: GameEdition::Java,
        game_version: "1.21.4".to_owned(),
        loader_kind: ModLoaderKind::Fabric,
        loader_version: Some("0.16.10".to_owned()),
        edition_hints: None,
        remote_files: vec![PortableRemoteFile {
            relative_path: PathBuf::from("mods/fabric-api.jar"),
            downloads: vec!["https://cdn.modrinth.com/fabric-api.jar".to_owned()],
            file_size: 512,
            sha1: Some("1111".to_owned()),
            sha512: None,
            curseforge: Some(PortableCurseForgeRef {
                project_id: 306612,
                file_id: 555555,
            }),
            required: true,
        }],
        override_entries: vec![PortableOverrideEntry {
            relative_path: PathBuf::from("options.txt"),
            source: PortableOverrideSource::InlineBytes(b"gamma:1.0".to_vec()),
        }],
        pipack_theme: None,
        pipack_assets: Vec::new(),
    };

    for (fmt, expected_fmt, fname) in [
        (
            ExportPackFormat::ModrinthMrpack,
            LocalPackFormat::ModrinthMrpack,
            "pack.mrpack",
        ),
        (
            ExportPackFormat::CurseForgeZip,
            LocalPackFormat::CurseForgeZip,
            "cf.zip",
        ),
        (
            ExportPackFormat::MultiMcZip,
            LocalPackFormat::MultiMcZip,
            "mmc.zip",
        ),
        (
            ExportPackFormat::McbbsZip,
            LocalPackFormat::McbbsZip,
            "mcbbs.zip",
        ),
    ] {
        let path = root.join(fname);
        codec
            .write_archive(fmt, &base_spec, &path, CancellationToken::new(), None)
            .await
            .expect("write");
        let parsed = codec.inspect(&path).await.expect("inspect");
        assert_eq!(parsed.format, expected_fmt);
        assert_eq!(parsed.game_version, "1.21.4");
        assert_eq!(parsed.loader_kind, ModLoaderKind::Fabric);
        assert_eq!(parsed.loader_version.as_deref(), Some("0.16.10"));
    }

    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn external_launcher_adapters_scan_and_filter_credentials() {
    let root = temp_test_dir("ore-ext-scan");

    // 1. Mock PrismLauncher installation
    let prism_root = root.join("PrismLauncher");
    let prism_inst = prism_root.join("instances").join("Skyblock");
    let prism_mc = prism_inst.join(".minecraft");
    std::fs::create_dir_all(prism_mc.join("mods")).expect("prism mods");
    std::fs::create_dir_all(prism_mc.join("logs")).expect("prism logs");
    std::fs::write(
        prism_inst.join("mmc-pack.json"),
        r#"{"formatVersion":1,"components":[{"uid":"net.minecraft","version":"1.20.1"},{"uid":"net.fabricmc.fabric-loader","version":"0.15.11"}]}"#,
    )
    .expect("mmc-pack");
    std::fs::write(
        prism_inst.join("instance.cfg"),
        "[General]\nname=My Skyblock\n",
    )
    .expect("instance.cfg");
    std::fs::write(prism_mc.join("mods/sodium.jar"), b"jar").expect("mod");
    std::fs::write(prism_mc.join("accounts.json"), b"SECRET").expect("accounts");
    std::fs::write(prism_mc.join("logs/latest.log"), b"log").expect("log");

    let prism = PrismMmcAdapter::prism();
    let list = prism.scan_instances(&prism_root).await.expect("scan prism");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].name, "My Skyblock");
    assert_eq!(list[0].loader_kind, ModLoaderKind::Fabric);
    let plan = prism
        .plan_copy(&list[0], &ExternalCopyOptions::default())
        .await
        .expect("plan");
    assert_eq!(plan.files.len(), 1);
    assert_eq!(
        plan.files[0].relative_dest,
        PathBuf::from("mods/sodium.jar")
    );

    // 2. Mock HMCL non-isolated .minecraft
    let mc_root = root.join(".minecraft");
    let ver_dir = mc_root.join("versions").join("1.21.1-NF");
    std::fs::create_dir_all(&ver_dir).expect("ver dir");
    std::fs::create_dir_all(mc_root.join("mods")).expect("shared mods");
    std::fs::write(
        ver_dir.join("1.21.1-NF.json"),
        r#"{"id":"1.21.1-NF","patches":[{"id":"game","version":"1.21.1"},{"id":"neoforge","version":"21.1.77"}]}"#,
    )
    .expect("ver json");
    std::fs::write(ver_dir.join("hmclversion.cfg"), r#"{"gameDirType":0}"#).expect("hmcl cfg");
    std::fs::write(mc_root.join("mods/shared.jar"), b"jar").expect("shared mod");
    std::fs::write(mc_root.join("options.txt"), b"fov:0.0").expect("options");

    let hmcl = DotMinecraftAdapter::hmcl();
    let hmcl_list = hmcl.scan_instances(&mc_root).await.expect("scan hmcl");
    assert_eq!(hmcl_list.len(), 1);
    assert!(!hmcl_list[0].is_version_isolated);
    let default_plan = hmcl
        .plan_copy(&hmcl_list[0], &ExternalCopyOptions::default())
        .await
        .expect("plan default");
    // Non-isolated skips shared mods by default, keeps options.txt
    assert_eq!(default_plan.files.len(), 1);
    assert_eq!(
        default_plan.files[0].relative_dest,
        PathBuf::from("options.txt")
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn pcl2_portable_directory_variants_and_no_hardcoded_autodetect() {
    // Portable launchers (PCL2 / HMCL) must NEVER hardcode `%APPDATA%\.minecraft` in auto-detect.
    assert!(
        DotMinecraftAdapter::pcl2()
            .detect_default_installs()
            .await
            .is_empty(),
        "PCL2 must not auto-detect hardcoded paths"
    );
    assert!(
        DotMinecraftAdapter::hmcl()
            .detect_default_installs()
            .await
            .is_empty(),
        "HMCL must not auto-detect hardcoded paths"
    );

    let root = temp_test_dir("ore-pcl2-portable");
    let pcl_dir = root.join("D_Games_PCL2");
    let external_mc = root.join("ExtraGames").join(".minecraft");
    let local_ver = pcl_dir
        .join(".minecraft")
        .join("versions")
        .join("MyNeoPack");
    let extra_ver = external_mc.join("versions").join("Fabric121");

    std::fs::create_dir_all(pcl_dir.join("PCL")).expect("mkdir PCL");
    std::fs::create_dir_all(local_ver.join("PCL")).expect("mkdir ver PCL");
    std::fs::create_dir_all(local_ver.join("mods")).expect("mkdir mods");
    std::fs::create_dir_all(&extra_ver).expect("mkdir extra ver");

    // Global PCL2 `Setup.ini` using PCL2's native `Key:Value` format with `LaunchFolders`
    std::fs::write(
        pcl_dir.join("PCL").join("Setup.ini"),
        format!(
            "VersionArgumentIndie:4\nLaunchFolders:额外目录>{}\n",
            external_mc.display()
        ),
    )
    .expect("write global setup.ini");

    // Per-version PCL2 `Setup.ini` + renamed version JSON (filename != folder name) + NeoForge FML args
    std::fs::write(
        local_ver.join("PCL").join("Setup.ini"),
        "VersionArgumentIndieV2:1\n",
    )
    .expect("write ver setup.ini");
    std::fs::write(local_ver.join("mods").join("sodium.jar"), b"jar").expect("write mod");
    // Custom mod folders (`tacz/`) and top-level `hotbar.nbt` must ALL be bundled!
    std::fs::create_dir_all(local_ver.join("tacz")).expect("mkdir tacz");
    std::fs::write(local_ver.join("tacz").join("pack.json"), b"taczdata").expect("write tacz");
    std::fs::write(local_ver.join("hotbar.nbt"), b"hb").expect("write hotbar");
    std::fs::write(
        local_ver.join("1.21.1-neoforge.json"),
        r#"{
          "id": "MyNeoPack",
          "clientVersion": "1.21.1",
          "mainClass": "cpw.mods.bootstraplauncher.BootstrapLauncher",
          "arguments": { "game": ["--fml.mcVersion", "1.21.1", "--fml.neoForgeVersion", "21.1.73"] },
          "libraries": [{ "name": "net.neoforged.fancymodloader:loader:4.0.24" }]
        }"#,
    )
    .expect("write renamed neo json");

    std::fs::write(
        extra_ver.join("Fabric121.json"),
        r#"{
          "id": "Fabric121",
          "inheritsFrom": "1.21.4",
          "libraries": [{ "name": "net.fabricmc:fabric-loader:0.16.10" }]
        }"#,
    )
    .expect("write extra fabric json");

    // An empty/incomplete vanilla stub folder (only JSON, no `.jar` and no user files) must be skipped.
    let empty_stub = pcl_dir
        .join(".minecraft")
        .join("versions")
        .join("empty-stub");
    std::fs::create_dir_all(&empty_stub).expect("mkdir empty stub");
    std::fs::write(
        empty_stub.join("empty-stub.json"),
        r#"{"id":"empty-stub","mainClass":"net.minecraft.client.main.Main","libraries":[]}"#,
    )
    .expect("write empty stub json");

    let adapter = DotMinecraftAdapter::official();

    // 1. Selecting the PCL2 launcher root finds BOTH local `.minecraft` and `LaunchFolders`, tagged as `Pcl2`,
    //    and skips `empty-stub` completely.
    let from_root = adapter.scan_instances(&pcl_dir).await.expect("scan root");
    assert_eq!(from_root.len(), 2);
    assert!(from_root.iter().all(|i| i.name != "empty-stub"));
    assert!(
        from_root
            .iter()
            .all(|i| i.launcher_kind == ExternalLauncherKind::Pcl2)
    );
    let neo = from_root
        .iter()
        .find(|i| i.name == "MyNeoPack")
        .expect("neo pack");
    assert_eq!(neo.game_version, "1.21.1");
    assert_eq!(neo.loader_kind, ModLoaderKind::NeoForge);
    assert_eq!(neo.loader_version.as_deref(), Some("21.1.73"));
    assert!(neo.is_version_isolated);

    let fab = from_root
        .iter()
        .find(|i| i.name == "Fabric121")
        .expect("fabric pack");
    assert_eq!(fab.game_version, "1.21.4");
    assert_eq!(fab.loader_kind, ModLoaderKind::Fabric);
    assert!(fab.is_version_isolated); // global VersionArgumentIndie:4

    // 2. Selecting `versions/` directly works
    let from_versions = adapter
        .scan_instances(&pcl_dir.join(".minecraft").join("versions"))
        .await
        .expect("scan versions dir");
    assert_eq!(from_versions.len(), 1);
    assert_eq!(from_versions[0].name, "MyNeoPack");
    assert_eq!(from_versions[0].launcher_kind, ExternalLauncherKind::Pcl2);

    // 3. Selecting a single version folder directly works
    let from_single = adapter
        .scan_instances(&local_ver)
        .await
        .expect("scan single ver dir");
    assert_eq!(from_single.len(), 1);
    assert_eq!(from_single[0].name, "MyNeoPack");
    assert_eq!(from_single[0].launcher_kind, ExternalLauncherKind::Pcl2);
    // Modded isolated instance bundles `mods/`, custom `tacz/`, and `hotbar.nbt` together so zero configs are missed!
    let bundle_item = from_single[0]
        .content_items
        .iter()
        .find(|it| it.relative_path == "__modded_bundle__")
        .expect("complete modded bundle item");
    assert_eq!(bundle_item.file_count, 3);
    assert_eq!(bundle_item.size_bytes, 3 + 8 + 2);
    assert!(bundle_item.default_selected);
    assert!(bundle_item.copy_paths.iter().any(|p| p == "mods"));
    assert!(bundle_item.copy_paths.iter().any(|p| p == "tacz"));
    assert!(bundle_item.copy_paths.iter().any(|p| p == "hotbar.nbt"));

    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn official_launcher_profiles_and_per_world_selective_copy() {
    use flate2::{Compression, write::GzEncoder};
    use std::io::Write;

    fn make_level_dat(level_name: &str, version_name: &str) -> Vec<u8> {
        let mut nbt = Vec::new();
        let push_s = |b: &mut Vec<u8>, s: &str| {
            b.extend_from_slice(&(s.len() as u16).to_be_bytes());
            b.extend_from_slice(s.as_bytes());
        };
        nbt.push(10);
        push_s(&mut nbt, "");
        nbt.push(10);
        push_s(&mut nbt, "Data");
        nbt.push(8);
        push_s(&mut nbt, "LevelName");
        push_s(&mut nbt, level_name);
        nbt.push(10);
        push_s(&mut nbt, "Version");
        nbt.push(8);
        push_s(&mut nbt, "Name");
        push_s(&mut nbt, version_name);
        nbt.push(0);
        nbt.push(0);
        nbt.push(0);
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&nbt).expect("gzip");
        enc.finish().expect("finish")
    }

    let root = temp_test_dir("ore-official-profiles");
    let mc = root.join(".minecraft");
    let custom_game_dir = root.join("CustomFabricDir");

    // 2 valid versions in versions/ (plus 1 historical snapshot cache that shouldn't duplicate profiles)
    for (ver, is_fab) in [
        ("1.21.4", false),
        ("26.4-snapshot-2", false),
        ("1.21.4-fabric", true),
    ] {
        let vdir = mc.join("versions").join(ver);
        std::fs::create_dir_all(&vdir).expect("mkdir ver");
        if is_fab {
            std::fs::write(
                vdir.join(format!("{ver}.json")),
                r#"{"id":"1.21.4-fabric","inheritsFrom":"1.21.4","libraries":[{"name":"net.fabricmc:fabric-loader:0.16.10"}]}"#,
            )
            .expect("write fabric json");
        } else {
            std::fs::write(
                vdir.join(format!("{ver}.json")),
                format!(r#"{{"id":"{ver}","mainClass":"net.minecraft.client.main.Main","libraries":[]}}"#),
            )
            .expect("write vanilla json");
            std::fs::write(vdir.join(format!("{ver}.jar")), b"fakejar").expect("write jar");
        }
    }

    // Shared .minecraft saves: one matching 1.21.4, one matching 1.20.1
    let w_match = mc.join("saves").join("Survival21");
    let w_old = mc.join("saves").join("OldWorld20");
    std::fs::create_dir_all(&w_match).expect("mkdir w_match");
    std::fs::create_dir_all(&w_old).expect("mkdir w_old");
    std::fs::write(
        w_match.join("level.dat"),
        make_level_dat("生存主世界", "1.21.4"),
    )
    .expect("write level.dat");
    std::fs::write(
        w_old.join("level.dat"),
        make_level_dat("老版本存档", "1.20.1"),
    )
    .expect("write old level.dat");
    std::fs::write(mc.join("options.txt"), b"gamma:1.0").expect("options");
    std::fs::create_dir_all(mc.join("resourcepacks")).expect("mkdir resourcepacks");
    std::fs::write(mc.join("resourcepacks").join("Faithful.zip"), b"packbytes").expect("write rp");
    std::fs::write(mc.join("launcher_accounts.json"), b"secret").expect("secret");

    // Isolated custom gameDir for Fabric profile
    std::fs::create_dir_all(custom_game_dir.join("mods")).expect("mkdir custom mods");
    std::fs::write(custom_game_dir.join("mods").join("sodium.jar"), b"modbytes").expect("mod");

    std::fs::write(
        mc.join("launcher_profiles.json"),
        serde_json::json!({
            "profiles": {
                "rel": {
                    "name": "最新版本",
                    "type": "latest-release",
                    "lastVersionId": "latest-release"
                },
                "fab": {
                    "name": "Fabric 独立服",
                    "type": "custom",
                    "lastVersionId": "1.21.4-fabric",
                    "gameDir": custom_game_dir.display().to_string()
                }
            }
        })
        .to_string(),
    )
    .expect("write launcher_profiles.json");

    let official = DotMinecraftAdapter::official();
    let scanned = official.scan_instances(&mc).await.expect("scan official");
    // Only the 2 configured profiles appear (historical `26.4-snapshot-2` cache is NOT dumped as a fake instance!)
    assert_eq!(scanned.len(), 2);

    let rel = scanned
        .iter()
        .find(|i| i.name == "最新版本")
        .expect("rel profile");
    assert!(!rel.is_version_isolated);
    assert_eq!(rel.game_version, "1.21.4");
    let matching_world = rel
        .content_items
        .iter()
        .find(|c| c.relative_path == "saves/Survival21")
        .expect("matching world");
    assert_eq!(matching_world.label, "生存主世界");
    assert_eq!(matching_world.version_hint.as_deref(), Some("1.21.4"));
    assert!(matching_world.default_selected);

    let old_world = rel
        .content_items
        .iter()
        .find(|c| c.relative_path == "saves/OldWorld20")
        .expect("old world");
    assert_eq!(old_world.label, "老版本存档");
    assert_eq!(old_world.version_hint.as_deref(), Some("1.20.1"));
    assert!(!old_world.default_selected);

    // Vanilla profile must surface `resourcepacks/` checked by default with exact size
    let rp_item = rel
        .content_items
        .iter()
        .find(|c| c.relative_path == "resourcepacks")
        .expect("vanilla resourcepacks item");
    assert_eq!(rp_item.size_bytes, 9);
    assert!(rp_item.default_selected);

    // Custom gameDir profile is detected as isolated with its complete modded bundle
    let fab = scanned
        .iter()
        .find(|i| i.name == "Fabric 独立服")
        .expect("fab profile");
    assert!(fab.is_version_isolated);
    assert!(
        fab.content_items
            .iter()
            .any(|c| c.relative_path == "__modded_bundle__" && c.size_bytes == 8)
    );

    // Selective copy with `selected_paths` copies ONLY the chosen world + options.txt (and never credentials)
    let selective_plan = official
        .plan_copy(
            rel,
            &ExternalCopyOptions {
                selected_paths: Some(vec![
                    "saves/Survival21".to_owned(),
                    "options.txt".to_owned(),
                ]),
                ..ExternalCopyOptions::default()
            },
        )
        .await
        .expect("selective plan");
    assert_eq!(selective_plan.files.len(), 2);
    assert!(
        selective_plan
            .files
            .iter()
            .any(|f| f.relative_dest == std::path::Path::new("saves/Survival21/level.dat"))
    );
    assert!(
        selective_plan
            .files
            .iter()
            .any(|f| f.relative_dest == std::path::Path::new("options.txt"))
    );
    assert!(
        !selective_plan
            .files
            .iter()
            .any(|f| f.relative_dest.to_string_lossy().contains("OldWorld20"))
    );

    let _ = std::fs::remove_dir_all(&root);
}
