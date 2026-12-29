use std::sync::OnceLock;

use serde_json::Value as Json;

use super::subtitle::{Business, LegalOperator};
use crate::features::terms::constants::{DOCUMENTS_JSON, LICENSES_JSON, NEWER_DOCUMENTS_JSON, OPERATOR_JSON};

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

fn read_documents(json: &str, file: &str) -> Vec<Document> {
    let json = parse(json, file);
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

pub fn documents() -> &'static [Document] {
    static DOCUMENTS: OnceLock<Vec<Document>> = OnceLock::new();
    DOCUMENTS.get_or_init(|| {
        let mut all = read_documents(DOCUMENTS_JSON, "documents.json");
        all.extend(read_documents(LICENSES_JSON, "licenses.json"));
        all
    })
}

pub fn newer_documents() -> &'static [Document] {
    static DOCUMENTS: OnceLock<Vec<Document>> = OnceLock::new();
    DOCUMENTS.get_or_init(|| read_documents(NEWER_DOCUMENTS_JSON, "documents-1.4.json"))
}

pub fn operator_in(language: &str) -> LegalOperator {
    if language.get(..2).is_some_and(|prefix| prefix.eq_ignore_ascii_case("ko")) {
        return operator().clone();
    }
    let mut op = operator().clone();
    let json = parse(OPERATOR_JSON, "operator.json");
    let en = &json["operatorEn"];
    if let LegalOperator::Business(business) = &mut op {
        business.trade_name = text(en, "tradeName");
        business.representative = text(en, "representative");
        business.mail_order_number = text(en, "mailOrderNumber");
        business.address = text(en, "address");
    }
    op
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
                hosting_provider: text(op, "hostingProvider"),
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
        let LegalOperator::Business(business) = operator() else { unreachable!() };
        assert_eq!(business.hosting_provider, "Cloudflare, Inc., HOSTINGER PTE LTD");
    }

    #[test]
    fn documents_are_parsed_once() {
        assert!(std::ptr::eq(documents(), documents()));
        assert_eq!(documents().len(), 6);
        assert!(documents().iter().any(|d| d.kind == "openSourceLicenses"));
    }

    #[test]
    fn the_license_document_carries_the_mpl_sources_and_the_ijg_notice() {
        let licenses = documents().iter().find(|d| d.kind == "openSourceLicenses").unwrap();
        let all = licenses.blocks.join("\n");
        assert!(all.contains("cssparser"));
        assert!(all.contains("dtoa-short"));
        assert!(all.contains("jpeg-encoder"));
        assert!(all.contains("Independent JPEG Group"));
    }

    fn hangul(text: &str) -> bool {
        text.chars()
            .any(|c| ('가'..='힣').contains(&c) || ('\u{1100}'..='\u{11FF}').contains(&c) || ('\u{3130}'..='\u{318F}').contains(&c))
    }

    #[test]
    fn english_business_lines_name_the_representative_and_hold_no_hangul() {
        let korean = crate::features::my::business_lines("ko", &operator_in("ko"));
        assert_eq!(korean, crate::features::my::business_lines("ko", operator()));
        let english = crate::features::my::business_lines("en", &operator_in("en"));
        assert_eq!(english[1], "Representative: Youngjoon Chae");
        assert!(english.iter().all(|line| !hangul(line)), "{english:?}");
    }
}
