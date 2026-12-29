//! Concurrent network diagnostics covering DNS resolution, proxy TCP reachability,
//! official & mirror metadata sources, and resource/mod/Java CDN edge nodes.

use std::net::IpAddr;
use std::time::{Duration, Instant};

use futures::stream::{self, StreamExt};
use ore_domain::{DownloadSettings, MirrorSourceMode, OreError, OreResult, ProxyMode};
use ore_ports::{
    ConnectivityProbeEntry, ConnectivityProbeReport, ConnectivityProbeRequest,
    ConnectivityProbeScope,
};
use reqwest::header::HeaderMap;
use tokio::net::{TcpStream, lookup_host};
use tokio_util::sync::CancellationToken;
use url::Url;

use crate::config::{PROBE_TIMEOUT, build_http_client_with_timeouts};
use crate::core::mirror::BMCLAPI_BASE_URL;

const DNS_TIMEOUT: Duration = Duration::from_secs(4);
const PROXY_TCP_TIMEOUT: Duration = Duration::from_secs(4);

const MOJANG_MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const MOJANG_ASSETS_CDN_URL: &str = "https://resources.download.minecraft.net/";
const MOJANG_LIBRARIES_CDN_URL: &str = "https://libraries.minecraft.net/";
const MODRINTH_API_URL: &str = "https://api.modrinth.com/";
const MODRINTH_CDN_URL: &str = "https://cdn.modrinth.com/";
const ADOPTIUM_CDN_URL: &str = "https://api.adoptium.net/v3/info/available_releases";

#[derive(Debug, Clone)]
enum ProbeTargetKind {
    Dns {
        host: String,
        port: u16,
    },
    ProxyTcp {
        host: String,
        port: u16,
        scheme: &'static str,
    },
    Http {
        url: String,
        use_get_range: bool,
    },
}

#[derive(Debug, Clone)]
struct ProbeTarget {
    id: String,
    category: &'static str,
    label: String,
    host: String,
    kind: ProbeTargetKind,
}

/// Runs concurrent DNS, proxy, source, and CDN diagnostics under `settings` and `request`.
pub async fn run_connectivity_probe(
    settings: &DownloadSettings,
    request: ConnectivityProbeRequest,
    cancel: CancellationToken,
) -> OreResult<ConnectivityProbeReport> {
    let uses_explicit_proxy = matches!(settings.proxy_mode, ProxyMode::Http | ProxyMode::Socks5);
    if uses_explicit_proxy && settings.sanitized_proxy_endpoint().is_none() {
        return Err(OreError::Download(
            ore_domain::DownloadError::ProxyConfigInvalid {
                message: "请先填写代理服务器地址后再测试连通性".to_owned(),
            },
        ));
    }

    let total_started = Instant::now();
    let targets = build_probe_targets(settings, &request);
    let client = build_http_client_with_timeouts(settings, PROBE_TIMEOUT, PROBE_TIMEOUT)?;

    let entries = stream::iter(targets.into_iter().enumerate())
        .map(|(idx, target)| {
            let client = client.clone();
            let cancel = cancel.clone();
            async move {
                let entry =
                    execute_probe_target(&client, target, uses_explicit_proxy, cancel).await;
                (idx, entry)
            }
        })
        .buffer_unordered(6)
        .collect::<Vec<_>>()
        .await;

    if cancel.is_cancelled() {
        return Err(OreError::Cancelled);
    }

    let mut ordered = entries;
    ordered.sort_by_key(|(idx, _)| *idx);
    let mut final_entries = Vec::with_capacity(ordered.len());
    for (_, res) in ordered {
        final_entries.push(res?);
    }

    let (recommended_mirror, recommendation_reason) =
        evaluate_recommendation(settings.mirror_mode, settings.proxy_mode, &final_entries);

    Ok(ConnectivityProbeReport {
        mirror_mode: settings.mirror_mode.as_str().to_owned(),
        proxy_mode: settings.proxy_mode.as_str().to_owned(),
        tested_scope: request.scope.as_str().to_owned(),
        total_duration_ms: total_started.elapsed().as_millis() as u64,
        recommended_mirror,
        recommendation_reason,
        entries: final_entries,
    })
}

