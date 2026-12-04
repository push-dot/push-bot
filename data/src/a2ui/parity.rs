use exact_runner::Value;
use serde_json::Value as Json;

use crate::shapes::{self, ContractValue};
use crate::testing::{normal, shape_json, source_result};

const FIXTURE: &str = include_str!("fixtures/parity.json");

fn arg(value: &Json) -> Value {
    match value {
        Json::String(s) => Value::str(s),
        Json::Bool(b) => Value::Bool(*b),
        Json::Array(items) if items.iter().all(Json::is_string) => items.iter().filter_map(Json::as_str).map(String::from).collect::<Vec<_>>().to_value(),
        Json::Array(items) => items
            .iter()
            .map(|e| shapes::A2uiEdit {
                path: e["path"].as_str().unwrap_or_default().into(),
                kind: e["kind"].as_str().unwrap_or_default().into(),
                value: e["value"].as_str().unwrap_or_default().into(),
            })
            .collect::<Vec<_>>()
            .to_value(),
        _ => Value::Option(None),
    }
}

fn json_edits_parsed(value: Json) -> Json {
    match value {
        Json::Object(mut fields) => {
            if fields.get("kind").and_then(Json::as_str) == Some("json") {
                if let Some(parsed) = fields.get("value").and_then(Json::as_str).and_then(|v| serde_json::from_str(v).ok()) {
                    fields.insert("value".into(), parsed);
                }
            }
            Json::Object(fields.into_iter().map(|(k, v)| (k, json_edits_parsed(v))).collect())
        }
        Json::Array(items) => Json::Array(items.into_iter().map(json_edits_parsed).collect()),
        other => other,
    }
}

#[test]
fn every_a2ui_source_answers_as_the_typescript_one_did() {
    let calls: Vec<Json> = serde_json::from_str(FIXTURE).unwrap();
    assert!(calls.len() > 100, "the fixture covers every A2UI fixture");
    for call in calls {
        let (name, source) = (call["name"].as_str().unwrap(), call["source"].as_str().unwrap());
        let args: Vec<Value> = call["args"].as_array().unwrap().iter().map(arg).collect();
        let answer = super::answer(source, &args)
            .expect("an a2ui source")
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let (got, want) = (shape_json(&source_result(source), &answer), call["answer"].clone());
        assert!(normal(json_edits_parsed(got)) == normal(json_edits_parsed(want)), "{name}");
    }
}
