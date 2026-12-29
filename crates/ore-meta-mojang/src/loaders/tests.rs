use std::io::Write as _;

use crate::version_info::MojangVersionInfo;

use super::catalog::filter_neoforge_versions;
use super::{
    filter_forge_versions, merge_loader_profile, neoforge_prefixes_for_mc,
    parse_installer_jar_blocking, parse_maven_metadata_versions,
};

#[test]
fn parses_maven_metadata_xml_and_filters_neoforge_and_forge_versions() {
    let neo_xml = r#"
        <metadata><versioning><versions>
            <version>21.1.95</version>
            <version>21.1.129</version>
            <version>21.4.84-beta</version>
            <version>21.4.123-beta</version>
            <version>21.4.124</version>
        </versions></versioning></metadata>
    "#;
    let all_neo = parse_maven_metadata_versions(neo_xml);
    assert_eq!(all_neo.len(), 5);

    let p214 = neoforge_prefixes_for_mc("1.21.4");
    assert_eq!(p214, vec!["21.4.".to_owned()]);
    let filtered_214 = filter_neoforge_versions(&all_neo, &p214);
    assert_eq!(filtered_214.len(), 3);
    assert_eq!(filtered_214[0].version, "21.4.124");
    assert!(filtered_214[0].stable);
    assert!(filtered_214[0].recommended);
    assert_eq!(filtered_214[1].version, "21.4.123-beta");
    assert!(!filtered_214[1].stable);

    assert_eq!(neoforge_prefixes_for_mc("1.21"), vec!["21.0.".to_owned()]);
    assert!(neoforge_prefixes_for_mc("24w45a").is_empty());

    let forge_xml = r#"
        <metadata><versioning><versions>
            <version>1.20.1-47.2.0</version>
            <version>1.20.1-47.3.12</version>
            <version>1.20.10-48.0.1</version>
            <version>1.7.10-10.13.4.1614-1.7.10</version>
        </versions></versioning></metadata>
    "#;
    let all_forge = parse_maven_metadata_versions(forge_xml);
    let f1201 = filter_forge_versions("1.20.1", &all_forge, Some("47.2.0"));
    assert_eq!(f1201.len(), 2);
    assert_eq!(f1201[0].version, "47.3.12");
    assert_eq!(f1201[0].maven_version.as_deref(), Some("1.20.1-47.3.12"));
    assert!(!f1201[0].recommended);
    assert_eq!(f1201[1].version, "47.2.0");
    assert!(f1201[1].recommended);

    let f1710 = filter_forge_versions("1.7.10", &all_forge, None);
    assert_eq!(f1710.len(), 1);
    assert_eq!(f1710[0].version, "10.13.4.1614");
    assert_eq!(
        f1710[0].maven_version.as_deref(),
        Some("1.7.10-10.13.4.1614-1.7.10")
    );
}

#[test]
fn merges_fabric_profile_over_vanilla_deduplicating_upgraded_libraries()
-> Result<(), Box<dyn std::error::Error>> {
    let vanilla: MojangVersionInfo = serde_json::from_str(
        r#"{
            "id": "1.21.4",
            "type": "release",
            "mainClass": "net.minecraft.client.main.Main",
            "arguments": {
                "jvm": ["-Djava.library.path=${natives_directory}", "-cp", "${classpath}"],
                "game": ["--username", "${auth_player_name}"]
            },
            "libraries": [
                { "name": "org.ow2.asm:asm:9.6" },
                { "name": "com.mojang:logging:1.2.7" }
            ]
        }"#,
    )?;
    let fabric: MojangVersionInfo = serde_json::from_str(
        r#"{
            "id": "fabric-loader-0.16.10-1.21.4",
            "inheritsFrom": "1.21.4",
            "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
            "arguments": {
                "jvm": ["-DFabricMcEmu=net.minecraft.client.main.Main"],
                "game": []
            },
            "libraries": [
                { "name": "org.ow2.asm:asm:9.7.1", "url": "https://maven.fabricmc.net/" },
                { "name": "net.fabricmc:fabric-loader:0.16.10", "url": "https://maven.fabricmc.net/" }
            ]
        }"#,
    )?;

    let merged = merge_loader_profile(&vanilla, &fabric, "1.21.4-fabric-0.16.10");
    assert_eq!(merged.id, "1.21.4-fabric-0.16.10");
    assert_eq!(merged.inherits_from.as_deref(), Some("1.21.4"));
    assert_eq!(
        merged.main_class.as_deref(),
        Some("net.fabricmc.loader.impl.launch.knot.KnotClient")
    );

    let lib_names: Vec<&str> = merged.libraries.iter().map(|l| l.name.as_str()).collect();
    assert!(!lib_names.contains(&"org.ow2.asm:asm:9.6"));
    assert!(lib_names.contains(&"org.ow2.asm:asm:9.7.1"));
    assert!(lib_names.contains(&"com.mojang:logging:1.2.7"));
    assert!(lib_names.contains(&"net.fabricmc:fabric-loader:0.16.10"));

    let jvm_args = merged
        .arguments
        .as_ref()
        .and_then(|a| a.get("jvm"))
        .and_then(|v| v.as_array())
        .ok_or("missing jvm args")?;
    assert_eq!(jvm_args.len(), 4);
    Ok(())
}

