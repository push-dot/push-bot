use super::super::answer::{answered, no_answer, own_action, stopped};
use super::super::resume::IDLE;
use super::{last_index, last_surface_id, open_surface, running, upsert, upsert_vault, with_items, with_sources};
use crate::features::chat::constants::{MS_PER_SECOND, PROFILE_UPDATE_TOOL};
use crate::features::chat::types::{
    date_ms, handover_operation, Awaiting, ChatItem, ChatState, Frame, HandoverStatus, Link, Run, RunNotice, RunStatus, StatusPhase, StreamEvent, ToolAnswer,
    ToolFrame, ToolItem, ToolState,
};
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::number::js_round;
use serde_json::Value as Json;

fn stamp_id(ev: &StreamEvent) -> String {
    format!(
        "{}:{}",
        ev.turn.as_deref().unwrap_or("undefined"),
        ev.seq.map_or("undefined".into(), |s| s.to_string())
    )
}

pub(super) fn at_of(ev: &StreamEvent) -> &str {
    ev.at.as_deref().unwrap_or_default()
}

fn token(s: &ChatState, ev: &StreamEvent, text: &str) -> ChatState {
    let mut items = s.items.clone();
    match items.last_mut() {
        Some(ChatItem::AgentText { text: last, undo, .. }) if undo.as_deref().is_none_or(str::is_empty) => last.push_str(text),
        _ => items.push(ChatItem::AgentText {
            id: stamp_id(ev),
            text: text.into(),
            sources: None,
            undo: None,
            message_id: None,
        }),
    }
    with_items(s, items, at_of(ev))
}

pub(super) fn status(s: &ChatState, text: &str, phase: &StatusPhase, since: &str) -> ChatState {
    let Run::Running { started_at, after, .. } = running(s, date_ms(since)) else {
        unreachable!()
    };
    let waiting = matches!(phase, StatusPhase::Waiting { .. });
    ChatState {
        run: Run::Running {
            started_at: if waiting { started_at } else { started_at.min(date_ms(since)) },
            status: Some(RunStatus {
                text: text.into(),
                ahead: match phase {
                    StatusPhase::Queued { ahead } => Some(*ahead),
                    _ => None,
                },
            }),
            waiting_on: match phase {
                StatusPhase::Waiting { card_id, .. } => Some(card_id.clone()),
                _ => None,
            },
            after,
        },
        ..s.clone()
    }
}

fn result_text(tool: &ToolFrame, key: &str) -> Option<String> {
    tool.result.as_ref()?.get(key)?.as_str().map(str::to_string)
}

fn non_empty(value: &Option<String>) -> Option<String> {
    value.clone().filter(|v| !v.is_empty())
}

fn tool_status(t: &ToolFrame) -> String {
    t.status.as_deref().filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| {
        match t.state {
            ToolState::Run => "running",
            ToolState::Wait => "waiting",
            ToolState::Ok => "done",
            ToolState::Err => "failed",
        }
        .into()
    })
}

