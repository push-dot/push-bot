use std::cell::RefCell;
use std::rc::Rc;

use exact_runner::{Message, Outcome, Request, Value};
use serde_json::{json, Value as Json};

use super::{shape, start};
use crate::infra::flow::Reply;
use crate::infra::runtime::Start;
use crate::infra::world::{Call, World, BASE, NOW};
use crate::materials::Staged;
use crate::shapes::{self, ContractValue};
use crate::testing::reply;

const AT: &str = "2026-11-25T21:00:00Z";

pub type Route = Rc<dyn Fn(&Request) -> Outcome>;

pub fn world(route: impl Fn(&Request) -> Outcome + 'static) -> World {
    let session = json!({ "accessToken": "old", "refreshToken": "r1", "accessExpiresAt": NOW + 600_000.0 }).to_string();
    World::new(&[("session", session)], move |r| Some(route(r)))
}

pub fn s(v: &str) -> Value {
    Value::str(v)
}

pub fn n(v: f64) -> Value {
    Value::Number(v)
}

pub fn frame(body: Json, seq: f64, turn: &str) -> Outcome {
    let mut body = body;
    body["seq"] = json!(seq);
    body["at"] = json!(AT);
    body["turn"] = json!(turn);
    Outcome::Message(Message {
        event: "message".into(),
        data: body.to_string(),
        ..Message::default()
    })
}

pub fn token(text: &str, seq: f64) -> Outcome {
    frame(json!({ "type": "token", "text": text }), seq, "job-1")
}

pub fn done_frame(seq: f64) -> Outcome {
    frame(json!({ "type": "done", "operation": null }), seq, "job-1")
}

pub fn cut() -> Outcome {
    Outcome::Failed {
        kind: exact_runner::FailureKind::Network,
        message: "the event stream ended".into(),
    }
}

pub fn status(code: u16) -> Outcome {
    reply(code, Json::Null)
}

pub fn turn(id: &str, text: &str, answer: &str, seq: f64) -> Json {
    json!({
        "id": id, "status": "DONE", "createdAt": AT,
        "user": { "messageId": format!("m-{id}"), "text": text, "attachments": [] },
        "answer": null,
        "events": [{ "type": "token", "text": answer, "seq": seq, "at": AT }],
        "assistant": { "messageId": format!("a-{id}"), "text": answer, "sources": [] }
    })
}

pub fn page(data: Vec<Json>, next: Option<&str>, live: Json) -> Outcome {
    reply(
        200,
        json!({ "data": data, "page": { "nextCursor": next, "hasMore": next.is_some() }, "live": live }),
    )
}

pub fn empty() -> Outcome {
    page(vec![], None, Json::Null)
}

pub fn view_of(reply: &Reply) -> shapes::ChatView {
    shapes::ChatView::from_value(&shape(reply.clone()).expect("an answer")).expect("a chat view")
}

pub fn ask<T: ContractValue>(w: &mut World, source: &str, args: &[Value]) -> T {
    let value = match start(&mut w.app, &mut w.store, source, args).expect("a chat source").expect("started") {
        Start::Now(value) => value,
        Start::Flow(flow) => {
            let id = w.spawn_boxed(flow);
            w.settle();
            shape(w.done.remove(&id).expect("finished")).expect("an answer")
        }
    };
    T::from_value(&value).expect("the shape")
}

pub fn thread(w: &mut World, bot: &str, step: f64) -> u64 {
    let Start::Flow(flow) = start(&mut w.app, &mut w.store, "chatThread", &[s(bot), n(step)]).unwrap().unwrap() else {
        panic!("chatThread is a flow")
    };
    let id = w.spawn_boxed(flow);
    w.settle();
    id
}

pub fn answered(w: &World, id: u64) -> shapes::ChatView {
    w.done
        .get(&id)
        .map(view_of)
        .or_else(|| w.emitted.get(&id).and_then(|e| e.last()).map(view_of))
        .expect("an answer")
}

pub fn push(w: &mut World, id: u64, outcome: Outcome) -> shapes::ChatView {
    w.deliver(id, outcome);
    w.settle();
    answered(w, id)
}

pub fn send(w: &mut World, bot: &str, text: &str) -> shapes::ChatView {
    ask(w, "chatSend", &[s(bot), s(text)])
}

pub fn texts(v: &shapes::ChatView) -> Vec<String> {
    v.rows.iter().map(|r| format!("{}:{}", r.kind, r.text)).collect()
}

pub fn streams(w: &World) -> Vec<&Call> {
    w.calls.iter().filter(|c| c.path.contains("/stream") && !c.path.ends_with("/cancel")).collect()
}

pub fn header(c: &Call, name: &str) -> Option<String> {
    c.headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone())
}

pub fn stage(w: &mut World, bot: &str, kind: &str, id: &str, title: &str) {
    w.app.library().stage.stage(
        bot,
        Staged {
            kind: kind.into(),
            id: id.into(),
            title: title.into(),
            file: None,
        },
    );
}

pub fn picked() -> crate::domain::files::Picked {
    crate::domain::files::Picked {
        path: "app:/tmp/picked/1.pdf".into(),
        name: "이력서.pdf".into(),
        mime_type: "application/pdf".into(),
        size: 3.0,
    }
}

pub fn stage_file(w: &mut World, bot: &str) {
    let file = picked();
    w.app.library().stage.stage(
        bot,
        Staged {
            kind: "picked".into(),
            id: "file".into(),
            title: file.name.clone(),
            file: Some(file),
        },
    );
}

pub fn routed(routes: Rc<RefCell<Vec<(String, Outcome)>>>) -> impl Fn(&Request) -> Outcome {
    move |r| {
        let path = r.url.replace(BASE, "");
        let key = format!("{} {}", r.method, path.split('?').next().unwrap_or_default());
        routes.borrow().iter().find(|(k, _)| *k == key).map(|(_, o)| o.clone()).unwrap_or_else(empty)
    }
}

