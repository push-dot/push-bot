use serde_json::Value as Json;

use super::answer::{answered, no_answer, own_action, stopped};
use super::reducer::{cancel_tools_for_card, empty_chat, reduce_with};
use super::resume::IDLE;
use super::sse::event_of;
use crate::features::a2ui::{is_open_card, surface_of, CardInput};
use crate::features::chat::constants::{REREAD_DELAYS_MS, REREAD_MAX_MS};
use crate::features::chat::types::{ChatAction, ChatItem, ChatState, Frame, Link, Liveness, Run, StreamEvent, ToolAnswer};
use crate::shared::api::contract::{Live, Turn};

fn as_frame(turn: &Turn, event: &Json) -> Option<StreamEvent> {
    let mut event = event.clone();
    event.as_object_mut()?.insert("turn".into(), Json::String(turn.id.clone()));
    event_of(&event)
}

fn is_live(turn: &Turn, live: Option<&Live>) -> bool {
    live.is_some_and(|l| l.turn_id == turn.id)
}

fn replay(s: ChatState, turn: &Turn, live: Option<&Live>) -> ChatState {
    let mut with_user = s;
    if let Some(user) = turn
        .user
        .as_ref()
        .filter(|u| !u.text.is_empty() || u.attachments.iter().any(|a| a.unread_reason.is_some()))
    {
        with_user.items.push(ChatItem::User {
            id: user.message_id.clone(),
            text: user.text.clone(),
            chips: None,
            attachments: user.attachments.clone(),
        });
    }
    let events: Vec<&Json> = match live.filter(|_| is_live(turn, live)) {
        Some(live) => turn
            .events
            .iter()
            .filter(|e| e.get("seq").and_then(Json::as_f64).is_some_and(|seq| seq <= live.last_seq))
            .collect(),
        None => turn.events.iter().collect(),
    };
    let user_count = with_user.items.len();
    let opened = ChatState {
        link: Link::Open {
            turn: Some(turn.id.clone()),
            seq: None,
            retries: 0,
            resend: false,
        },
        ..with_user
    };
    let mut streamed = events
        .iter()
        .filter(|e| e.get("type").and_then(Json::as_str) != Some("status"))
        .filter_map(|e| as_frame(turn, e))
        .fold(opened, |acc, ev| reduce_with(&acc, &ChatAction::Frame(ev), true));
    if let Some(assistant) = turn.assistant.as_ref() {
        for item in &mut streamed.items[user_count..] {
            if let ChatItem::AgentText { message_id, .. } = item {
                *message_id = Some(assistant.message_id.clone());
            }
        }
    }
    let spoke = streamed.items[user_count..].iter().any(|i| matches!(i, ChatItem::AgentText { .. }));
    let mut played = streamed;
    if let Some(assistant) = turn.assistant.as_ref().filter(|a| !a.text.is_empty() && !spoke) {
        played.items.push(ChatItem::AgentText {
            id: format!("{}:reply", turn.id),
            text: assistant.text.clone(),
            sources: None,
            undo: None,
            message_id: Some(assistant.message_id.clone()),
        });
    }
    mark_rejected_tools(turn, &mut played.items);
    apply_stored_option(turn, &mut played.items[user_count..]);
    let Some(assistant) = turn.assistant.as_ref() else { return played };
    if is_live(turn, live) || !matches!(played.link, Link::Open { .. }) {
        return played;
    }
    let last = events.last();
    let done = StreamEvent {
        seq: Some(last.and_then(|e| e.get("seq")).and_then(Json::as_f64).unwrap_or(0.0) + 1.0),
        at: Some(last.and_then(|e| e.get("at")).and_then(Json::as_str).unwrap_or(&turn.created_at).to_string()),
        turn: Some(turn.id.clone()),
        frame: Frame::Done {
            operation: Json::Null,
            awaiting: None,
            sources: Some(assistant.sources.clone()),
        },
    };
    reduce_with(&played, &ChatAction::Frame(done), true)
}

fn resolved_status(status: &str) -> bool {
    ["APPROVED", "REJECTED", "RESOLVED", "EXPIRED"]
        .iter()
        .any(|resolved| status.eq_ignore_ascii_case(resolved))
}

fn answer_status<'a>(turn: &'a Turn, card_id: &str) -> Option<&'a str> {
    let answer = turn.answer.as_ref()?;
    let id = answer.get("id").or_else(|| answer.get("cardId")).and_then(Json::as_str);
    if id.is_some_and(|id| id != card_id) {
        return None;
    }
    answer.get("status")?.as_str()
}

fn apply_stored_option(turn: &Turn, items: &mut [ChatItem]) {
    let Some(answer) = turn.answer.as_ref() else { return };
    let Some(id) = answer.get("approvalId").and_then(Json::as_str) else { return };
    let Some(option) = answer.get("optionId").and_then(Json::as_str) else {
        return;
    };
    let Some(tool_answer) = ToolAnswer::of_option(option) else { return };
    for item in items.iter_mut() {
        if let ChatItem::ToolAction { card, answer } = item {
            if card.id == id {
                *answer = Some(tool_answer);
            }
        }
    }
}

fn mark_rejected_tools(turn: &Turn, items: &mut [ChatItem]) {
    let cards: Vec<(usize, String, String)> = items
        .iter()
        .enumerate()
        .filter_map(|(at, item)| match item {
            ChatItem::ToolAction { card, .. } => Some((at, card.id.clone(), card.tool.clone())),
            _ => None,
        })
        .collect();
    for (_, id, _) in cards {
        let rejected = answer_status(turn, &id).is_some_and(|status| status.eq_ignore_ascii_case("REJECTED"));
        if rejected {
            let updated = cancel_tools_for_card(items, &id);
            items.clone_from_slice(&updated);
        }
    }
}

