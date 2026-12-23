use serde_json::json;

use super::reducer::{ev_in, run, texts};
use crate::features::chat::{empty_chat, reduce, ChatAction, ChatItem, ChatState, CloseReason, Link, Run, ServerError, STREAM_LOST, STREAM_UNAUTHORIZED};
use crate::shared::utils::resume::RESUME_DELAYS_MS;

fn token(seq: f64, text: &str) -> ChatAction {
    ev_in(seq, json!({ "type": "token", "text": text }), "job-1")
}

fn done(seq: f64) -> ChatAction {
    ev_in(seq, json!({ "type": "done", "operation": null }), "job-1")
}

fn send() -> ChatAction {
    ChatAction::Send {
        id: "u1".into(),
        text: "백엔드로 바꿔줘".into(),
        at: 0.0,
        chips: None,
    }
}

const ENDED: ChatAction = ChatAction::Closed {
    reason: CloseReason::Ended,
    at: 0.0,
};
const UNAUTHORIZED: ChatAction = ChatAction::Closed {
    reason: CloseReason::Unauthorized,
    at: 0.0,
};

fn follow(turn: &str, after: Option<f64>) -> ChatAction {
    ChatAction::Follow {
        turn: Some(turn.into()),
        after,
        at: 0.0,
        send: false,
    }
}

fn last_error_code(s: &ChatState) -> Option<&str> {
    match s.items.last() {
        Some(ChatItem::Error { error, .. }) => Some(&error.code),
        _ => None,
    }
}

fn resume(seq: f64, retries: usize, delay_ms: f64, refresh: bool) -> Link {
    Link::Resume {
        turn: Some("job-1".into()),
        seq,
        retries,
        delay_ms,
        refresh,
        reload: false,
    }
}

fn follow_at(at: f64) -> ChatAction {
    ChatAction::Follow {
        turn: Some("job-1".into()),
        after: Some(1.0),
        at,
        send: false,
    }
}

#[test]
fn one_failed_reconnect_then_a_recovered_stream_keeps_the_banner_off() {
    let s = run(&[send(), token(1.0, "안"), ENDED, follow_at(0.0), token(2.0, "녕")], empty_chat());
    assert!(!s.reconnecting_banner);
    assert_eq!(s.reconnect_failures, 0);
}

#[test]
fn two_consecutive_failed_reconnects_turn_the_banner_on() {
    let s = run(&[send(), token(1.0, "안"), ENDED, follow_at(0.0), ENDED], empty_chat());
    assert!(s.reconnecting_banner);
    assert_eq!(s.reconnect_failures, 2);
}

#[test]
fn a_reconnect_attempt_still_running_after_3s_turns_the_banner_on() {
    let mut s = run(&[send(), token(1.0, "안"), ENDED], empty_chat());
    s = reduce(&s, &follow_at(1_000.0));
    assert!(!s.reconnecting_banner);
    s = reduce(&s, &ChatAction::Tick { at: 3_999.0, now: 3_999.0 });
    assert!(!s.reconnecting_banner);
    s = reduce(&s, &ChatAction::Tick { at: 4_000.0, now: 4_000.0 });
    assert!(s.reconnecting_banner);
}

#[test]
fn a_tick_after_the_reconnect_succeeds_does_not_turn_the_banner_on() {
    let mut s = run(&[send(), token(1.0, "안"), ENDED, follow_at(0.0), token(2.0, "녕")], empty_chat());
    s = reduce(&s, &ChatAction::Tick { at: 10_000.0, now: 10_000.0 });
    assert!(!s.reconnecting_banner);
}

#[test]
fn receiving_an_event_turns_the_reconnect_banner_off() {
    let mut s = run(&[send(), token(1.0, "안"), ENDED, follow_at(0.0), ENDED], empty_chat());
    assert!(s.reconnecting_banner);
    s = reduce(&s, &token(2.0, "녕"));
    assert!(!s.reconnecting_banner);
    assert_eq!(s.reconnect_failures, 0);
}

