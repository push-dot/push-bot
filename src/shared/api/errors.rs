use serde_json::{Map, Value};

use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::constants::{HTTP_ERROR, INVALID_RESPONSE, MALFORMED_BODY, NETWORK_ERROR};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Unauthorized,
    Forbidden,
    ConsentRequired,
    TermsRequired,
    NotFound,
    Conflict,
    Invalid,
    RateLimited,
    Server,
    Network,
    Unknown,
}

impl ErrorKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            ErrorKind::Unauthorized => "unauthorized",
            ErrorKind::Forbidden => "forbidden",
            ErrorKind::ConsentRequired => "consentRequired",
            ErrorKind::TermsRequired => "termsRequired",
            ErrorKind::NotFound => "notFound",
            ErrorKind::Conflict => "conflict",
            ErrorKind::Invalid => "invalid",
            ErrorKind::RateLimited => "rateLimited",
            ErrorKind::Server => "server",
            ErrorKind::Network => "network",
            ErrorKind::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ApiFailure {
    pub kind: ErrorKind,
    pub status: u16,
    pub code: String,
    pub message: String,
    pub user_message: Option<String>,
    pub details: Option<Map<String, Value>>,
}

pub const ABORTED: &str = "ABORTED";
pub const CONSENT_REQUIRED: &str = "CONSENT_REQUIRED";
pub const TERMS_REQUIRED: &str = "TERMS_REQUIRED";

pub fn aborted_failure() -> ApiFailure {
    ApiFailure {
        kind: ErrorKind::Network,
        status: 0,
        code: ABORTED.into(),
        message: String::new(),
        user_message: None,
        details: None,
    }
}

pub fn is_aborted(failure: &ApiFailure) -> bool {
    failure.code == ABORTED
}

pub fn kind_of_status(status: u16) -> ErrorKind {
    match status {
        0 => ErrorKind::Network,
        400 | 422 => ErrorKind::Invalid,
        401 => ErrorKind::Unauthorized,
        403 => ErrorKind::Forbidden,
        404 => ErrorKind::NotFound,
        409 => ErrorKind::Conflict,
        429 => ErrorKind::RateLimited,
        s if s >= 500 => ErrorKind::Server,
        _ => ErrorKind::Unknown,
    }
}

