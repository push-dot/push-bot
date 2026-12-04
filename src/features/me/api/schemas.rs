use serde_json::Value as Json;

use crate::shared::api::contract::read::{flag, list, opt_number, opt_text, text};
use crate::features::me::Career;

pub fn careers(v: &Json) -> Vec<Career> {
    list(v.get("careers"), |c| {
        Some(Career {
            company: text(c, "company"),
            role: text(c, "role"),
            started_on: opt_text(c, "startedOn"),
            ended_on: opt_text(c, "endedOn"),
            description: text(c, "description"),
        })
    })
}

pub fn skills(v: &Json) -> Vec<String> {
    list(v.get("skills"), |s| s.as_str().map(str::to_string))
}

pub fn tenure(v: &Json) -> Option<f64> {
    opt_number(v, "tenureYears")
}

pub fn has_avatar(v: &Json) -> bool {
    v.get("avatarUrl").and_then(Json::as_str).is_some_and(|a| !a.is_empty())
}

pub fn on(v: &Json, name: &str) -> bool {
    flag(v, name)
}

pub fn user_id(v: &Json) -> String {
    text(v, "userId")
}
