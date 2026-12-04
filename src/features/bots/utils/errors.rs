use serde_json::Value as Json;

use crate::shared::api::errors::ApiFailure;
use crate::shared::utils::number::js_number;
use crate::features::bots::constants::{
    BOT_LIMIT_BODY_TAIL, CONFLICT_BODY, CONFLICT_TITLE, FALLBACK_BODY, FALLBACK_TITLE, LIMIT_BODY, LIMIT_BODY_MID, LIMIT_TITLE, PROTECTED_BODY, PROTECTED_TITLE,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotErrorKind {
    Limit,
    Protected,
    Conflict,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotErrorCopy {
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotReply {
    pub ok: bool,
    pub code: String,
    pub title: String,
    pub body: String,
}

pub fn ok_bot_reply() -> BotReply {
    BotReply {
        ok: true,
        code: String::new(),
        title: String::new(),
        body: String::new(),
    }
}

pub fn bot_error_kind(failure: Option<&ApiFailure>) -> BotErrorKind {
    match failure.map(|f| f.code.as_str()) {
        Some("BOT_LIMIT") => BotErrorKind::Limit,
        Some("DEFAULT_BOT_PROTECTED") => BotErrorKind::Protected,
        Some("REVISION_CONFLICT") => BotErrorKind::Conflict,
        _ => BotErrorKind::Other,
    }
}

fn as_number(value: Option<&Json>) -> f64 {
    match value {
        Some(Json::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Json::String(s)) => js_number(s),
        Some(Json::Bool(b)) => f64::from(u8::from(*b)),
        Some(Json::Null) => 0.0,
        _ => f64::NAN,
    }
}

fn as_text(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => String::new(),
        Some(Json::String(s)) => s.clone(),
        Some(Json::Number(n)) => n.as_f64().map_or_else(|| n.to_string(), |f| f.to_string()),
        Some(other) => other.to_string(),
    }
}

fn copy(title: &str, body: &str) -> BotErrorCopy {
    BotErrorCopy {
        title: title.into(),
        body: body.into(),
    }
}

fn limit_copy(failure: Option<&ApiFailure>) -> BotErrorCopy {
    let details = failure.and_then(|f| f.details.as_ref());
    let limit = as_number(details.and_then(|d| d.get("limit")));
    let plan = as_text(details.and_then(|d| d.get("plan")));
    if limit.is_finite() && limit.fract() == 0.0 && !plan.is_empty() {
        return copy(LIMIT_TITLE, &format!("{plan}{LIMIT_BODY_MID}{limit}{BOT_LIMIT_BODY_TAIL}"));
    }
    copy(LIMIT_TITLE, LIMIT_BODY)
}

pub fn bot_error_copy(failure: Option<&ApiFailure>) -> BotErrorCopy {
    match bot_error_kind(failure) {
        BotErrorKind::Limit => limit_copy(failure),
        BotErrorKind::Protected => copy(PROTECTED_TITLE, PROTECTED_BODY),
        BotErrorKind::Conflict => copy(CONFLICT_TITLE, CONFLICT_BODY),
        BotErrorKind::Other => copy(FALLBACK_TITLE, FALLBACK_BODY),
    }
}

pub fn bot_reply_of(failure: Option<&ApiFailure>) -> BotReply {
    let BotErrorCopy { title, body } = bot_error_copy(failure);
    BotReply {
        ok: false,
        code: failure.map_or("UNKNOWN".into(), |f| f.code.clone()),
        title,
        body,
    }
}
