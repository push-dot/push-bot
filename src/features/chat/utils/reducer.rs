use super::resume::{close_link, IDLE};
use crate::features::chat::constants::{ANSWER_LOST_MS, ANSWER_SLOW_MS, RECONNECT_BANNER_MS, STREAM_PARSE, STREAM_SILENT_MS};
use crate::features::chat::types::{
    date_ms, ChatAction, ChatItem, ChatState, CloseReason, EvidenceAnswer, Frame, HandoverStatus, Link, Liveness, Run, StreamEvent, ToolAnswer, VaultCard,
};
use crate::features::vault::{STATUS_EXPIRED, STATUS_PENDING};
use serde_json::json;

mod items;
pub(crate) use items::cancel_tools_for_card;
use items::{
    answer_items, awaiting_of, expire_vault, last_index, last_surface_id, open_surface, patch_model, set_evidence_answer, set_handover, set_tool_answer,
    status_answer, upsert, upsert_vault, with_sources,
};
mod events;
use events::{apply_event, at_of, stop};

pub fn empty_chat() -> ChatState {
    ChatState {
        items: vec![],
        run: IDLE,
        link: Link::Closed,
        reconnecting_banner: false,
        reconnect_failures: 0,
        reconnect_started_at: None,
        language: "en".into(),
        liveness: Default::default(),
    }
}

pub fn empty_chat_in(language: &str) -> ChatState {
    ChatState {
        language: language.into(),
        ..empty_chat()
    }
}

fn open_link(turn: Option<String>, seq: Option<f64>, retries: usize, resend: bool) -> Link {
    Link::Open { turn, seq, retries, resend }
}

fn is_fresh(link: &Link, ev: &StreamEvent) -> bool {
    let (turn, seq) = match link {
        Link::Open { turn, seq, .. } => (turn, *seq),
        Link::Resume { turn, seq, .. } => (turn, Some(*seq)),
        _ => return true,
    };
    match (ev.seq, seq) {
        (Some(ev_seq), Some(seq)) if ev.turn.is_some() && ev.turn == *turn => ev_seq > seq,
        _ => true,
    }
}

fn running(s: &ChatState, started_at: f64) -> Run {
    match &s.run {
        run @ Run::Running { .. } => run.clone(),
        _ => Run::Running {
            started_at,
            status: None,
            waiting_on: None,
            after: s.items.last().map(|i| i.id().to_string()),
        },
    }
}

fn with_items(s: &ChatState, items: Vec<ChatItem>, at: &str) -> ChatState {
    ChatState {
        run: running(s, date_ms(at)),
        items,
        link: s.link.clone(),
        ..s.clone()
    }
}

fn terminal(frame: &Frame) -> bool {
    matches!(frame, Frame::Done { .. } | Frame::Error { .. } | Frame::Cancelled { .. })
}

fn is_transient(s: &ChatState, ev: &StreamEvent) -> bool {
    let Frame::Error { error } = &ev.frame else { return false };
    let seq = match &s.link {
        Link::Open { seq, .. } => *seq,
        Link::Resume { seq, .. } => Some(*seq),
        _ => return false,
    };
    ev.seq.is_none() && error.code != STREAM_PARSE && seq.is_some()
}

fn is_keepalive(frame: &Frame) -> bool {
    matches!(frame, Frame::Notice { text } if text.is_empty())
}

