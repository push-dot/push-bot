use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value as Json};

use super::session_tests::{ask, cut, empty, gated, n, push, s, send, stage_file, status, streams, thread, world};
use super::start;
use crate::app::runtime::Start;
use crate::app::world::{World, NOW};
use crate::shapes;
use crate::shared::testing::reply;

fn refusal(code: &str, status_code: u16) -> exact_runner::Outcome {
    reply(status_code, json!({ "error": { "code": code, "message": "막혔어요", "details": {} } }))
}

fn retry_flow(w: &mut World) -> Box<dyn crate::app::flow::Flow> {
    match start(&mut w.app, &mut w.store, "chatRetryAnswer", &[s("b1"), s("t1")]).unwrap().unwrap() {
        Start::Flow(flow) => flow,
        _ => panic!("chatRetryAnswer is a flow"),
    }
}

fn keepalives_for(w: &mut World, id: u64, ms: f64) {
    let mut elapsed = 0.0;
    while elapsed < ms {
        w.now += 30_000.0;
        w.deliver(id, super::session_tests::frame(json!({ "type": "notice", "text": "" }), 1.0, "t1"));
        w.settle();
        elapsed += 30_000.0;
    }
}

#[test]
fn gap_a_a_consent_refusal_leaves_the_bubble_unaccepted_while_the_sheet_is_open() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "서류 봐 줘");
    let first = thread(&mut w, "b1", 1.0);
    let held = push(&mut w, first, refusal("CONSENT_REQUIRED", 403));
    assert!(held.consent);
    let row = held.rows.iter().find(|r| r.text == "서류 봐 줘").unwrap();
    assert_eq!(row.kind, "sending", "a message waiting for consent is not accepted");
}

#[test]
fn gap_a_declining_marks_the_bubble_failed_and_try_again_opens_the_sheet() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "서류 봐 줘");
    let first = thread(&mut w, "b1", 1.0);
    let held = push(&mut w, first, refusal("CONSENT_REQUIRED", 403));
    assert!(held.consent);

    let declined: shapes::ChatView = ask(&mut w, "chatConsentDeclined", &[s("b1")]);
    assert!(!declined.consent);
    assert!(declined.rows.iter().any(|r| r.kind == "failed" && r.text == "서류 봐 줘"));

    let before = streams(&w).len();
    let retried: shapes::ChatView = ask(&mut w, "chatResend", &[s("b1")]);
    assert!(retried.consent, "Try again opens the consent sheet instead of posting");
    assert!(retried.rows.iter().any(|r| r.kind == "sending" && r.text == "서류 봐 줘"));
    assert_eq!(streams(&w).len(), before, "Try again sends nothing while the sheet is open");
}

#[test]
fn gap_b_a_transcript_read_keeps_a_failed_bubble_until_it_is_accepted() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let first = thread(&mut w, "b1", 1.0);
    let failed = push(&mut w, first, cut());
    assert!(failed.rows.iter().any(|r| r.kind == "failed"));

    let reopened = thread(&mut w, "b1", 0.0);
    let v = super::session_tests::answered(&w, reopened);
    assert!(
        v.rows.iter().any(|r| r.kind == "failed" && r.text == "안녕"),
        "the failed bubble survives the read"
    );
}

#[test]
fn gap_b_a_transcript_read_keeps_a_not_yet_accepted_bubble_and_the_working_row() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let _first = thread(&mut w, "b1", 1.0);

    let reopened = thread(&mut w, "b1", 0.0);
    let v = super::session_tests::answered(&w, reopened);
    assert!(v.rows.iter().any(|r| r.kind == "sending" && r.text == "안녕"));
    assert!(v.running, "the chat never looks idle while the message is unaccepted");
}

#[test]
fn gap_c_a_replaced_stream_still_marks_its_unaccepted_message_failed() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let first = thread(&mut w, "b1", 1.0);
    w.app.chat().sessions.of("b1").send_seq += 1;
    let v = push(&mut w, first, status(500));
    assert!(v.rows.iter().any(|r| r.kind == "failed" && r.text == "안녕"));
}

#[test]
fn gap_d_a_send_whose_flow_dies_before_the_post_is_sent_when_the_chat_opens_again() {
    let open = Rc::new(RefCell::new(false));
    let mut w = gated(open.clone(), Rc::new(RefCell::new(false)), |_| empty());
    thread(&mut w, "b1", 0.0);
    w.now = NOW + 600_000.0;
    send(&mut w, "b1", "안녕");
    let old = thread(&mut w, "b1", 1.0);
    assert!(streams(&w).is_empty(), "the POST has not started while the token is unavailable");
    w.abandon(old);
    *open.borrow_mut() = true;

    let _again = thread(&mut w, "b1", 2.0);
    assert_eq!(streams(&w).len(), 1, "the reopened chat posts the waiting message");
    assert_eq!(streams(&w)[0].body, json!({ "text": "안녕" }));
}

#[test]
fn gap_d_a_send_that_never_starts_fails_after_the_accept_window() {
    let open = Rc::new(RefCell::new(false));
    let mut w = gated(open, Rc::new(RefCell::new(false)), |_| empty());
    thread(&mut w, "b1", 0.0);
    w.now = NOW + 600_000.0;
    send(&mut w, "b1", "안녕");
    let old = thread(&mut w, "b1", 1.0);
    w.abandon(old);

    w.now += 15_000.0;
    let v: shapes::ChatView = ask(&mut w, "chatReconnectTick", &[s("b1"), n(0.0)]);
    assert!(v.rows.iter().any(|r| r.kind == "failed" && r.text == "안녕"));
    assert!(!v.running);
}

#[test]
fn gap_c_reopening_while_the_post_is_open_keeps_one_bubble_when_the_first_post_is_accepted() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let first = thread(&mut w, "b1", 1.0);

    let reopened = thread(&mut w, "b1", 0.0);
    let _ = super::session_tests::answered(&w, reopened);
    let v = push(
        &mut w,
        first,
        super::session_tests::raw(json!({
            "type": "user_message",
            "id": "server-1",
            "text": "안녕",
            "masked": false
        })),
    );
    let mine: Vec<_> = v.rows.iter().filter(|r| r.text == "안녕").collect();
    assert_eq!(mine.len(), 1, "one bubble for the accepted message");
    assert_ne!(mine[0].kind, "failed");
}