#[test]
fn closes_quietly_when_the_done_frame_came_before_the_stream_ended() {
    let s = run(&[send(), token(1.0, "네"), done(2.0), ENDED], empty_chat());
    assert_eq!(s.link, Link::Closed);
    assert!(!s.items.iter().any(|i| matches!(i, ChatItem::Error { .. })));
}

#[test]
fn resumes_after_the_last_seq_and_keeps_the_rest_of_the_answer_in_the_same_bubble() {
    let cut = run(&[send(), token(36.0, "변경 후 역할을 "), ENDED], empty_chat());
    assert_eq!(cut.link, resume(36.0, 1, 1_000.0, false));
    assert!(matches!(cut.run, Run::Running { .. }));
    let s = run(&[token(36.0, "변경 후 역할을 "), token(37.0, "백엔드로 바꿨어요"), done(38.0), ENDED], cut);
    assert_eq!(texts(&s), ["변경 후 역할을 백엔드로 바꿨어요"]);
    assert!(matches!(s.run, Run::Idle { .. }));
    assert_eq!(s.items.iter().filter(|i| matches!(i, ChatItem::User { .. })).count(), 1);
}

#[test]
fn waits_1s_2s_4s_then_8s_between_failed_reconnects_and_gives_up_after_five_minutes() {
    let mut s = run(&[send(), token(1.0, "안")], empty_chat());
    let mut delays = vec![];
    for _ in 0..(RESUME_DELAYS_MS.len() + 2) {
        s = reduce(&s, &ENDED);
        if let Link::Resume { delay_ms, .. } = s.link {
            delays.push(delay_ms);
        }
    }
    assert_eq!(delays, [1_000.0, 2_000.0, 4_000.0, 8_000.0, 8_000.0]);
    s = reduce(
        &s,
        &ChatAction::Closed {
            reason: CloseReason::Ended,
            at: 300_000.0,
        },
    );
    assert_eq!(s.link, Link::Closed);
    assert!(matches!(s.run, Run::Idle { .. }));
    assert_eq!(last_error_code(&s), Some(STREAM_LOST));
    assert!(matches!(s.items.last(), Some(ChatItem::Error { retry: true, retry_turn: Some(turn), .. }) if turn == "job-1"));
}

#[test]
fn counts_reconnects_again_from_one_after_a_reconnect_delivers_a_new_frame() {
    let s = run(&[send(), token(1.0, "안"), ENDED, ENDED, token(2.0, "녕"), ENDED], empty_chat());
    assert_eq!(s.link, resume(2.0, 1, 1_000.0, false));
}

#[test]
fn renews_the_session_and_resumes_at_once_on_401_instead_of_sending_the_message_again() {
    let s = run(&[send(), token(3.0, "안"), UNAUTHORIZED], empty_chat());
    assert_eq!(s.link, resume(3.0, 1, 0.0, true));
    assert_eq!(s.items.iter().map(ChatItem::type_name).collect::<Vec<_>>(), ["user", "agentText"]);
}

#[test]
fn fails_instead_of_sending_again_when_the_send_was_cut_before_any_frame() {
    let lost = run(&[send(), ENDED], empty_chat());
    assert_eq!(lost.link, Link::Closed);
    assert_eq!(last_error_code(&lost), Some(STREAM_LOST));
}

#[test]
fn sends_once_more_after_a_401_before_any_frame_and_fails_on_a_second_401() {
    let refused = run(&[send(), UNAUTHORIZED], empty_chat());
    assert_eq!(refused.link, Link::Resend);
    assert!(matches!(refused.run, Run::Running { .. }));
    assert!(!refused.items.iter().any(|i| matches!(i, ChatItem::Error { .. })));
    assert_eq!(reduce(&refused, &token(1.0, "안")), refused);
    let again = reduce(&refused, &ChatAction::Resent);
    assert_eq!(
        again.link,
        Link::Open {
            turn: None,
            seq: None,
            retries: 0,
            resend: false
        }
    );
    let denied = reduce(&again, &UNAUTHORIZED);
    assert_eq!(last_error_code(&denied), Some(STREAM_UNAUTHORIZED));
    assert_eq!(denied.link, Link::Closed);
}

