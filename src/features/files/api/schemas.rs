use serde_json::Value;

use crate::shared::api::errors::ApiFailure;

pub fn title_of(doc: &Value) -> &str {
    doc.get("title").and_then(Value::as_str).unwrap_or_default()
}

pub fn created_id(made: Option<&Value>) -> String {
    made.and_then(|m| m.get("id")).and_then(Value::as_str).unwrap_or_default().to_string()
}

pub fn failure_reason(failure: &ApiFailure) -> Option<&str> {
    failure.details.as_ref().and_then(|d| d.get("reason")).and_then(Value::as_str)
}
