use serde_json::Value as Json;

use super::constants::DOCUMENTS_JSON;

pub struct Document {
    pub kind: String,
    pub title: String,
    pub effective: String,
    pub blocks: Vec<String>,
}

fn text(json: &Json, key: &str) -> String {
    json[key].as_str().unwrap_or_default().to_string()
}

pub fn documents() -> Vec<Document> {
    let json: Json = serde_json::from_str(DOCUMENTS_JSON).expect("components/terms/documents.json is JSON");
    let Some(all) = json["documents"].as_object() else { return vec![] };
    all.iter()
        .map(|(kind, doc)| Document {
            kind: kind.clone(),
            title: text(doc, "title"),
            effective: text(doc, "effective"),
            blocks: doc["blocks"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|b| b.as_str().map(str::to_string))
                .collect(),
        })
        .collect()
}