#[test]
fn gap_d_reopening_after_the_post_started_reuses_its_key_and_keeps_one_bubble() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let first = thread(&mut w, "b1", 1.0);
    let key = super::session_tests::header(streams(&w)[0], "Idempotency-Key").unwrap();

    let reopened = thread(&mut w, "b1", 0.0);
    let _ = super::session_tests::answered(&w, reopened);
    for call in streams(&w) {
        assert_eq!(super::session_tests::header(call, "Idempotency-Key").as_deref(), Some(key.as_str()));
    }
    let v = push(
        &mut w,
        first,
        super::session_tests::raw(json!({
            "type": "user_message",
            "id": "server-1",
            "text": "안녕",
            "masked": false
        })),
    );
    assert_eq!(v.rows.iter().filter(|r| r.text == "안녕").count(), 1);
}

#[test]
fn gap_e_a_new_send_does_not_make_an_earlier_failed_bubble_look_accepted_and_each_retry_uses_its_own_key() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "첫 번째");
    let first = thread(&mut w, "b1", 1.0);
    let failed_first = push(&mut w, first, cut());
    assert!(failed_first.rows.iter().any(|r| r.kind == "failed" && r.text == "첫 번째"));
    let key_first = super::session_tests::header(streams(&w)[0], "Idempotency-Key").unwrap();

    let second_view = send(&mut w, "b1", "두 번째");
    assert!(
        second_view.rows.iter().any(|r| r.kind == "failed" && r.text == "첫 번째"),
        "the earlier failed bubble stays failed"
    );
    let second = thread(&mut w, "b1", 2.0);
    let failed_second = push(&mut w, second, cut());
    let failed: Vec<_> = failed_second.rows.iter().filter(|r| r.kind == "failed").collect();
    assert_eq!(failed.len(), 2, "both failed bubbles stay, in order");
    assert_eq!(failed[0].text, "첫 번째");
    assert_eq!(failed[1].text, "두 번째");
    let key_second = super::session_tests::header(streams(&w)[1], "Idempotency-Key").unwrap();
    assert_ne!(key_first, key_second);

    let retried: shapes::ChatView = ask(&mut w, "chatResend", &[s("b1"), s("local-1")]);
    assert!(retried.rows.iter().any(|r| r.kind == "sending" && r.text == "첫 번째"));
    let _third = thread(&mut w, "b1", 3.0);
    let calls = streams(&w);
    let retry_call = calls.last().unwrap();
    assert_eq!(retry_call.body, json!({ "text": "첫 번째" }));
    assert_eq!(super::session_tests::header(retry_call, "Idempotency-Key").as_deref(), Some(key_first.as_str()));
    assert!(
        retried.rows.iter().any(|r| r.kind == "failed" && r.text == "두 번째"),
        "the other failed bubble stays"
    );
}

fn turn_json(id: &str, status: &str, text: &str, answer: Option<&str>, events: Json) -> Json {
    json!({
        "id": id,
        "status": status,
        "createdAt": "2026-11-25T21:00:00Z",
        "user": { "messageId": format!("m-{id}"), "text": text, "attachments": [] },
        "answer": null,
        "events": events,
        "assistant": answer.map(|text| json!({ "messageId": format!("a-{id}"), "text": text, "sources": [] })),
    })
}

#[test]
fn a_204_then_a_transcript_without_a_reply_shows_the_no_answer_row() {
    let transcript = Rc::new(RefCell::new(None::<Json>));
    let seen = transcript.clone();
    let mut w = world(move |r| {
        if r.url.contains("/transcript") {
            if let Some(turn) = seen.borrow().clone() {
                return super::session_tests::page(vec![turn], None, Json::Null);
            }
        }
        empty()
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let id = thread(&mut w, "b1", 1.0);
    assert_eq!(push(&mut w, id, status(204)).link, "reload");
    *transcript.borrow_mut() = Some(turn_json("t1", "DONE", "안녕", None, json!([])));
    let reread = thread(&mut w, "b1", 2.0);
    let v = super::session_tests::answered(&w, reread);
    assert!(v.rows.iter().any(|r| r.retry && r.text.contains("답변을 받지 못했어요")), "{:?}", v.rows);
    assert!(!v.running);
}

#[test]
fn a_pending_turn_without_live_keeps_the_working_row_through_repeated_reads() {
    let transcript = Rc::new(RefCell::new(turn_json("t1", "PENDING", "안녕", None, json!([]))));
    let seen = transcript.clone();
    let mut w = world(move |r| {
        if r.url.contains("/transcript") {
            return super::session_tests::page(vec![seen.borrow().clone()], None, Json::Null);
        }
        empty()
    });
    let first = thread(&mut w, "b1", 0.0);
    let v = super::session_tests::answered(&w, first);
    assert!(v.running);
    assert_eq!(v.reread_ms, 2_000.0);
    assert!(!v.rows.iter().any(|r| r.retry));

    let second = thread(&mut w, "b1", 1.0);
    let v = super::session_tests::answered(&w, second);
    assert!(v.running);
    assert_eq!(v.reread_ms, 4_000.0);
    assert!(!v.rows.iter().any(|r| r.retry));

    let third = thread(&mut w, "b1", 2.0);
    let v = super::session_tests::answered(&w, third);
    assert_eq!(v.reread_ms, 8_000.0);
    assert!(!v.rows.iter().any(|r| r.retry));
}

#[test]
fn a_keepalive_only_stream_shows_the_slow_line_and_a_real_event_clears_it() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let id = thread(&mut w, "b1", 1.0);
    let v = push(
        &mut w,
        id,
        super::session_tests::raw(json!({ "type": "user_message", "id": "server-1", "text": "안녕", "masked": false })),
    );
    assert!(!v.status.contains("늦어지고"));
    let v = push(&mut w, id, super::session_tests::frame(json!({ "type": "notice", "text": "" }), 2.0, "t1"));
    assert!(!v.status.contains("늦어지고"));
    w.now += 30_000.0;
    let v: shapes::ChatView = ask(&mut w, "chatReconnectTick", &[s("b1")]);
    assert_eq!(v.status, "답변이 늦어지고 있어요");
    let v = push(&mut w, id, super::session_tests::token("답", 1.0));
    assert!(!v.status.contains("늦어지고"));
}

#[test]
fn silence_without_bytes_uses_the_resume_path_after_45_seconds() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let id = thread(&mut w, "b1", 1.0);
    let _ = push(
        &mut w,
        id,
        super::session_tests::raw(json!({ "type": "user_message", "id": "server-1", "text": "안녕", "masked": false })),
    );
    let v = push(&mut w, id, super::session_tests::token("답", 1.0));
    assert!(v.running);
    w.now += 45_000.0;
    let v: shapes::ChatView = ask(&mut w, "chatReconnectTick", &[s("b1")]);
    assert_eq!(v.link, "resume");
    assert!(v.running);
    let _again = thread(&mut w, "b1", 2.0);
    assert!(streams(&w).iter().any(|c| c.path.starts_with("/bots/b1/stream?after=1")));
}

