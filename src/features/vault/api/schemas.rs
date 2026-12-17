use serde_json::Value as Json;

pub fn rows(data: Option<&Json>) -> Option<&Json> {
    data.and_then(|d| d.get("items").or(Some(d)))
}