#[test]
fn asks_for_the_transcript_to_be_read_again_when_a_resume_finds_nothing_running() {
    let s = run(
        &[
            send(),
            token(1.0, "안"),
            ENDED,
            ChatAction::Closed {
                reason: CloseReason::Idle,
                at: 0.0,
            },
        ],
        empty_chat(),
    );
    assert_eq!(s.link, Link::Reload);
    assert_eq!(s.run, Run::Idle { interrupted: false });
    assert!(!s.items.iter().any(|i| matches!(i, ChatItem::Error { .. })));
    assert_eq!(reduce(&s, &token(2.0, "녕")), s);
    assert_eq!(reduce(&s, &ENDED), s);
    let reopened = reduce(&s, &follow("job-2", None));
    assert_eq!(
        reopened.link,
        Link::Open {
            turn: Some("job-2".into()),
            seq: None,
            retries: 0,
            resend: false
        }
    );
}

#[test]
fn keeps_the_reconnect_count_when_the_driver_reconnects_with_follow_beyond_three_tries() {
    let reconnect = follow("job-1", Some(1.0));
    let once = run(&[send(), token(1.0, "안"), ENDED, reconnect.clone()], empty_chat());
    assert_eq!(
        once.link,
        Link::Open {
            turn: Some("job-1".into()),
            seq: Some(1.0),
            retries: 1,
            resend: false
        }
    );
    let s = run(&[ENDED, reconnect.clone(), ENDED, reconnect, ENDED], once);
    assert_eq!(s.link, resume(1.0, 4, 8_000.0, false));
    assert!(s.items.iter().all(|item| !matches!(item, ChatItem::Error { .. })));
}

#[test]
fn starts_the_count_from_zero_when_a_chat_opens_and_follows_a_live_run() {
    let s = run(&[follow("job-1", Some(4.0))], empty_chat());
    assert_eq!(
        s.link,
        Link::Open {
            turn: Some("job-1".into()),
            seq: Some(4.0),
            retries: 0,
            resend: false
        }
    );
}

#[test]
fn shows_the_server_error_when_a_reconnect_is_refused() {
    let refused = ChatAction::Closed {
        reason: CloseReason::Rejected(ServerError {
            code: "FORBIDDEN".into(),
            message: "other member".into(),
            user_message: String::new(),
            details: None,
        }),
        at: 0.0,
    };
    let s = run(&[send(), token(1.0, "안"), ENDED, refused], empty_chat());
    assert_eq!(s.link, Link::Closed);
    assert_eq!(last_error_code(&s), Some("FORBIDDEN"));
}

#[test]
fn ignores_a_close_after_the_run_already_ended() {
    let s = run(&[send(), done(1.0)], empty_chat());
    assert_eq!(reduce(&s, &ENDED), s);
}

fn gateway_error(seq: Option<f64>) -> ChatAction {
    let mut event = json!({ "type": "error", "error": { "code": "INTERNAL", "message": "poll failed" } });
    if let Some(seq) = seq {
        event["seq"] = json!(seq);
        event["turn"] = json!("job-1");
    }
    ChatAction::Frame(crate::features::chat::event_of(&event).unwrap())
}

#[test]
fn an_error_without_a_seq_resumes_from_the_last_seq_and_the_answer_goes_on() {
    let cut = run(&[send(), token(5.0, "안"), gateway_error(None), ENDED], empty_chat());
    assert_eq!(cut.link, resume(5.0, 1, 1_000.0, false));
    assert!(!cut.items.iter().any(|i| matches!(i, ChatItem::Error { .. })));
    let s = run(&[token(6.0, "녕"), done(7.0), ENDED], cut);
    assert_eq!(texts(&s), ["안녕"]);
    assert!(matches!(s.run, Run::Idle { .. }));
}

