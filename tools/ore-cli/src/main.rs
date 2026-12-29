//! Minimal headless CLI driving `ore-app-core` directly for smoke testing and CI verification.

use std::path::PathBuf;
use std::process::ExitCode;

use ore_app_core::AppContext;
use ore_diagnostics::init_tracing;
use ore_domain::{CreateInstanceSpec, GameEdition, ModLoaderKind};
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() -> ExitCode {
    init_tracing("info");
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("ore-cli error: {err}");
            ExitCode::FAILURE
        }
    }
}

/// Parses Steam-shortcut-friendly direct launch flags (`--launch <id|slug>` or `--launch=<id|slug>`).
fn parse_direct_launch_arg(args: &[String]) -> Option<String> {
    for (idx, arg) in args.iter().enumerate() {
        if let Some(rest) = arg.strip_prefix("--launch=") {
            let trimmed = rest.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        } else if arg == "--launch"
            && let Some(next) = args.get(idx + 1)
        {
            let trimmed = next.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        }
    }
    None
}

/// Optional `--data-dir <path>` override (falls back to `ORE_DATA_DIR` then `"data"`).
fn parse_data_dir_arg(args: &[String]) -> Option<PathBuf> {
    for (idx, arg) in args.iter().enumerate() {
        if let Some(rest) = arg.strip_prefix("--data-dir=") {
            let trimmed = rest.trim();
            if !trimmed.is_empty() {
                return Some(PathBuf::from(trimmed));
            }
        } else if arg == "--data-dir"
            && let Some(next) = args.get(idx + 1)
        {
            let trimmed = next.trim();
            if !trimmed.is_empty() {
                return Some(PathBuf::from(trimmed));
            }
        }
    }
    None
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let data_dir = parse_data_dir_arg(&args)
        .or_else(|| std::env::var("ORE_DATA_DIR").ok().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("data"));

    let ctx = AppContext::open_at(&data_dir).await?;

    if let Some(target) = parse_direct_launch_arg(&args) {
        launch_instance_and_stream(&ctx, &target).await?;
        return Ok(());
    }

    match args.first().map(String::as_str) {
        Some("doctor") => {
            let report = ctx.build_diagnostic_report().await?;
            println!("{report}");
        }
        Some("versions") => {
            let force = args.get(1).is_some_and(|a| a == "--refresh");
            let catalog = ctx.versions.refresh_catalog(force).await?;
            println!(
                "Mojang catalog: latest_release={} total={} from_cache={} groups={}",
                catalog.latest_release,
                catalog.total_versions,
                catalog.from_cache,
                catalog.groups.len()
            );
            for group in catalog.groups.iter().take(8) {
                println!(
                    "  - {:<12} {:<28} releases={:<2} snapshots={:<3} art={}",
                    group.short_title,
                    group.title,
                    group.release_count,
                    group.snapshot_count,
                    group.artwork_url
                );
            }
            if let Some(first) = catalog.groups.first() {
                let cached_uri = ctx.versions.resolve_artwork_uri(&first.id).await;
                println!("Cached artwork for `{}`: {:?}", first.id, cached_uri);
            }
        }
        Some("loaders") => {
            let game_version = args.get(1).cloned().unwrap_or_else(|| "1.21.4".to_owned());
            let loader_str = args.get(2).cloned().unwrap_or_else(|| "fabric".to_owned());
            let force = args.iter().any(|a| a == "--refresh");
            let loader_kind = ModLoaderKind::parse_str(&loader_str)
                .ok_or_else(|| format!("unsupported loader `{loader_str}`"))?;
            let catalog = ctx
                .versions
                .list_loader_versions(&game_version, loader_kind, force)
                .await?;
            println!(
                "Loader catalog: mc={} loader={} supported={} from_cache={} total={}",
                catalog.game_version,
                catalog.loader_kind.as_str(),
                catalog.supported,
                catalog.from_cache,
                catalog.versions.len()
            );
            for item in catalog.versions.iter().take(12) {
                println!(
                    "  - {:<24} stable={:<5} recommended={:<5} maven={:?}",
                    item.version, item.stable, item.recommended, item.maven_version
                );
            }
        }
        Some("java") => match args.get(1).map(String::as_str) {
            Some("scan") => {
                let list = ctx.java.scan_and_sync().await?;
                println!("Discovered {} Java runtime(s):", list.len());
                for rt in list {
                    println!(
                        "  - Java {:<2} {:<20} {:<18} {:<7} managed={:<5} {}",
                        rt.major_version,
                        rt.full_version,
                        rt.vendor,
                        rt.arch.as_str(),
                        rt.is_managed,
                        rt.path.display()
                    );
                }
            }
            _ => {
                let list = ctx.java.list_cached().await?;
                println!("Cached {} Java runtime(s):", list.len());
                for rt in list {
                    println!(
                        "  - Java {:<2} {:<20} {:<18} {}",
                        rt.major_version,
                        rt.full_version,
                        rt.vendor,
                        rt.path.display()
                    );
                }
            }
        },
        Some("accounts") => match args.get(1).map(String::as_str) {
            Some("login") => {
                let flow = ctx.accounts.start_microsoft_device_login().await?;
                println!(
                    "Open {} and enter code: {}",
                    flow.verification_uri
                        .as_deref()
                        .unwrap_or("https://www.microsoft.com/link"),
                    flow.user_code.as_deref().unwrap_or_default()
                );
                loop {
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    let st = ctx.accounts.microsoft_login_status();
                    match st.phase {
                        ore_app_core::MicrosoftLoginPhase::Succeeded => {
                            if let Some(acc) = st.account {
                                println!(
                                    "Signed in: {} [{}] uuid={} id={}",
                                    acc.username,
                                    acc.provider.as_str(),
                                    acc.mc_uuid,
                                    acc.id
                                );
                            }
                            break;
                        }
                        ore_app_core::MicrosoftLoginPhase::Failed => {
                            return Err(st
                                .error
                                .unwrap_or_else(|| "Microsoft login failed".to_owned())
                                .into());
                        }
                        ore_app_core::MicrosoftLoginPhase::Cancelled
                        | ore_app_core::MicrosoftLoginPhase::Idle => {
                            println!("Login cancelled.");
                            break;
                        }
                        ore_app_core::MicrosoftLoginPhase::WaitingUser => {}
                    }
                }
            }
            Some("switch") => {
                let query = args
                    .get(2)
                    .ok_or("usage: ore-cli accounts switch <id|username>")?;
                let target = ctx
                    .accounts
                    .list()
                    .await?
                    .into_iter()
                    .find(|a| a.id.to_string() == *query || a.username.eq_ignore_ascii_case(query))
                    .ok_or_else(|| format!("account `{query}` not found"))?;
                ctx.accounts.set_active(target.id).await?;
                println!("Switched active account to {}", target.username);
            }
            Some("logout") => {
                let query = args
                    .get(2)
                    .ok_or("usage: ore-cli accounts logout <id|username>")?;
                let target = ctx
                    .accounts
                    .list()
                    .await?
                    .into_iter()
                    .find(|a| a.id.to_string() == *query || a.username.eq_ignore_ascii_case(query))
                    .ok_or_else(|| format!("account `{query}` not found"))?;
                ctx.accounts.remove(target.id).await?;
                println!("Logged out account {}", target.username);
            }
            _ => {
                let list = ctx.accounts.list().await?;
                if list.is_empty() {
                    println!(
                        "No accounts signed in. Run `ore-cli accounts login` to sign in with Microsoft."
                    );
                } else {
                    for acc in list {
                        println!(
                            "- {} [{}] active={} uuid={} id={}",
                            acc.username,
                            acc.provider.as_str(),
                            acc.is_active,
                            acc.mc_uuid,
                            acc.id
                        );
                    }
                }
            }
        },
        Some("instances") => match args.get(1).map(String::as_str) {
            Some("create") => {
                let name = args
                    .get(2)
                    .cloned()
                    .unwrap_or_else(|| "Minecraft 1.21.4".to_owned());
                let version = args.get(3).cloned().unwrap_or_else(|| "1.21.4".to_owned());
                let loader_kind = args
                    .iter()
                    .position(|a| a == "--loader")
                    .and_then(|i| args.get(i + 1))
                    .and_then(|raw| ModLoaderKind::parse_str(raw))
                    .unwrap_or(ModLoaderKind::Vanilla);
                let loader_version = args
                    .iter()
                    .position(|a| a == "--loader-version")
                    .and_then(|i| args.get(i + 1))
                    .cloned();
                let created = ctx
                    .instances
                    .create(CreateInstanceSpec {
                        name,
                        folder_name: None,
                        edition: GameEdition::Java,
                        game_version: version,
                        loader_kind,
                        loader_version,
                        icon_ref: None,
                    })
                    .await?;
                println!(
                    "Created instance {} ({} / {} {:?}, slug={}, id={})",
                    created.name,
                    created.game_version,
                    created.loader_kind.as_str(),
                    created.loader_version,
                    created.slug,
                    created.id
                );
            }
            Some("deploy") => {
                let target = args
                    .get(2)
                    .ok_or("usage: ore-cli instances deploy <id|slug> [--no-java]")?;
                let auto_java = !args.iter().any(|a| a == "--no-java");
                let inst = resolve_instance(&ctx, target).await?;
                println!(
                    "Deploying Minecraft {} into instances/{} (auto_java={auto_java})...",
                    inst.game_version, inst.slug
                );
                let report = ctx
                    .instances
                    .deploy_and_wait(inst.id, auto_java, CancellationToken::new())
                    .await?;
                print_readiness(&report);
            }
            Some("verify") => {
                let target = args
                    .get(2)
                    .ok_or("usage: ore-cli instances verify <id|slug>")?;
                let inst = resolve_instance(&ctx, target).await?;
                let report = ctx.instances.verify(inst.id).await?;
                print_readiness(&report);
            }
            Some("launch") => {
                let target = args
                    .get(2)
                    .ok_or("usage: ore-cli instances launch <id|slug>")?;
                launch_instance_and_stream(&ctx, target).await?;
            }
            _ => {
                let list = ctx.instances.list().await?;
                if list.is_empty() {
                    println!("No instances found.");
                } else {
                    for inst in list {
                        println!(
                            "- {} [{} / {} / {}] slug={} id={}",
                            inst.name,
                            inst.edition.as_str(),
                            inst.game_version,
                            inst.status.as_str(),
                            inst.slug,
                            inst.id
                        );
                    }
                }
            }
        },
        Some("download") => match args.get(1).map(String::as_str) {
            Some("probe") => {
                let scope = args
                    .get(2)
                    .and_then(|s| ore_app_core::ConnectivityProbeScope::parse_str(s))
                    .unwrap_or_default();
                let report = ctx
                    .probe_download_connectivity(ore_app_core::ConnectivityProbeRequest {
                        scope,
                        target_id: None,
                    })
                    .await?;
                println!(
                    "Connectivity probe (scope={} mirror={} proxy={} total={}ms):",
                    report.tested_scope,
                    report.mirror_mode,
                    report.proxy_mode,
                    report.total_duration_ms
                );
                println!("Recommendation: {}", report.recommendation_reason);
                for entry in report.entries {
                    println!(
                        "  - [{}] {:<18} ok={:<5} latency={:>4}ms dns={:?} ip={:?} cdn={:?} status={:?} err={:?}",
                        entry.category,
                        entry.label,
                        entry.reachable,
                        entry.latency_ms,
                        entry.dns_ms,
                        entry.resolved_ip,
                        entry.cdn_edge,
                        entry.status_code,
                        entry.error
                    );
                }
            }
            Some("mc") => {
                let version_id = args.get(2).cloned().unwrap_or_else(|| "1.21.4".to_owned());
                println!(
                    "Planning and downloading Minecraft {version_id} via universal backend..."
                );
                let report = ctx
                    .versions
                    .download_vanilla_version(&version_id, None, CancellationToken::new())
                    .await?;
                println!(
                    "Done: downloaded={} skipped={} failed={} bytes={} elapsed={}ms",
                    report.downloaded_files,
                    report.skipped_files,
                    report.failed_jobs.len(),
                    report.bytes_transferred,
                    report.elapsed_ms
                );
                for fail in report.failed_jobs.iter().take(5) {
                    println!("  [FAILED] {}: {}", fail.job.id, fail.error);
                }
            }
            Some("cache-clear") => {
                let freed = ctx.downloads.clear_temp_cache().await?;
                println!("Cleared temporary download cache: {freed} bytes freed.");
            }
            _ => {
                println!("Download subcommands:");
                println!("  ore-cli download probe");
                println!("  ore-cli download mc <version_id>");
                println!("  ore-cli download cache-clear");
            }
        },
        _ => {
            println!("OreLauncher CLI (headless harness)");
            println!("Usage:");
            println!("  ore-cli doctor");
            println!("  ore-cli versions [--refresh]");
            println!("  ore-cli java [scan]");
            println!("  ore-cli download <probe|mc <ver>|cache-clear>");
            println!("  ore-cli accounts [list|login|switch <id|name>|logout <id|name>]");
            println!("  ore-cli instances list");
            println!("  ore-cli instances create <name> <version>");
            println!("  ore-cli instances deploy <id|slug> [--no-java]");
            println!("  ore-cli instances verify <id|slug>");
            println!("  ore-cli instances launch <id|slug>");
            println!(
                "  ore-cli --launch <id|slug> [--data-dir <path>]  (Steam Deck shortcut direct launch)"
            );
        }
    }
    Ok(())
}

