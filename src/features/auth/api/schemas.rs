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

pub fn needs_terms(consent: &Value) -> bool {
    let Some(terms) = consent.get("terms").filter(|t| !t.is_null()) else {
        return true;
    };
    if let Some(valid) = terms.get("termsValid").and_then(Value::as_bool) {
        return !valid;
    }
    !stamped(terms, "age14At") || !stamped(terms, "serviceTermsAt") || !stamped(terms, "privacyAt")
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
    fn only_the_servers_terms_valid_answer_decides_when_it_is_present() {
        for version in ["1.1", "1.3", "1.4"] {
            let terms = json!({ "version": version, "termsValid": true });
            assert!(!needs_terms(&json!({ "terms": terms })), "version {version}");
        }
        assert!(needs_terms(&json!({ "terms": { "version": "1.4", "termsValid": false } })));
        assert!(needs_terms(&json!({})));
    }

    #[test]
    fn an_older_server_without_terms_valid_counts_only_the_three_stamps() {
        let terms = json!({ "version": "0.9", "age14At": "a", "serviceTermsAt": "b", "privacyAt": "c" });
        assert!(!needs_terms(&json!({ "terms": terms })));
        let mut missing = terms.clone();
        missing["privacyAt"] = Value::Null;
        assert!(needs_terms(&json!({ "terms": missing })));
        assert!(needs_terms(
            &json!({ "terms": { "version": LEGAL_VERSION, "termsValid": null, "age14At": "a" } })
        ));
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
