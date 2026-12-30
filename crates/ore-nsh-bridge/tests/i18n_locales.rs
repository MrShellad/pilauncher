//! Automated validation gate for `ui/locales/zh-CN.json` and `ui/locales/en.json`.
//!
//! Ensures every translation key, non-empty string value, and `%{param}`
//! interpolation placeholder stays 100% synchronized between Chinese and English.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

fn locales_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("ui")
        .join("locales")
}

fn flatten_locale_json(
    value: &Value,
    prefix: &str,
    out: &mut BTreeMap<String, String>,
    errors: &mut Vec<String>,
) {
    match value {
        Value::Object(map) => {
            if map.is_empty() {
                errors.push(format!("empty object at key `{prefix}`"));
                return;
            }
            for (k, v) in map {
                let next = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten_locale_json(v, &next, out, errors);
            }
        }
        Value::String(s) => {
            if s.trim().is_empty() {
                errors.push(format!("empty string value at key `{prefix}`"));
            }
            out.insert(prefix.to_owned(), s.clone());
        }
        other => {
            errors.push(format!(
                "unsupported non-string leaf at key `{prefix}`: {other}"
            ));
        }
    }
}

fn extract_placeholders(template: &str) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    let bytes = template.as_bytes();
    let mut i = 0;
    while i + 2 < bytes.len() {
        if bytes[i] == b'%'
            && bytes[i + 1] == b'{'
            && let Some(rel_end) = template[i + 2..].find('}')
        {
            let name = &template[i + 2..i + 2 + rel_end];
            if !name.is_empty() {
                set.insert(name.to_owned());
            }
            i = i + 2 + rel_end + 1;
            continue;
        }
        i += 1;
    }
    set
}

fn load_flattened_locale(file_name: &str) -> Result<BTreeMap<String, String>, String> {
    let path = locales_dir().join(file_name);
    let raw =
        fs::read_to_string(&path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    let parsed: Value = serde_json::from_str(&raw)
        .map_err(|e| format!("invalid JSON in {}: {e}", path.display()))?;
    let mut entries = BTreeMap::new();
    let mut errors = Vec::new();
    flatten_locale_json(&parsed, "", &mut entries, &mut errors);
    if !errors.is_empty() {
        return Err(format!(
            "structural errors in {}:\n- {}",
            path.display(),
            errors.join("\n- ")
        ));
    }
    Ok(entries)
}

#[test]
fn zh_cn_and_en_locales_have_identical_keys_and_placeholders() -> Result<(), String> {
    let zh = load_flattened_locale("zh-CN.json")?;
    let en = load_flattened_locale("en.json")?;

    assert!(!zh.is_empty(), "zh-CN.json must not be empty");
    assert!(!en.is_empty(), "en.json must not be empty");

    let zh_keys: BTreeSet<&String> = zh.keys().collect();
    let en_keys: BTreeSet<&String> = en.keys().collect();

    let missing_in_en: Vec<&String> = zh_keys.difference(&en_keys).copied().collect();
    let missing_in_zh: Vec<&String> = en_keys.difference(&zh_keys).copied().collect();

    assert!(
        missing_in_en.is_empty(),
        "keys present in zh-CN.json but missing in en.json:\n- {}",
        missing_in_en
            .iter()
            .map(|k| k.as_str())
            .collect::<Vec<_>>()
            .join("\n- ")
    );
    assert!(
        missing_in_zh.is_empty(),
        "keys present in en.json but missing in zh-CN.json:\n- {}",
        missing_in_zh
            .iter()
            .map(|k| k.as_str())
            .collect::<Vec<_>>()
            .join("\n- ")
    );

    let mut placeholder_mismatches = Vec::new();
    for (key, zh_val) in &zh {
        let en_val = &en[key];
        let zh_ph = extract_placeholders(zh_val);
        let en_ph = extract_placeholders(en_val);
        if zh_ph != en_ph {
            placeholder_mismatches.push(format!("{key}: zh-CN has {zh_ph:?}, en has {en_ph:?}"));
        }
    }

    assert!(
        placeholder_mismatches.is_empty(),
        "placeholder mismatches between zh-CN.json and en.json:\n- {}",
        placeholder_mismatches.join("\n- ")
    );
    Ok(())
}