pub(super) fn tool(s: &ChatState, ev: &StreamEvent, t: &ToolFrame) -> ChatState {
    let turn = format!("tool-{}:", ev.turn.as_deref().unwrap_or("undefined"));
    let in_turn = |item: &ToolItem| item.id.starts_with(&turn);
    let started = t.started_at.as_deref().filter(|at| !at.is_empty());
    let keyed = started.and_then(|at| {
        last_index(
            &s.items,
            |x| matches!(x, ChatItem::Tool(item) if in_turn(item) && item.name == t.name && item.started_at.as_deref() == Some(at)),
        )
    });
    let open = keyed.or_else(|| {
        last_index(
            &s.items,
            |x| matches!(x, ChatItem::Tool(item) if in_turn(item) && item.name == t.name && matches!(item.state, ToolState::Run | ToolState::Wait)),
        )
    });
    let previous = open.and_then(|i| match &s.items[i] {
        ChatItem::Tool(item) => Some(item),
        _ => None,
    });
    let terminal = matches!(t.state, ToolState::Ok | ToolState::Err);
    let started_at = if terminal {
        t.started_at.clone().or_else(|| previous.and_then(|p| p.started_at.clone()))
    } else {
        previous.and_then(|p| p.started_at.clone()).or_else(|| t.started_at.clone())
    };
    let error = if t.state == ToolState::Err { result_text(t, "error") } else { None };
    let explicit = t.status.as_deref().is_some_and(|s| !s.is_empty());
    let current = s.items.iter().rposition(|item| matches!(item, ChatItem::User { .. })).map_or(0, |at| at + 1);
    let rejected = s
        .items
        .get(current..)
        .unwrap_or_default()
        .iter()
        .any(|item| matches!(item, ChatItem::ToolAction { card, answer: Some(ToolAnswer::Rejected) } if card.tool == t.name));
    let (status, status_explicit) = if explicit {
        (tool_status(t), true)
    } else if let Some(previous) = previous.filter(|p| p.status_explicit) {
        (previous.status.clone(), true)
    } else if t.state == ToolState::Err && rejected {
        ("cancelled".into(), false)
    } else {
        (tool_status(t), false)
    };
    let item = ChatItem::Tool(ToolItem {
        id: open.map_or_else(|| format!("tool-{}", stamp_id(ev)), |i| s.items[i].id().to_string()),
        name: t.name.clone(),
        action: t.summary.clone(),
        state: t.state,
        target: non_empty(&t.target),
        result: non_empty(&t.result_line),
        extra: t.extra.clone().filter(|e| !e.is_empty()),
        warning: non_empty(&t.warning),
        error: non_empty(&error),
        label: non_empty(&t.label).or_else(|| previous.and_then(|p| p.label.clone())),
        status,
        status_explicit,
        summary: t.summary.clone(),
        started_at,
        ended_at: t.ended_at.clone(),
    });
    let mut items = s.items.clone();
    match open {
        Some(i) => items[i] = item,
        None => items.push(item),
    }
    let change = if t.name == PROFILE_UPDATE_TOOL && t.state == ToolState::Ok {
        result_text(t, "changeId").filter(|c| !c.is_empty())
    } else {
        None
    };
    let items = match change {
        Some(change) => upsert(
            &items,
            ChatItem::AgentText {
                id: format!("undo-{change}"),
                text: catalog_text(&s.language, "chat.profile.saved", &[]),
                sources: None,
                undo: Some(change),
                message_id: None,
            },
        ),
        None => items,
    };
    with_items(s, items, at_of(ev))
}

pub(super) fn stop(s: &ChatState, resumable: bool, turn: Option<&str>) -> ChatState {
    let mut items = s.items.clone();
    if matches!(
        items.last(),
        Some(ChatItem::Notice {
            notice: RunNotice::Stopped { .. },
            ..
        })
    ) {
        items.pop();
    }
    let id = format!("stopped-{}", turn.map_or_else(|| items.len().to_string(), str::to_string));
    ChatState {
        items: upsert(
            &items,
            ChatItem::Notice {
                id,
                notice: RunNotice::Stopped { resumable },
            },
        ),
        run: Run::Idle { interrupted: true },
        link: Link::Closed,
        reconnecting_banner: false,
        reconnect_failures: 0,
        reconnect_started_at: None,
        language: s.language.clone(),
        liveness: s.liveness.clone(),
    }
}

fn done(
    s: &ChatState,
    ev: &StreamEvent,
    awaiting: Option<Awaiting>,
    sources: &Option<Vec<crate::features::chat::types::Attachment>>,
    operation: &Json,
    replay: bool,
) -> ChatState {
    let (seconds, waiting_on, after) = match &s.run {
        Run::Running {
            started_at, waiting_on, after, ..
        } => (
            js_max(1.0, js_round((date_ms(at_of(ev)) - started_at) / MS_PER_SECOND)),
            waiting_on.clone(),
            after.clone(),
        ),
        _ => (0.0, None, None),
    };
    let is_running = matches!(s.run, Run::Running { .. });
    let mut items = with_sources(&s.items, sources);
    items.push(ChatItem::Worked {
        id: format!("worked-{}", ev.turn.as_deref().unwrap_or("undefined")),
        seconds,
    });
    if let Some(operation_id) = handover_operation(operation) {
        let id = format!("handover-{operation_id}");
        if !items.iter().any(|item| item.id() == id) {
            items.push(ChatItem::Handover {
                id,
                operation_id,
                status: HandoverStatus::Waiting,
                error: String::new(),
            });
        }
    }
    let run = match awaiting {
        Some(awaiting) => Run::Awaiting {
            awaiting: Some(awaiting),
            surface_id: waiting_on.or_else(|| last_surface_id(s, if is_running { after.as_deref() } else { None })),
        },
        None => match waiting_on.filter(|id| open_surface(&s.items, id)) {
            Some(surface_id) => Run::Awaiting {
                awaiting: None,
                surface_id: Some(surface_id),
            },
            None => IDLE,
        },
    };
    let mut next = ChatState {
        items,
        run,
        link: s.link.clone(),
        ..s.clone()
    };
    if !replay && matches!(next.run, Run::Idle { .. }) {
        let Some(at) = next.items.iter().rposition(|item| matches!(item, ChatItem::User { .. })) else {
            return next;
        };
        let from = at + 1;
        if !answered(&next.items, from) && !stopped(&next.items, from) {
            next.items.push(no_answer(ev.turn.as_deref()));
        }
    }
    next
}