#[test]
fn a_cancelled_accepted_stream_does_not_mark_the_send_interrupted() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let id = thread(&mut w, "b1", 1.0);
    let _ = push(
        &mut w,
        id,
        super::session_tests::raw(json!({ "type": "user_message", "id": "server-1", "text": "안녕", "masked": false })),
    );
    let _ = push(&mut w, id, super::session_tests::token("답", 1.0));
    w.abandon(id);
    let session = w.app.chat().sessions.of("b1");
    assert!(!session.send_interrupted);
    assert!(session.sending.is_none());
}

#[test]
fn a_resume_after_silence_posts_once_and_keeps_one_user_bubble() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let id = thread(&mut w, "b1", 1.0);
    let _ = push(
        &mut w,
        id,
        super::session_tests::raw(json!({ "type": "user_message", "id": "server-1", "text": "안녕", "masked": false })),
    );
    let _ = push(&mut w, id, super::session_tests::token("답", 1.0));
    w.now += 45_000.0;
    let v: shapes::ChatView = ask(&mut w, "chatReconnectTick", &[s("b1")]);
    assert_eq!(v.link, "resume");
    let _again = thread(&mut w, "b1", 2.0);
    let v: shapes::ChatView = ask(&mut w, "chatWriteDiagnostics", &[s("b1")]);
    assert_eq!(streams(&w).iter().filter(|c| c.path == "/bots/b1/messages/stream").count(), 1);
    assert_eq!(v.rows.iter().filter(|r| r.text == "안녕").count(), 1);
    assert!(!w.app.chat().sessions.of("b1").send_interrupted);
}

#[test]
fn a_failed_resume_stream_returns_to_resume_with_its_delay() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let id = thread(&mut w, "b1", 1.0);
    let _ = push(
        &mut w,
        id,
        super::session_tests::raw(json!({ "type": "user_message", "id": "server-1", "text": "안녕", "masked": false })),
    );
    let _ = push(&mut w, id, super::session_tests::token("답", 1.0));
    w.now += 45_000.0;
    let v: shapes::ChatView = ask(&mut w, "chatReconnectTick", &[s("b1")]);
    assert_eq!(v.link, "resume");
    let again = thread(&mut w, "b1", 2.0);
    let v = push(&mut w, again, cut());
    assert_eq!(v.link, "resume");
    assert_eq!(v.delay_ms, 2_000.0);
    assert!(v.running);
    let _third = thread(&mut w, "b1", 3.0);
    assert_eq!(streams(&w).iter().filter(|c| c.path.starts_with("/bots/b1/stream?after=1")).count(), 2);
}

#[test]
fn a_stream_with_no_bytes_for_45_seconds_resumes_without_a_banner() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let id = thread(&mut w, "b1", 1.0);
    let _ = push(
        &mut w,
        id,
        super::session_tests::raw(json!({ "type": "user_message", "id": "server-1", "text": "안녕", "masked": false })),
    );
    let v = push(&mut w, id, super::session_tests::token("답", 1.0));
    assert!(v.running);
    w.advance(45_000.0);
    let v = super::session_tests::answered(&w, id);
    assert_eq!(v.link, "resume");
    assert!(!v.reconnecting_banner);
    assert!(v.running);
}

#[test]
fn keepalives_are_bytes_and_do_not_trigger_the_45_second_resume() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let id = thread(&mut w, "b1", 1.0);
    let _ = push(
        &mut w,
        id,
        super::session_tests::raw(json!({ "type": "user_message", "id": "server-1", "text": "안녕", "masked": false })),
    );
    let keepalive = || super::session_tests::frame(json!({ "type": "notice", "text": "" }), 1.0, "t1");
    let mut v = push(&mut w, id, keepalive());
    w.advance(44_000.0);
    v = super::session_tests::answered(&w, id);
    assert_eq!(v.link, "open");
    assert!(v.running);
    v = push(&mut w, id, keepalive());
    w.advance(44_000.0);
    v = super::session_tests::answered(&w, id);
    assert_eq!(v.link, "open");
    assert!(!v.reconnecting_banner);
    assert!(v.running);
}

#[test]
fn a_waiting_card_does_not_show_the_slow_line_or_an_error_for_ten_minutes() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let id = thread(&mut w, "b1", 1.0);
    let _ = push(
        &mut w,
        id,
        super::session_tests::raw(json!({ "type": "user_message", "id": "server-1", "text": "안녕", "masked": false })),
    );
    let v = push(
        &mut w,
        id,
        super::session_tests::frame(
            json!({ "type": "status", "text": "답을 기다려요", "phase": "waiting", "since": "2026-11-25T21:00:00Z", "for": "answer", "cardId": "c1" }),
            1.0,
            "t1",
        ),
    );
    assert_eq!(v.status, "답을 기다려요");
    w.now += 600_000.0;
    let v: shapes::ChatView = ask(&mut w, "chatReconnectTick", &[s("b1")]);
    assert_eq!(v.status, "답을 기다려요");
    assert!(!v.rows.iter().any(|r| r.retry));
    assert!(v.running);
}