async fn launch_instance_and_stream(
    ctx: &AppContext,
    target: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let inst = resolve_instance(ctx, target).await?;
    let launched = ctx.instances.launch(inst.id).await?;
    println!(
        "Launched {} (pid={:?}, player={}, java={} at {})",
        inst.name,
        launched.pid,
        launched.username,
        launched.java_version,
        launched.java_path.display()
    );
    let mut printed = 0_usize;
    loop {
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        let snap = ctx.instances.runtime_snapshot(inst.id, 1500).await?;
        if snap.logs.len() > printed {
            for entry in &snap.logs[printed..] {
                println!("[{}] {}", entry.stream.as_str(), entry.line);
            }
            printed = snap.logs.len();
        }
        if snap.status != ore_domain::InstanceStatus::Running {
            println!(
                "Process exited: code={:?} crash={:?}",
                snap.last_exit_code, snap.last_crash_summary
            );
            break;
        }
    }
    Ok(())
}

async fn resolve_instance(
    ctx: &AppContext,
    query: &str,
) -> Result<ore_domain::Instance, Box<dyn std::error::Error>> {
    let list = ctx.instances.list().await?;
    list.into_iter()
        .find(|i| i.id.to_string() == query || i.slug.eq_ignore_ascii_case(query))
        .ok_or_else(|| format!("instance `{query}` not found").into())
}