fn frame(s: &ChatState, ev: &StreamEvent, replay: bool) -> ChatState {
    let (turn, seq) = match &s.link {
        Link::Closed | Link::Reload | Link::Resend => return s.clone(),
        Link::Open { turn, seq, .. } => (turn.clone(), *seq),
        Link::Resume { turn, seq, .. } => (turn.clone(), Some(*seq)),
    };
    if !replay && ev.turn.is_some() && ev.turn == s.liveness.previous_turn {
        let known = s.liveness.turn.is_some() && ev.turn != s.liveness.turn;
        if s.liveness.turn.is_none() || known {
            return s.clone();
        }
    }
    let event_ms = date_ms(at_of(ev));
    if is_keepalive(&ev.frame) {
        return ChatState {
            link: open_link(turn, seq.or(Some(0.0)), 0, false),
            reconnecting_banner: false,
            reconnect_failures: 0,
            reconnect_started_at: None,
            liveness: crate::features::chat::types::Liveness {
                last_byte_at: if event_ms.is_finite() { event_ms } else { s.liveness.last_byte_at },
                reconnect_since: None,
                stream_gone_turn: None,
                ..s.liveness.clone()
            },
            ..s.clone()
        };
    }
    if !is_fresh(&s.link, ev) || is_transient(s, ev) {
        return s.clone();
    }
    let link = if terminal(&ev.frame) {
        Link::Closed
    } else {
        open_link(ev.turn.clone().or(turn), ev.seq.or(seq), 0, false)
    };
    let base = if replay {
        s.clone()
    } else {
        ChatState {
            items: s
                .items
                .iter()
                .filter(|item| {
                    !matches!(
                        item,
                        ChatItem::Error { retry: true, retry_turn: Some(turn), .. }
                            if Some(turn) == ev.turn.as_ref()
                    )
                })
                .cloned()
                .collect(),
            ..s.clone()
        }
    };
    let mut next = apply_event(&base, ev, replay);
    next.link = link;
    next.reconnecting_banner = false;
    next.reconnect_failures = 0;
    next.reconnect_started_at = None;
    next.liveness.reconnect_since = None;
    next.liveness.stream_gone_turn = None;
    if !replay {
        next.liveness.last_byte_at = if event_ms.is_finite() { event_ms } else { s.liveness.last_byte_at };
        next.liveness.last_event_at = if event_ms.is_finite() { event_ms } else { s.liveness.last_event_at };
        next.liveness.slow = false;
        next.liveness.last_lost_read_at = 0.0;
        if let Some(turn) = &ev.turn {
            next.liveness.turn = Some(turn.clone());
        }
    }
    next
}

pub fn reduce(s: &ChatState, action: &ChatAction) -> ChatState {
    reduce_with(s, action, false)
}