fn is_open(turn: &Turn, item: &ChatItem) -> bool {
    if let ChatItem::ToolAction { card, answer } = item {
        return answer.is_none() && !resolved_status(&turn.status) && !answer_status(turn, &card.id).is_some_and(resolved_status);
    }
    let ChatItem::Surface { id, kind, messages } = item else { return false };
    let card = CardInput {
        surface_id: id.clone(),
        kind: kind.clone(),
        messages: Json::Array(messages.clone()).to_string(),
    };
    surface_of(&card).is_ok_and(|surface| is_open_card(&surface))
}

fn waiting_run(turn: Option<&Turn>, items: &[ChatItem]) -> Run {
    let Some(turn) = turn.filter(|t| t.status != "FAILED" && t.status != "CANCELLED") else {
        return IDLE;
    };
    let card_id = turn
        .events
        .iter()
        .filter(|e| e.get("type").and_then(Json::as_str) == Some("status") && e.get("phase").and_then(Json::as_str) == Some("waiting"))
        .filter_map(|e| e.get("cardId").and_then(Json::as_str))
        .last();
    let open: Vec<&ChatItem> = items.iter().filter(|i| is_open(turn, i)).collect();
    let card = open.iter().find(|x| Some(x.id()) == card_id).or(open.last());
    match card {
        Some(card) => Run::Awaiting {
            awaiting: None,
            surface_id: Some(card.id().to_string()),
        },
        None => IDLE,
    }
}

fn running_turn(turn: &Turn) -> Run {
    Run::Running {
        started_at: crate::features::chat::types::date_ms(&turn.created_at),
        status: None,
        waiting_on: None,
        after: turn.user.as_ref().map(|user| user.message_id.clone()),
    }
}

fn pending(status: &str) -> bool {
    status.eq_ignore_ascii_case("PENDING") || status.eq_ignore_ascii_case("RUNNING")
}

fn next_reread(previous: f64) -> f64 {
    if previous <= 0.0 {
        REREAD_DELAYS_MS[0]
    } else if previous < REREAD_DELAYS_MS[1] {
        REREAD_DELAYS_MS[1]
    } else if previous < REREAD_DELAYS_MS[2] {
        REREAD_DELAYS_MS[2]
    } else {
        REREAD_MAX_MS
    }
}

fn apply_unanswered(items: &mut Vec<ChatItem>, turn: &Turn) {
    let Some(at) = items.iter().rposition(|item| matches!(item, ChatItem::User { .. })) else {
        return;
    };
    let from = at + 1;
    if stopped(items, from) {
        return;
    }
    if turn.status.eq_ignore_ascii_case("FAILED") {
        if items
            .iter()
            .skip(from)
            .any(|item| matches!(item, ChatItem::Error { error, .. } if own_action(error)))
        {
            return;
        }
        if let Some(ChatItem::Error { retry, retry_turn, .. }) = items.iter_mut().skip(from).rev().find(|item| matches!(item, ChatItem::Error { .. })) {
            *retry = true;
            *retry_turn = Some(turn.id.clone());
            return;
        }
        items.push(no_answer(Some(&turn.id)));
        return;
    }
    if !answered(items, from) {
        items.push(no_answer(Some(&turn.id)));
    }
}

pub fn restore_turns(turns: &[Turn], live: Option<&Live>) -> ChatState {
    restore_turns_with(turns, live, 0.0, Liveness::default())
}

pub fn restore_turns_with(turns: &[Turn], live: Option<&Live>, previous_reread: f64, previous: Liveness) -> ChatState {
    let Some((newest, rest)) = turns.split_first() else { return empty_chat() };
    let earlier = rest.iter().rev().fold(empty_chat(), |acc, turn| replay(acc, turn, live));
    let earlier_count = earlier.items.len();
    let s = replay(earlier, newest, live);
    let live_now = is_live(newest, live);
    let is_pending = pending(&newest.status);
    let mut run = waiting_run(Some(newest), &s.items[earlier_count..]);
    let mut reread_ms = 0.0;
    if live_now || is_pending {
        run = running_turn(newest);
    }
    if is_pending && !live_now {
        reread_ms = next_reread(previous_reread);
    }
    let mut items = s.items;
    if !live_now && !is_pending {
        apply_unanswered(&mut items, newest);
    }
    let mut liveness = Liveness {
        turn: Some(newest.id.clone()),
        reread_ms,
        reread_key: previous.reread_key + if reread_ms > 0.0 { 1.0 } else { 0.0 },
        reconnect_since: previous.reconnect_since,
        stream_gone_turn: previous.stream_gone_turn.clone(),
        ..Liveness::default()
    };
    if previous.slow && matches!(run, Run::Running { .. }) {
        liveness.slow = true;
        liveness.last_event_at = previous.last_event_at;
        liveness.last_lost_read_at = previous.last_lost_read_at;
        liveness.reread_ms = crate::features::chat::constants::ANSWER_LOST_MS;
        liveness.reread_key = previous.reread_key + 1.0;
    }
    ChatState {
        run,
        items,
        link: Link::Closed,
        reconnecting_banner: false,
        reconnect_failures: 0,
        reconnect_started_at: None,
        language: s.language.clone(),
        liveness,
    }
}

pub fn message_ids_of(turn: &Turn) -> Vec<String> {
    turn.user
        .iter()
        .map(|u| u.message_id.clone())
        .chain(turn.assistant.iter().map(|a| a.message_id.clone()))
        .collect()
}
