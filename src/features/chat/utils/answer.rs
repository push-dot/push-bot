use crate::features::chat::constants::NO_ANSWER;
use crate::features::chat::types::{ChatItem, RunNotice, ServerError};

pub fn own_action(error: &ServerError) -> bool {
    matches!(
        error.code.as_str(),
        "FEATURE_DISABLED" | "INSUFFICIENT_CREDITS" | "CONSENT_REQUIRED" | "NEEDS_PERSON"
    )
}

pub fn answered(items: &[ChatItem], from: usize) -> bool {
    items.iter().skip(from).any(|item| {
        matches!(
            item,
            ChatItem::AgentText { .. }
                | ChatItem::ToolAction { .. }
                | ChatItem::EvidenceDraft { .. }
                | ChatItem::Surface { .. }
                | ChatItem::File { .. }
                | ChatItem::CodeSession { .. }
                | ChatItem::Handover { .. }
                | ChatItem::Vault(_)
                | ChatItem::Error { .. }
                | ChatItem::Notice {
                    notice: RunNotice::Stopped { .. },
                    ..
                }
        )
    })
}

pub fn stopped(items: &[ChatItem], from: usize) -> bool {
    items.iter().skip(from).any(|item| {
        matches!(
            item,
            ChatItem::Notice {
                notice: RunNotice::Stopped { .. },
                ..
            }
        )
    })
}

pub fn no_answer(turn: Option<&str>) -> ChatItem {
    ChatItem::Error {
        id: format!("no-answer-{}", turn.unwrap_or_default()),
        error: ServerError {
            code: NO_ANSWER.into(),
            message: String::new(),
            user_message: String::new(),
            details: None,
        },
        retry: true,
        retry_turn: turn.map(str::to_string),
    }
}
