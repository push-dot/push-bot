use crate::features::chat::constants::{REFRESH_RESUME_DELAY_MS, RESUME_DELAYS_MS, STREAM_LOST, STREAM_UNAUTHORIZED};
use crate::features::chat::types::{ChatItem, ChatState, CloseReason, Link, Run, ServerError};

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

pub fn fail(s: &ChatState, error: ServerError) -> ChatState {
    let mut items = s.items.clone();
    items.push(ChatItem::Error {
        id: format!("err-{}", s.items.len()),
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
        liveness: s.liveness.clone(),
    }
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

pub fn close_link(s: &ChatState, reason: &CloseReason) -> ChatState {
    let (turn, seq, retries, resend) = match &s.link {
        Link::Closed | Link::Reload | Link::Resend => return s.clone(),
        Link::Open { turn, seq, retries, resend } => (turn, *seq, *retries, *resend),
        Link::Resume { turn, seq, retries, .. } => (turn, Some(*seq), *retries, false),
    };
    match reason {
        CloseReason::Idle => {
            let run = if matches!(s.run, Run::Running { .. }) { IDLE } else { s.run.clone() };
            return ChatState {
                run,
                link: Link::Reload,
                reconnecting_banner: false,
                reconnect_failures: 0,
                reconnect_started_at: None,
                liveness: crate::features::chat::types::Liveness {
                    reread_ms: 0.0,
                    ..s.liveness.clone()
                },
                ..s.clone()
            };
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
            ..s.clone()
        };
    }
    let Some(seq) = seq else {
        return fail(s, if refresh { unauthorized() } else { lost() });
    };
    let delay_ms = if refresh {
        Some(REFRESH_RESUME_DELAY_MS)
    } else {
        RESUME_DELAYS_MS.get(retries).copied()
    };
    match delay_ms {
        Some(delay_ms) if retries < RESUME_DELAYS_MS.len() => resumed(
            s,
            Link::Resume {
                turn: turn.clone(),
                seq,
                retries: retries + 1,
                delay_ms,
                refresh,
            },
        ),
        _ => fail(s, lost()),
    }
}