pub(super) fn apply_event(s: &ChatState, ev: &StreamEvent, replay: bool) -> ChatState {
    let at = at_of(ev);
    match &ev.frame {
        Frame::Token { text } => token(s, ev, text),
        Frame::Status { text, phase, since } => status(s, text, phase, since),
        Frame::Tool(t) => tool(s, ev, t),
        Frame::ToolAction(card) => {
            let item = ChatItem::ToolAction {
                card: card.clone(),
                answer: None,
            };
            with_items(s, upsert(&s.items, item), at)
        }
        Frame::EvidenceDraft(card) => {
            let item = ChatItem::EvidenceDraft {
                card: card.clone(),
                answer: None,
            };
            with_items(s, upsert(&s.items, item), at)
        }
        Frame::A2ui { kind, surface_id, messages } => {
            let item = ChatItem::Surface {
                id: surface_id.clone(),
                kind: kind.clone(),
                messages: messages.clone(),
            };
            with_items(s, upsert(&s.items, item), at)
        }
        Frame::Think { seconds, .. } => {
            let item = ChatItem::Think {
                id: format!("think-{}", stamp_id(ev)),
                seconds: *seconds,
            };
            with_items(s, upsert(&s.items, item), at)
        }
        Frame::File {
            name, file_id, download_url, ..
        } => {
            let item = ChatItem::File {
                id: format!("file-{file_id}"),
                name: name.clone(),
                url: download_url.clone(),
            };
            with_items(s, upsert(&s.items, item), at)
        }
        Frame::CodeSession {
            session_id,
            title,
            status,
            repo_owner,
            repo_name,
            repo_ref,
            created_at,
        } => {
            let item = ChatItem::CodeSession {
                id: format!("code-session-{session_id}"),
                session_id: session_id.clone(),
                title: title.clone(),
                status: status.clone(),
                repo_owner: repo_owner.clone(),
                repo_name: repo_name.clone(),
                repo_ref: repo_ref.clone(),
                created_at: created_at.clone(),
            };
            with_items(s, upsert(&s.items, item), at)
        }
        Frame::Notice { text } if !text.is_empty() => {
            let mut items = s.items.clone();
            items.push(ChatItem::Notice {
                id: format!("notice-{}", stamp_id(ev)),
                notice: RunNotice::Failed { text: text.clone() },
            });
            with_items(s, items, at)
        }
        Frame::Notice { .. } => s.clone(),
        Frame::UserMessage { .. } => s.clone(),
        Frame::Vault(card) => ChatState {
            items: upsert_vault(&s.items, card),
            ..s.clone()
        },
        Frame::SecretInChat { message_id } => {
            let mut items = s.items.clone();
            items.push(ChatItem::Notice {
                id: format!("secret-in-chat-{message_id}"),
                notice: RunNotice::Failed {
                    text: catalog_text(&s.language, "vault.notice.secretInChat", &[]),
                },
            });
            ChatState { items, ..s.clone() }
        }
        Frame::Cancelled { resumable } => stop(s, *resumable, ev.turn.as_deref()),
        Frame::Done { awaiting, sources, operation } => done(s, ev, *awaiting, sources, operation, replay),
        Frame::Error { error } => {
            let id = format!(
                "err-{}:{}",
                ev.turn.as_deref().unwrap_or_default(),
                ev.seq.map_or_else(|| s.items.len().to_string(), |seq| seq.to_string())
            );
            ChatState {
                run: IDLE,
                items: upsert(
                    &s.items,
                    ChatItem::Error {
                        id,
                        error: error.clone(),
                        retry: !own_action(error),
                        retry_turn: ev.turn.clone(),
                    },
                ),
                link: s.link.clone(),
                ..s.clone()
            }
        }
    }
}

fn js_max(a: f64, b: f64) -> f64 {
    if b.is_nan() {
        b
    } else {
        a.max(b)
    }
}