fn build_probe_targets(
    settings: &DownloadSettings,
    request: &ConnectivityProbeRequest,
) -> Vec<ProbeTarget> {
    let mut all = Vec::new();

    // 1. Proxy channel TCP check (when explicit HTTP / SOCKS5 proxy is configured)
    if matches!(settings.proxy_mode, ProxyMode::Http | ProxyMode::Socks5)
        && let Some(host) = settings
            .proxy_host
            .as_deref()
            .map(str::trim)
            .filter(|h| !h.is_empty())
    {
        let port = settings.proxy_port.unwrap_or(7890);
        let scheme = match settings.proxy_mode {
            ProxyMode::Socks5 => "socks5",
            _ => "http",
        };
        all.push(ProbeTarget {
            id: "proxy_channel".to_owned(),
            category: "proxy",
            label: format!("{} 代理通道", scheme.to_ascii_uppercase()),
            host: format!("{host}:{port}"),
            kind: ProbeTargetKind::ProxyTcp {
                host: host.to_owned(),
                port,
                scheme,
            },
        });
    }

    // 2. DNS resolution checks for core domains
    all.push(ProbeTarget {
        id: "dns_mojang".to_owned(),
        category: "dns",
        label: "Mojang 官方域名解析".to_owned(),
        host: "piston-meta.mojang.com".to_owned(),
        kind: ProbeTargetKind::Dns {
            host: "piston-meta.mojang.com".to_owned(),
            port: 443,
        },
    });
    all.push(ProbeTarget {
        id: "dns_bmclapi".to_owned(),
        category: "dns",
        label: "BMCLAPI 镜像域名解析".to_owned(),
        host: "bmclapi2.bangbang93.com".to_owned(),
        kind: ProbeTargetKind::Dns {
            host: "bmclapi2.bangbang93.com".to_owned(),
            port: 443,
        },
    });
    all.push(ProbeTarget {
        id: "dns_modrinth_cdn".to_owned(),
        category: "dns",
        label: "Modrinth CDN 域名解析".to_owned(),
        host: "cdn.modrinth.com".to_owned(),
        kind: ProbeTargetKind::Dns {
            host: "cdn.modrinth.com".to_owned(),
            port: 443,
        },
    });

    // 3. Metadata & Mirror sources
    all.push(ProbeTarget {
        id: "meta_mojang".to_owned(),
        category: "meta",
        label: "Mojang 官方元数据".to_owned(),
        host: "piston-meta.mojang.com".to_owned(),
        kind: ProbeTargetKind::Http {
            url: MOJANG_MANIFEST_URL.to_owned(),
            use_get_range: false,
        },
    });
    all.push(ProbeTarget {
        id: "meta_bmclapi".to_owned(),
        category: "meta",
        label: "BMCLAPI 镜像源".to_owned(),
        host: "bmclapi2.bangbang93.com".to_owned(),
        kind: ProbeTargetKind::Http {
            url: format!("{BMCLAPI_BASE_URL}/mc/game/version_manifest_v2.json"),
            use_get_range: false,
        },
    });
    if let Some(custom) = settings
        .custom_mirror_url
        .as_deref()
        .map(str::trim)
        .filter(|u| !u.is_empty())
    {
        let host = Url::parse(custom)
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
            .unwrap_or_else(|| custom.to_owned());
        all.push(ProbeTarget {
            id: "meta_custom".to_owned(),
            category: "meta",
            label: "自定义镜像源".to_owned(),
            host,
            kind: ProbeTargetKind::Http {
                url: format!(
                    "{}/mc/game/version_manifest_v2.json",
                    custom.trim_end_matches('/')
                ),
                use_get_range: false,
            },
        });
    }

    // 4. Resource, Library, Mod & Java CDN edge nodes
    all.push(ProbeTarget {
        id: "cdn_assets".to_owned(),
        category: "cdn",
        label: "Mojang 游戏资源 CDN".to_owned(),
        host: "resources.download.minecraft.net".to_owned(),
        kind: ProbeTargetKind::Http {
            url: MOJANG_ASSETS_CDN_URL.to_owned(),
            use_get_range: false,
        },
    });
    all.push(ProbeTarget {
        id: "cdn_libraries".to_owned(),
        category: "cdn",
        label: "Mojang 依赖库 CDN".to_owned(),
        host: "libraries.minecraft.net".to_owned(),
        kind: ProbeTargetKind::Http {
            url: MOJANG_LIBRARIES_CDN_URL.to_owned(),
            use_get_range: false,
        },
    });
    all.push(ProbeTarget {
        id: "cdn_modrinth".to_owned(),
        category: "cdn",
        label: "Modrinth 资源 CDN".to_owned(),
        host: "cdn.modrinth.com".to_owned(),
        kind: ProbeTargetKind::Http {
            url: MODRINTH_CDN_URL.to_owned(),
            use_get_range: false,
        },
    });
    all.push(ProbeTarget {
        id: "cdn_modrinth_api".to_owned(),
        category: "cdn",
        label: "Modrinth API 节点".to_owned(),
        host: "api.modrinth.com".to_owned(),
        kind: ProbeTargetKind::Http {
            url: MODRINTH_API_URL.to_owned(),
            use_get_range: false,
        },
    });
    all.push(ProbeTarget {
        id: "cdn_adoptium".to_owned(),
        category: "cdn",
        label: "Adoptium Java 托管源".to_owned(),
        host: "api.adoptium.net".to_owned(),
        kind: ProbeTargetKind::Http {
            url: ADOPTIUM_CDN_URL.to_owned(),
            use_get_range: true,
        },
    });

    if let Some(target_id) = request
        .target_id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty())
    {
        return all.into_iter().filter(|t| t.id == target_id).collect();
    }

    match request.scope {
        ConnectivityProbeScope::All => all,
        ConnectivityProbeScope::Dns => all.into_iter().filter(|t| t.category == "dns").collect(),
        ConnectivityProbeScope::Meta => all.into_iter().filter(|t| t.category == "meta").collect(),
        ConnectivityProbeScope::Cdn => all.into_iter().filter(|t| t.category == "cdn").collect(),
        ConnectivityProbeScope::Proxy => {
            all.into_iter().filter(|t| t.category == "proxy").collect()
        }
    }
}

