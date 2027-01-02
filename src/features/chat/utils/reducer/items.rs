use crate::features::a2ui::{is_open_card, surface_of, with_model, CardInput};
use crate::features::chat::types::{Awaiting, ChatItem, ChatState, EvidenceAnswer, HandoverStatus, ToolAnswer, ToolItem, ToolState, VaultCard};
use crate::features::vault::{STATUS_EXPIRED, STATUS_PENDING};
use serde_json::{json, Value as Json};

pub(super) fn last_index(items: &[ChatItem], matches: impl Fn(&ChatItem) -> bool) -> Option<usize> {
    items.iter().rposition(matches)
}

fn merge_surface(current: &ChatItem, next: &ChatItem) -> Option<ChatItem> {
    let (ChatItem::Surface { id, messages, .. }, ChatItem::Surface { kind, messages: more, .. }) = (current, next) else {
        return None;
    };
    let fresh = more.iter().filter(|m| m.get("createSurface").is_none() || !m.is_object()).cloned();
    Some(ChatItem::Surface {
        id: id.clone(),
        kind: kind.clone(),
        messages: messages.iter().cloned().chain(fresh).collect(),
    })
}

pub(super) fn upsert(items: &[ChatItem], item: ChatItem) -> Vec<ChatItem> {
    let mut out = items.to_vec();
    match items.iter().position(|x| x.id() == item.id()) {
        None => out.push(item),
        Some(i) => out[i] = merge_surface(&items[i], &item).unwrap_or(item),
    }
    out
}

pub(super) fn upsert_vault(items: &[ChatItem], card: &VaultCard) -> Vec<ChatItem> {
    let answered = items
        .iter()
        .any(|x| matches!(x, ChatItem::Vault(old) if old.id == card.id && old.status != STATUS_PENDING))
        && card.status == STATUS_PENDING;
    if answered {
        return items.to_vec();
    }
    upsert(items, ChatItem::Vault(card.clone()))
}

pub(super) fn last_surface_id(s: &ChatState, after: Option<&str>) -> Option<String> {
    let from = match after {
        None => 0,
        Some(after) => s.items.iter().position(|x| x.id() == after).map_or(0, |i| i + 1),
    };
    let at = last_index(&s.items, |x| {
        matches!(x, ChatItem::Surface { .. } | ChatItem::ToolAction { .. } | ChatItem::EvidenceDraft { .. })
    })?;
    (at >= from).then(|| s.items[at].id().to_string())
}

pub(super) fn open_surface(items: &[ChatItem], id: &str) -> bool {
    items.iter().any(|item| {
        let ChatItem::Surface {
            id: surface_id,
            kind,
            messages,
        } = item
        else {
            return false;
        };
        if surface_id != id {
            return false;
        }
        let card = CardInput {
            surface_id: surface_id.clone(),
            kind: kind.clone(),
            messages: Json::Array(messages.clone()).to_string(),
        };
        surface_of(&card).is_ok_and(|surface| is_open_card(&surface))
    })
}

pub(super) fn with_sources(items: &[ChatItem], sources: &Option<Vec<crate::features::chat::types::Attachment>>) -> Vec<ChatItem> {
    let mut out = items.to_vec();
    let Some(sources) = sources.as_ref().filter(|s| !s.is_empty()) else {
        return out;
    };
    if let Some(at) = last_index(items, |x| matches!(x, ChatItem::AgentText { .. } | ChatItem::User { .. })) {
        if let ChatItem::AgentText { sources: line, .. } = &mut out[at] {
            *line = Some(sources.clone());
        }
    }
    out
}

pub(super) fn patch_model(items: &[ChatItem], surface_id: &str, values: &[(&str, Json)]) -> Vec<ChatItem> {
    items
        .iter()
        .map(|x| match x {
            ChatItem::Surface { id, kind, messages } if id == surface_id => ChatItem::Surface {
                id: id.clone(),
                kind: kind.clone(),
                messages: with_model(messages, surface_id, values),
            },
            other => other.clone(),
        })
        .collect()
}

pub(super) fn set_tool_answer(items: &[ChatItem], id: &str, answer: Option<ToolAnswer>) -> Vec<ChatItem> {
    items
        .iter()
        .map(|item| match item {
            ChatItem::ToolAction { card, .. } if card.id == id => ChatItem::ToolAction { card: card.clone(), answer },
            other => other.clone(),
        })
        .collect()
}