#[test]
fn a_picked_file_goes_up_only_when_its_message_is_sent_and_rides_with_it_as_a_file() {
    let mut w = world(|r| {
        if r.url.contains("/sources") {
            reply(201, json!({ "data": { "id": "s9" } }))
        } else {
            empty()
        }
    });
    thread(&mut w, "b1", 0.0);
    stage_file(&mut w, "b1");
    assert!(!w.paths().iter().any(|p| p.contains("/sources")));
    send(&mut w, "b1", "검토해 줘");
    thread(&mut w, "b1", 1.0);
    assert!(w.paths().iter().any(|p| p == "POST /sources?kind=RESUME"));
    assert_eq!(
        streams(&w)[0].body,
        json!({ "text": "검토해 줘", "attachments": [{ "kind": "file", "id": "s9" }] })
    );
}

#[test]
fn an_upload_that_fails_ends_the_run_with_its_words_and_sends_nothing() {
    for (code, text, reason) in [
        (500, "파일을 올리지 못했어요. 네트워크를 확인하고 다시 올려 주세요.", None),
        (400, "올릴 수 없는 파일이에요. PDF, Word, 텍스트 파일만 올릴 수 있어요.", None),
        (413, "16MB까지 올릴 수 있어요. 크기를 줄여서 다시 올려 주세요.", None),
        (413, "파일을 더 올릴 수 없어요. 올릴 수 있는 파일 수나 용량을 다 썼어요.", Some("UPLOAD_QUOTA")),
    ] {
        let mut w = world(move |r| {
            if r.url.contains("/sources") {
                reply(
                    code,
                    json!({ "error": { "code": "X", "message": "no", "details": reason.map(|r| json!({ "reason": r })) } }),
                )
            } else {
                empty()
            }
        });
        thread(&mut w, "b1", 0.0);
        stage_file(&mut w, "b1");
        send(&mut w, "b1", "봐 줘");
        let id = thread(&mut w, "b1", 1.0);
        let v = answered(&w, id);
        assert!(streams(&w).is_empty());
        assert_eq!(texts(&v), ["user:봐 줘".to_string(), format!("notice:{text}")]);
        assert!(!v.running);
    }
}

#[test]
fn opening_reads_the_newest_transcript_page_and_draws_its_turns_oldest_first() {
    let mut w = world(|_| page(vec![turn("t2", "두 번째", "네", 1.0), turn("t1", "처음", "안녕하세요", 1.0)], None, Json::Null));
    let id = thread(&mut w, "b1", 0.0);
    assert_eq!(header(&w.calls[0], "A2UI-Version").as_deref(), Some("1.0"));
    assert_eq!(w.paths(), ["GET /bots/b1/transcript?limit=30"]);
    let v = answered(&w, id);
    assert_eq!(texts(&v), ["user:처음", "bot:안녕하세요", "user:두 번째", "bot:네"]);
    assert!(!v.running);
}

#[test]
fn a_run_under_way_is_followed_after_the_last_stored_frame() {
    let mut live = turn("t1", "찾아줘", "찾는 중", 1.0);
    live["status"] = json!("RUNNING");
    live["assistant"] = Json::Null;
    let mut w = world(move |_| page(vec![live.clone()], None, json!({ "turnId": "t1", "lastSeq": 1 })));
    let id = thread(&mut w, "b1", 0.0);
    assert_eq!(streams(&w)[0].path, "/bots/b1/stream?after=1");
    let v = push(&mut w, id, frame(json!({ "type": "token", "text": "이에요" }), 2.0, "t1"));
    assert_eq!(v.rows.last().unwrap().text, "찾는 중이에요");
    assert!(v.running);
}

#[test]
fn a_send_posts_the_text_with_staged_materials_folds_tokens_and_resumes_after_a_cut() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    stage(&mut w, "b1", "document", "d1", "이력서");
    let sent = send(&mut w, "b1", "검토해 줘");
    assert_eq!(texts(&sent), ["user:검토해 줘"]);
    let id = thread(&mut w, "b1", 1.0);
    let first = streams(&w)[0];
    assert_eq!((first.method.as_str(), first.path.as_str()), ("POST", "/bots/b1/messages/stream"));
    assert_eq!(first.body, json!({ "text": "검토해 줘", "attachments": [{ "kind": "document", "id": "d1" }] }));
    for (name, value) in [
        ("Authorization", "Bearer old"),
        ("X-Client-App", "push-bot"),
        ("A2UI-Version", "1.0"),
        ("Content-Type", "application/json"),
        ("Accept", "text/event-stream"),
    ] {
        assert_eq!(header(first, name).as_deref(), Some(value), "{name}");
    }
    let key = header(first, "Idempotency-Key").unwrap();
    assert!(w.app.library().stage.peek("b1").is_empty());
    push(&mut w, id, token("좋아요, ", 1.0));
    assert_eq!(push(&mut w, id, token("볼게요", 2.0)).rows.last().unwrap().text, "좋아요, 볼게요");
    let v = push(&mut w, id, cut());
    assert_eq!((v.link.as_str(), v.delay_ms, v.running), ("resume", 1000.0, true));
    let next = thread(&mut w, "b1", 2.0);
    let second = streams(&w)[1];
    assert_eq!(second.path, "/bots/b1/stream?after=2");
    assert_eq!(header(second, "A2UI-Version").as_deref(), Some("1.0"));
    assert_eq!((header(second, "Idempotency-Key"), header(second, "Content-Type")), (None, None));
    let v = push(&mut w, next, done_frame(3.0));
    assert_eq!((v.link.as_str(), v.running), ("closed", false));
    send(&mut w, "b1", "하나 더");
    thread(&mut w, "b1", 3.0);
    let third = header(streams(&w)[2], "Idempotency-Key").unwrap();
    assert_ne!(third, key);
}

fn quick(w: &mut World, bot: &str, text: &str, intent: &str, document: &str) -> shapes::ChatView {
    let body = super::core::outgoing(&mut w.app, bot, text, Some((intent.into(), document.into())));
    w.app.chat().sessions.of(bot).send(body, w.now);
    w.app.chat().sessions.of(bot).view(w.now, "")
}

