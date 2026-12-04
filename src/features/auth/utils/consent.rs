use serde_json::Value;

fn stamped(terms: &Value, name: &str) -> bool {
    match terms.get(name) {
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Null | Value::Bool(false)) | None => false,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|n| n != 0.0),
        Some(_) => true,
    }
}

pub fn needs_terms(consent: &Value, version: &str) -> bool {
    let Some(terms) = consent.get("terms").filter(|t| !t.is_null()) else {
        return true;
    };
    !stamped(terms, "age14At")
        || !stamped(terms, "serviceTermsAt")
        || !stamped(terms, "privacyAt")
        || terms.get("version").and_then(Value::as_str) != Some(version)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::shared::utils::constants::LEGAL_VERSION;

    #[test]
    fn terms_are_needed_when_any_required_stamp_is_missing_or_the_version_is_old() {
        let terms = json!({ "version": "1.0", "age14At": "a", "serviceTermsAt": "b", "privacyAt": "c", "marketing": false, "marketingAt": null });
        assert!(!needs_terms(&json!({ "terms": terms }), "1.0"));
        assert!(needs_terms(&json!({}), "1.0"));
        let mut missing = terms.clone();
        missing["privacyAt"] = Value::Null;
        assert!(needs_terms(&json!({ "terms": missing }), "1.0"));
        let mut old = terms.clone();
        old["version"] = json!("0.9");
        assert!(needs_terms(&json!({ "terms": old }), LEGAL_VERSION));
    }
}
