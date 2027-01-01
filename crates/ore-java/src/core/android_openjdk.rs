//! Pure Android OpenJDK release-asset matching and deterministic direct-URL fallback.
//!
//! Upstream primary distribution:
//! `AngelAuraMC/angelauramc-openjdk-build` (Android bionic OpenJDK 8, 17, 21, and 25 builds),
//! with `PojavLauncherTeam/android-openjdk-build-multiarch` retained as legacy JRE 8/17 fallback.

use ore_domain::CpuArch;
use serde::Deserialize;

/// Ordered GitHub Releases API endpoints queried for Android bionic OpenJDK builds.
///
/// `AngelAuraMC/angelauramc-openjdk-build` publishes maintained ARM64 / x86_64 / ARM / x86
/// `.tar.xz` runtimes for Java 8, 17, 21, and 25. `PojavLauncherTeam/android-openjdk-build-multiarch`
/// only publishes legacy Java 8 and 17 releases and is kept as a secondary fallback.
pub const ANDROID_JDK_RELEASES_APIS: &[&str] = &[
    "https://api.github.com/repos/AngelAuraMC/angelauramc-openjdk-build/releases?per_page=10",
    "https://api.github.com/repos/PojavLauncherTeam/android-openjdk-build-multiarch/releases?per_page=20",
];

const ANGELAURA_DOWNLOAD_BASE: &str =
    "https://github.com/AngelAuraMC/angelauramc-openjdk-build/releases/download";

/// Minimal GitHub Release JSON payload used for Android OpenJDK asset discovery.
#[derive(Debug, Clone, Deserialize)]
pub struct GitHubRelease {
    /// Release tag (e.g. `"download_jre21"` or `"download"`).
    #[serde(default)]
    pub tag_name: String,
    /// Uploaded release assets.
    #[serde(default)]
    pub assets: Vec<GitHubReleaseAsset>,
}

/// Minimal GitHub Release asset entry.
#[derive(Debug, Clone, Deserialize)]
pub struct GitHubReleaseAsset {
    /// Asset filename (e.g. `"jre21-android-arm64.tar.xz"`).
    pub name: String,
    /// Direct HTTPS download URL.
    pub browser_download_url: String,
    /// Expected size in bytes when reported by GitHub.
    #[serde(default)]
    pub size: Option<u64>,
}

/// Resolved Android OpenJDK archive candidate (primary URL + fallback URLs + optional size).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedAndroidJdkAsset {
    /// Primary HTTPS archive URL.
    pub url: String,
    /// Optional fallback HTTPS URLs attempted if the primary URL fails.
    pub fallback_urls: Vec<String>,
    /// Expected archive size in bytes, if known.
    pub size: Option<u64>,
}

/// Returns whether `major` is a supported Android bionic OpenJDK major version.
pub const fn is_supported_android_java_major(major: u32) -> bool {
    matches!(major, 8 | 17 | 21 | 25)
}

/// Selects the best matching Android archive asset for `(major, arch)` from GitHub Releases.
///
/// Rejects non-Android targets (such as `-ios` builds), avoids `x86`/`x86_64` and `arm`/`arm64`
/// substring collisions, and prefers `jre` archives over full `jdk` archives.
pub fn select_android_openjdk_release_asset(
    releases: &[GitHubRelease],
    major: u32,
    arch: CpuArch,
) -> Option<ResolvedAndroidJdkAsset> {
    if !is_supported_android_java_major(major) {
        return None;
    }

    let mut best: Option<(u8, &GitHubReleaseAsset)> = None;

    for release in releases {
        let tag_lower = release.tag_name.to_ascii_lowercase();
        for asset in &release.assets {
            let name_lower = asset.name.to_ascii_lowercase();
            if !is_supported_archive_name(&name_lower) {
                continue;
            }
            if is_non_android_asset(&name_lower, &tag_lower) {
                continue;
            }
            if !matches_major_version(&name_lower, &tag_lower, major) {
                continue;
            }
            if !matches_arch_token(&name_lower, arch) {
                continue;
            }

            let score = score_candidate(&name_lower);
            if best.is_none_or(|(best_score, _)| score > best_score) {
                best = Some((score, asset));
            }
        }
    }

    let (_, chosen) = best?;
    let mut fallback_urls = Vec::new();
    if let Some(direct) = direct_android_openjdk_fallback(major, arch) {
        if direct.url != chosen.browser_download_url {
            fallback_urls.push(direct.url);
        }
        for fb in direct.fallback_urls {
            if fb != chosen.browser_download_url && !fallback_urls.contains(&fb) {
                fallback_urls.push(fb);
            }
        }
    }

    Some(ResolvedAndroidJdkAsset {
        url: chosen.browser_download_url.clone(),
        fallback_urls,
        size: chosen.size,
    })
}