#[test]
fn a_quick_start_posts_its_intent_and_document_with_the_text_and_the_staged_materials() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    stage(&mut w, "b1", "posting", "p1", "백엔드");
    quick(&mut w, "b1", "점수를 올려 주세요", "boost", "d1");
    thread(&mut w, "b1", 1.0);
    assert_eq!(
        streams(&w)[0].body,
        json!({ "text": "점수를 올려 주세요", "intent": "boost", "attachments": [{ "kind": "posting", "id": "p1" }, { "kind": "document", "id": "d1" }] })
    );
}

#[test]
fn a_quick_start_with_a_full_stage_still_sends_its_document_within_push_bes_10_attachments() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    for i in 1..=12 {
        stage(&mut w, "b1", "posting", &format!("p{i}"), &format!("공고 {i}"));
    }
    let sent = quick(&mut w, "b1", "점수를 올려 주세요", "boost", "d1");
    thread(&mut w, "b1", 1.0);
    let ids: Vec<String> = streams(&w)[0].body["attachments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(ids, ["p4", "p5", "p6", "p7", "p8", "p9", "p10", "p11", "p12", "d1"]);
    let label = (4..=12).map(|n| format!("공고 {n}")).collect::<Vec<_>>().join(", ");
    assert_eq!(sent.rows.iter().find(|r| r.kind == "user").unwrap().label, label);
}

#[test]
fn a_sign_in_or_sign_out_drops_what_was_staged_so_the_next_accounts_send_carries_none_of_it() {
    let mut w = world(|_| empty());
    stage_file(&mut w, "b1");
    stage(&mut w, "b2", "document", "d1", "이력서");
    w.app.auth.sessions.clear(&mut w.store).unwrap();
    assert!(w.app.library().stage.peek("b1").is_empty() && w.app.library().stage.peek("b2").is_empty());
    let session = json!({ "accessToken": "old", "refreshToken": "r1", "accessExpiresAt": NOW + 600_000.0 });
    w.store.set("session", &session.to_string()).unwrap();
    thread(&mut w, "b2", 0.0);
    send(&mut w, "b2", "봐 줘");
    thread(&mut w, "b2", 1.0);
    assert_eq!(streams(&w)[0].body, json!({ "text": "봐 줘" }));
}

#[test]
fn a_quick_start_with_no_document_sends_the_intent_alone_and_a_plain_send_carries_neither() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    quick(&mut w, "b1", "마감 공고 정리", "deadline_postings", "");
    let id = thread(&mut w, "b1", 1.0);
    assert_eq!(streams(&w)[0].body, json!({ "text": "마감 공고 정리", "intent": "deadline_postings" }));
    push(&mut w, id, done_frame(1.0));
    send(&mut w, "b1", "그냥 말");
    thread(&mut w, "b1", 2.0);
    assert_eq!(streams(&w)[1].body, json!({ "text": "그냥 말" }));
}

#[test]
fn a_quick_start_sent_while_a_run_works_keeps_its_intent_and_document_in_the_queue() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "첫 번째");
    let first = thread(&mut w, "b1", 1.0);
    push(&mut w, first, token("하는 중", 1.0));
    quick(&mut w, "b1", "비교해 줘", "fit", "d2");
    push(&mut w, first, done_frame(2.0));
    ask::<shapes::ChatView>(&mut w, "chatFlush", &[s("b1")]);
    thread(&mut w, "b1", 2.0);
    assert_eq!(
        streams(&w)[1].body,
        json!({ "text": "비교해 줘", "intent": "fit", "attachments": [{ "kind": "document", "id": "d2" }] })
    );
}

pub fn refreshing(count: Rc<RefCell<u32>>, rest: impl Fn(&Request) -> Outcome + 'static) -> impl Fn(&Request) -> Outcome {
    move |r| {
        if r.url.ends_with("/auth/refresh") {
            *count.borrow_mut() += 1;
            reply(200, json!({ "data": { "accessToken": "new", "refreshToken": "r2", "expiresIn": 900 } }))
        } else {
            rest(r)
        }
    }
}

#[test]
fn a_401_renews_the_session_before_reattaching_and_a_204_rereads_the_transcript() {
    let refreshed = Rc::new(RefCell::new(0));
    let mut w = world(refreshing(refreshed.clone(), |_| {
        page(vec![turn("t1", "안녕", "끝났어요", 1.0)], None, Json::Null)
    }));
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "계속");
    let id = thread(&mut w, "b1", 1.0);
    push(&mut w, id, frame(json!({ "type": "token", "text": "하는 중" }), 4.0, "t2"));
    let v = push(&mut w, id, status(401));
    assert_eq!((v.link.as_str(), v.refresh, v.delay_ms), ("resume", true, 0.0));
    let second = thread(&mut w, "b1", 2.0);
    assert_eq!(*refreshed.borrow(), 1);
    assert_eq!(header(streams(&w)[1], "Authorization").as_deref(), Some("Bearer new"));
    assert_eq!(push(&mut w, second, status(204)).link, "reload");
    let reread = thread(&mut w, "b1", 3.0);
    assert_eq!(texts(&answered(&w, reread)), ["user:안녕", "bot:끝났어요"]);
}

pub fn gated(open: Rc<RefCell<bool>>, fail: Rc<RefCell<bool>>, rest: impl Fn(&Request) -> Outcome + 'static) -> World {
    let session = json!({ "accessToken": "old", "refreshToken": "r1", "accessExpiresAt": NOW + 600_000.0 }).to_string();
    World::new(&[("session", session)], move |r| {
        if r.url.ends_with("/auth/refresh") {
            if !*open.borrow() {
                return None;
            }
            if *fail.borrow() {
                return Some(crate::testing::offline("offline"));
            }
            return Some(reply(200, json!({ "data": { "accessToken": "new", "refreshToken": "r2", "expiresIn": 900 } })));
        }
        Some(rest(r))
    })
}

fn cancel_conflict(r: &Request) -> Outcome {
    if r.url.ends_with("/stream/cancel") {
        reply(409, json!({ "error": { "code": "CONFLICT", "message": "no run" } }))
    } else if r.method == "DELETE" {
        status(204)
    } else {
        empty()
    }
}

