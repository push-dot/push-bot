use serde_json::{json, Value};

use super::Auth;
use crate::features::auth::{needs_terms, phone_verified, status_of, BotAccessStatus};

pub struct Held {
    pub terms: Value,
    pub access: Value,
}

pub enum NextSeat {
    Terms,
    Contact,
    Waiting,
    Read(Value),
}

pub fn keep(auth: &mut Auth, value: &Value) {
    auth.held = held_of(value);
}

pub fn held_of(value: &Value) -> Option<Held> {
    let terms = value.get("terms")?;
    let access = value.get("botAccess")?;
    if let Some(error) = value.get("botAccessError").filter(|error| !error.is_null()) {
        let code = error.get("code").and_then(Value::as_str)?;
        if !matches!(code, "PHONE_REQUIRED" | "TERMS_REQUIRED" | "FORBIDDEN" | "INTERNAL") {
            return None;
        }
    }
    if !access.is_null() {
        let status = access.get("status").and_then(Value::as_str)?;
        if !matches!(status, "ADMITTED" | "NONE" | "WAITLISTED") {
            return None;
        }
    }
    Some(Held {
        terms: terms.clone(),
        access: access.clone(),
    })
}

pub fn decide(held: &Held) -> NextSeat {
    let needed = needs_terms(&json!({ "terms": held.terms }));
    if held.access.is_null() {
        return if needed { NextSeat::Terms } else { NextSeat::Waiting };
    }
    let unverified = status_of(&held.access) != BotAccessStatus::Admitted && !phone_verified(&held.access);
    if needed && unverified {
        return NextSeat::Contact;
    }
    if needed {
        return NextSeat::Terms;
    }
    NextSeat::Read(held.access.clone())
}
