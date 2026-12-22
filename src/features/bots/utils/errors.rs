use crate::features::bots::api::plan_limit;
use crate::shared::api::errors::ApiFailure;
use crate::shared::utils::catalog::catalog_text;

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

fn copy(title: &str, body: &str) -> BotErrorCopy {
    BotErrorCopy {
        title: title.into(),
        body: body.into(),
    }
}

fn limit_copy(language: &str, failure: Option<&ApiFailure>) -> BotErrorCopy {
    let title = catalog_text(language, "bot.error.limitTitle", &[]);
    if let Some((limit, plan)) = plan_limit(failure) {
        let limit = limit.to_string();
        return copy(&title, &catalog_text(language, "bot.error.limitBody", &[("plan", &plan), ("limit", &limit)]));
    }
    copy(&title, &catalog_text(language, "bot.error.limitReached", &[]))
}

pub fn bot_error_copy(language: &str, failure: Option<&ApiFailure>) -> BotErrorCopy {
    match bot_error_kind(failure) {
        BotErrorKind::Limit => limit_copy(language, failure),
        BotErrorKind::Protected => copy(
            &catalog_text(language, "bot.error.protectedTitle", &[]),
            &catalog_text(language, "bot.error.protectedBody", &[]),
        ),
        BotErrorKind::Conflict => copy(
            &catalog_text(language, "bot.error.conflictTitle", &[]),
            &catalog_text(language, "bot.error.conflictBody", &[]),
        ),
        BotErrorKind::Other => copy(
            &catalog_text(language, "chat.error.failed", &[]),
            &catalog_text(language, "chat.error.tryLater", &[]),
        ),
    }
}

pub fn bot_reply_of(language: &str, failure: Option<&ApiFailure>) -> BotReply {
    let BotErrorCopy { title, body } = bot_error_copy(language, failure);
    BotReply {
        ok: false,
        code: failure.map_or("UNKNOWN".into(), |f| f.code.clone()),
        title,
        body,
    }
}