pub(super) fn set_handover(items: &[ChatItem], operation_id: &str, status: HandoverStatus, error: String) -> Vec<ChatItem> {
    items
        .iter()
        .map(|item| match item {
            ChatItem::Handover {
                operation_id: id,
                status: current,
                ..
            } if id == operation_id
                && matches!(current, HandoverStatus::Waiting | HandoverStatus::Sending)
                && !(status == HandoverStatus::Sending && *current == HandoverStatus::Sending) =>
            {
                ChatItem::Handover {
                    id: format!("handover-{operation_id}"),
                    operation_id: operation_id.into(),
                    status,
                    error: error.clone(),
                }
            }
            other => other.clone(),
        })
        .collect()
}

pub(super) fn set_evidence_answer(items: &[ChatItem], id: &str, answer: Option<EvidenceAnswer>) -> Vec<ChatItem> {
    items
        .iter()
        .map(|item| match item {
            ChatItem::EvidenceDraft { card, .. } if card.id == id => ChatItem::EvidenceDraft { card: card.clone(), answer },
            other => other.clone(),
        })
        .collect()
}

pub(super) fn expire_vault(items: &[ChatItem], request_id: Option<&str>) -> Vec<ChatItem> {
    items
        .iter()
        .map(|item| match item {
            ChatItem::Vault(card) if card.status == STATUS_PENDING && request_id.is_none_or(|id| id == card.request_id) => ChatItem::Vault(VaultCard {
                status: STATUS_EXPIRED.into(),
                ..card.clone()
            }),
            other => other.clone(),
        })
        .collect()
}

pub(crate) fn cancel_tools_for_card(items: &[ChatItem], card_id: &str) -> Vec<ChatItem> {
    let Some(card_at) = items
        .iter()
        .position(|item| matches!(item, ChatItem::ToolAction { card, .. } if card.id == card_id))
    else {
        return items.to_vec();
    };
    let ChatItem::ToolAction { card, .. } = &items[card_at] else {
        return items.to_vec();
    };
    let from = items[..card_at]
        .iter()
        .rposition(|item| matches!(item, ChatItem::User { .. }))
        .map_or(0, |at| at + 1);
    let target = items[from..card_at]
        .iter()
        .rposition(|item| matches!(item, ChatItem::Tool(tool) if tool.name == card.tool && tool.state == ToolState::Err && !tool.status_explicit))
        .map(|at| from + at);
    let Some(target) = target else {
        return items.to_vec();
    };
    items
        .iter()
        .enumerate()
        .map(|(index, item)| match item {
            ChatItem::Tool(tool) if index == target => ChatItem::Tool(ToolItem {
                status: "cancelled".into(),
                ..tool.clone()
            }),
            other => other.clone(),
        })
        .collect()
}

pub(super) fn answer_items(items: &[ChatItem], id: &str, picked: &[String]) -> Vec<ChatItem> {
    let closed = patch_model(items, id, &[("open", json!(false)), ("picked", json!(picked))]);
    let answer = picked.first().and_then(|option| ToolAnswer::of_option(option));
    let items = set_tool_answer(&closed, id, answer);
    let items = if answer == Some(ToolAnswer::Rejected) {
        cancel_tools_for_card(&items, id)
    } else {
        items
    };
    if picked.is_empty() {
        expire_vault(&items, Some(id))
    } else {
        items
    }
}

pub(super) fn status_answer(items: &[ChatItem], id: &str, status: &str) -> Vec<ChatItem> {
    match ToolAnswer::of_status(status) {
        Some(answer) => {
            let items = set_tool_answer(items, id, Some(answer));
            if answer == ToolAnswer::Rejected {
                cancel_tools_for_card(&items, id)
            } else {
                items
            }
        }
        None => items.to_vec(),
    }
}

pub(super) fn awaiting_of(items: &[ChatItem], surface_id: &str) -> Awaiting {
    let choice = items
        .iter()
        .any(|x| matches!(x, ChatItem::Surface { id, kind, .. } if id == surface_id && kind == "choice"));
    if choice {
        Awaiting::Choice
    } else {
        Awaiting::Approval
    }
}
