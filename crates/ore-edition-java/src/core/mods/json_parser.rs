//! Pure JSON descriptor parsers (`fabric.mod.json`, `quilt.mod.json`) for Java mods.

use ore_domain::ModMetadataKind;
use serde_json::Value;

use super::{ParsedModDescriptor, push_unique_dep};

/// Pure parser for `fabric.mod.json`.
pub fn parse_fabric_mod_json(raw: &str) -> Option<ParsedModDescriptor> {
    let json: Value = serde_json::from_str(raw).ok()?;
    let mod_id = json.get("id")?.as_str()?.trim().to_owned();
    if mod_id.is_empty() {
        return None;
    }
    let name = json
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&mod_id)
        .to_owned();
    let version = json
        .get("version")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("unknown")
        .to_owned();
    let description = json
        .get("description")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    let mut authors = Vec::new();
    if let Some(arr) = json.get("authors").and_then(Value::as_array) {
        for entry in arr {
            let author_name = entry
                .as_str()
                .or_else(|| entry.get("name").and_then(Value::as_str))
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if let Some(a) = author_name {
                authors.push(a.to_owned());
            }
        }
    }

    let mut required_deps = Vec::new();
    if let Some(obj) = json.get("depends").and_then(Value::as_object) {
        for dep_id in obj.keys() {
            if !dep_id.eq_ignore_ascii_case(&mod_id) {
                push_unique_dep(&mut required_deps, dep_id);
            }
        }
    }

    Some(ParsedModDescriptor {
        mod_id,
        name,
        version,
        description,
        authors,
        required_deps,
        icon_entry: extract_json_icon(json.get("icon")),
        kind: ModMetadataKind::Fabric,
    })
}

/// Pure parser for `quilt.mod.json`.
pub fn parse_quilt_mod_json(raw: &str) -> Option<ParsedModDescriptor> {
    let json: Value = serde_json::from_str(raw).ok()?;
    let loader = json.get("quilt_loader")?;
    let mod_id = loader.get("id")?.as_str()?.trim().to_owned();
    if mod_id.is_empty() {
        return None;
    }
    let meta = loader.get("metadata");
    let name = meta
        .and_then(|m| m.get("name"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&mod_id)
        .to_owned();
    let version = loader
        .get("version")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("unknown")
        .to_owned();
    let description = meta
        .and_then(|m| m.get("description"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    let mut authors = Vec::new();
    if let Some(contributors) = meta
        .and_then(|m| m.get("contributors"))
        .and_then(Value::as_object)
    {
        for contributor in contributors.keys() {
            let trimmed = contributor.trim();
            if !trimmed.is_empty() {
                authors.push(trimmed.to_owned());
            }
        }
    }

    let mut required_deps = Vec::new();
    if let Some(arr) = loader.get("depends").and_then(Value::as_array) {
        for dep in arr {
            if dep
                .get("optional")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                continue;
            }
            let dep_id = dep
                .as_str()
                .or_else(|| dep.get("id").and_then(Value::as_str));
            if let Some(id) = dep_id
                && !id.eq_ignore_ascii_case(&mod_id)
            {
                push_unique_dep(&mut required_deps, id);
            }
        }
    }

    Some(ParsedModDescriptor {
        mod_id,
        name,
        version,
        description,
        authors,
        required_deps,
        icon_entry: extract_json_icon(meta.and_then(|m| m.get("icon"))),
        kind: ModMetadataKind::Quilt,
    })
}

fn extract_json_icon(value: Option<&Value>) -> Option<String> {
    let val = value?;
    if let Some(s) = val.as_str() {
        let trimmed = s.trim().trim_start_matches('/');
        return (!trimmed.is_empty()).then(|| trimmed.to_owned());
    }
    let map = val.as_object()?;
    map.iter()
        .filter_map(|(size_key, path_val)| {
            let sz = size_key.parse::<u32>().unwrap_or(0);
            let p = path_val.as_str()?.trim().trim_start_matches('/');
            (!p.is_empty()).then(|| (sz, p.to_owned()))
        })
        .max_by_key(|(sz, _)| *sz)
        .map(|(_, p)| p)
}