#[test]
fn an_offline_transcript_read_is_a_connection_error_not_the_no_answer_row() {
    let mode = Rc::new(RefCell::new("empty"));
    let seen = mode.clone();
    let mut w = world(move |r| {
        if r.url.contains("/transcript") {
            return match *seen.borrow() {
                "offline" => reply(500, json!({ "error": { "code": "INTERNAL", "message": "down" } })),
                "pending" => super::session_tests::page(vec![turn_json("t1", "PENDING", "안녕", None, json!([]))], None, Json::Null),
                _ => empty(),
            };
        }
        empty()
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let id = thread(&mut w, "b1", 1.0);
    assert_eq!(push(&mut w, id, status(204)).link, "reload");
    *mode.borrow_mut() = "pending";
    let reread = thread(&mut w, "b1", 2.0);
    assert!(super::session_tests::answered(&w, reread).running);
    *mode.borrow_mut() = "offline";
    let reread = thread(&mut w, "b1", 3.0);
    let v = super::session_tests::answered(&w, reread);
    assert!(!v.rows.iter().any(|r| r.text.contains("답변을 받지 못했어요")));
    assert!(v.rows.iter().any(|r| r.kind == "notice"));
}
#[test]
fn a_running_turn_silent_for_180_seconds_keeps_working_and_rereads_for_30_minutes() {
    let turn = Rc::new(RefCell::new(turn_json("t1", "RUNNING", "안녕", None, json!([]))));
    let seen = turn.clone();
    let mut w = world(move |r| {
        if r.url.contains("/transcript") {
            super::session_tests::page(vec![seen.borrow().clone()], None, json!({ "turnId": "t1", "lastSeq": 1 }))
        } else {
            empty()
        }
    });
    let mut id = thread(&mut w, "b1", 0.0);
    let mut v = push(
        &mut w,
        id,
        super::session_tests::frame(
            json!({ "type": "status", "text": "읽는 중", "phase": "working", "since": "2026-11-25T21:00:00Z" }),
            1.0,
            "t1",
        ),
    );
    assert!(v.running);
    for _ in 0..10 {
        keepalives_for(&mut w, id, 180_000.0);
        let tick: shapes::ChatView = ask(&mut w, "chatReconnectTick", &[s("b1")]);
        assert!(tick.running);
        assert!(!tick.rows.iter().any(|r| r.retry));
        id = thread(&mut w, "b1", 1.0);
        v = ask(&mut w, "chatWriteDiagnostics", &[s("b1")]);
        assert!(v.running);
        assert!(!v.rows.iter().any(|r| r.retry));
    }
    assert_eq!(v.status, "답변이 늦어지고 있어요");
}

#[test]
fn a_silent_turn_that_ended_without_an_answer_shows_the_error_after_180_seconds() {
    let turn = Rc::new(RefCell::new(turn_json("t1", "RUNNING", "안녕", None, json!([]))));
    let live = Rc::new(RefCell::new(true));
    let seen = turn.clone();
    let seen_live = live.clone();
    let mut w = world(move |r| {
        if r.url.contains("/transcript") {
            let live = if *seen_live.borrow() {
                json!({ "turnId": "t1", "lastSeq": 1 })
            } else {
                Json::Null
            };
            super::session_tests::page(vec![seen.borrow().clone()], None, live)
        } else {
            empty()
        }
    });
    let id = thread(&mut w, "b1", 0.0);
    let _ = push(
        &mut w,
        id,
        super::session_tests::frame(
            json!({ "type": "status", "text": "읽는 중", "phase": "working", "since": "2026-11-25T21:00:00Z" }),
            1.0,
            "t1",
        ),
    );
    keepalives_for(&mut w, id, 180_000.0);
    let tick: shapes::ChatView = ask(&mut w, "chatReconnectTick", &[s("b1")]);
    assert!(tick.reread_ms > 0.0);
    *turn.borrow_mut() = turn_json("t1", "DONE", "안녕", None, json!([]));
    *live.borrow_mut() = false;
    let reread = thread(&mut w, "b1", 1.0);
    let v = super::session_tests::answered(&w, reread);
    assert!(!v.running);
    assert!(v.rows.iter().any(|r| r.retry && r.text.contains("답변을 받지 못했어요")));
}

#[test]
fn an_offline_read_at_the_lost_answer_check_is_a_connection_error() {
    let turn = Rc::new(RefCell::new(turn_json("t1", "RUNNING", "안녕", None, json!([]))));
    let mode = Rc::new(RefCell::new("running"));
    let seen = turn.clone();
    let seen_mode = mode.clone();
    let mut w = world(move |r| {
        if r.url.contains("/transcript") {
            if *seen_mode.borrow() == "offline" {
                return reply(500, json!({ "error": { "code": "INTERNAL", "message": "down" } }));
            }
            return super::session_tests::page(vec![seen.borrow().clone()], None, json!({ "turnId": "t1", "lastSeq": 1 }));
        }
        empty()
    });
    let id = thread(&mut w, "b1", 0.0);
    let _ = push(
        &mut w,
        id,
        super::session_tests::frame(
            json!({ "type": "status", "text": "읽는 중", "phase": "working", "since": "2026-11-25T21:00:00Z" }),
            1.0,
            "t1",
        ),
    );
    keepalives_for(&mut w, id, 180_000.0);
    let _: shapes::ChatView = ask(&mut w, "chatReconnectTick", &[s("b1")]);
    *mode.borrow_mut() = "offline";
    let reread = thread(&mut w, "b1", 1.0);
    let v = super::session_tests::answered(&w, reread);
    assert!(!v.running);
    assert!(!v.rows.iter().any(|r| r.text.contains("답변을 받지 못했어요")));
    assert!(v.rows.iter().any(|r| r.kind == "notice"));
}

#[test]
fn try_again_on_an_ended_turn_reads_once_and_sends_no_post() {
    let mut w = world(|_| super::session_tests::page(vec![turn_json("t1", "DONE", "안녕", None, json!([]))], None, Json::Null));
    let opened = thread(&mut w, "b1", 0.0);
    let v = super::session_tests::answered(&w, opened);
    assert!(v.rows.iter().any(|r| r.retry));
    let before = streams(&w).len();
    let v: shapes::ChatView = ask(&mut w, "chatRetryAnswer", &[s("b1"), s("t1")]);
    assert!(v.rows.iter().any(|r| r.retry));
    assert!(!v.retrying);
    assert_eq!(streams(&w).len(), before, "no POST for an ended turn in commit 1");
    assert_eq!(v.rows.iter().filter(|r| r.text == "안녕").count(), 1);
}

#[test]
fn try_again_on_a_running_turn_follows_it_and_sends_nothing() {
    let mut w = world(|_| {
        super::session_tests::page(
            vec![turn_json("t1", "RUNNING", "안녕", None, json!([]))],
            None,
            json!({ "turnId": "t1", "lastSeq": 2 }),
        )
    });
    let _opened = thread(&mut w, "b1", 0.0);
    assert!(streams(&w).iter().any(|c| c.path.starts_with("/bots/b1/stream?after=2")));
    let before = streams(&w).len();
    let v: shapes::ChatView = ask(&mut w, "chatRetryAnswer", &[s("b1"), s("t1")]);
    assert!(v.running);
    assert_eq!(v.link, "resume");
    assert_eq!(streams(&w).len(), before, "Try again opens no second stream and sends nothing");
    assert!(!v.rows.iter().any(|r| r.retry));
}
#[test]
fn try_again_on_an_answered_turn_shows_it_and_sends_nothing() {
    let mode = Rc::new(RefCell::new("unanswered"));
    let seen = mode.clone();
    let mut w = world(move |_| {
        let turn = if *seen.borrow() == "answered" {
            turn_json(
                "t1",
                "DONE",
                "안녕",
                Some("네"),
                json!([{ "type": "token", "text": "네", "seq": 1, "at": "2026-11-25T21:00:00Z" }]),
            )
        } else {
            turn_json("t1", "DONE", "안녕", None, json!([]))
        };
        super::session_tests::page(vec![turn], None, Json::Null)
    });
    let opened = thread(&mut w, "b1", 0.0);
    let v = super::session_tests::answered(&w, opened);
    assert!(v.rows.iter().any(|r| r.retry));
    *mode.borrow_mut() = "answered";
    let before = streams(&w).len();
    let v: shapes::ChatView = ask(&mut w, "chatRetryAnswer", &[s("b1"), s("t1")]);
    assert!(!v.rows.iter().any(|r| r.retry));
    assert!(v.rows.iter().any(|r| r.kind == "bot" && r.text == "네"));
    assert_eq!(streams(&w).len(), before);
}
#[test]
fn try_again_on_a_failed_read_puts_the_row_back_with_the_button() {
    let mode = Rc::new(RefCell::new("unanswered"));
    let seen = mode.clone();
    let mut w = world(move |r| {
        if r.url.contains("/transcript") {
            if *seen.borrow() == "offline" {
                return reply(500, json!({ "error": { "code": "INTERNAL", "message": "down" } }));
            }
            return super::session_tests::page(vec![turn_json("t1", "DONE", "안녕", None, json!([]))], None, Json::Null);
        }
        empty()
    });
    let opened = thread(&mut w, "b1", 0.0);
    let v = super::session_tests::answered(&w, opened);
    assert!(v.rows.iter().any(|r| r.retry));
    *mode.borrow_mut() = "offline";
    let v: shapes::ChatView = ask(&mut w, "chatRetryAnswer", &[s("b1"), s("t1")]);
    assert!(v.rows.iter().any(|r| r.retry));
    assert!(!v.retrying);
}

#[test]
fn a_double_tap_on_try_again_reads_once_and_adds_no_bubble() {
    let mut w = world(|_| super::session_tests::page(vec![turn_json("t1", "DONE", "안녕", None, json!([]))], None, Json::Null));
    let opened = thread(&mut w, "b1", 0.0);
    let v = super::session_tests::answered(&w, opened);
    assert!(v.rows.iter().any(|r| r.retry));
    let reads = |w: &World| w.paths().iter().filter(|p| *p == "GET /bots/b1/transcript?limit=30").count();
    let before = reads(&w);
    let first_flow = retry_flow(&mut w);
    let first = w.spawn_boxed(first_flow);
    let second_flow = retry_flow(&mut w);
    let second = w.spawn_boxed(second_flow);
    w.settle();
    assert_eq!(reads(&w), before + 1);
    let v = super::session_tests::answered(&w, first);
    assert_eq!(v.rows.iter().filter(|r| r.text == "안녕").count(), 1);
    assert!(v.rows.iter().any(|r| r.retry));
    let _ = second;
}

#[test]
fn a_failed_turn_with_fixed_text_shows_one_error_row_with_retry() {
    let turn = turn_json(
        "t1",
        "FAILED",
        "안녕",
        Some("잠시 뒤에 다시 시도해 주세요."),
        json!([
            { "type": "token", "text": "잠시 뒤에 다시 시도해 주세요.", "seq": 1, "at": "2026-11-25T21:00:00Z" },
            { "type": "error", "error": { "code": "TURN_FAILED", "message": "잠시 뒤에 다시 시도해 주세요.", "userMessage": "잠시 뒤에 다시 시도해 주세요." }, "seq": 2, "at": "2026-11-25T21:00:00Z" }
        ]),
    );
    let mut w = world(move |_| super::session_tests::page(vec![turn.clone()], None, Json::Null));
    let opened = thread(&mut w, "b1", 0.0);
    let v = super::session_tests::answered(&w, opened);
    let errors: Vec<_> = v.rows.iter().filter(|r| r.retry).collect();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].text, "잠시 뒤에 다시 시도해 주세요.");
}

