use super::thread::{awaiting_text, Mascot, STORED_THINKING};
use crate::features::chat::types::{ChatItem, ChatState, Run, ToolAnswer};
use crate::shared::utils::catalog::catalog_text;

fn card_answered(items: &[ChatItem], id: &str) -> bool {
    items.iter().any(|item| match item {
        ChatItem::ToolAction { card, answer } => card.id == id && answer.is_some(),
        _ => false,
    })
}

pub(super) fn row_left_by_an_answered_card(items: &[ChatItem], at: usize) -> bool {
    let ChatItem::Tool(tool) = &items[at] else {
        return false;
    };
    let new_turn = |item: &ChatItem| matches!(item, ChatItem::User { .. });
    let from = items[..at].iter().rposition(new_turn).map_or(0, |user| user + 1);
    let to = items[at..].iter().position(new_turn).map_or(items.len(), |user| at + user);
    items[from..to].iter().any(|item| match item {
        ChatItem::ToolAction { card, answer: Some(answer) } if card.tool == tool.name => match tool.status.as_str() {
            "waiting" => true,
            "running" | "cancelled" => *answer == ToolAnswer::Rejected,
            _ => false,
        },
        _ => false,
    })
}

pub(super) fn status_of(language: &str, s: &ChatState) -> (String, Mascot) {
    match &s.run {
        Run::Awaiting { awaiting: Some(awaiting), .. } => (awaiting_text(language, *awaiting), Mascot::Help),
        Run::Running { status, waiting_on, .. } => match status.as_ref().filter(|_| !waiting_on.as_ref().is_some_and(|id| card_answered(&s.items, id))) {
            Some(st) if waiting_on.is_some() => (st.text.clone(), Mascot::Help),
            _ if s.liveness.slow && status.as_ref().is_none_or(|st| st.ahead.is_none()) => (catalog_text(language, "chat.status.slow", &[]), Mascot::Work),
            None => (catalog_text(language, "chat.status.thinking", &[]), Mascot::Think),
            Some(st) if STORED_THINKING.contains(&st.text.as_str()) => (catalog_text(language, "chat.status.thinking", &[]), Mascot::Think),
            Some(st) => match st.ahead {
                Some(ahead) if ahead > 0.0 => {
                    let queue = catalog_text(language, "chat.status.queue", &[]);
                    let ahead = ahead.to_string();
                    (
                        catalog_text(language, "chat.status.queueAhead", &[("queue", &queue), ("n", &ahead)]),
                        Mascot::Idle,
                    )
                }
                Some(_) => (catalog_text(language, "chat.status.queue", &[]), Mascot::Idle),
                None => (st.text.strip_suffix('…').unwrap_or(&st.text).into(), Mascot::Work),
            },
        },
        _ => (String::new(), Mascot::Idle),
    }
}
