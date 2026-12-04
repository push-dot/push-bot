use std::path::PathBuf;

use serde_json::Value as Json;

use crate::shared::api::contract::A2uiVersion;
use crate::features::a2ui::{parse_frame, CardInput, Surface};

fn dir(version: A2uiVersion) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features/a2ui/fixtures");
    match version {
        A2uiVersion::V091 => root,
        A2uiVersion::V1 => root.join("v1.0"),
    }
}

pub fn fixture_names() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir(A2uiVersion::V091))
        .expect("domain/a2ui/fixtures is readable")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|name| name.strip_suffix(".json").map(str::to_string))
        .collect();
    names.sort();
    names
}

pub fn raw_text(name: &str, version: A2uiVersion) -> String {
    let path = dir(version).join(format!("{name}.json"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"))
}

pub fn raw_fixture(name: &str, version: A2uiVersion) -> Json {
    let path = dir(version).join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"))).unwrap()
}

pub fn fixture_of(name: &str, version: A2uiVersion) -> Surface {
    parse_frame(&raw_fixture(name, version)).unwrap_or_else(|reason| panic!("{}/{name}: {reason}", version.as_str()))
}

pub fn fixture(name: &str) -> Surface {
    fixture_of(name, A2uiVersion::V091)
}

pub fn card_of_frame(frame: &Json) -> CardInput {
    CardInput {
        surface_id: frame["surfaceId"].as_str().unwrap_or_default().into(),
        kind: frame["kind"].as_str().unwrap_or_default().into(),
        messages: frame["messages"].to_string(),
    }
}

pub fn card(name: &str, version: A2uiVersion) -> CardInput {
    card_of_frame(&raw_fixture(name, version))
}
