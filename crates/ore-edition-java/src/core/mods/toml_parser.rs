//! Pure TOML (`mods.toml` / `neoforge.mods.toml`) and `MANIFEST.MF` parsers for Java mods.

use ore_domain::ModMetadataKind;

use super::{ParsedModDescriptor, push_unique_dep};

#[derive(Clone, Copy, PartialEq, Eq)]
enum TomlSection {
    Root,
    Mod,
    Dependency,
    Other,
}

#[derive(Default)]
struct ForgeTomlAcc {
    mod_seen: bool,
    mod_id: String,
    display_name: String,
    version: String,
    authors: Vec<String>,
    description_lines: Vec<String>,
    icon_file: Option<String>,
    logo_file: Option<String>,
    required_deps: Vec<String>,
    dep_id: String,
    dep_required: bool,
    in_multiline_desc: bool,
    multiline_delim: &'static str,
}

impl ForgeTomlAcc {
    fn flush_dep(&mut self) {
        if self.dep_required
            && !self.dep_id.is_empty()
            && !self.dep_id.eq_ignore_ascii_case(&self.mod_id)
        {
            push_unique_dep(&mut self.required_deps, &self.dep_id);
        }
        self.dep_id.clear();
        self.dep_required = false;
    }

    fn feed_multiline_desc(&mut self, raw_line: &str) {
        if let Some((before, _)) = raw_line.split_once(self.multiline_delim) {
            let trimmed = before.trim();
            if !trimmed.is_empty() {
                self.description_lines.push(trimmed.to_owned());
            }
            self.in_multiline_desc = false;
        } else {
            let trimmed = raw_line.trim();
            if !trimmed.is_empty() {
                self.description_lines.push(trimmed.to_owned());
            }
        }
    }

    fn apply_mod_field(&mut self, key: &str, val: &str) {
        match key {
            "modId" => self.mod_id = unquote_toml_string(val),
            "displayName" => self.display_name = unquote_toml_string(val),
            "version" => self.version = unquote_toml_string(val),
            "authors" => {
                for part in unquote_toml_string(val).split(',') {
                    let a = part.trim();
                    if !a.is_empty() {
                        self.authors.push(a.to_owned());
                    }
                }
            }
            "iconFile" => {
                let p = unquote_toml_string(val).trim_start_matches('/').to_owned();
                if !p.is_empty() {
                    self.icon_file = Some(p);
                }
            }
            "logoFile" => {
                let p = unquote_toml_string(val).trim_start_matches('/').to_owned();
                if !p.is_empty() {
                    self.logo_file = Some(p);
                }
            }
            "description" => self.apply_description_value(val),
            _ => {}
        }
    }

    fn apply_description_value(&mut self, val: &str) {
        let Some(rest) = val
            .strip_prefix("'''")
            .or_else(|| val.strip_prefix("\"\"\""))
        else {
            let t = unquote_toml_string(val);
            if !t.is_empty() {
                self.description_lines.push(t);
            }
            return;
        };
        self.multiline_delim = if val.starts_with("'''") {
            "'''"
        } else {
            "\"\"\""
        };
        if let Some((single, _)) = rest.split_once(self.multiline_delim) {
            let t = single.trim();
            if !t.is_empty() {
                self.description_lines.push(t.to_owned());
            }
        } else {
            let t = rest.trim();
            if !t.is_empty() {
                self.description_lines.push(t.to_owned());
            }
            self.in_multiline_desc = true;
        }
    }
}

/// Pure parser for `META-INF/neoforge.mods.toml` and `META-INF/mods.toml`.
pub fn parse_forge_mods_toml(raw: &str, is_neoforge: bool) -> Option<ParsedModDescriptor> {
    let mut section = TomlSection::Root;
    let mut acc = ForgeTomlAcc::default();

    for raw_line in raw.lines() {
        if acc.in_multiline_desc {
            acc.feed_multiline_desc(raw_line);
            continue;
        }
        let line = strip_toml_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("[[") && line.ends_with("]]") {
            if section == TomlSection::Dependency {
                acc.flush_dep();
            }
            let header = line.trim_matches(|c| c == '[' || c == ']').trim();
            section = if header == "mods" {
                if !acc.mod_seen {
                    acc.mod_seen = true;
                    TomlSection::Mod
                } else {
                    TomlSection::Other
                }
            } else if header.starts_with("dependencies.") {
                TomlSection::Dependency
            } else {
                TomlSection::Other
            };
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            if section == TomlSection::Dependency {
                acc.flush_dep();
            }
            section = TomlSection::Other;
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match section {
            TomlSection::Mod => acc.apply_mod_field(key, val),
            TomlSection::Dependency => match key {
                "modId" => acc.dep_id = unquote_toml_string(val),
                "mandatory" => acc.dep_required = val.eq_ignore_ascii_case("true"),
                "type" => {
                    acc.dep_required = unquote_toml_string(val).eq_ignore_ascii_case("required")
                }
                _ => {}
            },
            TomlSection::Root | TomlSection::Other => {}
        }
    }
    if section == TomlSection::Dependency {
        acc.flush_dep();
    }
    if acc.mod_id.is_empty() {
        return None;
    }

    Some(ParsedModDescriptor {
        name: if acc.display_name.is_empty() {
            acc.mod_id.clone()
        } else {
            acc.display_name
        },
        mod_id: acc.mod_id,
        version: if acc.version.is_empty() {
            "unknown".to_owned()
        } else {
            acc.version
        },
        description: (!acc.description_lines.is_empty()).then(|| acc.description_lines.join(" ")),
        authors: acc.authors,
        required_deps: acc.required_deps,
        icon_entry: acc.icon_file.or(acc.logo_file),
        kind: if is_neoforge {
            ModMetadataKind::NeoForge
        } else {
            ModMetadataKind::Forge
        },
    })
}

fn strip_toml_comment(line: &str) -> &str {
    let mut in_double = false;
    let mut in_single = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_double => escaped = true,
            '"' if !in_single => in_double = !in_double,
            '\'' if !in_double => in_single = !in_single,
            '#' if !in_double && !in_single => return &line[..idx],
            _ => {}
        }
    }
    line
}

fn unquote_toml_string(val: &str) -> String {
    let trimmed = val.trim();
    if let Some(inner) = trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return inner
            .replace("\\\"", "\"")
            .replace("\\\\", "\\")
            .trim()
            .to_owned();
    }
    if let Some(inner) = trimmed
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
    {
        return inner.trim().to_owned();
    }
    trimmed.to_owned()
}

/// Extracts `Implementation-Version` from a `META-INF/MANIFEST.MF` file.
pub fn parse_manifest_impl_version(manifest: &str) -> Option<String> {
    for line in manifest.lines() {
        if let Some((key, value)) = line.split_once(':')
            && key.trim().eq_ignore_ascii_case("Implementation-Version")
        {
            let v = value.trim();
            if !v.is_empty() {
                return Some(v.to_owned());
            }
        }
    }
    None
}
