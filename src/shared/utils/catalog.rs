use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::Value;

const KO_JSON: &str = include_str!("../../../strings/ko.json");
const EN_JSON: &str = include_str!("../../../strings/en.json");

fn table(language: &str) -> &'static HashMap<String, String> {
    static KO: OnceLock<HashMap<String, String>> = OnceLock::new();
    static EN: OnceLock<HashMap<String, String>> = OnceLock::new();
    fn parse(raw: &str) -> HashMap<String, String> {
        serde_json::from_str::<Value>(raw)
            .ok()
            .and_then(|value| value.as_object().cloned())
            .map(|object| {
                object
                    .into_iter()
                    .filter_map(|(key, value)| value.as_str().map(|text| (key, text.to_string())))
                    .collect()
            })
            .unwrap_or_default()
    }
    let english = language.get(..2).is_some_and(|prefix| prefix.eq_ignore_ascii_case("en"));
    if english {
        EN.get_or_init(|| parse(EN_JSON))
    } else {
        KO.get_or_init(|| parse(KO_JSON))
    }
}

fn render(primary: &HashMap<String, String>, fallback: &HashMap<String, String>, key: &str, values: &[(&str, &str)]) -> String {
    let Some(template) = primary.get(key).or_else(|| fallback.get(key)) else {
        return key.to_string();
    };
    let mut out = String::with_capacity(template.len());
    let mut rest = template.as_str();
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('}') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let name = &rest[start + 1..start + end];
        match values.iter().find(|(candidate, _)| *candidate == name) {
            Some((_, value)) => out.push_str(value),
            None => out.push_str(&rest[start..start + end + 1]),
        }
        rest = &rest[start + end + 1..];
    }
    out.push_str(rest);
    out
}

/// The app's catalog text for `key` in `language` ("en" or "ko", anything else reads Korean),
/// with `{name}` placeholders filled from `values`. A key missing from English falls back to Korean.
pub fn catalog_text(language: &str, key: &str, values: &[(&str, &str)]) -> String {
    let primary = table(language);
    let fallback = table("ko");
    render(primary, fallback, key, values)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(entries: &[(&str, &str)]) -> HashMap<String, String> {
        entries.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect()
    }

    #[test]
    fn reads_each_language_and_fills_named_values() {
        assert_eq!(catalog_text("ko", "common.retry", &[]), "다시 시도");
        assert_eq!(catalog_text("en", "common.retry", &[]), "Try again");
        assert_eq!(
            catalog_text("en", "settings.notifications.registerError", &[("error", "boom")]),
            "Device registration failed: boom"
        );
        assert_eq!(
            catalog_text("ko", "settings.notifications.registerError", &[("error", "boom")]),
            "기기 등록 실패: boom"
        );
    }

    #[test]
    fn a_key_missing_from_english_falls_back_to_korean() {
        let en = map(&[("only.english", "Hello")]);
        let ko = map(&[("only.korean", "안녕"), ("only.english", "영어")]);
        assert_eq!(render(&en, &ko, "only.korean", &[]), "안녕");
        assert_eq!(render(&en, &ko, "only.english", &[]), "Hello");
        assert_eq!(render(&en, &ko, "missing.key", &[]), "missing.key");
    }

    #[test]
    fn every_key_literal_rust_passes_to_the_catalog_exists_in_both_tables() {
        let ko = table("ko");
        let en = table("en");
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
        let mut keys = Vec::new();
        for entry in walk(&std::path::Path::new(root).join("src")) {
            let Ok(source) = std::fs::read_to_string(&entry) else { continue };
            for call in ["catalog_text(", "app_text("] {
                let mut rest = source.as_str();
                while let Some(at) = rest.find(call) {
                    rest = &rest[at + call.len()..];
                    let end = rest.find(')').unwrap_or(rest.len());
                    for literal in string_literals(&rest[..end]) {
                        if is_key(&literal) {
                            keys.push(literal);
                        }
                    }
                }
            }
        }
        keys.sort();
        keys.dedup();
        let missing: Vec<&str> = keys
            .iter()
            .map(String::as_str)
            .filter(|key| !ko.contains_key(*key) || !en.contains_key(*key))
            .collect();
        assert!(missing.is_empty(), "catalog keys missing from a table: {missing:?}");
    }

    fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
        let mut files = Vec::new();
        let Ok(entries) = std::fs::read_dir(dir) else { return files };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                files.extend(walk(&path));
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                files.push(path);
            }
        }
        files
    }

    fn string_literals(text: &str) -> Vec<String> {
        let mut literals = Vec::new();
        let bytes = text.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] != b'"' {
                i += 1;
                continue;
            }
            i += 1;
            let mut value = String::new();
            while i < bytes.len() && bytes[i] != b'"' {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 1;
                    match bytes[i] {
                        b'n' => value.push('\n'),
                        b't' => value.push('\t'),
                        other => value.push(other as char),
                    }
                } else {
                    value.push(bytes[i] as char);
                }
                i += 1;
            }
            i += 1;
            literals.push(value);
        }
        literals
    }

    fn is_key(literal: &str) -> bool {
        let mut chars = literal.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        first.is_ascii_lowercase()
            && literal.contains('.')
            && literal.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
    }
}