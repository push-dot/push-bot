use serde_json::Value as Json;

use super::Kind;
use crate::shared::utils::catalog::catalog_text;

const SEVERAL: &str = "SENSITIVE_NUMBER";

pub fn removed_reason(value: &Json) -> Option<String> {
    let reason = value.get("originalRemovedReason")?.as_str()?;
    let kinds = value.get("maskedKinds").and_then(Json::as_array);
    Some(match kinds.map(Vec::as_slice) {
        Some([only]) => only.as_str().unwrap_or(SEVERAL).to_string(),
        Some([_, _, ..]) => SEVERAL.to_string(),
        _ => reason.to_string(),
    })
}

pub fn kinds_text(language: &str, key: &str, kinds: &[&str]) -> String {
    let kind = match kinds {
        ["RESIDENT_NUMBER"] => "sensitive.resident",
        ["PASSPORT"] => "sensitive.passport",
        ["DRIVER_LICENCE"] => "sensitive.driverLicence",
        ["CARD"] => "sensitive.card",
        ["CARD_CODE"] => "sensitive.cardCode",
        ["ACCOUNT"] => "sensitive.account",
        ["HEALTH_INSURANCE"] => "sensitive.healthInsurance",
        _ => "sensitive.several",
    };
    catalog_text(language, key, &[("kind", &catalog_text(language, kind, &[]))])
}

pub fn found_text(language: &str, key: &str, kinds: &[Kind]) -> String {
    let names: Vec<&str> = kinds.iter().map(|kind| kind.name()).collect();
    kinds_text(language, key, &names)
}