/// Constructs deterministic direct GitHub Release download URLs for `AngelAuraMC/angelauramc-openjdk-build`
/// so Android Java downloads still work even when `api.github.com` is rate-limited (HTTP 403/429).
pub fn direct_android_openjdk_fallback(
    major: u32,
    arch: CpuArch,
) -> Option<ResolvedAndroidJdkAsset> {
    if !is_supported_android_java_major(major) {
        return None;
    }
    if major == 25 && arch == CpuArch::X86 {
        // Upstream does not publish a 32-bit x86 JRE 25 archive.
        return None;
    }
    let arch_slug = match arch {
        CpuArch::Aarch64 => "arm64",
        CpuArch::X86_64 => "x86_64",
        CpuArch::Arm => "arm",
        CpuArch::X86 => "x86",
    };
    let filename = format!("jre{major}-android-{arch_slug}.tar.xz");
    let primary = format!("{ANGELAURA_DOWNLOAD_BASE}/download_jre{major}/{filename}");
    let aggregate = format!("{ANGELAURA_DOWNLOAD_BASE}/download/{filename}");
    Some(ResolvedAndroidJdkAsset {
        url: primary,
        fallback_urls: vec![aggregate],
        size: None,
    })
}

fn is_supported_archive_name(name_lower: &str) -> bool {
    name_lower.ends_with(".tar.xz")
        || name_lower.ends_with(".txz")
        || name_lower.ends_with(".tar.gz")
        || name_lower.ends_with(".tgz")
        || name_lower.ends_with(".zip")
}

fn is_non_android_asset(name_lower: &str, tag_lower: &str) -> bool {
    let tokens_match = |haystack: &str| {
        split_tokens(haystack).any(|tok| {
            matches!(
                tok,
                "ios" | "darwin" | "macos" | "osx" | "windows" | "win32" | "win64"
            )
        })
    };
    tokens_match(name_lower) || tokens_match(tag_lower)
}

fn matches_major_version(name_lower: &str, tag_lower: &str, major: u32) -> bool {
    let jre_tok = format!("jre{major}");
    let jdk_tok = format!("jdk{major}");
    let java_tok = format!("java{major}");
    let has_exact_major = |haystack: &str| {
        split_tokens(haystack).any(|tok| tok == jre_tok || tok == jdk_tok || tok == java_tok)
    };
    has_exact_major(name_lower) || has_exact_major(tag_lower)
}

fn matches_arch_token(name_lower: &str, arch: CpuArch) -> bool {
    // Strip archive suffix so `...-arm.tar.xz` cleanly yields token `"arm"`.
    let stem = name_lower
        .strip_suffix(".tar.xz")
        .or_else(|| name_lower.strip_suffix(".tar.gz"))
        .or_else(|| name_lower.strip_suffix(".txz"))
        .or_else(|| name_lower.strip_suffix(".tgz"))
        .or_else(|| name_lower.strip_suffix(".zip"))
        .unwrap_or(name_lower);

    let has_x86_64 =
        stem.contains("x86_64") || split_tokens(stem).any(|t| t == "x64" || t == "amd64");
    match arch {
        CpuArch::Aarch64 => split_tokens(stem).any(|t| matches!(t, "arm64" | "aarch64")),
        CpuArch::X86_64 => has_x86_64,
        CpuArch::Arm => {
            split_tokens(stem).any(|t| matches!(t, "arm" | "arm32" | "armv7" | "aarch32"))
        }
        CpuArch::X86 => {
            !has_x86_64 && split_tokens(stem).any(|t| matches!(t, "x86" | "i386" | "i686"))
        }
    }
}

fn score_candidate(name_lower: &str) -> u8 {
    let mut score = 0_u8;
    if split_tokens(name_lower).any(|t| t.starts_with("jre")) {
        score += 4;
    }
    if split_tokens(name_lower).any(|t| t == "android") {
        score += 2;
    }
    if name_lower.ends_with(".tar.xz") || name_lower.ends_with(".txz") {
        score += 1;
    }
    score
}

