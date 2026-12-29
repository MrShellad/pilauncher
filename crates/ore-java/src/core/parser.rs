//! Pure parsers for Java version strings, `<java_home>/release` files, and
//! `java -XshowSettings:properties -version` stderr output.

use ore_domain::CpuArch;

/// Parsed metadata extracted from a Java runtime probe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedJavaInfo {
    /// Parsed major Java version (e.g., `8`, `17`, `21`, `25`).
    pub major_version: u32,
    /// Full human-readable version string (e.g., `"21.0.5+11-LTS"` or `"1.8.0_432"`).
    pub full_version: String,
    /// Detected distribution vendor (e.g., `"Eclipse Adoptium"`).
    pub vendor: String,
    /// Normalized CPU architecture.
    pub arch: CpuArch,
}

/// Extracts the major Java version number from standard OpenJDK / Oracle version strings.
///
/// Examples:
/// - `"1.8.0_432"` -> `Some(8)`
/// - `"17.0.13+11-LTS"` -> `Some(17)`
/// - `"21.0.5"` -> `Some(21)`
/// - `"25-ea"` -> `Some(25)`
pub fn extract_major_version(raw: &str) -> Option<u32> {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.is_empty() {
        return None;
    }

    let mut parts = trimmed.split('.');
    let first = parts.next()?;
    let first_num = leading_digits(first)?.parse::<u32>().ok()?;
    if first_num == 1 {
        let second = parts.next()?;
        return leading_digits(second)?.parse::<u32>().ok();
    }
    Some(first_num)
}

/// Parses a UI label or numeric string (e.g. `"Java 21 (LTS)"` or `"17"`) into a major version.
pub fn parse_java_major_label(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    if let Ok(direct) = trimmed.parse::<u32>() {
        return (direct > 0).then_some(direct);
    }
    for token in trimmed.split(|c: char| !c.is_ascii_digit()) {
        if let Ok(num) = token.parse::<u32>()
            && num > 0
        {
            return Some(num);
        }
    }
    None
}

/// Normalizes JVM `os.arch` or `<java_home>/release` `OS_ARCH` strings into [`CpuArch`].
pub fn parse_cpu_arch(raw: &str) -> Option<CpuArch> {
    match raw.trim().trim_matches('"').to_ascii_lowercase().as_str() {
        "amd64" | "x86_64" | "x64" => Some(CpuArch::X86_64),
        "aarch64" | "arm64" => Some(CpuArch::Aarch64),
        "x86" | "i386" | "i486" | "i586" | "i686" => Some(CpuArch::X86),
        "arm" | "arm32" | "armv7" | "armv7l" => Some(CpuArch::Arm),
        _ => None,
    }
}

/// Parses key-value metadata from a JDK/JRE `<java_home>/release` file.
pub fn parse_release_file(content: &str) -> Option<ParsedJavaInfo> {
    let mut java_version: Option<String> = None;
    let mut full_version: Option<String> = None;
    let mut implementor: Option<String> = None;
    let mut os_arch: Option<CpuArch> = None;

    for line in content.lines() {
        let trimmed = line.trim();
        let Some((key, val)) = trimmed.split_once('=') else {
            continue;
        };
        let clean = val.trim().trim_matches('"').to_owned();
        if clean.is_empty() {
            continue;
        }
        match key.trim() {
            "JAVA_VERSION" => java_version = Some(clean),
            "JAVA_RUNTIME_VERSION" => full_version = Some(clean),
            "IMPLEMENTOR" => implementor = Some(clean),
            "OS_ARCH" => os_arch = parse_cpu_arch(&clean),
            _ => {}
        }
    }

    let version_str = full_version.or(java_version)?;
    let major_version = extract_major_version(&version_str)?;
    Some(ParsedJavaInfo {
        major_version,
        full_version: version_str,
        vendor: implementor.unwrap_or_else(|| "Unknown".to_owned()),
        arch: os_arch.unwrap_or_else(CpuArch::current),
    })
}

/// Parses output produced by `java -XshowSettings:properties -version` (usually written to stderr).
pub fn parse_java_properties_output(output: &str) -> Option<ParsedJavaInfo> {
    let mut java_version: Option<String> = None;
    let mut runtime_version: Option<String> = None;
    let mut vendor: Option<String> = None;
    let mut arch: Option<CpuArch> = None;

    for line in output.lines() {
        let trimmed = line.trim();
        let Some((key, val)) = trimmed.split_once('=') else {
            continue;
        };
        let k = key.trim();
        let v = val.trim();
        if v.is_empty() {
            continue;
        }
        match k {
            "java.version" => java_version = Some(v.to_owned()),
            "java.runtime.version" => runtime_version = Some(v.to_owned()),
            "java.vendor" => vendor = Some(v.to_owned()),
            "os.arch" => arch = parse_cpu_arch(v),
            _ => {}
        }
    }

    if let Some(version_str) = runtime_version.or(java_version)
        && let Some(major_version) = extract_major_version(&version_str)
    {
        return Some(ParsedJavaInfo {
            major_version,
            full_version: version_str,
            vendor: vendor.unwrap_or_else(|| infer_vendor_from_banner(output)),
            arch: arch.unwrap_or_else(CpuArch::current),
        });
    }

    parse_java_version_banner(output)
}

