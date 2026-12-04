use std::sync::OnceLock;

use serde_json::Value as Json;

use super::subtitle::{Business, LegalOperator};
use crate::features::terms::constants::{DOCUMENTS_JSON, OPERATOR_JSON};

pub struct Document {
    pub kind: String,
    pub title: String,
    pub effective: String,
    pub blocks: Vec<String>,
}

fn text(json: &Json, key: &str) -> String {
    json[key].as_str().unwrap_or_default().to_string()
}

fn parse(json: &str, file: &str) -> Json {
    serde_json::from_str(json).unwrap_or_else(|e| panic!("components/terms/{file} is not JSON: {e}"))
}

pub fn documents() -> &'static [Document] {
    static DOCUMENTS: OnceLock<Vec<Document>> = OnceLock::new();
    DOCUMENTS.get_or_init(|| {
        let json = parse(DOCUMENTS_JSON, "documents.json");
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
    })
}

pub fn operator() -> &'static LegalOperator {
    static OPERATOR: OnceLock<LegalOperator> = OnceLock::new();
    OPERATOR.get_or_init(|| {
        let json = parse(OPERATOR_JSON, "operator.json");
        let op = &json["operator"];
        match op["kind"].as_str() {
            Some("individual") => LegalOperator::Individual {
                display_name: text(op, "displayName"),
                contact_email: text(op, "contactEmail"),
            },
            _ => LegalOperator::Business(Business {
                trade_name: text(op, "tradeName"),
                representative: text(op, "representative"),
                business_number: text(op, "businessNumber"),
                mail_order_number: text(op, "mailOrderNumber"),
                address: text(op, "address"),
                phone: text(op, "phone"),
                contact_email: text(op, "contactEmail"),
            }),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_operator_is_the_business_the_settings_list() {
        assert!(matches!(operator(), LegalOperator::Business(_)));
        assert_eq!(parse(OPERATOR_JSON, "operator.json")["operator"]["tradeName"], "데브씨와이준");
    }

    #[test]
    fn documents_are_parsed_once() {
        assert!(std::ptr::eq(documents(), documents()));
        assert_eq!(documents().len(), 4);
    }
}
