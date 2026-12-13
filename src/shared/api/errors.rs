use serde_json::{Map, Value};

use crate::shared::utils::constants::{HTTP_ERROR, INVALID_RESPONSE, MALFORMED_BODY, NETWORK_ERROR};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Unauthorized,
    Forbidden,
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
    pub details: Option<Map<String, Value>>,
}

pub const ABORTED: &str = "ABORTED";

pub fn aborted_failure() -> ApiFailure {
    ApiFailure {
        kind: ErrorKind::Network,
        status: 0,
        code: ABORTED.into(),
        message: String::new(),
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

pub fn failure_from(status: u16, body: Option<&Value>, fallback_message: &str) -> ApiFailure {
    let error = body.and_then(|b| b.get("error")).filter(|e| e.is_object());
    let field = |name: &str| error.and_then(|e| e.get(name));
    ApiFailure {
        kind: kind_of_status(status),
        status,
        code: field("code")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| (if status == 0 { NETWORK_ERROR } else { HTTP_ERROR }).to_string()),
        message: field("message").and_then(Value::as_str).unwrap_or(fallback_message).to_string(),
        details: field("details").and_then(Value::as_object).cloned(),
    }
}

pub fn network_failure(message: &str) -> ApiFailure {
    failure_from(0, None, message)
}

pub fn malformed_failure(status: u16) -> ApiFailure {
    ApiFailure {
        kind: ErrorKind::Server,
        status,
        code: INVALID_RESPONSE.into(),
        message: MALFORMED_BODY.into(),
        details: None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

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
                details: json!({ "revision": 3 }).as_object().cloned(),
            }
        );
    }

    #[test]
    fn an_aborted_failure_is_treated_as_cancelled_not_offline() {
        assert_eq!(aborted_failure().code, ABORTED);
        assert!(is_aborted(&aborted_failure()));
        assert!(!is_aborted(&network_failure("offline")));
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
                details: None,
            }
        );
        assert_eq!(network_failure("offline").code, "NETWORK_ERROR");
    }
}
