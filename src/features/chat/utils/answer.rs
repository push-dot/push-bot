use serde_json::Value as Json;

use crate::features::chat::constants::NO_ANSWER;
use crate::features::chat::types::{ChatItem, RunNotice, ServerError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreditRefusal {
    RunningTurns,
    Balance,
}

pub fn credit_refusal(details: Option<&Json>) -> CreditRefusal {
    match details.and_then(|d| d.get("reason")).and_then(Json::as_str) {
        Some("RUNNING_TURNS") => CreditRefusal::RunningTurns,
        _ => CreditRefusal::Balance,
    }
}

pub fn usage_exhausted(error: &ServerError) -> bool {
    match error.code.as_str() {
        "FEATURE_DISABLED" => true,
        "INSUFFICIENT_CREDITS" => credit_refusal(error.details.as_ref()) == CreditRefusal::Balance,
        _ => false,
    }
}

pub fn own_action(error: &ServerError) -> bool {
    usage_exhausted(error) || matches!(error.code.as_str(), "CONSENT_REQUIRED" | "NEEDS_PERSON" | "SAMPLE_POSTING")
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