#[test]
fn a_409_idempotency_conflict_fails_at_once_and_try_again_uses_a_new_key() {
    let mut w = world(|r| {
        if r.url.contains("/transcript") {
            empty()
        } else {
            reply(409, json!({ "error": { "code": "IDEMPOTENCY_CONFLICT", "message": "다른 메시지" } }))
        }
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let first = thread(&mut w, "b1", 1.0);
    let failed = push(
        &mut w,
        first,
        reply(409, json!({ "error": { "code": "IDEMPOTENCY_CONFLICT", "message": "다른 메시지" } })),
    );
    assert!(failed.rows.iter().any(|r| r.kind == "failed" && r.text == "안녕"));
    let key = super::session_tests::header(streams(&w)[0], "Idempotency-Key").unwrap();

    let retried: shapes::ChatView = ask(&mut w, "chatResend", &[s("b1"), s("local-1")]);
    assert!(retried.rows.iter().any(|r| r.kind == "sending" && r.text == "안녕"));
    let _second = thread(&mut w, "b1", 2.0);
    let calls = streams(&w);
    assert_eq!(calls.len(), 2);
    let new_key = super::session_tests::header(calls[1], "Idempotency-Key").unwrap();
    assert_ne!(new_key, key);
}

#[test]
fn a_500_and_503_keep_the_same_key_for_try_again() {
    for code in [500u16, 503] {
        let mut w = world(move |r| {
            if r.url.contains("/transcript") {
                empty()
            } else {
                reply(code, json!({ "error": { "code": "INTERNAL", "message": "down" } }))
            }
        });
        thread(&mut w, "b1", 0.0);
        send(&mut w, "b1", "안녕");
        let first = thread(&mut w, "b1", 1.0);
        let failed = push(&mut w, first, reply(code, json!({ "error": { "code": "INTERNAL", "message": "down" } })));
        assert!(failed.rows.iter().any(|r| r.kind == "failed"));
        let key = super::session_tests::header(streams(&w)[0], "Idempotency-Key").unwrap();

        let _retried: shapes::ChatView = ask(&mut w, "chatResend", &[s("b1"), s("local-1")]);
        let _second = thread(&mut w, "b1", 2.0);
        let calls = streams(&w);
        assert_eq!(calls.len(), 2);
        assert_eq!(super::session_tests::header(calls[1], "Idempotency-Key").as_deref(), Some(key.as_str()));
    }
}

#[test]
fn a_refused_connection_marks_the_bubble_failed_and_keeps_the_key() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let first = thread(&mut w, "b1", 1.0);
    let failed = push(
        &mut w,
        first,
        exact_runner::Outcome::Failed {
            kind: exact_runner::FailureKind::Refused,
            message: "connection refused".into(),
        },
    );
    assert!(failed.rows.iter().any(|r| r.kind == "failed" && r.text == "안녕"));
    let key = super::session_tests::header(streams(&w)[0], "Idempotency-Key").unwrap();
    let _retried: shapes::ChatView = ask(&mut w, "chatResend", &[s("b1"), s("local-1")]);
    let _second = thread(&mut w, "b1", 2.0);
    let calls = streams(&w);
    assert_eq!(calls.len(), 2);
    assert_eq!(super::session_tests::header(calls[1], "Idempotency-Key").as_deref(), Some(key.as_str()));
}

#[test]
fn a_post_with_no_answer_for_15_seconds_fails_with_a_timeout() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let _id = thread(&mut w, "b1", 1.0);
    w.now += 15_000.0;
    let v: shapes::ChatView = ask(&mut w, "chatReconnectTick", &[s("b1")]);
    assert!(v.rows.iter().any(|r| r.kind == "failed" && r.text == "안녕"));
    assert!(!v.running);
    let send = w.app.startup.sends.last().expect("a diagnostic line");
    assert!(send.started);
    assert_eq!(send.error.as_deref(), Some("timeout"));
}