pub fn reduce_with(s: &ChatState, action: &ChatAction, replay: bool) -> ChatState {
    match action {
        ChatAction::Send { id, text, at, chips } => {
            let mut items = expire_vault(&s.items, None);
            items.push(ChatItem::User {
                id: id.clone(),
                text: text.clone(),
                chips: chips.clone().filter(|c| !c.is_empty()),
                attachments: vec![],
            });
            ChatState {
                items,
                run: Run::Running {
                    started_at: *at,
                    status: None,
                    waiting_on: None,
                    after: Some(id.clone()),
                },
                link: open_link(None, None, 0, true),
                reconnecting_banner: false,
                reconnect_failures: 0,
                reconnect_started_at: None,
                language: s.language.clone(),
                liveness: crate::features::chat::types::Liveness {
                    last_byte_at: *at,
                    last_event_at: *at,
                    previous_turn: s.liveness.turn.clone(),
                    ..Default::default()
                },
            }
        }
        ChatAction::Resent => ChatState {
            link: open_link(None, None, 0, false),
            reconnecting_banner: false,
            reconnect_failures: 0,
            reconnect_started_at: None,
            liveness: Liveness {
                reconnect_since: None,
                stream_gone_turn: None,
                ..s.liveness.clone()
            },
            ..s.clone()
        },
        ChatAction::Follow { turn, after, at, send } => {
            let reconnect = !*send
                && match &s.link {
                    Link::Resume { .. } => true,
                    Link::Open { retries, .. } => *retries > 0,
                    _ => false,
                };
            ChatState {
                run: running(s, *at),
                link: open_link(
                    turn.clone(),
                    *after,
                    match s.link {
                        Link::Resume { retries, .. } => retries,
                        _ => 0,
                    },
                    *send,
                ),
                items: s.items.clone(),
                reconnecting_banner: reconnect && s.reconnecting_banner,
                reconnect_failures: if reconnect { s.reconnect_failures } else { 0 },
                reconnect_started_at: if reconnect { Some(*at) } else { None },
                language: s.language.clone(),
                liveness: Liveness {
                    last_byte_at: *at,
                    last_event_at: *at,
                    turn: turn.clone(),
                    reconnect_since: if *send { None } else { s.liveness.reconnect_since },
                    server_user: if *send { false } else { s.liveness.server_user },
                    stream_gone_turn: if *send { None } else { s.liveness.stream_gone_turn.clone() },
                    ..s.liveness.clone()
                },
            }
        }
        ChatAction::Frame(ev) => frame(s, ev, replay),
        ChatAction::UserMessage { local, id, text, .. } => {
            let mut items = s.items.clone();
            let Some(at) = items.iter().position(|item| matches!(item, ChatItem::User { id, .. } if id == local)) else {
                return s.clone();
            };
            let ChatItem::User { chips, attachments, .. } = &items[at] else {
                unreachable!()
            };
            let chips = chips.clone();
            let attachments = attachments.clone();
            items[at] = ChatItem::User {
                id: id.clone(),
                text: text.clone(),
                chips,
                attachments,
            };
            let run = match &s.run {
                Run::Running {
                    started_at,
                    status,
                    waiting_on,
                    after,
                } if after.as_deref() == Some(local.as_str()) => Run::Running {
                    started_at: *started_at,
                    status: status.clone(),
                    waiting_on: waiting_on.clone(),
                    after: Some(id.clone()),
                },
                _ => s.run.clone(),
            };
            ChatState {
                items,
                run,
                link: s.link.clone(),
                liveness: Liveness {
                    server_user: true,
                    ..s.liveness.clone()
                },
                ..s.clone()
            }
        }
        ChatAction::Closed { reason, at } => close_link(s, reason, *at),
        ChatAction::Tick { at, now } => {
            let reconnecting = matches!(s.link, Link::Open { retries, .. } if retries > 0);
            let expired = s.reconnect_started_at.is_some_and(|started| at - started >= RECONNECT_BANNER_MS);
            let mut next = if reconnecting && expired {
                ChatState {
                    reconnecting_banner: true,
                    ..s.clone()
                }
            } else {
                s.clone()
            };
            let Run::Running { waiting_on, status, .. } = &next.run else {
                return next;
            };
            let quiet = waiting_on.is_some() || status.as_ref().is_some_and(|st| st.ahead.is_some());
            let streaming = matches!(next.link, Link::Open { resend: false, .. });
            if streaming && *at - next.liveness.last_byte_at >= STREAM_SILENT_MS {
                return close_link(&next, &CloseReason::Ended, *now);
            }
            if quiet {
                return next;
            }
            if *at - next.liveness.last_event_at >= ANSWER_SLOW_MS {
                next.liveness.slow = true;
            }
            if streaming
                && *at - next.liveness.last_event_at >= ANSWER_LOST_MS
                && (next.liveness.last_lost_read_at <= 0.0 || *at - next.liveness.last_lost_read_at >= ANSWER_LOST_MS)
            {
                next.liveness.last_lost_read_at = *at;
                next.liveness.reread_ms = 1.0;
            }
            next
        }
        ChatAction::Stopped { resumable } => stop(s, *resumable, None),
        ChatAction::Paused => ChatState {
            run: IDLE,
            link: Link::Closed,
            items: s.items.clone(),
            reconnecting_banner: false,
            reconnect_failures: 0,
            reconnect_started_at: None,
            language: s.language.clone(),
            liveness: s.liveness.clone(),
        },
        ChatAction::Answer { surface_id, picked, at } => ChatState {
            items: answer_items(&s.items, surface_id, picked),
            run: Run::Running {
                started_at: *at,
                status: None,
                waiting_on: None,
                after: Some(surface_id.clone()),
            },
            link: s.link.clone(),
            ..s.clone()
        },
        ChatAction::AnswerDone => ChatState { run: IDLE, ..s.clone() },
        ChatAction::Vault(cards) => ChatState {
            items: cards.iter().fold(s.items.clone(), |items, card| upsert_vault(&items, card)),
            ..s.clone()
        },
        ChatAction::VaultExpire(ids) => ChatState {
            items: s
                .items
                .iter()
                .map(|item| match item {
                    ChatItem::Vault(card) if card.status == STATUS_PENDING && ids.iter().any(|id| id == &card.request_id) => ChatItem::Vault(VaultCard {
                        status: STATUS_EXPIRED.into(),
                        ..card.clone()
                    }),
                    other => other.clone(),
                })
                .collect(),
            ..s.clone()
        },
        ChatAction::VaultStatus { request_id, status } => ChatState {
            items: s
                .items
                .iter()
                .map(|item| match item {
                    ChatItem::Vault(card) if card.request_id == *request_id => ChatItem::Vault(VaultCard {
                        status: status.clone(),
                        ..card.clone()
                    }),
                    other => other.clone(),
                })
                .collect(),
            ..s.clone()
        },
        ChatAction::AnswerStatus { id, status } => ChatState {
            items: status_answer(&s.items, id, status),
            ..s.clone()
        },
        ChatAction::HandoverSend { operation_id } => ChatState {
            items: set_handover(&s.items, operation_id, HandoverStatus::Sending, String::new()),
            ..s.clone()
        },
        ChatAction::HandoverDone { operation_id } => ChatState {
            items: set_handover(&s.items, operation_id, HandoverStatus::Done, String::new()),
            ..s.clone()
        },
        ChatAction::HandoverFailed {
            operation_id,
            message,
            expired,
        } => ChatState {
            items: set_handover(
                &s.items,
                operation_id,
                if *expired { HandoverStatus::Expired } else { HandoverStatus::Waiting },
                message.clone(),
            ),
            ..s.clone()
        },
        ChatAction::EvidenceAnswered { id, option } => ChatState {
            items: set_evidence_answer(&s.items, id, EvidenceAnswer::of_option(option)),
            ..s.clone()
        },
        ChatAction::Reopen { surface_id, error } => {
            let is_tool = s
                .items
                .iter()
                .any(|item| matches!(item, ChatItem::ToolAction { card, .. } if card.id == *surface_id));
            if is_tool && error.code == "APPROVAL_ALREADY_RESOLVED" {
                return ChatState {
                    items: set_tool_answer(&s.items, surface_id, Some(ToolAnswer::Resolved)),
                    run: IDLE,
                    link: s.link.clone(),
                    ..s.clone()
                };
            }
            let is_evidence = s
                .items
                .iter()
                .any(|item| matches!(item, ChatItem::EvidenceDraft { card, .. } if card.id == *surface_id));
            if is_evidence && error.code == "APPROVAL_ALREADY_RESOLVED" {
                return ChatState {
                    items: set_evidence_answer(&s.items, surface_id, Some(EvidenceAnswer::Resolved)),
                    run: IDLE,
                    link: s.link.clone(),
                    ..s.clone()
                };
            }
            let mut items = patch_model(&s.items, surface_id, &[("open", json!(true)), ("picked", json!([]))]);
            items = set_tool_answer(&items, surface_id, None);
            items.push(ChatItem::Error {
                id: format!("err-answer-{}", s.items.len()),
                error: error.clone(),
                retry: false,
                retry_turn: None,
            });
            ChatState {
                items,
                run: Run::Awaiting {
                    awaiting: Some(awaiting_of(&s.items, surface_id)),
                    surface_id: Some(surface_id.clone()),
                },
                link: s.link.clone(),
                ..s.clone()
            }
        }
    }
}