async fn execute_probe_target(
    client: &reqwest::Client,
    target: ProbeTarget,
    uses_explicit_proxy: bool,
    cancel: CancellationToken,
) -> OreResult<ConnectivityProbeEntry> {
    if cancel.is_cancelled() {
        return Err(OreError::Cancelled);
    }

    match target.kind {
        ProbeTargetKind::Dns { host, port } => {
            let started = Instant::now();
            let res = tokio::select! {
                _ = cancel.cancelled() => return Err(OreError::Cancelled),
                r = tokio::time::timeout(DNS_TIMEOUT, lookup_host((host.as_str(), port))) => r,
            };
            let elapsed = started.elapsed().as_millis() as u64;
            match res {
                Ok(Ok(addrs)) => {
                    let ips: Vec<IpAddr> = addrs.map(|a| a.ip()).collect();
                    let summary = format_resolved_ips(&ips);
                    let reachable = !ips.is_empty();
                    Ok(ConnectivityProbeEntry {
                        id: target.id,
                        category: target.category.to_owned(),
                        label: target.label,
                        host: host.clone(),
                        url: format!("dns://{host}:{port}"),
                        reachable,
                        status_code: None,
                        dns_ms: Some(elapsed),
                        latency_ms: elapsed,
                        resolved_ip: summary,
                        cdn_edge: None,
                        error: if reachable {
                            None
                        } else {
                            Some("未返回任何 IP 记录".to_owned())
                        },
                    })
                }
                Ok(Err(err)) => Ok(ConnectivityProbeEntry {
                    id: target.id,
                    category: target.category.to_owned(),
                    label: target.label,
                    host: host.clone(),
                    url: format!("dns://{host}:{port}"),
                    reachable: false,
                    status_code: None,
                    dns_ms: Some(elapsed),
                    latency_ms: elapsed,
                    resolved_ip: None,
                    cdn_edge: None,
                    error: Some(format!("DNS 解析失败：{err}")),
                }),
                Err(_) => Ok(ConnectivityProbeEntry {
                    id: target.id,
                    category: target.category.to_owned(),
                    label: target.label,
                    host: host.clone(),
                    url: format!("dns://{host}:{port}"),
                    reachable: false,
                    status_code: None,
                    dns_ms: Some(elapsed),
                    latency_ms: elapsed,
                    resolved_ip: None,
                    cdn_edge: None,
                    error: Some("DNS 解析超时（> 4s）".to_owned()),
                }),
            }
        }
        ProbeTargetKind::ProxyTcp { host, port, scheme } => {
            let started = Instant::now();
            let res = tokio::select! {
                _ = cancel.cancelled() => return Err(OreError::Cancelled),
                r = tokio::time::timeout(PROXY_TCP_TIMEOUT, TcpStream::connect((host.as_str(), port))) => r,
            };
            let elapsed = started.elapsed().as_millis() as u64;
            match res {
                Ok(Ok(stream)) => {
                    let peer_ip = stream.peer_addr().ok().map(|a| a.ip().to_string());
                    Ok(ConnectivityProbeEntry {
                        id: target.id,
                        category: target.category.to_owned(),
                        label: target.label,
                        host: format!("{host}:{port}"),
                        url: format!("{scheme}://{host}:{port}"),
                        reachable: true,
                        status_code: None,
                        dns_ms: None,
                        latency_ms: elapsed,
                        resolved_ip: peer_ip,
                        cdn_edge: Some("TCP 握手成功".to_owned()),
                        error: None,
                    })
                }
                Ok(Err(err)) => Ok(ConnectivityProbeEntry {
                    id: target.id,
                    category: target.category.to_owned(),
                    label: target.label,
                    host: format!("{host}:{port}"),
                    url: format!("{scheme}://{host}:{port}"),
                    reachable: false,
                    status_code: None,
                    dns_ms: None,
                    latency_ms: elapsed,
                    resolved_ip: None,
                    cdn_edge: None,
                    error: Some(format!("代理端口不可达：{err}")),
                }),
                Err(_) => Ok(ConnectivityProbeEntry {
                    id: target.id,
                    category: target.category.to_owned(),
                    label: target.label,
                    host: format!("{host}:{port}"),
                    url: format!("{scheme}://{host}:{port}"),
                    reachable: false,
                    status_code: None,
                    dns_ms: None,
                    latency_ms: elapsed,
                    resolved_ip: None,
                    cdn_edge: None,
                    error: Some("代理连接超时（> 4s）".to_owned()),
                }),
            }
        }
        ProbeTargetKind::Http { url, use_get_range } => {
            // Measure local DNS latency alongside HTTP when not tunnelling DNS through an explicit proxy.
            let (dns_ms, resolved_ip) = if !uses_explicit_proxy {
                let dns_start = Instant::now();
                match tokio::time::timeout(DNS_TIMEOUT, lookup_host((target.host.as_str(), 443)))
                    .await
                {
                    Ok(Ok(addrs)) => {
                        let ips: Vec<IpAddr> = addrs.map(|a| a.ip()).collect();
                        (
                            Some(dns_start.elapsed().as_millis() as u64),
                            format_resolved_ips(&ips),
                        )
                    }
                    _ => (None, None),
                }
            } else {
                (None, None)
            };

            let started = Instant::now();
            let req = if use_get_range {
                client.get(&url).header(reqwest::header::RANGE, "bytes=0-0")
            } else {
                client.head(&url)
            };
            let outcome = tokio::select! {
                _ = cancel.cancelled() => return Err(OreError::Cancelled),
                res = req.send() => res,
            };
            let latency_ms = started.elapsed().as_millis() as u64;

            match outcome {
                Ok(resp) => {
                    let code = resp.status().as_u16();
                    let reachable = code < 500;
                    let cdn_edge = detect_cdn_edge(resp.headers());
                    let remote_ip =
                        resolved_ip.or_else(|| resp.remote_addr().map(|a| a.ip().to_string()));
                    Ok(ConnectivityProbeEntry {
                        id: target.id,
                        category: target.category.to_owned(),
                        label: target.label,
                        host: target.host,
                        url,
                        reachable,
                        status_code: Some(code),
                        dns_ms,
                        latency_ms,
                        resolved_ip: remote_ip,
                        cdn_edge,
                        error: if reachable {
                            None
                        } else {
                            Some(format!("服务端异常 HTTP {code}"))
                        },
                    })
                }
                Err(err) => Ok(ConnectivityProbeEntry {
                    id: target.id,
                    category: target.category.to_owned(),
                    label: target.label,
                    host: target.host,
                    url,
                    reachable: false,
                    status_code: None,
                    dns_ms,
                    latency_ms,
                    resolved_ip,
                    cdn_edge: None,
                    error: Some(classify_probe_error(&err)),
                }),
            }
        }
    }
}