pub fn user_message_of(body: Option<&Value>) -> Option<String> {
    body.and_then(|b| b.get("error"))
        .and_then(|e| e.get("userMessage"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub fn failure_text(language: &str, failure: &ApiFailure, fallback_key: &str) -> String {
    failure
        .user_message
        .clone()
        .filter(|message| !message.is_empty())
        .unwrap_or_else(|| catalog_text(language, fallback_key, &[]))
}

pub fn failure_from(status: u16, body: Option<&Value>, fallback_message: &str) -> ApiFailure {
    let error = body.and_then(|b| b.get("error")).filter(|e| e.is_object());
    let field = |name: &str| error.and_then(|e| e.get(name));
    let code = field("code")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| (if status == 0 { NETWORK_ERROR } else { HTTP_ERROR }).to_string());
    let kind = match (status, code.as_str()) {
        (403, CONSENT_REQUIRED) => ErrorKind::ConsentRequired,
        (403, TERMS_REQUIRED) => ErrorKind::TermsRequired,
        _ => kind_of_status(status),
    };
    ApiFailure {
        kind,
        status,
        code,
        message: field("message").and_then(Value::as_str).unwrap_or(fallback_message).to_string(),
        user_message: user_message_of(body),
        details: field("details").and_then(Value::as_object).cloned(),
    }
}

pub fn network_failure(message: &str) -> ApiFailure {
    failure_from(0, None, message)
}

const REASON_MAX_CHARS: usize = 200;
const HEX_TOKEN_MIN: usize = 32;
const API_KEY_MIN: usize = 16;
const REDACTED: &str = "[redacted]";

fn find_ascii_case(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|window| window.eq_ignore_ascii_case(needle))
}

fn token_prefix_len(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    for prefix in [b"ExponentPushToken[".as_slice(), b"ExpoPushToken[".as_slice()] {
        if bytes.len() >= prefix.len() && bytes[..prefix.len()].eq_ignore_ascii_case(prefix) {
            let rest = &bytes[prefix.len()..];
            let end = rest.iter().position(|&b| b == b']').map_or(bytes.len(), |i| prefix.len() + i + 1);
            return Some(end);
        }
    }
    for prefix in [b"ExponentPushToken%5B".as_slice(), b"ExpoPushToken%5B".as_slice()] {
        if bytes.len() >= prefix.len() && bytes[..prefix.len()].eq_ignore_ascii_case(prefix) {
            let rest = &bytes[prefix.len()..];
            let end = find_ascii_case(rest, b"%5D").map_or(bytes.len(), |i| prefix.len() + i + 3);
            return Some(end);
        }
    }
    None
}

fn api_key_len(bytes: &[u8]) -> Option<usize> {
    let body = bytes
        .strip_prefix(b"sk-")?
        .iter()
        .take_while(|&&b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        .count();
    (body >= API_KEY_MIN).then_some(3 + body)
}

fn redact_tokens(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        if let Some(len) = token_prefix_len(&text[i..]) {
            out.push_str(REDACTED);
            i += len;
        } else if let Some(len) = api_key_len(&bytes[i..]).filter(|_| i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) {
            out.push_str(REDACTED);
            i += len;
        } else if bytes[i].is_ascii_hexdigit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                i += 1;
            }
            if i - start >= HEX_TOKEN_MIN {
                out.push_str(REDACTED);
            } else {
                out.push_str(&text[start..i]);
            }
        } else {
            let ch = text[i..].chars().next().expect("a char boundary");
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

pub fn redact_secrets(text: &str) -> String {
    redact_tokens(text)
}

pub fn redact(text: &str) -> String {
    let redacted = redact_secrets(text);
    if redacted.chars().count() > REASON_MAX_CHARS {
        redacted.chars().take(REASON_MAX_CHARS).collect()
    } else {
        redacted
    }
}

impl ApiFailure {
    pub fn refused(&self) -> bool {
        matches!(self.kind, ErrorKind::Unauthorized | ErrorKind::Forbidden)
    }

    pub fn is_consent_required(&self) -> bool {
        self.kind == ErrorKind::ConsentRequired
    }

    pub fn is_terms_required(&self) -> bool {
        self.kind == ErrorKind::TermsRequired
    }

    pub fn log_reason(&self) -> String {
        let mut parts = Vec::new();
        if self.status != 0 {
            parts.push(format!("HTTP {}", self.status));
        }
        if !self.code.is_empty() && self.code != NETWORK_ERROR && self.code != HTTP_ERROR {
            parts.push(self.code.clone());
        }
        if !self.message.is_empty() {
            parts.push(self.message.clone());
        }
        redact(&parts.join(": "))
    }
}

pub fn malformed_failure(status: u16) -> ApiFailure {
    ApiFailure {
        kind: ErrorKind::Server,
        status,
        code: INVALID_RESPONSE.into(),
        message: MALFORMED_BODY.into(),
        user_message: None,
        details: None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_made_up_api_key_is_redacted_and_a_word_with_sk_is_not() {
        assert_eq!(redact_secrets("bad sk-test-aaaaaaaaaaaaaaaaaaaaaaaa here"), "bad [redacted] here");
        assert_eq!(redact_secrets("sk-test-aaaaaaaaaaaaaaaaaaaaaaaa"), "[redacted]");
        assert_eq!(
            redact_secrets("task-attachment-upload-failed sk-short"),
            "task-attachment-upload-failed sk-short"
        );
    }

    #[test]
    fn each_status_maps_to_the_kind_a_screen_branches_on() {
        let kinds: Vec<&str> = [0, 400, 401, 403, 404, 409, 422, 429, 500, 503, 418]
            .map(|s| kind_of_status(s).as_str())
            .to_vec();
        assert_eq!(
            kinds,
            [
                "network",
                "invalid",
                "unauthorized",
                "forbidden",
                "notFound",
                "conflict",
                "invalid",
                "rateLimited",
                "server",
                "server",
                "unknown"
            ]
        );
    }

    #[test]
    fn the_server_error_envelope_keeps_its_code_message_and_details() {
        let body = json!({ "error": { "code": "REVISION_CONFLICT", "message": "stale", "details": { "revision": 3 } } });
        assert_eq!(
            failure_from(409, Some(&body), "request failed"),
            ApiFailure {
                kind: ErrorKind::Conflict,
                status: 409,
                code: "REVISION_CONFLICT".into(),
                message: "stale".into(),
                user_message: None,
                details: json!({ "revision": 3 }).as_object().cloned(),
            }
        );
    }

    #[test]
    fn the_two_required_403_codes_are_classified_apart_from_other_forbidden_and_401() {
        let consent = failure_from(403, Some(&json!({ "error": { "code": "CONSENT_REQUIRED" } })), "");
        assert_eq!(consent.kind, ErrorKind::ConsentRequired);
        assert!(consent.is_consent_required());
        assert!(!consent.is_terms_required());
        let terms = failure_from(403, Some(&json!({ "error": { "code": "TERMS_REQUIRED" } })), "");
        assert_eq!(terms.kind, ErrorKind::TermsRequired);
        assert!(terms.is_terms_required());
        assert_eq!(failure_from(403, Some(&json!({ "error": { "code": "OTHER" } })), "").kind, ErrorKind::Forbidden);
        assert_eq!(
            failure_from(401, Some(&json!({ "error": { "code": "CONSENT_REQUIRED" } })), "").kind,
            ErrorKind::Unauthorized
        );
    }

    #[test]
    fn an_aborted_failure_is_treated_as_cancelled_not_offline() {
        assert_eq!(aborted_failure().code, ABORTED);
        assert!(is_aborted(&aborted_failure()));
        assert!(!is_aborted(&network_failure("offline")));
    }

    #[test]
    fn a_log_reason_keeps_status_code_and_message_and_drops_token_values() {
        let apns = "ab".repeat(32);
        let failure = ApiFailure {
            kind: ErrorKind::Server,
            status: 422,
            code: "BAD_DEVICE".into(),
            message: format!("echo ExponentPushToken[secret] and {apns}"),
            user_message: None,
            details: None,
        };
        let reason = failure.log_reason();
        assert!(reason.starts_with("HTTP 422: BAD_DEVICE: "), "{reason}");
        assert!(!reason.contains("ExponentPushToken"), "{reason}");
        assert!(!reason.contains(&apns), "{reason}");
        assert!(reason.contains(REDACTED), "{reason}");
    }

    #[test]
    fn a_log_reason_omits_generic_codes_and_is_cut_to_200_characters() {
        assert_eq!(network_failure("offline").log_reason(), "offline");
        let failure = ApiFailure {
            kind: ErrorKind::Server,
            status: 0,
            code: NETWORK_ERROR.into(),
            message: "x".repeat(500),
            user_message: None,
            details: None,
        };
        assert_eq!(failure.log_reason().chars().count(), 200);
    }

    #[test]
    fn a_body_without_the_envelope_falls_back_to_a_generic_code() {
        assert_eq!(
            failure_from(502, Some(&json!("<html>")), "Bad Gateway"),
            ApiFailure {
                kind: ErrorKind::Server,
                status: 502,
                code: "HTTP_ERROR".into(),
                message: "Bad Gateway".into(),
                user_message: None,
                details: None,
            }
        );
        assert_eq!(network_failure("offline").code, "NETWORK_ERROR");
    }
}