#[test]
fn a_message_found_in_the_transcript_after_failed_becomes_accepted() {
    let mode = Rc::new(RefCell::new("empty"));
    let seen = mode.clone();
    let mut w = world(move |r| {
        if r.url.contains("/transcript") {
            if *seen.borrow() == "found" {
                return super::session_tests::page(vec![turn_json("t1", "DONE", "안녕", Some("네"), json!([]))], None, Json::Null);
            }
            return empty();
        }
        empty()
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let first = thread(&mut w, "b1", 1.0);
    let failed = push(&mut w, first, cut());
    assert!(failed.rows.iter().any(|r| r.kind == "failed"));
    *mode.borrow_mut() = "found";
    let reopened = thread(&mut w, "b1", 0.0);
    let v = super::session_tests::answered(&w, reopened);
    assert!(!v.rows.iter().any(|r| r.kind == "failed"));
    assert!(v.rows.iter().any(|r| r.kind == "user" && r.text == "안녕"));
    assert!(!v.rows.iter().any(|r| r.retry));
}

#[test]
fn try_again_finds_the_message_in_the_transcript_and_sends_nothing() {
    let mode = Rc::new(RefCell::new("empty"));
    let seen = mode.clone();
    let mut w = world(move |r| {
        if r.url.contains("/transcript") {
            if *seen.borrow() == "found" {
                return super::session_tests::page(vec![turn_json("t1", "DONE", "안녕", Some("네"), json!([]))], None, Json::Null);
            }
            return empty();
        }
        empty()
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let first = thread(&mut w, "b1", 1.0);
    let failed = push(&mut w, first, cut());
    assert!(failed.rows.iter().any(|r| r.kind == "failed"));
    *mode.borrow_mut() = "found";
    let before = streams(&w).len();
    let v: shapes::ChatView = ask(&mut w, "chatResend", &[s("b1"), s("local-1")]);
    assert!(!v.rows.iter().any(|r| r.kind == "failed"));
    assert!(v.rows.iter().any(|r| r.kind == "user" && r.text == "안녕"));
    let _again = thread(&mut w, "b1", 2.0);
    assert_eq!(streams(&w).len(), before);
}

#[test]
fn a_429_reads_the_transcript_first_and_follows_it_when_the_message_is_there() {
    let turn = turn_json("t1", "RUNNING", "안녕", None, json!([]));
    let mut w = world(move |r| {
        if r.url.contains("/transcript") {
            super::session_tests::page(vec![turn.clone()], None, json!({ "turnId": "t1", "lastSeq": 3 }))
        } else {
            empty()
        }
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let id = thread(&mut w, "b1", 1.0);
    w.deliver(id, reply(429, json!({ "error": { "code": "RATE_LIMITED", "message": "too many" } })));
    w.settle();
    let v = super::session_tests::answered(&w, id);
    assert!(!v.rows.iter().any(|r| r.kind == "failed"));
    assert!(streams(&w).iter().any(|c| c.path.starts_with("/bots/b1/stream?after=3")));
}

#[test]
fn a_429_without_the_message_in_the_transcript_is_failed_at_once() {
    let mut w = world(|r| {
        if r.url.contains("/transcript") {
            empty()
        } else {
            reply(429, json!({ "error": { "code": "RATE_LIMITED", "message": "too many" } }))
        }
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let id = thread(&mut w, "b1", 1.0);
    let v = push(&mut w, id, reply(429, json!({ "error": { "code": "RATE_LIMITED", "message": "too many" } })));
    assert!(v.rows.iter().any(|r| r.kind == "failed" && r.text == "안녕"));
}

#[test]
fn diagnostics_write_one_safe_line_per_send_and_one_when_the_post_never_started() {
    use crate::app::diagnostics::{parse_sends, FILE};
    let mut w = world(|r| {
        if r.url.contains("/sources") {
            reply(201, json!({ "data": { "id": "s9" } }))
        } else {
            empty()
        }
    });
    thread(&mut w, "b1", 0.0);
    stage_file(&mut w, "b1");
    send(&mut w, "b1", "비밀 메시지");
    let id = thread(&mut w, "b1", 1.0);
    let key = super::session_tests::header(streams(&w)[0], "Idempotency-Key").unwrap();
    w.deliver(
        id,
        super::session_tests::raw(json!({ "type": "user_message", "id": "server-1", "text": "비밀 메시지", "masked": false })),
    );
    w.settle();
    w.deliver(id, status(204));
    w.settle();
    let _: shapes::ChatView = ask(&mut w, "chatWriteDiagnostics", &[s("b1")]);
    let _: shapes::ChatView = ask(&mut w, "chatWriteDiagnostics", &[s("b1")]);
    let bytes = w.stored.get(FILE).expect("diagnostics written").clone();
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(!text.contains("비밀 메시지"), "{text}");
    assert!(!text.contains("이력서.pdf"), "{text}");
    assert!(!text.contains(&key), "{text}");
    let value: Json = serde_json::from_slice(&bytes).unwrap();
    let sends = parse_sends(&value).unwrap();
    assert_eq!(sends.len(), 1);
    assert!(sends[0].started);
    assert_eq!(sends[0].status, Some(200));

    let open = Rc::new(RefCell::new(false));
    let mut w = gated(open, Rc::new(RefCell::new(false)), |_| empty());
    thread(&mut w, "b1", 0.0);
    w.now = NOW + 600_000.0;
    send(&mut w, "b1", "보내지지 않음");
    let old = thread(&mut w, "b1", 1.0);
    w.abandon(old);
    w.now += 15_000.0;
    let _: shapes::ChatView = ask(&mut w, "chatReconnectTick", &[s("b1")]);
    let _: shapes::ChatView = ask(&mut w, "chatWriteDiagnostics", &[s("b1")]);
    let bytes = w.stored.get(FILE).expect("diagnostics written for a send that never started").clone();
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(!text.contains("보내지지 않음"), "{text}");
    let value: Json = serde_json::from_slice(&bytes).unwrap();
    let sends = parse_sends(&value).unwrap();
    assert_eq!(sends.len(), 1);
    assert!(!sends[0].started);
    assert_eq!(sends[0].error.as_deref(), Some("not_started"));
}

#[test]
fn diagnostics_write_one_line_for_a_replaced_streams_unaccepted_send() {
    use crate::app::diagnostics::{parse_sends, FILE};
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let first = thread(&mut w, "b1", 1.0);
    let key = super::session_tests::header(streams(&w)[0], "Idempotency-Key").unwrap();
    w.app.chat().sessions.of("b1").send_seq += 1;
    let v = push(&mut w, first, status(500));
    assert!(v.rows.iter().any(|r| r.kind == "failed"));
    let _: shapes::ChatView = ask(&mut w, "chatWriteDiagnostics", &[s("b1")]);
    let _: shapes::ChatView = ask(&mut w, "chatWriteDiagnostics", &[s("b1")]);
    let bytes = w.stored.get(FILE).expect("diagnostics written").clone();
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(!text.contains("안녕"), "{text}");
    assert!(!text.contains(&key), "{text}");
    let value: Json = serde_json::from_slice(&bytes).unwrap();
    let sends = parse_sends(&value).unwrap();
    assert_eq!(sends.len(), 1);
    assert!(sends[0].started);
    assert_eq!(sends[0].status, Some(500));
}

#[test]
fn try_again_follows_a_live_turn_that_is_not_in_the_page() {
    let mut w = world(|_| super::session_tests::page(vec![], None, json!({ "turnId": "t1", "lastSeq": 2 })));
    let _ = thread(&mut w, "b1", 0.0);
    let before = streams(&w).len();
    let v: shapes::ChatView = ask(&mut w, "chatRetryAnswer", &[s("b1"), s("t1")]);
    assert_eq!(v.link, "resume");
    assert_eq!(streams(&w).len(), before, "the retry only reads the chat");
}

fn retry_local(w: &mut World, local: &str) -> Box<dyn crate::app::flow::Flow> {
    match start(&mut w.app, &mut w.store, "chatResend", &[s("b1"), s(local)]).unwrap().unwrap() {
        Start::Flow(flow) => flow,
        _ => panic!("chatResend is a flow"),
    }
}

fn item_ids(w: &mut World) -> Vec<String> {
    w.app.chat().sessions.of("b1").state.items.iter().map(|item| item.id().to_string()).collect()
}

fn spawn_retry(w: &mut World, local: &str) -> u64 {
    let flow = retry_local(w, local);
    w.spawn_boxed(flow)
}

#[test]
fn retrying_an_old_message_moves_it_to_the_end_once() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "첫 메시지");
    let session = w.app.chat().sessions.of("b1");
    session.fail_sending(NOW, None, Some("timeout".into()), false);
    session.state.items.push(crate::features::chat::ChatItem::User {
        id: "local-2".into(),
        text: "새 메시지".into(),
        chips: None,
        attachments: vec![],
    });
    let first = spawn_retry(&mut w, "local-1");
    w.settle();
    assert!(w.done.contains_key(&first));
    assert_eq!(item_ids(&mut w), ["local-2", "local-1"]);
    let second = spawn_retry(&mut w, "local-1");
    w.settle();
    assert!(w.done.contains_key(&second));
    assert_eq!(item_ids(&mut w), ["local-2", "local-1"], "two taps keep one bubble at the end");
    let session = w.app.chat().sessions.of("b1");
    session.fail_sending(NOW, None, Some("timeout".into()), false);
    let v = session.view("ko", NOW, "");
    assert_eq!(v.rows.last().map(|r| (r.id.as_str(), r.kind.as_str())), Some(("local-1", "failed")));
    assert!(v.rows.iter().any(|r| r.id == "local-2"));
}

#[test]
fn retrying_moves_the_message_even_when_the_transcript_read_fails() {
    let mut w = world(|_| reply(500, json!({ "error": { "code": "INTERNAL", "message": "down" } })));
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "첫 메시지");
    let session = w.app.chat().sessions.of("b1");
    session.fail_sending(NOW, None, Some("timeout".into()), false);
    session.state.items.push(crate::features::chat::ChatItem::User {
        id: "local-2".into(),
        text: "새 메시지".into(),
        chips: None,
        attachments: vec![],
    });
    let retry = spawn_retry(&mut w, "local-1");
    w.settle();
    assert!(w.done.contains_key(&retry));
    assert_eq!(item_ids(&mut w), ["local-2", "local-1"]);
}

fn old_page() -> exact_runner::Outcome {
    let old = turn_json("t0", "DONE", "옛 질문", Some("옛 답"), json!([]));
    super::session_tests::page(vec![old], None, Json::Null)
}

fn retry_held() -> (World, u64, Rc<std::cell::Cell<bool>>) {
    let mut w = world(|_| old_page());
    thread(&mut w, "b1", 0.0);
    let holding = Rc::new(std::cell::Cell::new(true));
    let flag = holding.clone();
    let at = w.calls.len();
    w.hold = Box::new(move |i| flag.get() && i == at);
    let flow = retry_flow(&mut w);
    let retry = w.spawn_boxed(flow);
    w.settle();
    assert!(w.app.chat().sessions.of("b1").retrying);
    (w, retry, holding)
}

fn land(w: &mut World, retry: u64, holding: &std::cell::Cell<bool>) -> shapes::ChatView {
    holding.set(false);
    w.settle();
    assert!(!w.app.chat().sessions.of("b1").retrying);
    super::session_tests::answered(w, retry)
}

fn sent_with(w: &mut World, frames: Vec<Json>) {
    send(w, "b1", "새 질문");
    let stream = thread(w, "b1", 1.0);
    for (at, body) in frames.into_iter().enumerate() {
        push(w, stream, super::session_tests::frame(body, at as f64 + 1.0, "job-1"));
    }
}

fn has(v: &shapes::ChatView, kind: &str, text: &str) -> bool {
    v.rows.iter().any(|r| r.kind == kind && (text.is_empty() || r.text == text))
}

#[test]
fn a_retry_read_that_lands_after_a_newer_answer_keeps_its_card() {
    let card: Json = serde_json::from_str(super::session_tests::CARDS[0].1).unwrap();
    let (mut w, retry, holding) = retry_held();
    sent_with(
        &mut w,
        vec![json!({ "type": "a2ui", "kind": card["kind"], "surfaceId": card["surfaceId"], "messages": card["messages"] })],
    );
    let v = land(&mut w, retry, &holding);
    assert!(has(&v, "surface", ""), "{:?}", super::session_tests::texts(&v));
    assert!(super::session_tests::texts(&v).contains(&"user:새 질문".to_string()));
    assert!(v.running);
}

#[test]
fn a_retry_read_that_lands_after_a_newer_approval_keeps_it_answerable() {
    let (mut w, retry, holding) = retry_held();
    sent_with(
        &mut w,
        vec![
            super::session_tests::tool_action_body("card-1"),
            json!({ "type": "done", "operation": null, "awaiting": "approval" }),
        ],
    );
    let v = land(&mut w, retry, &holding);
    assert!(has(&v, "toolAction", ""), "{:?}", super::session_tests::texts(&v));
    assert_eq!(v.answerable, "card-1");
}

#[test]
fn a_retry_read_that_lands_while_a_message_waits_to_be_posted_keeps_it() {
    let (mut w, retry, holding) = retry_held();
    send(&mut w, "b1", "새 질문");
    let v = land(&mut w, retry, &holding);
    assert!(super::session_tests::texts(&v).contains(&"user:새 질문".to_string()));
    assert!(v.running);
}

#[test]
fn a_retry_read_applies_the_history_when_nothing_was_sent_meanwhile() {
    let (mut w, retry, holding) = retry_held();
    w.app.chat().sessions.of("b1").opened(vec![], None, None, NOW);
    let v = land(&mut w, retry, &holding);
    assert_eq!(super::session_tests::texts(&v), ["user:옛 질문", "bot:옛 답"]);
}