#[test]
fn an_error_with_a_seq_still_ends_the_run() {
    let s = run(&[send(), token(5.0, "안"), gateway_error(Some(6.0))], empty_chat());
    assert_eq!(s.link, Link::Closed);
    assert_eq!(last_error_code(&s), Some("INTERNAL"));
}

#[test]
fn an_error_without_a_seq_stays_hidden_until_the_five_minutes_are_spent() {
    let mut s = run(&[send(), token(5.0, "안")], empty_chat());
    for _ in 0..(RESUME_DELAYS_MS.len() + 2) {
        s = run(&[gateway_error(None), ENDED], s);
    }
    assert_eq!(s.link, resume(5.0, 5, 8_000.0, false));
    assert!(!s.items.iter().any(|i| matches!(i, ChatItem::Error { .. })));
    s = reduce(
        &s,
        &ChatAction::Closed {
            reason: CloseReason::Ended,
            at: 300_000.0,
        },
    );
    assert_eq!(s.link, Link::Closed);
    assert_eq!(last_error_code(&s), Some(STREAM_LOST));
}

fn keepalive(seq: Option<f64>) -> ChatAction {
    let mut event = json!({ "type": "notice", "text": "" });
    if let Some(seq) = seq {
        event["seq"] = json!(seq);
        event["turn"] = json!("job-1");
    }
    ChatAction::Frame(crate::features::chat::event_of(&event).unwrap())
}

#[test]
fn an_empty_notice_adds_nothing_and_a_clean_close_after_it_resumes_from_the_last_real_seq() {
    let before = run(&[send(), token(5.0, "안")], empty_chat());
    let s = run(&[keepalive(None)], before.clone());
    assert_eq!(s.items, before.items);
    assert_eq!(s.run, before.run);
    let cut = run(&[ENDED], s);
    assert_eq!(cut.link, resume(5.0, 1, 1_000.0, false));
}

#[test]
fn a_keepalive_with_a_seq_does_not_move_the_cursor() {
    let s = run(&[send(), token(5.0, "안"), keepalive(Some(9.0)), ENDED], empty_chat());
    assert_eq!(s.link, resume(5.0, 1, 1_000.0, false));
}

#[test]
fn each_keepalive_cycle_starts_the_retries_over() {
    let mut s = run(&[send(), token(5.0, "안")], empty_chat());
    for _ in 0..(RESUME_DELAYS_MS.len() + 2) {
        s = run(&[keepalive(None), ENDED], s);
        assert_eq!(s.link, resume(5.0, 1, 1_000.0, false));
    }
    assert!(!s.items.iter().any(|i| matches!(i, ChatItem::Error { .. })));
}

#[test]
fn a_keepalive_before_any_event_resumes_from_the_start_instead_of_failing() {
    let s = run(&[send(), keepalive(None), ENDED], empty_chat());
    assert!(matches!(s.link, Link::Resume { seq, retries: 1, .. } if seq == 0.0));
    assert!(!s.items.iter().any(|i| matches!(i, ChatItem::Error { .. })));
}

fn closed_at(at: f64) -> ChatAction {
    ChatAction::Closed {
        reason: CloseReason::Ended,
        at,
    }
}

#[test]
fn the_five_minute_window_is_measured_with_the_clock_not_the_number_of_tries() {
    let mut s = run(&[send(), token(1.0, "안"), closed_at(0.0)], empty_chat());
    assert_eq!(s.link, resume(1.0, 1, 1_000.0, false));
    s = reduce(&s, &closed_at(200_000.0));
    assert_eq!(s.link, resume(1.0, 2, 2_000.0, false));
    s = reduce(&s, &closed_at(299_500.0));
    assert_eq!(s.link, resume(1.0, 3, 500.0, false));
    s = reduce(&s, &closed_at(300_000.0));
    assert_eq!(s.link, Link::Closed);
    assert_eq!(last_error_code(&s), Some(STREAM_LOST));
    assert!(matches!(s.items.last(), Some(ChatItem::Error { retry: true, retry_turn: Some(turn), .. }) if turn == "job-1"));
}