fn split_tokens(raw: &str) -> impl Iterator<Item = &str> {
    raw.split(['-', '_', '.', '/']).filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str, url: &str, size: u64) -> GitHubReleaseAsset {
        GitHubReleaseAsset {
            name: name.to_owned(),
            browser_download_url: url.to_owned(),
            size: Some(size),
        }
    }

    #[test]
    fn selects_angelaura_jre21_and_jre25_for_arm64() -> Result<(), Box<dyn std::error::Error>> {
        let releases = vec![
            GitHubRelease {
                tag_name: "download_jre21".to_owned(),
                assets: vec![
                    asset(
                        "jre21-android-arm.tar.xz",
                        "https://example.invalid/jre21-android-arm.tar.xz",
                        26_000_000,
                    ),
                    asset(
                        "jre21-android-arm64.tar.xz",
                        "https://example.invalid/jre21-android-arm64.tar.xz",
                        28_675_516,
                    ),
                    asset(
                        "jre21-android-x86.tar.xz",
                        "https://example.invalid/jre21-android-x86.tar.xz",
                        28_689_112,
                    ),
                    asset(
                        "jre21-android-x86_64.tar.xz",
                        "https://example.invalid/jre21-android-x86_64.tar.xz",
                        29_662_988,
                    ),
                ],
            },
            GitHubRelease {
                tag_name: "download_jre25".to_owned(),
                assets: vec![asset(
                    "jre25-android-arm64.tar.xz",
                    "https://example.invalid/jre25-android-arm64.tar.xz",
                    38_031_580,
                )],
            },
        ];

        let jre21_arm64 = select_android_openjdk_release_asset(&releases, 21, CpuArch::Aarch64)
            .ok_or("expected JRE 21 arm64")?;
        assert_eq!(
            jre21_arm64.url,
            "https://example.invalid/jre21-android-arm64.tar.xz"
        );
        assert_eq!(jre21_arm64.size, Some(28_675_516));
        assert!(!jre21_arm64.fallback_urls.is_empty());

        let jre21_arm32 = select_android_openjdk_release_asset(&releases, 21, CpuArch::Arm)
            .ok_or("expected JRE 21 arm")?;
        assert_eq!(
            jre21_arm32.url,
            "https://example.invalid/jre21-android-arm.tar.xz"
        );

        let jre21_x86 = select_android_openjdk_release_asset(&releases, 21, CpuArch::X86)
            .ok_or("expected JRE 21 x86")?;
        assert_eq!(
            jre21_x86.url,
            "https://example.invalid/jre21-android-x86.tar.xz"
        );

        let jre21_x86_64 = select_android_openjdk_release_asset(&releases, 21, CpuArch::X86_64)
            .ok_or("expected JRE 21 x86_64")?;
        assert_eq!(
            jre21_x86_64.url,
            "https://example.invalid/jre21-android-x86_64.tar.xz"
        );

        let jre25_arm64 = select_android_openjdk_release_asset(&releases, 25, CpuArch::Aarch64)
            .ok_or("expected JRE 25 arm64")?;
        assert_eq!(
            jre25_arm64.url,
            "https://example.invalid/jre25-android-arm64.tar.xz"
        );
        Ok(())
    }

    #[test]
    fn rejects_ios_builds_and_x86_64_when_requesting_x86() {
        let releases = vec![
            GitHubRelease {
                tag_name: "jre8-99f3f8b".to_owned(),
                assets: vec![asset(
                    "jre8-halfjit-aarch64-ios.tar.xz",
                    "https://example.invalid/jre8-ios.tar.xz",
                    44_000_000,
                )],
            },
            GitHubRelease {
                tag_name: "jre17-ec28559".to_owned(),
                assets: vec![asset(
                    "jre17-x86_64-20210825-release.tar.xz",
                    "https://example.invalid/jre17-x86_64.tar.xz",
                    39_000_000,
                )],
            },
        ];

        assert!(select_android_openjdk_release_asset(&releases, 8, CpuArch::Aarch64).is_none());
        assert!(select_android_openjdk_release_asset(&releases, 17, CpuArch::X86).is_none());
    }

    #[test]
    fn direct_fallback_generates_expected_urls_and_rejects_unsupported_pairs()
    -> Result<(), Box<dyn std::error::Error>> {
        let j21 = direct_android_openjdk_fallback(21, CpuArch::Aarch64)
            .ok_or("expected direct fallback for JRE 21 arm64")?;
        assert_eq!(
            j21.url,
            "https://github.com/AngelAuraMC/angelauramc-openjdk-build/releases/download/download_jre21/jre21-android-arm64.tar.xz"
        );
        assert_eq!(
            j21.fallback_urls,
            vec![
                "https://github.com/AngelAuraMC/angelauramc-openjdk-build/releases/download/download/jre21-android-arm64.tar.xz"
                    .to_owned()
            ]
        );
        assert!(direct_android_openjdk_fallback(25, CpuArch::X86).is_none());
        assert!(direct_android_openjdk_fallback(11, CpuArch::Aarch64).is_none());
        Ok(())
    }
}
