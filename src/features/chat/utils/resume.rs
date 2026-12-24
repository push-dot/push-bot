use crate::features::chat::constants::{REFRESH_RESUME_DELAY_MS, STREAM_LOST, STREAM_UNAUTHORIZED};
use crate::features::chat::types::{ChatItem, ChatState, CloseReason, Link, Liveness, Run, ServerError};
use crate::shared::utils::resume::{next_resume_ms, RESUME_DELAYS_MS};

pub const IDLE: Run = Run::Idle { interrupted: false };

fn lost() -> ServerError {
    ServerError {
        code: STREAM_LOST.into(),
        message: "stream closed and could not be resumed".into(),
        user_message: String::new(),
        details: None,
    }
}

fn unauthorized() -> ServerError {
    ServerError {
        code: STREAM_UNAUTHORIZED.into(),
        message: "stream closed before the session was renewed".into(),
        user_message: String::new(),
        details: None,
    }
}

fn reloaded(s: &ChatState) -> ChatState {
    let run = if matches!(s.run, Run::Running { .. }) { IDLE } else { s.run.clone() };
    ChatState {
        run,
        link: Link::Reload,
        reconnecting_banner: false,
        reconnect_failures: 0,
        reconnect_started_at: None,
        liveness: Liveness {
            reread_ms: 0.0,
            reconnect_since: None,
            stream_gone_turn: None,
            ..s.liveness.clone()
        },
        ..s.clone()
    }
}

pub fn fail(s: &ChatState, error: ServerError) -> ChatState {
    let mut items = s.items.clone();
    let mut n = s.items.len();
    while s.items.iter().any(|item| item.id() == format!("err-{n}")) {
        n += 1;
    }
    items.push(ChatItem::Error {
        id: format!("err-{n}"),
        error,
        retry: false,
        retry_turn: None,
    });
    ChatState {
        items,
        run: IDLE,
        link: Link::Closed,
        reconnecting_banner: false,
        reconnect_failures: 0,
        reconnect_started_at: None,
        language: s.language.clone(),
        liveness: Liveness {
            reconnect_since: None,
            server_user: false,
            stream_gone_turn: None,
            ..s.liveness.clone()
        },
    }
}

fn fail_resumable(s: &ChatState, error: ServerError, turn: Option<String>) -> ChatState {
    let mut next = fail(s, error);
    if let Some(ChatItem::Error { retry, retry_turn, .. }) = next.items.last_mut() {
        *retry = true;
        *retry_turn = turn;
    }
    next
}

fn resumed(s: &ChatState, link: Link) -> ChatState {
    let failures = s.reconnect_failures.saturating_add(1);
    ChatState {
        link,
        reconnecting_banner: s.reconnecting_banner || failures >= 2,
        reconnect_failures: failures,
        reconnect_started_at: None,
        ..s.clone()
    }
}

fn retry_reload(s: &ChatState, at: f64) -> ChatState {
    let since = s.liveness.reconnect_since.unwrap_or(at);
    let Some(delay_ms) = next_resume_ms(0, (at - since).max(0.0)) else {
        return fail_resumable(s, lost(), None);
    };
    let mut next = resumed(
        s,
        Link::Resume {
            turn: None,
            seq: 0.0,
            retries: 1,
            delay_ms,
            refresh: false,
            reload: true,
        },
    );
    next.liveness.reconnect_since = Some(since);
    next
}

pub fn close_link(s: &ChatState, reason: &CloseReason, at: f64) -> ChatState {
    let (turn, seq, retries, resend, reload) = match &s.link {
        Link::Closed | Link::Reload | Link::Resend => return s.clone(),
        Link::Open { turn, seq, retries, resend } => (turn, *seq, *retries, *resend, false),
        Link::Resume {
            turn, seq, retries, reload, ..
        } => (turn, Some(*seq), *retries, false, *reload),
    };
    match reason {
        CloseReason::Idle => {
            if s.liveness.stream_gone_turn.is_some() && s.liveness.stream_gone_turn == turn.clone() {
                let since = s.liveness.reconnect_since.unwrap_or(at);
                let Some(delay_ms) = next_resume_ms(retries, (at - since).max(0.0)) else {
                    return fail_resumable(s, lost(), turn.clone());
                };
                let mut next = resumed(
                    s,
                    Link::Resume {
                        turn: turn.clone(),
                        seq: seq.unwrap_or(0.0),
                        retries: retries + 1,
                        delay_ms,
                        refresh: false,
                        reload: false,
                    },
                );
                next.liveness.reconnect_since = Some(since);
                return next;
            }
            let mut next = reloaded(s);
            next.liveness.stream_gone_turn = turn.clone();
            next.liveness.reconnect_since = Some(at);
            return next;
        }
        CloseReason::Rejected(error) => return fail(s, error.clone()),
        _ => {}
    }
    let refresh = *reason == CloseReason::Unauthorized;
    let open = matches!(s.link, Link::Open { .. });
    if refresh && open && seq.is_none() && resend {
        return ChatState {
            link: Link::Resend,
            reconnecting_banner: false,
            reconnect_failures: 0,
            reconnect_started_at: None,
            liveness: Liveness {
                reconnect_since: None,
                ..s.liveness.clone()
            },
            ..s.clone()
        };
    }
    if reload {
        let since = s.liveness.reconnect_since.unwrap_or(at);
        let Some(delay_ms) = next_resume_ms(retries, (at - since).max(0.0)) else {
            return fail_resumable(s, lost(), turn.clone());
        };
        let mut next = resumed(
            s,
            Link::Resume {
                turn: None,
                seq: 0.0,
                retries: retries + 1,
                delay_ms,
                refresh: false,
                reload: true,
            },
        );
        next.liveness.reconnect_since = Some(since);
        return next;
    }
    let Some(seq) = seq else {
        if !refresh && s.liveness.server_user {
            return retry_reload(s, at);
        }
        return fail(s, if refresh { unauthorized() } else { lost() });
    };
    if refresh {
        if retries >= RESUME_DELAYS_MS.len() {
            return fail(s, unauthorized());
        }
        return resumed(
            s,
            Link::Resume {
                turn: turn.clone(),
                seq,
                retries: retries + 1,
                delay_ms: REFRESH_RESUME_DELAY_MS,
                refresh,
                reload: false,
            },
        );
    }
    let since = s.liveness.reconnect_since.unwrap_or(at);
    let Some(delay_ms) = next_resume_ms(retries, (at - since).max(0.0)) else {
        return fail_resumable(s, lost(), turn.clone());
    };
    let mut next = resumed(
        s,
        Link::Resume {
            turn: turn.clone(),
            seq,
            retries: retries + 1,
            delay_ms,
            refresh,
            reload: false,
        },
    );
    next.liveness.reconnect_since = Some(since);
    next
}
