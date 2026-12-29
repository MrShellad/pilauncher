//! Pure Mojang platform rule evaluation for libraries, natives, and launch arguments.
//!
//! # Attribution & License
//! OS/architecture rule evaluation semantics (including ignoring undefined `os.version`
//! regexes and handling macOS/Linux ARM64 mappings) are informed by Modrinth App
//! (`packages/app-lib/src/util/platform.rs`, https://github.com/modrinth/code),
//! licensed under GNU GPL v3.0-only (Copyright © Rinth, Inc. and contributors).
//!
//! # Modifications for OreLauncher
//! - Implemented as zero-IO pure functions over `TargetPlatform` and `ore_domain::CpuArch`.
//! - Added explicit Android target handling for cross-platform compilation and testing.

use std::collections::BTreeMap;

use ore_domain::CpuArch;
use serde::{Deserialize, Serialize};

/// Canonical operating system family in Mojang version manifests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetOs {
    /// Microsoft Windows.
    Windows,
    /// Apple macOS (`osx` in Mojang JSON).
    MacOs,
    /// Desktop Linux / SteamOS.
    Linux,
    /// Android mobile / handheld OS (treated as Linux-like for pure Java libraries unless disallowed).
    Android,
}

impl TargetOs {
    /// Detects the compile-time target OS.
    pub const fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "android") {
            Self::Android
        } else {
            Self::Linux
        }
    }

    /// Returns the Mojang `natives` key for this OS (`"windows"`, `"osx"`, `"linux"`).
    pub const fn mojang_name(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::MacOs => "osx",
            Self::Linux | Self::Android => "linux",
        }
    }
}

/// Complete target host platform descriptor passed to pure rule evaluators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TargetPlatform {
    /// Target OS family.
    pub os: TargetOs,
    /// Target CPU architecture.
    pub arch: CpuArch,
}

impl TargetPlatform {
    /// Detects the active host platform.
    pub fn current() -> Self {
        Self {
            os: TargetOs::current(),
            arch: CpuArch::current(),
        }
    }

    /// Returns Mojang's `${arch}` placeholder (`"64"` or `"32"`).
    pub const fn arch_bits(self) -> &'static str {
        match self.arch {
            CpuArch::X86_64 | CpuArch::Aarch64 => "64",
            CpuArch::X86 | CpuArch::Arm => "32",
        }
    }
}

/// Mojang rule action (`"allow"` or `"disallow"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleAction {
    /// Allow this item when conditions match.
    Allow,
    /// Disallow this item when conditions match.
    Disallow,
}

/// Mojang `rules[].os` predicate.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MojangOsRule {
    /// OS name (`"windows"`, `"osx"`, `"linux"`, or extended `"osx-arm64"` / `"windows-arm64"`).
    #[serde(default)]
    pub name: Option<String>,
    /// CPU arch hint (`"x86"`, `"arm64"`, `"aarch64"`, `"x86_64"`).
    #[serde(default)]
    pub arch: Option<String>,
    /// Legacy OS version regex (intentionally ignored, matching Modrinth/PrismLauncher).
    #[serde(default)]
    pub version: Option<String>,
}

/// Single Mojang manifest rule entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MojangRule {
    /// Rule outcome when matched.
    pub action: RuleAction,
    /// Optional OS/arch predicate.
    #[serde(default)]
    pub os: Option<MojangOsRule>,
    /// Optional launch feature flags (e.g., `is_demo_user`, `has_custom_resolution`).
    #[serde(default)]
    pub features: Option<BTreeMap<String, bool>>,
}

/// Pure Mojang rule evaluator:
/// - Empty rule list => `true` (allowed).
/// - Non-empty list => defaults to `false`; every matching rule overwrites the decision in order.
/// - Feature-gated rules evaluate to `false` when `enabled_features` does not satisfy all flags.
pub fn evaluate_rules(
    rules: &[MojangRule],
    platform: &TargetPlatform,
    enabled_features: &BTreeMap<String, bool>,
) -> bool {
    if rules.is_empty() {
        return true;
    }

    let mut allowed = false;
    for rule in rules {
        if rule_matches(rule, platform, enabled_features) {
            allowed = rule.action == RuleAction::Allow;
        }
    }
    allowed
}

