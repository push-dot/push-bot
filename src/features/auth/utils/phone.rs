use serde_json::Value;

use crate::shared::api::errors::ApiFailure;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::constants::{
    COOLDOWN_FALLBACK_SEC, OTP_EXPIRED, OTP_INVALID, PENDING_EXPIRED, PHONE_TAKEN, PHONE_UNAVAILABLE, TOO_MANY_ATTEMPTS, TRY_AGAIN,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PhoneAuthFailure {
    Invalid,
    Expired,
    TooMany,
    Taken,
    Unavailable,
    PendingExpired,
    Unknown,
    Cooldown(f64),
}

impl PhoneAuthFailure {
    pub const fn kind(self) -> &'static str {
        match self {
            PhoneAuthFailure::Invalid => "invalid",
            PhoneAuthFailure::Expired => "expired",
            PhoneAuthFailure::TooMany => "too-many",
            PhoneAuthFailure::Taken => "taken",
            PhoneAuthFailure::Unavailable => "unavailable",
            PhoneAuthFailure::PendingExpired => "pending-expired",
            PhoneAuthFailure::Unknown => "unknown",
            PhoneAuthFailure::Cooldown(_) => "cooldown",
        }
    }
}

fn number(value: Option<&Value>) -> f64 {
    match value {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) if s.trim().is_empty() => 0.0,
        Some(Value::String(s)) => s.trim().parse().unwrap_or(f64::NAN),
        Some(_) => f64::NAN,
    }
}

pub fn map_phone_auth_error(failure: &ApiFailure) -> PhoneAuthFailure {
    match failure.code.as_str() {
        "PHONE_CODE_INVALID" => PhoneAuthFailure::Invalid,
        "PHONE_CODE_EXPIRED" => PhoneAuthFailure::Expired,
        "PHONE_TAKEN" => PhoneAuthFailure::Taken,
        "NOT_CONFIGURED" => PhoneAuthFailure::Unavailable,
        "TOKEN_EXPIRED" | "UNAUTHENTICATED" => PhoneAuthFailure::PendingExpired,
        "RATE_LIMITED" if failure.message == TOO_MANY_ATTEMPTS => PhoneAuthFailure::TooMany,
        "RATE_LIMITED" => {
            let wait = number(failure.details.as_ref().and_then(|d| d.get("retryAfterSec")));
            PhoneAuthFailure::Cooldown(if wait.is_finite() && wait > 0.0 { wait } else { COOLDOWN_FALLBACK_SEC })
        }
        _ => PhoneAuthFailure::Unknown,
    }
}

pub fn phone_failure_line(failure: PhoneAuthFailure) -> &'static str {
    match failure {
        PhoneAuthFailure::Invalid => OTP_INVALID,
        PhoneAuthFailure::Expired => OTP_EXPIRED,
        PhoneAuthFailure::Unavailable => PHONE_UNAVAILABLE,
        PhoneAuthFailure::Taken => PHONE_TAKEN,
        PhoneAuthFailure::PendingExpired => PENDING_EXPIRED,
        _ => TRY_AGAIN,
    }
}

pub fn phone_failure_line_in(language: &str, failure: PhoneAuthFailure) -> String {
    let key = match failure {
        PhoneAuthFailure::Invalid => "auth.otp.invalid",
        PhoneAuthFailure::Expired => "auth.otp.expired",
        PhoneAuthFailure::Unavailable => "shared.phone.unavailable",
        PhoneAuthFailure::Taken => "shared.phone.taken",
        PhoneAuthFailure::PendingExpired => "shared.pending.expired",
        _ => "common.tryAgainLater",
    };
    catalog_text(language, key, &[])
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::shared::api::errors::failure_from;

    fn of(status: u16, code: &str, message: &str, details: Value) -> PhoneAuthFailure {
        map_phone_auth_error(&failure_from(
            status,
            Some(&json!({ "error": { "code": code, "message": message, "details": details } })),
            "",
        ))
    }

    #[test]
    fn server_codes_map_to_what_the_screen_does_next() {
        assert_eq!(of(429, "RATE_LIMITED", "too many attempts", Value::Null), PhoneAuthFailure::TooMany);
        assert_eq!(
            of(429, "RATE_LIMITED", "wait", json!({ "retryAfterSec": 40 })),
            PhoneAuthFailure::Cooldown(40.0)
        );
        assert_eq!(of(429, "RATE_LIMITED", "", Value::Null), PhoneAuthFailure::Cooldown(168.0));
        assert_eq!(
            of(429, "RATE_LIMITED", "wait", json!({ "retryAfterSec": 86400 })),
            PhoneAuthFailure::Cooldown(86400.0)
        );
        assert_eq!(
            of(429, "RATE_LIMITED", "wait", json!({ "retryAfterSec": "30" })),
            PhoneAuthFailure::Cooldown(30.0)
        );
        assert_eq!(of(409, "PHONE_TAKEN", "", Value::Null), PhoneAuthFailure::Taken);
        assert_eq!(of(401, "UNAUTHENTICATED", "", Value::Null), PhoneAuthFailure::PendingExpired);
        assert_eq!(of(500, "WHATEVER", "", Value::Null), PhoneAuthFailure::Unknown);
    }

    #[test]
    fn each_failure_has_its_line_and_the_rest_ask_to_try_again() {
        assert_eq!(phone_failure_line(PhoneAuthFailure::Invalid), OTP_INVALID);
        assert_eq!(phone_failure_line(PhoneAuthFailure::Cooldown(3.0)), TRY_AGAIN);
        assert_eq!(phone_failure_line(PhoneAuthFailure::TooMany), TRY_AGAIN);
    }
}