/// Fallback parser for standard `java -version` stderr banners.
pub fn parse_java_version_banner(output: &str) -> Option<ParsedJavaInfo> {
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(start) = trimmed.find('"')
            && let Some(rest) = trimmed.get(start + 1..)
            && let Some(end) = rest.find('"')
            && let Some(version_token) = rest.get(..end)
            && let Some(major_version) = extract_major_version(version_token)
        {
            let arch = if output.to_ascii_lowercase().contains("aarch64")
                || output.to_ascii_lowercase().contains("arm64")
            {
                CpuArch::Aarch64
            } else if output.contains("64-Bit") {
                CpuArch::X86_64
            } else {
                CpuArch::current()
            };
            return Some(ParsedJavaInfo {
                major_version,
                full_version: version_token.to_owned(),
                vendor: infer_vendor_from_banner(output),
                arch,
            });
        }
    }
    None
}

fn leading_digits(input: &str) -> Option<&str> {
    let end = input.bytes().take_while(u8::is_ascii_digit).count();
    (end > 0).then(|| &input[..end])
}

fn infer_vendor_from_banner(output: &str) -> String {
    let lower = output.to_ascii_lowercase();
    if lower.contains("temurin") || lower.contains("adoptium") {
        "Eclipse Adoptium".to_owned()
    } else if lower.contains("zulu") {
        "Azul Systems".to_owned()
    } else if lower.contains("microsoft") {
        "Microsoft".to_owned()
    } else if lower.contains("corretto") {
        "Amazon Corretto".to_owned()
    } else if lower.contains("graalvm") {
        "GraalVM".to_owned()
    } else if lower.contains("openjdk") {
        "OpenJDK".to_owned()
    } else {
        "Java Runtime".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_major_versions_across_legacy_and_modern_formats() {
        let cases = [
            ("1.8.0_432", Some(8)),
            ("1.8.0_432-b06", Some(8)),
            ("11.0.25+9-LTS", Some(11)),
            ("17.0.13+11-LTS", Some(17)),
            ("21.0.5", Some(21)),
            ("25-ea+30", Some(25)),
            ("invalid", None),
            ("", None),
        ];
        for (input, expected) in cases {
            assert_eq!(extract_major_version(input), expected, "input={input}");
        }
    }

    #[test]
    fn parses_ui_major_labels() {
        assert_eq!(parse_java_major_label("Java 21 (LTS)"), Some(21));
        assert_eq!(parse_java_major_label("Java 8 (LTS)"), Some(8));
        assert_eq!(parse_java_major_label("25"), Some(25));
        assert_eq!(parse_java_major_label("none"), None);
    }

    #[test]
    fn parses_xshow_settings_properties_output() -> Result<(), Box<dyn std::error::Error>> {
        let sample = r#"
Property settings:
    java.runtime.version = 21.0.5+11-LTS
    java.vendor = Eclipse Adoptium
    java.version = 21.0.5
    os.arch = amd64

openjdk version "21.0.5" 2024-10-15 LTS
OpenJDK Runtime Environment Temurin-21.0.5+11 (build 21.0.5+11-LTS)
"#;
        let parsed =
            parse_java_properties_output(sample).ok_or("failed to parse properties output")?;
        assert_eq!(parsed.major_version, 21);
        assert_eq!(parsed.full_version, "21.0.5+11-LTS");
        assert_eq!(parsed.vendor, "Eclipse Adoptium");
        assert_eq!(parsed.arch, CpuArch::X86_64);
        Ok(())
    }

    #[test]
    fn parses_release_file_metadata() -> Result<(), Box<dyn std::error::Error>> {
        let release = r#"
IMPLEMENTOR="Azul Systems, Inc."
JAVA_RUNTIME_VERSION="17.0.13+11-LTS"
JAVA_VERSION="17.0.13"
OS_ARCH="aarch64"
"#;
        let parsed = parse_release_file(release).ok_or("failed to parse release file")?;
        assert_eq!(parsed.major_version, 17);
        assert_eq!(parsed.full_version, "17.0.13+11-LTS");
        assert_eq!(parsed.vendor, "Azul Systems, Inc.");
        assert_eq!(parsed.arch, CpuArch::Aarch64);
        Ok(())
    }

    #[test]
    fn falls_back_to_version_banner() -> Result<(), Box<dyn std::error::Error>> {
        let banner = r#"
openjdk version "1.8.0_432"
OpenJDK Runtime Environment (Temurin)(build 1.8.0_432-b06)
OpenJDK 64-Bit Server VM (Temurin)(build 25.432-b06, mixed mode)
"#;
        let parsed = parse_java_version_banner(banner).ok_or("failed to parse version banner")?;
        assert_eq!(parsed.major_version, 8);
        assert_eq!(parsed.full_version, "1.8.0_432");
        assert_eq!(parsed.vendor, "Eclipse Adoptium");
        assert_eq!(parsed.arch, CpuArch::X86_64);
        Ok(())
    }
}