fn rule_matches(
    rule: &MojangRule,
    platform: &TargetPlatform,
    enabled_features: &BTreeMap<String, bool>,
) -> bool {
    if let Some(ref req_features) = rule.features {
        for (key, expected) in req_features {
            let actual = enabled_features.get(key).copied().unwrap_or(false);
            if actual != *expected {
                return false;
            }
        }
    }

    if let Some(ref os_rule) = rule.os {
        if let Some(ref name) = os_rule.name
            && !os_name_matches(name, platform)
        {
            return false;
        }
        if let Some(ref arch) = os_rule.arch
            && !os_arch_matches(arch, platform.arch)
        {
            return false;
        }
    }

    true
}

fn os_name_matches(name: &str, platform: &TargetPlatform) -> bool {
    match name.trim().to_ascii_lowercase().as_str() {
        "windows" => platform.os == TargetOs::Windows,
        "windows-arm64" => platform.os == TargetOs::Windows && platform.arch == CpuArch::Aarch64,
        "osx" | "macos" => platform.os == TargetOs::MacOs,
        "osx-arm64" | "macos-arm64" => {
            platform.os == TargetOs::MacOs && platform.arch == CpuArch::Aarch64
        }
        "linux" => matches!(platform.os, TargetOs::Linux | TargetOs::Android),
        "linux-arm64" => {
            matches!(platform.os, TargetOs::Linux | TargetOs::Android)
                && platform.arch == CpuArch::Aarch64
        }
        "linux-arm32" => {
            matches!(platform.os, TargetOs::Linux | TargetOs::Android)
                && platform.arch == CpuArch::Arm
        }
        _ => false,
    }
}

fn os_arch_matches(arch: &str, host: CpuArch) -> bool {
    match arch.trim().to_ascii_lowercase().as_str() {
        "x86" | "i386" | "i686" => host == CpuArch::X86,
        "x86_64" | "amd64" | "x64" => host == CpuArch::X86_64,
        "arm64" | "aarch64" => host == CpuArch::Aarch64,
        "arm" | "arm32" => host == CpuArch::Arm,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_allow_and_disallow_os_rules_accurately() {
        let win64 = TargetPlatform {
            os: TargetOs::Windows,
            arch: CpuArch::X86_64,
        };
        let mac_arm = TargetPlatform {
            os: TargetOs::MacOs,
            arch: CpuArch::Aarch64,
        };
        let linux64 = TargetPlatform {
            os: TargetOs::Linux,
            arch: CpuArch::X86_64,
        };
        let empty = BTreeMap::new();

        // Allow everything except macOS.
        let non_mac_rules = vec![
            MojangRule {
                action: RuleAction::Allow,
                os: None,
                features: None,
            },
            MojangRule {
                action: RuleAction::Disallow,
                os: Some(MojangOsRule {
                    name: Some("osx".to_owned()),
                    ..MojangOsRule::default()
                }),
                features: None,
            },
        ];
        assert!(evaluate_rules(&non_mac_rules, &win64, &empty));
        assert!(evaluate_rules(&non_mac_rules, &linux64, &empty));
        assert!(!evaluate_rules(&non_mac_rules, &mac_arm, &empty));

        // macOS ARM64 only rule.
        let mac_arm_only = vec![MojangRule {
            action: RuleAction::Allow,
            os: Some(MojangOsRule {
                name: Some("osx".to_owned()),
                arch: Some("arm64".to_owned()),
                version: None,
            }),
            features: None,
        }];
        assert!(evaluate_rules(&mac_arm_only, &mac_arm, &empty));
        assert!(!evaluate_rules(&mac_arm_only, &win64, &empty));

        // Feature-gated rule skipped when feature not enabled.
        let mut req_feat = BTreeMap::new();
        req_feat.insert("is_demo_user".to_owned(), true);
        let demo_rule = vec![MojangRule {
            action: RuleAction::Allow,
            os: None,
            features: Some(req_feat),
        }];
        assert!(!evaluate_rules(&demo_rule, &win64, &empty));
    }
}
