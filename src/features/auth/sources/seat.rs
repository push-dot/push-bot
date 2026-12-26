use serde_json::{json, Value};

use super::Auth;
use crate::features::auth::{needs_terms, phone_verified, status_of, BotAccessStatus};

pub struct Held {
    pub terms: Value,
    pub access: Value,
    pub refusal: Option<String>,
}

pub enum NextSeat {
    Terms,
    Contact,
    Waiting,
    Read(Value),
    Join,
}

pub fn keep(auth: &mut Auth, value: &Value) {
    auth.held = held_of(value);
}

pub fn note_agreed(auth: &mut Auth, body: Option<&Value>, invite: bool) {
    let absent = match body {
        Some(value) => {
            keep(auth, value);
            value.get("terms").is_none() || value.get("botAccess").is_none()
        }
        None => {
            auth.held = None;
            true
        }
    };
    auth.redeem_next = invite && auth.held.is_none() && absent;
}

pub fn held_of(value: &Value) -> Option<Held> {
    let terms = value.get("terms")?;
    let access = value.get("botAccess")?;
    let mut refusal = None;
    if let Some(error) = value.get("botAccessError").filter(|error| !error.is_null()) {
        let code = error.get("code").and_then(Value::as_str)?;
        if !matches!(code, "PHONE_REQUIRED" | "TERMS_REQUIRED" | "FORBIDDEN" | "INTERNAL") {
            return None;
        }
        refusal = Some(code.to_string());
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
        refusal,
    })
}

pub fn decide(held: &Held) -> NextSeat {
    match held.refusal.as_deref() {
        Some("PHONE_REQUIRED") => return NextSeat::Contact,
        Some("TERMS_REQUIRED" | "FORBIDDEN" | "INTERNAL") => return NextSeat::Join,
        _ => {}
    }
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