fn print_readiness(report: &ore_app_core::InstanceReadinessReport) {
    println!(
        "Instance readiness: ready={} version={} java_ready={} (need Java {}, resolved={:?})",
        report.is_ready,
        report.version_id,
        report.java_ready,
        report.required_java_major,
        report.resolved_java_version
    );
    println!(
        "  version_json={} client_jar={} asset_index={} natives={} libraries={}/{} assets={}/{} missing={}",
        report.version_json_ok,
        report.client_jar_ok,
        report.asset_index_ok,
        report.natives_ready,
        report.libraries_ok,
        report.libraries_total,
        report.assets_ok,
        report.assets_total,
        report.total_missing_files
    );
    for m in &report.missing_files {
        println!("  [MISSING] {m}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_direct_launch_and_data_dir_flags_for_steam_shortcuts() {
        let args = vec![
            "--data-dir".to_owned(),
            "/home/deck/.local/share/OreLauncher".to_owned(),
            "--launch".to_owned(),
            "minecraft-1-21-4".to_owned(),
        ];
        assert_eq!(
            parse_direct_launch_arg(&args).as_deref(),
            Some("minecraft-1-21-4")
        );
        assert_eq!(
            parse_data_dir_arg(&args),
            Some(PathBuf::from("/home/deck/.local/share/OreLauncher"))
        );

        let eq_args = vec!["--launch=neoforge-26-4".to_owned()];
        assert_eq!(
            parse_direct_launch_arg(&eq_args).as_deref(),
            Some("neoforge-26-4")
        );
        assert_eq!(parse_data_dir_arg(&eq_args), None);
    }
}