#[test]
fn parses_modern_neoforge_installer_jar_extracting_maven_and_data_entries()
-> Result<(), Box<dyn std::error::Error>> {
    let tmp_dir = std::env::temp_dir().join(format!("ore-nf-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tmp_dir)?;
    let installer_path = tmp_dir.join("installer.jar");

    {
        let f = std::fs::File::create(&installer_path)?;
        let mut zip = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();

        zip.start_file("install_profile.json", opts)?;
        zip.write_all(
            br#"{
                "libraries": [
                    { "name": "net.neoforged:installertools:2.1.2" }
                ],
                "data": {
                    "BINPATCH": { "client": "/data/client.lzma", "server": "/data/server.lzma" },
                    "PATCHED": { "client": "[net.neoforged:neoforge:21.4.123-beta:client]", "server": "" }
                },
                "processors": [
                    {
                        "sides": ["client"],
                        "jar": "net.neoforged:installertools:2.1.2",
                        "classpath": [],
                        "args": ["--input", "{MINECRAFT_JAR}", "--patch", "{BINPATCH}", "--output", "{PATCHED}"],
                        "outputs": { "{PATCHED}": "'deadbeef'" }
                    }
                ]
            }"#,
        )?;

        zip.start_file("version.json", opts)?;
        zip.write_all(
            br#"{
                "id": "neoforge-21.4.123-beta",
                "mainClass": "cpw.mods.bootstraplauncher.BootstrapLauncher",
                "libraries": [
                    { "name": "net.neoforged:neoforge:21.4.123-beta:universal" }
                ]
            }"#,
        )?;

        zip.start_file("data/client.lzma", opts)?;
        zip.write_all(b"fake-lzma")?;

        zip.start_file(
            "maven/net/neoforged/neoforge/21.4.123-beta/neoforge-21.4.123-beta-universal.jar",
            opts,
        )?;
        zip.write_all(b"fake-universal-jar")?;

        zip.finish()?;
    }

    let libs_dir = tmp_dir.join("libraries");
    let data_root = tmp_dir.join("installer_data");
    let parsed =
        parse_installer_jar_blocking(&installer_path, "21.4.123-beta", &libs_dir, &data_root)?;

    assert_eq!(parsed.loader_version, "21.4.123-beta");
    assert_eq!(
        parsed.partial_version.main_class.as_deref(),
        Some("cpw.mods.bootstraplauncher.BootstrapLauncher")
    );
    assert_eq!(parsed.processor_libraries.len(), 1);
    assert_eq!(parsed.processors.len(), 1);
    assert_eq!(parsed.installer_extractions.len(), 2);
    assert_eq!(parsed.embedded_library_paths.len(), 1);
    assert_eq!(
        parsed.processor_data.get("BINPATCH").map(String::as_str),
        Some(
            data_root
                .join("data")
                .join("client.lzma")
                .to_string_lossy()
                .as_ref()
        )
    );

    let _ = std::fs::remove_dir_all(&tmp_dir);
    Ok(())
}
