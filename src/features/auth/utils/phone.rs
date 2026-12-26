use serde_json::Value;

use crate::shared::api::errors::ApiFailure;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::constants::{COOLDOWN_FALLBACK_SEC, HOUR_SEC, TOO_MANY_ATTEMPTS, TOO_MANY_REQUESTS};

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
    Limit { wait: f64, daily: bool },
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
            PhoneAuthFailure::Limit { .. } => "limit",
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
            let wait = if wait.is_finite() && wait > 0.0 { wait } else { COOLDOWN_FALLBACK_SEC };
            let capped = failure.message == TOO_MANY_REQUESTS;
            if capped || wait >= HOUR_SEC {
                PhoneAuthFailure::Limit { wait, daily: capped }
            } else {
                PhoneAuthFailure::Cooldown(wait)
            }
        }
        _ => PhoneAuthFailure::Unknown,
    }
}

fn limit_line(language: &str, wait: f64, daily: bool) -> String {
    if wait < HOUR_SEC {
        let seconds = wait.ceil() as u64;
        let time = format!("{}:{:02}", seconds / 60, seconds % 60);
        return catalog_text(language, "auth.otp.countdown", &[("time", &time)]);
    }
    let hours = (wait / HOUR_SEC).ceil() as u64;
    let key = if hours == 1 { "shared.phone.waitHour" } else { "shared.phone.waitHours" };
    let again = catalog_text(language, key, &[("hours", &hours.to_string())]);
    if daily {
        format!("{} {again}", catalog_text(language, "shared.phone.dailyUsed", &[]))
    } else {
        again
    }
}

pub fn phone_failure_line_in(language: &str, failure: PhoneAuthFailure) -> String {
    if let PhoneAuthFailure::Limit { wait, daily } = failure {
        return limit_line(language, wait, daily);
    }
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
    use crate::shared::utils::catalog::catalog_text;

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
            PhoneAuthFailure::Limit { wait: 86400.0, daily: false }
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
        assert_eq!(
            phone_failure_line_in("ko", PhoneAuthFailure::Invalid),
            catalog_text("ko", "auth.otp.invalid", &[])
        );
        assert_eq!(
            phone_failure_line_in("ko", PhoneAuthFailure::Cooldown(3.0)),
            catalog_text("ko", "common.tryAgainLater", &[])
        );
        assert_eq!(
            phone_failure_line_in("ko", PhoneAuthFailure::TooMany),
            catalog_text("ko", "common.tryAgainLater", &[])
        );
    }
}