#[test]
fn a_send_refused_with_401_before_any_frame_goes_once_more_with_the_renewed_token_and_the_same_key() {
    let refreshed = Rc::new(RefCell::new(0));
    let mut w = world(refreshing(refreshed.clone(), |_| empty()));
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "공고 봐 줘");
    let first = thread(&mut w, "b1", 1.0);
    let v = push(&mut w, first, status(401));
    assert_eq!((v.link.as_str(), v.running), ("resend", true));
    let second = thread(&mut w, "b1", 2.0);
    assert_eq!(*refreshed.borrow(), 1);
    let calls = streams(&w);
    assert_eq!(calls.len(), 2);
    assert_eq!(header(calls[1], "Authorization").as_deref(), Some("Bearer new"));
    assert_eq!(header(calls[1], "Idempotency-Key"), header(calls[0], "Idempotency-Key"));
    assert_eq!(calls[1].body, calls[0].body);
    assert_eq!(texts(&push(&mut w, second, token("읽었어요", 1.0))), ["user:공고 봐 줘", "bot:읽었어요"]);
}

#[test]
fn a_second_401_on_the_resent_send_ends_the_run_with_an_error_and_sends_nothing_more() {
    let mut w = world(refreshing(Rc::default(), |_| empty()));
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "해 줘");
    let first = thread(&mut w, "b1", 1.0);
    push(&mut w, first, status(401));
    let second = thread(&mut w, "b1", 2.0);
    let ended = push(&mut w, second, status(401));
    assert_eq!((ended.link.as_str(), ended.running), ("closed", false));
    let last = ended.rows.last().unwrap();
    assert_eq!((last.kind.as_str(), last.id.as_str()), ("notice", "err-1"));
    thread(&mut w, "b1", 3.0);
    assert_eq!(streams(&w).len(), 2);
}

fn refused_once(rest: impl Fn(&Request) -> Outcome + 'static) -> (World, Rc<RefCell<bool>>, Rc<RefCell<bool>>) {
    let (open, fail) = (Rc::new(RefCell::new(true)), Rc::new(RefCell::new(false)));
    let mut w = gated(open.clone(), fail.clone(), rest);
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "해 줘");
    let first = thread(&mut w, "b1", 1.0);
    push(&mut w, first, status(401));
    *open.borrow_mut() = false;
    (w, open, fail)
}

#[test]
fn a_stop_while_the_token_renews_for_a_resend_lets_the_message_go_and_nothing_more_is_posted() {
    let (mut w, open, _) = refused_once(cancel_conflict);
    let resent = thread(&mut w, "b1", 2.0);
    let stopped: shapes::ChatView = ask(&mut w, "chatStop", &[s("b1")]);
    *open.borrow_mut() = true;
    w.settle();
    let after = answered(&w, resent);
    assert_eq!(streams(&w).len(), 1);
    assert_eq!((stopped.link.as_str(), after.link.as_str(), after.running), ("closed", "closed", false));
}

#[test]
fn a_clear_while_the_token_renews_for_a_resend_posts_nothing_into_the_cleared_chat() {
    let (mut w, open, _) = refused_once(cancel_conflict);
    let resent = thread(&mut w, "b1", 2.0);
    let cleared: shapes::ChatView = ask(&mut w, "chatClear", &[s("b1")]);
    *open.borrow_mut() = true;
    w.settle();
    let after = answered(&w, resent);
    assert_eq!(streams(&w).len(), 1);
    assert!(cleared.rows.is_empty() && after.rows.is_empty() && !after.running);
}

#[test]
fn a_sign_out_while_the_token_renews_for_a_resend_posts_nothing() {
    let (mut w, open, _) = refused_once(|_| empty());
    thread(&mut w, "b1", 2.0);
    w.app.auth.sessions.clear(&mut w.store).unwrap();
    *open.borrow_mut() = true;
    w.settle();
    assert_eq!(streams(&w).len(), 1);
}

#[test]
fn a_renewal_that_fails_before_the_resend_ends_the_run_with_an_error_and_posts_nothing_more() {
    let (mut w, open, fail) = refused_once(|_| empty());
    *open.borrow_mut() = true;
    *fail.borrow_mut() = true;
    let ended = thread(&mut w, "b1", 2.0);
    let v = answered(&w, ended);
    assert_eq!(streams(&w).len(), 1);
    assert_eq!((v.link.as_str(), v.running, v.rows.last().unwrap().kind.as_str()), ("closed", false, "notice"));
}

#[test]
fn a_401_after_a_frame_without_a_seq_is_not_a_refused_send_and_ends_without_posting_again() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "해 줘");
    let id = thread(&mut w, "b1", 1.0);
    let status_frame = json!({ "type": "status", "text": "읽는 중", "phase": "working", "at": AT, "turn": "job-1" });
    push(
        &mut w,
        id,
        Outcome::Message(Message {
            event: "message".into(),
            data: status_frame.to_string(),
            ..Message::default()
        }),
    );
    let ended = push(&mut w, id, status(401));
    assert_eq!((ended.link.as_str(), ended.running), ("closed", false));
    thread(&mut w, "b1", 2.0);
    assert_eq!(streams(&w).len(), 1);
}

fn sending_while_renewing(rest: impl Fn(&Request) -> Outcome + 'static) -> (World, u64, Rc<RefCell<bool>>) {
    let open = Rc::new(RefCell::new(false));
    let mut w = gated(open.clone(), Rc::default(), rest);
    thread(&mut w, "b1", 0.0);
    w.now = NOW + 600_000.0;
    send(&mut w, "b1", "해 줘");
    let sent = thread(&mut w, "b1", 1.0);
    (w, sent, open)
}

