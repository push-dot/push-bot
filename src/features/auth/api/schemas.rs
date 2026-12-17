use serde_json::Value;

use crate::features::auth::BotAccessStatus;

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

pub fn status_of(bot_access: &Value) -> BotAccessStatus {
    match bot_access.get("status").and_then(Value::as_str) {
        Some("ADMITTED") => BotAccessStatus::Admitted,
        Some("NONE") => BotAccessStatus::None,
        _ => BotAccessStatus::Waitlisted,
    }
}

pub fn phone_verified(bot_access: &Value) -> bool {
    bot_access.get("phoneVerified").and_then(Value::as_bool).unwrap_or(true)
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

    #[test]
    fn the_status_is_read_from_me_bot_access() {
        assert_eq!(status_of(&json!({ "status": "ADMITTED" })), BotAccessStatus::Admitted);
        assert_eq!(status_of(&json!({ "status": "NONE" })), BotAccessStatus::None);
        assert_eq!(status_of(&json!({ "status": "WAITLISTED" })), BotAccessStatus::Waitlisted);
    }

    #[test]
    fn only_an_explicit_false_says_the_phone_is_unverified() {
        assert!(!phone_verified(&json!({ "status": "NONE", "phoneVerified": false })));
        assert!(phone_verified(&json!({ "status": "NONE", "phoneVerified": true })));
        assert!(phone_verified(&json!({ "status": "ADMITTED" })));
    }
}
