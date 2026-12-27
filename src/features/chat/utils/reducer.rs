use serde_json::{json, Value as Json};

use super::answer::{answered, no_answer, own_action, stopped};
use super::resume::{close_link, IDLE};
use crate::features::a2ui::{is_open_card, surface_of, with_model, CardInput};
use crate::features::chat::constants::{
    ANSWER_LOST_MS, ANSWER_SLOW_MS, MS_PER_SECOND, PROFILE_UPDATE_TOOL, RECONNECT_BANNER_MS, STREAM_PARSE, STREAM_SILENT_MS,
};
use crate::features::chat::types::{
    date_ms, handover_operation, Awaiting, ChatAction, ChatItem, ChatState, CloseReason, EvidenceAnswer, Frame, HandoverStatus, Link, Liveness, Run, RunNotice,
    RunStatus, StatusPhase, StreamEvent, ToolAnswer, ToolFrame, ToolItem, ToolState, VaultCard,
};
use crate::features::vault::{STATUS_EXPIRED, STATUS_PENDING};
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::number::js_round;

pub fn empty_chat() -> ChatState {
    ChatState {
        items: vec![],
        run: IDLE,
        link: Link::Closed,
        reconnecting_banner: false,
        reconnect_failures: 0,
        reconnect_started_at: None,
        language: "ko".into(),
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

fn last_index(items: &[ChatItem], matches: impl Fn(&ChatItem) -> bool) -> Option<usize> {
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

fn upsert(items: &[ChatItem], item: ChatItem) -> Vec<ChatItem> {
    let mut out = items.to_vec();
    match items.iter().position(|x| x.id() == item.id()) {
        None => out.push(item),
        Some(i) => out[i] = merge_surface(&items[i], &item).unwrap_or(item),
    }
    out
}

fn upsert_vault(items: &[ChatItem], card: &VaultCard) -> Vec<ChatItem> {
    let answered = items
        .iter()
        .any(|x| matches!(x, ChatItem::Vault(old) if old.id == card.id && old.status != STATUS_PENDING))
        && card.status == STATUS_PENDING;
    if answered {
        return items.to_vec();
    }
    upsert(items, ChatItem::Vault(card.clone()))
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

fn stamp_id(ev: &StreamEvent) -> String {
    format!(
        "{}:{}",
        ev.turn.as_deref().unwrap_or("undefined"),
        ev.seq.map_or("undefined".into(), |s| s.to_string())
    )
}

fn at_of(ev: &StreamEvent) -> &str {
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

fn status(s: &ChatState, text: &str, phase: &StatusPhase, since: &str) -> ChatState {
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

fn tool(s: &ChatState, ev: &StreamEvent, t: &ToolFrame) -> ChatState {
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

fn stop(s: &ChatState, resumable: bool, turn: Option<&str>) -> ChatState {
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

fn last_surface_id(s: &ChatState, after: Option<&str>) -> Option<String> {
    let from = match after {
        None => 0,
        Some(after) => s.items.iter().position(|x| x.id() == after).map_or(0, |i| i + 1),
    };
    let at = last_index(&s.items, |x| {
        matches!(x, ChatItem::Surface { .. } | ChatItem::ToolAction { .. } | ChatItem::EvidenceDraft { .. })
    })?;
    (at >= from).then(|| s.items[at].id().to_string())
}

fn open_surface(items: &[ChatItem], id: &str) -> bool {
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

fn with_sources(items: &[ChatItem], sources: &Option<Vec<crate::features::chat::types::Attachment>>) -> Vec<ChatItem> {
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

fn apply_event(s: &ChatState, ev: &StreamEvent, replay: bool) -> ChatState {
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

fn patch_model(items: &[ChatItem], surface_id: &str, values: &[(&str, Json)]) -> Vec<ChatItem> {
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

fn set_tool_answer(items: &[ChatItem], id: &str, answer: Option<ToolAnswer>) -> Vec<ChatItem> {
    items
        .iter()
        .map(|item| match item {
            ChatItem::ToolAction { card, .. } if card.id == id => ChatItem::ToolAction { card: card.clone(), answer },
            other => other.clone(),
        })
        .collect()
}

fn set_handover(items: &[ChatItem], operation_id: &str, status: HandoverStatus, error: String) -> Vec<ChatItem> {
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

fn set_evidence_answer(items: &[ChatItem], id: &str, answer: Option<EvidenceAnswer>) -> Vec<ChatItem> {
    items
        .iter()
        .map(|item| match item {
            ChatItem::EvidenceDraft { card, .. } if card.id == id => ChatItem::EvidenceDraft { card: card.clone(), answer },
            other => other.clone(),
        })
        .collect()
}

fn expire_vault(items: &[ChatItem], request_id: Option<&str>) -> Vec<ChatItem> {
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

fn answer_items(items: &[ChatItem], id: &str, picked: &[String]) -> Vec<ChatItem> {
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

fn status_answer(items: &[ChatItem], id: &str, status: &str) -> Vec<ChatItem> {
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

fn awaiting_of(items: &[ChatItem], surface_id: &str) -> Awaiting {
    let choice = items
        .iter()
        .any(|x| matches!(x, ChatItem::Surface { id, kind, .. } if id == surface_id && kind == "choice"));
    if choice {
        Awaiting::Choice
    } else {
        Awaiting::Approval
    }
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