#[test]
fn a_stop_while_the_token_renews_for_a_send_lets_the_message_go_and_nothing_is_posted() {
    let (mut w, sent, open) = sending_while_renewing(cancel_conflict);
    let stopped: shapes::ChatView = ask(&mut w, "chatStop", &[s("b1")]);
    *open.borrow_mut() = true;
    w.settle();
    let after = answered(&w, sent);
    assert!(streams(&w).is_empty());
    assert_eq!((stopped.link.as_str(), after.link.as_str(), after.running), ("closed", "closed", false));
}

#[test]
fn a_clear_while_the_token_renews_for_a_send_posts_nothing_into_the_cleared_chat() {
    let (mut w, sent, open) = sending_while_renewing(cancel_conflict);
    let cleared: shapes::ChatView = ask(&mut w, "chatClear", &[s("b1")]);
    *open.borrow_mut() = true;
    w.settle();
    let after = answered(&w, sent);
    assert!(streams(&w).is_empty());
    assert!(cleared.rows.is_empty() && after.rows.is_empty() && !after.running);
}

#[test]
fn a_stop_and_a_new_send_while_the_first_send_waits_for_its_token_post_only_the_new_message() {
    let (mut w, _, open) = sending_while_renewing(cancel_conflict);
    ask::<shapes::ChatView>(&mut w, "chatStop", &[s("b1")]);
    send(&mut w, "b1", "두 번째");
    thread(&mut w, "b1", 2.0);
    *open.borrow_mut() = true;
    w.settle();
    assert_eq!(streams(&w).iter().map(|c| c.body.clone()).collect::<Vec<_>>(), [json!({ "text": "두 번째" })]);
}

#[test]
fn a_sign_out_while_the_token_renews_for_a_send_posts_nothing() {
    let (mut w, _, open) = sending_while_renewing(|_| empty());
    w.app.auth.sessions.clear(&mut w.store).unwrap();
    *open.borrow_mut() = true;
    w.settle();
    assert!(streams(&w).is_empty());
}

#[test]
fn a_send_while_a_run_works_is_held_keeps_the_running_stream_and_goes_when_the_run_is_done() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "첫 번째");
    let first = thread(&mut w, "b1", 1.0);
    push(&mut w, first, token("하는 중", 1.0));
    let held = send(&mut w, "b1", "두 번째");
    let third = send(&mut w, "b1", "세 번째");
    assert!(!held.sending);
    assert_eq!(
        texts(&third)[texts(&third).len() - 2..],
        ["queued:두 번째".to_string(), "queued:세 번째".to_string()]
    );
    assert!(!ask::<shapes::ChatView>(&mut w, "chatFlush", &[s("b1")]).sending);
    let done = push(&mut w, first, done_frame(2.0));
    assert_eq!(texts(&done), ["user:첫 번째", "bot:하는 중", "queued:두 번째", "queued:세 번째"]);
    assert!(done.flushable);
    let next: shapes::ChatView = ask(&mut w, "chatFlush", &[s("b1")]);
    assert_eq!((next.sending, next.flushable, next.running), (true, false, true));
    assert_eq!(
        texts(&next)[texts(&next).len() - 2..],
        ["user:두 번째".to_string(), "queued:세 번째".to_string()]
    );
    thread(&mut w, "b1", 2.0);
    assert_eq!(streams(&w)[1].body, json!({ "text": "두 번째" }));
}