fn format_resolved_ips(ips: &[IpAddr]) -> Option<String> {
    let mut unique = Vec::new();
    for ip in ips {
        if !unique.contains(ip) {
            unique.push(*ip);
        }
    }
    let first = unique.first()?;
    if unique.len() == 1 {
        Some(first.to_string())
    } else {
        Some(format!("{first} (+{})", unique.len() - 1))
    }
}

fn header_str<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get(name)?
        .to_str()
        .ok()
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// Extracts CDN provider, edge POP airport code, and cache hit status from HTTP response headers.
pub(crate) fn detect_cdn_edge(headers: &HeaderMap) -> Option<String> {
    if let Some(cf_ray) = header_str(headers, "cf-ray") {
        let pop = cf_ray.rsplit('-').next().unwrap_or(cf_ray);
        return Some(match header_str(headers, "cf-cache-status") {
            Some(hit) => format!("Cloudflare · {pop} ({hit})"),
            None => format!("Cloudflare · {pop}"),
        });
    }
    if let Some(pop) = header_str(headers, "x-amz-cf-pop") {
        let cache = header_str(headers, "x-cache").and_then(|c| c.split_whitespace().next());
        return Some(match cache {
            Some(status) => format!("CloudFront · {pop} ({status})"),
            None => format!("CloudFront · {pop}"),
        });
    }
    if let Some(served_by) = header_str(headers, "x-served-by") {
        let node = served_by.rsplit(',').next().unwrap_or(served_by).trim();
        let cache = header_str(headers, "x-cache")
            .and_then(|c| c.split(',').next())
            .map(str::trim);
        return Some(match cache {
            Some(status) if !status.is_empty() => format!("Fastly · {node} ({status})"),
            _ => format!("Fastly · {node}"),
        });
    }
    if header_str(headers, "x-akamai-transformed").is_some()
        || header_str(headers, "server").is_some_and(|s| s.to_ascii_lowercase().contains("akamai"))
    {
        return Some("Akamai CDN".to_owned());
    }
    if let Some(via) = header_str(headers, "via") {
        let lower = via.to_ascii_lowercase();
        if lower.contains("azure") || lower.contains("afd") {
            return Some("Azure Front Door".to_owned());
        }
        if lower.contains("varnish") || lower.contains("fastly") {
            return Some("Fastly / Varnish".to_owned());
        }
    }
    if header_str(headers, "x-azure-ref").is_some() {
        return Some("Azure Front Door".to_owned());
    }
    if let Some(server) = header_str(headers, "server") {
        let lower = server.to_ascii_lowercase();
        if lower.contains("cloudflare") {
            return Some("Cloudflare".to_owned());
        }
        if lower.contains("openresty") || lower.contains("nginx") {
            return Some(server.to_owned());
        }
    }
    None
}

