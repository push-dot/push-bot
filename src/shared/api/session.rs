use serde_json::{json, Value};

use super::errors::{malformed_failure, ApiFailure};
use crate::shared::utils::constants::REFRESH_LEEWAY_MS;

#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    pub access_token: String,
    pub refresh_token: String,
    pub access_expires_at: f64,
    pub user_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionGrant {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: f64,
    pub user_id: String,
}

pub fn session_from_grant(grant: &SessionGrant, now: f64) -> Session {
    Session {
        access_token: grant.access_token.clone(),
        refresh_token: grant.refresh_token.clone(),
        access_expires_at: now + grant.expires_in * 1_000.0,
        user_id: grant.user_id.clone(),
    }
}

pub fn is_access_expiring(session: &Session, now: f64) -> bool {
    session.access_expires_at - now <= REFRESH_LEEWAY_MS
}

fn text(value: &Value, name: &str) -> Option<String> {
    value.get(name).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string)
}

pub fn parse_grant(value: &Value) -> Option<SessionGrant> {
    let expires_in = value.get("expiresIn").and_then(Value::as_f64).filter(|n| n.is_finite() && *n > 0.0)?;
    Some(SessionGrant {
        access_token: text(value, "accessToken")?,
        refresh_token: text(value, "refreshToken")?,
        expires_in,
        user_id: value.get("user").and_then(|user| text(user, "id")).unwrap_or_default(),
    })
}

pub fn session_of(value: &Value, now: f64) -> Result<Session, ApiFailure> {
    parse_grant(value).map(|g| session_from_grant(&g, now)).ok_or_else(|| malformed_failure(200))
}

pub fn parse_session(raw: Option<&str>) -> Option<Session> {
    let value: Value = serde_json::from_str(raw.filter(|r| !r.is_empty())?).ok()?;
    Some(Session {
        access_token: text(&value, "accessToken")?,
        refresh_token: text(&value, "refreshToken")?,
        access_expires_at: value.get("accessExpiresAt").and_then(Value::as_f64)?,
        user_id: text(&value, "userId").unwrap_or_default(),
    })
}

fn number(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 {
        json!(n as i64)
    } else {
        json!(n)
    }
}

pub fn session_json(session: &Session) -> String {
    let user = if session.user_id.is_empty() {
        String::new()
    } else {
        format!(r#","userId":{}"#, json!(session.user_id))
    };
    format!(
        r#"{{"accessToken":{},"refreshToken":{},"accessExpiresAt":{}{user}}}"#,
        json!(session.access_token),
        json!(session.refresh_token),
        number(session.access_expires_at)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(access_expires_at: f64) -> Session {
        Session {
            access_token: "a".into(),
            refresh_token: "r".into(),
            access_expires_at,
            user_id: String::new(),
        }
    }

    #[test]
    fn a_grant_expires_expires_in_seconds_after_it_was_received() {
        let grant = SessionGrant {
            access_token: "a".into(),
            refresh_token: "r".into(),
            expires_in: 900.0,
            user_id: String::new(),
        };
        assert_eq!(session_from_grant(&grant, 1_000.0), session(901_000.0));
    }

    #[test]
    fn access_counts_as_expiring_within_the_last_minute() {
        assert!(!is_access_expiring(&session(100_000.0), 39_999.0));
        assert!(is_access_expiring(&session(100_000.0), 40_000.0));
    }

    #[test]
    fn a_stored_session_round_trips_as_the_typescript_wrote_it_and_anything_else_reads_as_signed_out() {
        let stored = r#"{"accessToken":"a","refreshToken":"r","accessExpiresAt":1}"#;
        assert_eq!(parse_session(Some(stored)), Some(session(1.0)));
        assert_eq!(session_json(&session(1.0)), stored);
        for bad in [
            None,
            Some(""),
            Some("not json"),
            Some(r#"{"accessToken":"a","refreshToken":"","accessExpiresAt":1}"#),
            Some(r#"{"accessToken":"a","refreshToken":"r","accessExpiresAt":"1"}"#),
        ] {
            assert_eq!(parse_session(bad), None);
        }
    }

    #[test]
    fn a_session_keeps_the_account_id_the_token_answer_named() {
        let answer = json!({ "accessToken": "a", "refreshToken": "r", "expiresIn": 1, "user": { "id": "u1" } });
        let named = session_of(&answer, 0.0).unwrap();
        assert_eq!(named.user_id, "u1");
        assert_eq!(parse_session(Some(&session_json(&named))), Some(named));
        assert_eq!(
            parse_session(Some(r#"{"accessToken":"a","refreshToken":"r","accessExpiresAt":1}"#)),
            Some(session(1.0))
        );
    }

    #[test]
    fn a_refresh_grant_is_read_only_when_every_field_has_its_type() {
        assert_eq!(
            parse_grant(&json!({ "accessToken": "a", "refreshToken": "r", "expiresIn": 900 })),
            Some(SessionGrant {
                access_token: "a".into(),
                refresh_token: "r".into(),
                expires_in: 900.0,
                user_id: String::new()
            })
        );
        for bad in [
            Value::Null,
            json!({}),
            json!({ "accessToken": "a", "refreshToken": "r" }),
            json!({ "accessToken": "a", "refreshToken": "r", "expiresIn": "900" }),
            json!({ "accessToken": "", "refreshToken": "r", "expiresIn": 900 }),
            json!({ "accessToken": "a", "refreshToken": "r", "expiresIn": 0 }),
        ] {
            assert_eq!(parse_grant(&bad), None);
        }
    }

    #[test]
    fn a_sign_in_reply_without_tokens_is_the_malformed_reply_error() {
        assert_eq!(session_of(&json!({ "accessToken": "a" }), 0.0).unwrap_err().code, "INVALID_RESPONSE");
        assert_eq!(
            session_of(&json!({ "accessToken": "a", "refreshToken": "r", "expiresIn": 1 }), 0.0).unwrap(),
            session(1_000.0)
        );
    }
}