#[test]
fn a_stop_answered_409_is_a_finished_stop_and_403_and_other_failures_keep_the_run_and_say_why() {
    let code = Rc::new(RefCell::new(409));
    let current = code.clone();
    let mut w = world(move |r| {
        if r.url.ends_with("/stream/cancel") {
            reply(*current.borrow(), json!({ "error": { "code": "X", "message": "x" } }))
        } else {
            empty()
        }
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "해 줘");
    *code.borrow_mut() = 403;
    let v: shapes::ChatView = ask(&mut w, "chatStop", &[s("b1")]);
    assert_eq!((v.running, v.stop_error.as_str()), (true, "다른 담당자가 시작한 작업이라 멈출 수 없어요"));
    *code.borrow_mut() = 500;
    let v: shapes::ChatView = ask(&mut w, "chatStop", &[s("b1")]);
    assert_eq!((v.running, v.stop_error.as_str()), (true, "멈추지 못했어요. 한 번 더 눌러 주세요"));
    *code.borrow_mut() = 409;
    let v: shapes::ChatView = ask(&mut w, "chatStop", &[s("b1")]);
    assert_eq!((v.running, v.stop_error.as_str()), (false, ""));
    assert_eq!(v.rows.last().unwrap().text, "중지했어요. 고치던 내용은 반영하지 않았어요.");
}

#[test]
fn a_stream_let_go_by_a_stop_no_longer_changes_the_chat() {
    let mut w = world(|r| {
        if r.url.ends_with("/stream/cancel") {
            reply(200, json!({ "data": { "status": "CANCELLED", "resumable": false } }))
        } else {
            empty()
        }
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "해 줘");
    let id = thread(&mut w, "b1", 1.0);
    ask::<shapes::ChatView>(&mut w, "chatStop", &[s("b1")]);
    let late = push(&mut w, id, token("늦은 토큰", 1.0));
    assert!(!late.rows.iter().any(|r| r.text == "늦은 토큰"));
}

#[test]
fn a_token_renewal_that_fails_ends_the_run_with_an_error_never_a_run_stuck_thinking() {
    let open = Rc::new(RefCell::new(true));
    let mut w = gated(open, Rc::new(RefCell::new(true)), |_| empty());
    thread(&mut w, "b1", 0.0);
    w.now = NOW + 600_000.0;
    send(&mut w, "b1", "해 줘");
    let id = thread(&mut w, "b1", 1.0);
    let v = answered(&w, id);
    assert_eq!((v.running, v.link.as_str()), (false, "closed"));
    let last = v.rows.last().unwrap();
    assert_eq!(
        (last.kind.as_str(), last.text.as_str()),
        ("notice", "작업 중 문제가 생겼어요. 연결이 끊겼어요. 다시 해 볼까요?")
    );
}

#[test]
fn a_renewal_that_fails_while_resuming_counts_as_another_cut_and_a_failed_reread_ends_with_an_error() {
    let (open, fail, down) = (Rc::new(RefCell::new(true)), Rc::new(RefCell::new(false)), Rc::new(RefCell::new(false)));
    let failing = down.clone();
    let mut w = gated(open, fail.clone(), move |_| {
        if *failing.borrow() {
            reply(500, json!({ "error": { "code": "INTERNAL", "message": "down" } }))
        } else {
            empty()
        }
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "해 줘");
    let id = thread(&mut w, "b1", 1.0);
    push(&mut w, id, token("반", 1.0));
    push(&mut w, id, status(401));
    *fail.borrow_mut() = true;
    let retried = thread(&mut w, "b1", 2.0);
    let v = answered(&w, retried);
    assert_eq!((v.link.as_str(), v.delay_ms, v.running), ("resume", 2000.0, true));
    *fail.borrow_mut() = false;
    let again = thread(&mut w, "b1", 3.0);
    assert_eq!(push(&mut w, again, status(204)).link, "reload");
    *down.borrow_mut() = true;
    let reread = thread(&mut w, "b1", 4.0);
    let v = answered(&w, reread);
    assert_eq!((v.link.as_str(), v.running, v.rows.last().unwrap().kind.as_str()), ("closed", false, "notice"));
}

#[test]
fn a_done_frames_sources_go_on_its_answer_at_once_with_no_transcript_read() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "비교해 줘");
    let id = thread(&mut w, "b1", 1.0);
    push(&mut w, id, token("비교했어요", 1.0));
    let v = push(
        &mut w,
        id,
        frame(
            json!({ "type": "done", "operation": null, "sources": [{ "kind": "posting", "id": "p1", "title": "토스" }] }),
            2.0,
            "job-1",
        ),
    );
    assert_eq!(
        v.rows.last().unwrap().sources.iter().map(|x| x.path.as_str()).collect::<Vec<_>>(),
        ["/materials/posting/p1"]
    );
    assert_eq!((v.running, v.link.as_str()), (false, "closed"));
    assert_eq!(w.paths().iter().filter(|p| p.contains("/transcript")).count(), 1);
}

fn cancelled(resumable: bool) -> impl Fn(&Request) -> Outcome {
    move |r| {
        if r.url.ends_with("/stream/cancel") {
            reply(200, json!({ "data": { "status": "CANCELLED", "resumable": resumable } }))
        } else {
            empty()
        }
    }
}

#[test]
fn stop_cancels_the_run_and_says_so_in_the_thread() {
    let mut w = world(cancelled(true));
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "오래 걸리는 일");
    let v: shapes::ChatView = ask(&mut w, "chatStop", &[s("b1")]);
    assert_eq!(w.paths().last().unwrap(), "POST /bots/b1/stream/cancel");
    assert!(!v.running);
    let last = v.rows.last().unwrap();
    assert_eq!(
        (last.kind.as_str(), last.text.as_str()),
        ("notice", "작업을 중지했어요. 어떻게 할지 알려 주세요.")
    );
}

fn older(w: &mut World, pages: f64, want: &str) -> shapes::OlderView {
    ask(w, "chatOlder", &[s("b1"), n(0.0), n(pages), s(want)])
}

fn cursor_of(r: &Request) -> Option<String> {
    url::Url::parse(&r.url)
        .ok()?
        .query_pairs()
        .find(|(k, _)| k == "cursor")
        .map(|(_, v)| v.into_owned())
}

#[test]
fn older_pages_load_on_demand_and_until_a_searched_message_is_among_them() {
    let mut w = world(|r| match cursor_of(r).as_deref() {
        Some("c2") => page(vec![turn("t1", "아주 예전", "옛 답", 1.0)], None, Json::Null),
        Some("c1") => page(vec![turn("t2", "예전", "답", 1.0)], Some("c2"), Json::Null),
        _ => page(vec![turn("t3", "최근", "새 답", 1.0)], Some("c1"), Json::Null),
    });
    thread(&mut w, "b1", 0.0);
    let first = older(&mut w, 1.0, "");
    assert_eq!((first.has_more, first.focus_id.as_str()), (true, ""));
    let found = older(&mut w, 1.0, "a-t1");
    assert_eq!(
        found.rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
        ["아주 예전", "옛 답", "예전", "답"]
    );
    assert_eq!((found.has_more, found.focus_id.as_str()), (false, "t1:1"));
    assert_eq!(older(&mut w, 1.0, "m-t3").focus_id, "m-t3");
}

#[test]
fn a_reread_after_new_turns_pages_back_from_its_own_first_page_so_no_turn_goes_missing() {
    let first = Rc::new(RefCell::new(page(vec![turn("t3", "셋", "답3", 1.0)], Some("c1"), Json::Null)));
    let current = first.clone();
    let mut w = world(move |r| match cursor_of(r).as_deref() {
        Some("c1") => page(vec![turn("t2", "둘", "답2", 1.0)], Some("c0"), Json::Null),
        Some("c0") => page(vec![turn("t1", "하나", "답1", 1.0)], None, Json::Null),
        Some("n1") => page(vec![turn("t3", "셋", "답3", 1.0)], Some("c1"), Json::Null),
        _ => current.borrow().clone(),
    });
    thread(&mut w, "b1", 0.0);
    assert_eq!(older(&mut w, 1.0, "").rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["둘", "답2"]);
    *first.borrow_mut() = page(vec![turn("t4", "넷", "답4", 1.0)], Some("n1"), Json::Null);
    let reread = thread(&mut w, "b1", 0.0);
    let reread = answered(&w, reread);
    let back = older(&mut w, 1.0, "");
    let all: Vec<&str> = back.rows.iter().chain(&reread.rows).map(|r| r.text.as_str()).collect();
    assert_eq!(all, ["셋", "답3", "넷", "답4"]);
    assert!(back.has_more);
}