fn classify_probe_error(err: &reqwest::Error) -> String {
    if err.is_timeout() {
        return "请求超时（> 8s）".to_owned();
    }
    if err.is_connect() {
        return "TCP / TLS 握手失败或连接被拒绝".to_owned();
    }
    let raw = err.to_string();
    let lower = raw.to_ascii_lowercase();
    if lower.contains("dns") || lower.contains("resolve") || lower.contains("no such host") {
        return "域名解析失败（DNS）".to_owned();
    }
    if lower.contains("proxy") {
        return "代理连接失败，请核对代理主机与端口".to_owned();
    }
    if lower.contains("certificate") || lower.contains("tls") || lower.contains("ssl") {
        return "TLS 证书校验失败".to_owned();
    }
    "网络不可达".to_owned()
}

/// Evaluates probe results and produces an actionable mirror / network recommendation.
pub(crate) fn evaluate_recommendation(
    current_mirror: MirrorSourceMode,
    proxy_mode: ProxyMode,
    entries: &[ConnectivityProbeEntry],
) -> (Option<String>, String) {
    if entries.is_empty() {
        return (None, "暂无探测结果，请点击重新测试。".to_owned());
    }

    if let Some(proxy) = entries.iter().find(|e| e.category == "proxy")
        && !proxy.reachable
    {
        return (
            None,
            format!(
                "{}代理通道不可达，请检查代理地址/端口或切换为「跟随系统 / 直连」。",
                proxy_mode.as_str().to_ascii_uppercase()
            ),
        );
    }

    let dns_entries: Vec<&ConnectivityProbeEntry> =
        entries.iter().filter(|e| e.category == "dns").collect();
    if !dns_entries.is_empty() && dns_entries.iter().all(|e| !e.reachable) {
        return (
            None,
            "核心域名 DNS 解析全部失败，请检查系统 DNS（如 223.5.5.5 / 1.1.1.1）或网络连接。"
                .to_owned(),
        );
    }

    let mojang = entries.iter().find(|e| e.id == "meta_mojang");
    let bmclapi = entries.iter().find(|e| e.id == "meta_bmclapi");

    if let (Some(m), Some(b)) = (mojang, bmclapi) {
        if !m.reachable && b.reachable {
            return (
                Some("auto_fallback".to_owned()),
                format!(
                    "Mojang 官方源当前不可达，BMCLAPI 镜像畅通（{}ms），建议切换至「自动回退」。",
                    b.latency_ms
                ),
            );
        }
        if m.reachable && b.reachable && m.latency_ms >= 220 && b.latency_ms * 2 <= m.latency_ms {
            let suggested = if matches!(
                current_mirror,
                MirrorSourceMode::Bmclapi | MirrorSourceMode::AutoFallback
            ) {
                None
            } else {
                Some("auto_fallback".to_owned())
            };
            return (
                suggested,
                format!(
                    "BMCLAPI 镜像显著更快（{}ms vs 官方 {}ms），推荐保持「自动回退」或「BMCLAPI」。",
                    b.latency_ms, m.latency_ms
                ),
            );
        }
        if m.reachable && !b.reachable && current_mirror == MirrorSourceMode::Bmclapi {
            return (
                Some("official".to_owned()),
                format!(
                    "BMCLAPI 当前不可达，Mojang 官方源畅通（{}ms），建议切换至「官方源」或「自动回退」。",
                    m.latency_ms
                ),
            );
        }
    }

    let ok_count = entries.iter().filter(|e| e.reachable).count();
    if ok_count == entries.len() {
        let avg_ms: u64 = entries.iter().map(|e| e.latency_ms).sum::<u64>() / entries.len() as u64;
        (
            None,
            format!("全部 {ok_count} 项检测通过（平均延迟 {avg_ms}ms），当前网络与 CDN 连通良好。"),
        )
    } else {
        let failed_count = entries.len() - ok_count;
        (
            None,
            format!(
                "{ok_count}/{} 项畅通，{failed_count} 项异常，可点击异常节点单独重测或调整镜像/代理。",
                entries.len()
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use reqwest::header::HeaderValue;

    use super::*;

    #[test]
    fn detects_cloudflare_cloudfront_and_fastly_cdn_headers() {
        let mut cf = HeaderMap::new();
        cf.insert("cf-ray", HeaderValue::from_static("8f91abc123-HKG"));
        cf.insert("cf-cache-status", HeaderValue::from_static("HIT"));
        assert_eq!(
            detect_cdn_edge(&cf).as_deref(),
            Some("Cloudflare · HKG (HIT)")
        );

        let mut cfront = HeaderMap::new();
        cfront.insert("x-amz-cf-pop", HeaderValue::from_static("NRT51-C2"));
        cfront.insert("x-cache", HeaderValue::from_static("Hit from cloudfront"));
        assert_eq!(
            detect_cdn_edge(&cfront).as_deref(),
            Some("CloudFront · NRT51-C2 (Hit)")
        );

        let mut fastly = HeaderMap::new();
        fastly.insert(
            "x-served-by",
            HeaderValue::from_static("cache-hkg17930-HKG"),
        );
        fastly.insert("x-cache", HeaderValue::from_static("HIT"));
        assert_eq!(
            detect_cdn_edge(&fastly).as_deref(),
            Some("Fastly · cache-hkg17930-HKG (HIT)")
        );
    }

    #[test]
    fn recommends_auto_fallback_when_bmclapi_outperforms_official() {
        let entries = vec![
            ConnectivityProbeEntry {
                id: "meta_mojang".to_owned(),
                category: "meta".to_owned(),
                label: "Mojang 官方元数据".to_owned(),
                host: "piston-meta.mojang.com".to_owned(),
                url: MOJANG_MANIFEST_URL.to_owned(),
                reachable: true,
                status_code: Some(200),
                dns_ms: Some(45),
                latency_ms: 420,
                resolved_ip: Some("13.107.246.45".to_owned()),
                cdn_edge: Some("Azure Front Door".to_owned()),
                error: None,
            },
            ConnectivityProbeEntry {
                id: "meta_bmclapi".to_owned(),
                category: "meta".to_owned(),
                label: "BMCLAPI 镜像源".to_owned(),
                host: "bmclapi2.bangbang93.com".to_owned(),
                url: format!("{BMCLAPI_BASE_URL}/mc/game/version_manifest_v2.json"),
                reachable: true,
                status_code: Some(200),
                dns_ms: Some(12),
                latency_ms: 58,
                resolved_ip: Some("1.2.3.4".to_owned()),
                cdn_edge: Some("openresty".to_owned()),
                error: None,
            },
        ];

        let (rec, reason) =
            evaluate_recommendation(MirrorSourceMode::Official, ProxyMode::System, &entries);
        assert_eq!(rec.as_deref(), Some("auto_fallback"));
        assert!(reason.contains("58ms"));
    }

    #[test]
    fn flags_dns_failure_clearly() {
        let entries = vec![ConnectivityProbeEntry {
            id: "dns_mojang".to_owned(),
            category: "dns".to_owned(),
            label: "Mojang 官方域名解析".to_owned(),
            host: "piston-meta.mojang.com".to_owned(),
            url: "dns://piston-meta.mojang.com:443".to_owned(),
            reachable: false,
            status_code: None,
            dns_ms: Some(4000),
            latency_ms: 4000,
            resolved_ip: None,
            cdn_edge: None,
            error: Some("DNS 解析超时".to_owned()),
        }];

        let (rec, reason) =
            evaluate_recommendation(MirrorSourceMode::Official, ProxyMode::Direct, &entries);
        assert!(rec.is_none());
        assert!(reason.contains("DNS"));
    }
}
