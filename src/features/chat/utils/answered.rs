use serde_json::Value as Json;

use super::thread::{awaiting_text, Mascot, STORED_THINKING};
use crate::features::a2ui::{surface_of, CardInput};
use crate::features::chat::types::{ChatItem, ChatState, Run, ToolAnswer};
use crate::shared::utils::catalog::catalog_text;

fn card_of(item: &ChatItem) -> Option<(&str, Option<ToolAnswer>)> {
    match item {
        ChatItem::ToolAction { card, answer } => Some((&card.id, *answer)),
        ChatItem::Surface { id, kind, messages } if kind == "approval" => Some((id, surface_answer(id, kind, messages))),
        _ => None,
    }
}

fn surface_answer(id: &str, kind: &str, messages: &[Json]) -> Option<ToolAnswer> {
    let surface = surface_of(&CardInput {
        surface_id: id.into(),
        kind: kind.into(),
        messages: Json::from(messages).to_string(),
    })
    .ok()?;
    if surface.model.get("open").and_then(Json::as_bool) != Some(false) {
        return None;
    }
    Some(match surface.model.pointer("/picked/0").and_then(Json::as_str) {
        Some("approve" | "approve_always") => ToolAnswer::Approved,
        Some("reject") => ToolAnswer::Rejected,
        _ => ToolAnswer::Resolved,
    })
}

fn card_answered(items: &[ChatItem], id: &str) -> bool {
    items
        .iter()
        .filter(|item| matches!(item, ChatItem::ToolAction { .. } | ChatItem::Surface { .. }) && item.id() == id)
        .filter_map(card_of)
        .any(|(_, answer)| answer.is_some())
}

pub(super) fn row_left_by_an_answered_card(items: &[ChatItem], at: usize) -> bool {
    let ChatItem::Tool(tool) = &items[at] else {
        return false;
    };
    if tool.status == "done" || tool.status == "failed" {
        return false;
    }
    let new_turn = |item: &ChatItem| matches!(item, ChatItem::User { .. });
    let from = items[..at].iter().rposition(new_turn).map_or(0, |user| user + 1);
    let to = items[at..].iter().position(new_turn).map_or(items.len(), |user| at + user);
    let declined = || {
        items[from..to]
            .iter()
            .filter_map(card_of)
            .any(|(_, answer)| answer == Some(ToolAnswer::Rejected))
    };
    if tool.status == "cancelled" && declined() {
        return true;
    }
    let asked = items[at + 1..to].iter().take_while(|item| !matches!(item, ChatItem::Tool(_))).find_map(card_of);
    let ran_again = || {
        items[at + 1..to]
            .iter()
            .any(|item| matches!(item, ChatItem::Tool(later) if later.name == tool.name))
    };
    match asked.and_then(|(_, answer)| answer) {
        Some(ToolAnswer::Rejected) => true,
        Some(_) => tool.status == "waiting" || ran_again(),
        None => false,
    }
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