#[test]
fn find_marks_keep_the_older_pages_after_a_reread_empties_them() {
    let mut w = world(|r| {
        if cursor_of(r).as_deref() == Some("c1") {
            page(vec![turn("t1", "예전 토스", "답", 1.0)], None, Json::Null)
        } else {
            page(vec![turn("t2", "최근", "새 답", 1.0)], Some("c1"), Json::Null)
        }
    });
    thread(&mut w, "b1", 0.0);
    older(&mut w, 1.0, "");
    thread(&mut w, "b1", 0.0);
    let marked: shapes::MarkedView = ask(&mut w, "chatMarked", &[s("b1"), s("토스"), s("m-t1"), n(0.0), n(0.0), n(1.0)]);
    assert_eq!(marked.rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["m-t1", "t1:1", "m-t2", "t2:1"]);
    assert!(marked.rows[0].marked.parts.iter().any(|p| p.mark == 2.0));
}

#[test]
fn two_older_reads_at_once_add_each_page_once() {
    let mut w = world(|r| {
        if cursor_of(r).as_deref() == Some("c1") {
            page(vec![turn("t1", "예전", "답", 1.0)], None, Json::Null)
        } else {
            page(vec![turn("t2", "최근", "새 답", 1.0)], Some("c1"), Json::Null)
        }
    });
    thread(&mut w, "b1", 0.0);
    let spawn = |w: &mut World| {
        let Start::Flow(flow) = start(&mut w.app, &mut w.store, "chatOlder", &[s("b1"), n(0.0), n(1.0), s("")])
            .unwrap()
            .unwrap()
        else {
            panic!()
        };
        w.spawn_boxed(flow)
    };
    let (a, b) = (spawn(&mut w), spawn(&mut w));
    w.settle();
    for id in [a, b] {
        let v = shapes::OlderView::from_value(&shape(w.done.remove(&id).unwrap()).unwrap()).unwrap();
        assert_eq!(v.rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["m-t1", "t1:1"]);
    }
}

#[test]
fn a_searched_message_the_chat_does_not_hold_stops_the_paging_after_want_pages_more_pages() {
    let mut w = world(|r| {
        let at: usize = cursor_of(r).and_then(|c| c.parse().ok()).unwrap_or(0);
        page(
            vec![turn(&format!("t{at}"), &format!("질문 {at}"), "답", 1.0)],
            Some(&(at + 1).to_string()),
            Json::Null,
        )
    });
    thread(&mut w, "b1", 0.0);
    let v = older(&mut w, 1.0, "gone");
    assert_eq!((v.has_more, v.focus_id.as_str()), (true, ""));
    assert_eq!(w.paths().iter().filter(|p| p.contains("cursor=")).count(), 1 + super::constants::WANT_PAGES);
}

fn refusal(code: &str, details: Json, status: u16) -> Outcome {
    reply(status, json!({ "error": { "code": code, "message": "막혔어요", "details": details } }))
}

fn granting(r: &Request) -> Outcome {
    match (r.method.as_str(), r.url.replace(BASE, "").as_str()) {
        ("PUT", "/me/consents") => reply(200, json!({ "data": { "referenceData": true } })),
        ("PATCH", "/me/settings") => reply(200, json!({ "data": {} })),
        _ => empty(),
    }
}

#[test]
fn a_send_with_a_material_held_behind_a_run_keeps_its_chip_queued_plain_then_named_when_it_goes() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "첫 번째");
    let first = thread(&mut w, "b1", 1.0);
    stage(&mut w, "b1", "document", "d1", "이력서.pdf");
    let held = send(&mut w, "b1", "이것도 봐 줘");
    let last = held.rows.last().unwrap();
    assert_eq!((last.kind.as_str(), last.text.as_str(), last.label.as_str()), ("queued", "이것도 봐 줘", ""));
    push(&mut w, first, done_frame(1.0));
    let next: shapes::ChatView = ask(&mut w, "chatFlush", &[s("b1")]);
    let last = next.rows.last().unwrap();
    assert_eq!(
        (last.kind.as_str(), last.text.as_str(), last.label.as_str()),
        ("user", "이것도 봐 줘", "이력서")
    );
    thread(&mut w, "b1", 2.0);
    assert_eq!(
        streams(&w)[1].body,
        json!({ "text": "이것도 봐 줘", "attachments": [{ "kind": "document", "id": "d1" }] })
    );
}

#[test]
fn a_send_with_a_material_refused_for_the_consent_keeps_its_chip_and_posts_again_without_it_in_the_body() {
    let mut w = world(granting);
    thread(&mut w, "b1", 0.0);
    stage(&mut w, "b1", "document", "d1", "이력서.pdf");
    send(&mut w, "b1", "서류 봐 줘");
    let first = thread(&mut w, "b1", 1.0);
    let held = push(&mut w, first, refusal("CONSENT_REQUIRED", json!({}), 403));
    assert_eq!(
        held.rows
            .iter()
            .map(|r| (r.kind.as_str(), r.text.as_str(), r.label.as_str()))
            .collect::<Vec<_>>(),
        [("user", "서류 봐 줘", "이력서")]
    );
    assert!(ask::<shapes::DoneShapes>(&mut w, "chatGrant", &[s("b1")]).ok);
    let second = thread(&mut w, "b1", 2.0);
    assert_eq!(
        streams(&w)[1].body,
        json!({ "text": "서류 봐 줘", "attachments": [{ "kind": "document", "id": "d1" }] })
    );
    assert_eq!(push(&mut w, second, token("봤어요", 1.0)).rows[0].label, "이력서");
}