#[test]
fn a_new_frame_starts_the_five_minute_window_again() {
    let mut s = run(&[send(), token(1.0, "안"), closed_at(100_000.0)], empty_chat());
    assert_eq!(s.link, resume(1.0, 1, 1_000.0, false));
    s = reduce(&s, &token(2.0, "녕"));
    assert!(s.liveness.reconnect_since.is_none());
    s = reduce(&s, &closed_at(250_000.0));
    assert_eq!(s.link, resume(2.0, 1, 1_000.0, false));
}

#[test]
fn a_message_the_server_took_before_any_numbered_frame_retries_the_chat_read() {
    let accepted = ChatAction::UserMessage {
        local: "u1".into(),
        id: "server-1".into(),
        text: "백엔드로 바꿔줘".into(),
        masked: false,
    };
    let s = run(&[send(), accepted, ENDED], empty_chat());
    assert!(matches!(s.link, Link::Resume { reload: true, delay_ms, .. } if delay_ms == 1_000.0));
    assert!(s.items.iter().all(|item| !matches!(item, ChatItem::Error { .. })));
}

#[test]
fn a_401_resumes_three_times_then_fails_unauthorized() {
    let mut s = run(&[send(), token(1.0, "안")], empty_chat());
    for _ in 0..RESUME_DELAYS_MS.len() {
        s = reduce(&s, &UNAUTHORIZED);
        assert!(matches!(s.link, Link::Resume { refresh: true, .. }));
    }
    s = reduce(&s, &UNAUTHORIZED);
    assert_eq!(s.link, Link::Closed);
    assert_eq!(last_error_code(&s), Some(STREAM_UNAUTHORIZED));
}

#[test]
fn the_five_minute_window_uses_the_runtime_clock_not_the_page_clock() {
    let page = 10.0 * 365.0 * 24.0 * 60.0 * 60.0 * 1000.0;
    let mut s = run(&[send(), token(1.0, "안")], empty_chat());
    let base = s.liveness.last_byte_at;
    s = reduce(
        &s,
        &ChatAction::Tick {
            at: base + page,
            now: base + 1_000.0,
        },
    );
    assert_eq!(s.link, resume(1.0, 1, 1_000.0, false));
    s = reduce(&s, &follow("job-1", Some(1.0)));
    s = reduce(
        &s,
        &ChatAction::Tick {
            at: base + page + 300_000.0,
            now: base + 301_000.0,
        },
    );
    assert_eq!(s.link, Link::Closed);
    assert_eq!(last_error_code(&s), Some(STREAM_LOST));
}

#[test]
fn a_silent_tick_uses_the_page_clock_for_the_silence() {
    let mut s = run(&[send(), token(1.0, "안")], empty_chat());
    let base = s.liveness.last_byte_at;
    s = reduce(&s, &ChatAction::Tick { at: base + 45_000.0, now: 0.0 });
    assert_eq!(s.link, resume(1.0, 1, 1_000.0, false));
}

#[test]
fn a_new_send_does_not_inherit_the_previous_server_user() {
    let accepted = ChatAction::UserMessage {
        local: "u1".into(),
        id: "server-1".into(),
        text: "백엔드로 바꿔줘".into(),
        masked: false,
    };
    let mut s = run(&[send(), accepted], empty_chat());
    assert!(s.liveness.server_user);
    s.liveness.reconnect_since = Some(1.0);
    s.liveness.stream_gone_turn = Some("job-1".into());
    let s = reduce(
        &s,
        &ChatAction::Follow {
            turn: None,
            after: None,
            at: 2.0,
            send: true,
        },
    );
    assert!(!s.liveness.server_user);
    assert!(s.liveness.reconnect_since.is_none());
    assert!(s.liveness.stream_gone_turn.is_none());
}