#[test]
fn a_send_refused_for_the_consent_is_held_and_posts_again_once_the_person_agrees() {
    let mut w = world(granting);
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "서류 봐 줘");
    let first = thread(&mut w, "b1", 1.0);
    let held = push(&mut w, first, refusal("CONSENT_REQUIRED", json!({}), 403));
    assert_eq!((held.consent, held.running, held.link.as_str(), held.flushable), (true, false, "closed", false));
    assert_eq!(texts(&held), ["user:서류 봐 줘"]);
    assert!(ask::<shapes::DoneShapes>(&mut w, "chatGrant", &[s("b1")]).ok);
    let tail: Vec<(String, String, Json)> = w
        .calls
        .iter()
        .rev()
        .take(2)
        .rev()
        .map(|c| (c.method.clone(), c.path.clone(), c.body.clone()))
        .collect();
    assert_eq!(
        tail,
        [
            ("PUT".to_string(), "/me/consents".to_string(), json!({ "referenceData": true })),
            ("PATCH".to_string(), "/me/settings".to_string(), json!({ "allowAiReadMyFiles": true })),
        ]
    );
    let second = thread(&mut w, "b1", 2.0);
    let again = streams(&w)[1];
    assert_eq!(
        (again.method.as_str(), again.path.as_str(), again.body.clone()),
        ("POST", "/bots/b1/messages/stream", json!({ "text": "서류 봐 줘" }))
    );
    let v = push(&mut w, second, token("봤어요", 1.0));
    assert_eq!((v.consent, v.running), (false, true));
    assert_eq!(v.rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["서류 봐 줘", "봤어요"]);
}

#[test]
fn the_message_sent_again_after_the_consent_also_goes_once_more_after_a_401_with_its_key() {
    let mut w = world(refreshing(Rc::default(), granting));
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "서류 봐 줘");
    let first = thread(&mut w, "b1", 1.0);
    push(&mut w, first, refusal("CONSENT_REQUIRED", json!({}), 403));
    ask::<shapes::DoneShapes>(&mut w, "chatGrant", &[s("b1")]);
    let second = thread(&mut w, "b1", 2.0);
    let v = push(&mut w, second, status(401));
    assert_eq!((v.link.as_str(), v.running), ("resend", true));
    thread(&mut w, "b1", 3.0);
    let calls = streams(&w);
    assert_eq!(calls.len(), 3);
    assert_eq!(header(calls[2], "Authorization").as_deref(), Some("Bearer new"));
    assert_eq!(header(calls[2], "Idempotency-Key"), header(calls[1], "Idempotency-Key"));
    assert_eq!(calls[2].body, json!({ "text": "서류 봐 줘" }));
}

#[test]
fn a_held_message_stays_when_the_sheet_closes_a_new_send_queues_behind_it_and_both_go_after_the_consent() {
    let mut w = world(granting);
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "하나");
    let first = thread(&mut w, "b1", 1.0);
    push(&mut w, first, refusal("CONSENT_REQUIRED", json!({}), 403));
    let again = send(&mut w, "b1", "둘");
    assert_eq!((again.consent, again.sending), (true, false));
    assert_eq!(texts(&again), ["user:하나", "queued:둘"]);
    ask::<shapes::DoneShapes>(&mut w, "chatGrant", &[s("b1")]);
    let second = thread(&mut w, "b1", 2.0);
    assert_eq!(streams(&w)[1].body["text"], "하나");
    push(&mut w, second, done_frame(1.0));
    assert!(ask::<shapes::ChatView>(&mut w, "chatFlush", &[s("b1")]).sending);
}

#[test]
fn a_consent_that_cannot_be_saved_keeps_the_message_held_for_another_try() {
    let mut w = world(|r| {
        if r.method == "PUT" && r.url.ends_with("/me/consents") {
            reply(500, json!({ "error": { "code": "X", "message": "x" } }))
        } else {
            empty()
        }
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "하나");
    let first = thread(&mut w, "b1", 1.0);
    push(&mut w, first, refusal("CONSENT_REQUIRED", json!({}), 403));
    assert!(!ask::<shapes::DoneShapes>(&mut w, "chatGrant", &[s("b1")]).ok);
    let v: shapes::ChatView = ask(&mut w, "chatFlush", &[s("b1")]);
    assert_eq!((v.consent, v.running), (true, false));
}

#[test]
fn a_busy_queue_says_how_long_to_wait_and_the_consent_read_says_whether_it_is_off() {
    let mut w = world(|r| {
        if r.url.ends_with("/me/consents") {
            reply(200, json!({ "data": { "referenceData": false } }))
        } else {
            empty()
        }
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "하나");
    let first = thread(&mut w, "b1", 1.0);
    let busy = push(&mut w, first, refusal("QUEUE_BUSY", json!({ "retryAfterSec": 12 }), 429));
    let last = busy.rows.last().unwrap();
    assert_eq!(
        (last.kind.as_str(), last.text.as_str()),
        ("notice", "지금 요청이 많아요. 12초 뒤에 다시 보내 주세요.")
    );
    assert!(ask::<shapes::ConsentState>(&mut w, "chatConsent", &[s("b1"), n(0.0)]).off);
}

#[test]
fn a_busy_queue_without_retry_after_in_its_body_takes_the_header() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "하나");
    let first = thread(&mut w, "b1", 1.0);
    let refused = Outcome::Response(exact_runner::Response {
        status: 429,
        headers: vec![("Retry-After".into(), "7".into())],
        body: json!({ "error": { "code": "QUEUE_BUSY", "message": "x", "details": null } })
            .to_string()
            .into_bytes(),
    });
    let busy = push(&mut w, first, refused);
    assert_eq!(busy.rows.last().unwrap().text, "지금 요청이 많아요. 7초 뒤에 다시 보내 주세요.");
}

#[test]
fn only_rows_that_arrive_after_the_chat_opened_are_live_and_a_running_line_counts_its_seconds() {
    let mut w = world(|_| page(vec![turn("t1", "처음", "안녕하세요", 1.0)], None, Json::Null));
    let opened = thread(&mut w, "b1", 0.0);
    let opened = answered(&w, opened);
    assert_eq!(opened.rows.iter().map(|r| r.live).collect::<Vec<_>>(), [false, false]);
    assert_eq!(opened.elapsed, -1.0);
    let sent = send(&mut w, "b1", "새 질문");
    assert_eq!(sent.rows.iter().map(|r| r.live).collect::<Vec<_>>(), [false, false, true]);
    assert_eq!(sent.elapsed, 0.0);
    let id = thread(&mut w, "b1", 1.0);
    let last = push(&mut w, id, token("답이에요", 1.0)).rows.last().unwrap().clone();
    assert_eq!((last.text.as_str(), last.live), ("답이에요", true));
}
