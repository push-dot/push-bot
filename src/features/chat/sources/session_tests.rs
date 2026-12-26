use std::cell::RefCell;
use std::rc::Rc;

use exact_runner::{Message, Outcome, Request, Value};
use serde_json::{json, Value as Json};

use super::{shape, start};
use crate::app::flow::Reply;
use crate::app::runtime::Start;
use crate::app::world::{Call, World, BASE, NOW};
use crate::features::chat::{ChatItem, HandoverStatus};
use crate::features::materials::Staged;
use crate::shapes::{self, ContractValue};
use crate::shared::testing::reply;

pub const AT: &str = "2026-11-25T21:00:00Z";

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

pub fn raw(data: Json) -> Outcome {
    Outcome::Message(Message {
        event: "message".into(),
        data: data.to_string(),
        ..Message::default()
    })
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
    v.rows
        .iter()
        .map(|r| format!("{}:{}", if r.kind == "sending" { "user" } else { r.kind.as_str() }, r.text))
        .collect()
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
            scan: None,
        },
    );
}

pub fn picked() -> crate::features::files::Picked {
    crate::features::files::Picked {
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
            scan: None,
        },
    );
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
        (413, "20MB까지 올릴 수 있어요. 크기를 줄여서 다시 올려 주세요.", None),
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
        let notice = format!("notice:{text}");
        if code == 500 {
            assert_eq!(texts(&v), ["failed:봐 줘".to_string(), notice]);
        } else {
            assert_eq!(texts(&v), [notice]);
            assert_eq!(v.returned, "봐 줘");
        }
        assert!(!v.running);
    }
}

#[test]
fn an_upload_that_takes_a_minute_does_not_fail_the_send_before_it_starts() {
    let session = json!({ "accessToken": "old", "refreshToken": "r1", "accessExpiresAt": NOW + 600_000.0 }).to_string();
    let uploaded = Rc::new(RefCell::new(false));
    let done = uploaded.clone();
    let mut w = World::new(&[("session", session)], move |r| {
        if r.url.contains("/sources") {
            if *done.borrow() {
                Some(reply(201, json!({ "data": { "id": "s9" } })))
            } else {
                None
            }
        } else {
            Some(empty())
        }
    });
    thread(&mut w, "b1", 0.0);
    stage_file(&mut w, "b1");
    send(&mut w, "b1", "봐 줘");
    let _id = thread(&mut w, "b1", 1.0);
    w.now += 60_000.0;
    let v: shapes::ChatView = ask(&mut w, "chatReconnectTick", &[s("b1")]);
    assert!(v.rows.iter().any(|r| r.kind == "sending" && r.text == "봐 줘"));
    assert!(v.running);
    *uploaded.borrow_mut() = true;
    w.settle();
    assert_eq!(streams(&w).len(), 1);
    assert_eq!(streams(&w)[0].body, json!({ "text": "봐 줘", "attachments": [{ "kind": "file", "id": "s9" }] }));
}

#[test]
fn a_storage_quota_upload_says_the_used_and_limit_sizes() {
    let mut w = world(|r| {
        if r.url.contains("/sources") {
            reply(
                413,
                json!({"error": {"code": "STORAGE_QUOTA_EXCEEDED", "message": "no", "details": {"limitBytes": 1073741824, "usedBytes": 1073741824}}}),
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
    assert_eq!(
        texts(&v),
        ["notice:저장 공간이 가득 찼어요. 1.0GB 중 1.0GB를 쓰고 있어요. 파일을 지우고 다시 올려 주세요.".to_string()]
    );
    assert_eq!(v.returned, "봐 줘");
    assert!(!v.running);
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
fn the_view_has_history_only_after_the_server_answered_the_transcript() {
    let mut down = world(|_| status(500));
    thread(&mut down, "b1", 0.0);
    let sent = send(&mut down, "b1", "hi");
    assert!(sent.version > 0.0 && !sent.history);
    let mut up = world(|_| empty());
    thread(&mut up, "b1", 0.0);
    let read: shapes::ChatView = ask(&mut up, "chatLocal", &[s("b1")]);
    assert!(read.history);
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
fn a_password_sent_in_chat_is_replaced_by_the_servers_stored_text_when_the_stream_opens() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    let sent = send(&mut w, "b1", "my password is qa-pass-1234");
    assert_eq!(texts(&sent), ["user:my password is qa-pass-1234"]);
    let id = thread(&mut w, "b1", 1.0);
    let v = push(
        &mut w,
        id,
        raw(json!({
            "type": "user_message",
            "id": "17b994cb-8580-5452-9668-35b8522b6b90",
            "text": "my password is ••••",
            "masked": true
        })),
    );
    assert_eq!(texts(&v), ["user:my password is ••••"]);
    let row = v.rows.iter().find(|r| r.kind == "user").unwrap();
    assert_eq!(row.id, "17b994cb-8580-5452-9668-35b8522b6b90");
    let session = format!("{:?}", w.app.chat().sessions.of("b1").state);
    assert!(!session.contains("qa-pass-1234"));
    assert!(w.app.chat().sessions.of("b1").inflight.is_none());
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
        ("X-Client-Version", "1.0.0"),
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
    let body = super::core::outgoing(&mut w.app, bot, text, Some((intent.into(), document.into())), w.now);
    w.app.chat().sessions.of(bot).send(body, w.now);
    w.app.chat().sessions.of(bot).view("ko", w.now, "")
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
    assert_eq!(sent.rows.iter().find(|r| r.kind == "sending").unwrap().label, label);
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
fn a_link_quick_start_posts_messages_stream_after_hub_profile_loads() {
    let hub = json!({
        "data": [{ "id": "hub1", "title": "기본 프로필" }],
        "page": { "nextCursor": Json::Null, "hasMore": false }
    });
    let mut w = world(move |r| {
        if r.url.contains("/documents") && r.url.contains("HUB_PROFILE") {
            reply(200, hub.clone())
        } else {
            empty()
        }
    });
    thread(&mut w, "b1", 1.0);
    let args = [
        s("b1"),
        s("link"),
        s(""),
        s("https://toss.im/jobs/1"),
        s(""),
        Value::Bool(false),
        s(""),
        s(""),
        s(""),
        n(1.0),
    ];
    let started: shapes::DoneShapes = ask(&mut w, "chatQuickStart", &args);
    assert!(started.ok, "link quick start should accept the URL and hub profile");
    let _: shapes::ChatView = ask(&mut w, "chatQuickStartSend", &[s("b1"), s("link"), n(1.0)]);
    thread(&mut w, "b1", 2.0);
    let posted = streams(&w);
    let stream = posted.last().expect("messages/stream after quick start");
    assert_eq!(stream.path, "/bots/b1/messages/stream");
    assert_eq!(stream.body["text"], "https://toss.im/jobs/1 공고에 맞춰 기본 프로필을 고쳐 주세요");
    assert_eq!(stream.body["intent"], "match_posting");
    assert_eq!(stream.body["attachments"], json!([{ "kind": "document", "id": "hub1" }]));
}

#[test]
fn every_hidden_chip_sends_its_own_words_with_what_was_picked_or_typed() {
    let cases: [(&str, &str, &str, bool, &str, &str); 6] = [
        (
            "deadline",
            "",
            "",
            false,
            "",
            "북마크한 공고 중 일주일 안에 마감되는 공고와 준비할 일을 알려 주세요",
        ),
        (
            "fit",
            "p2",
            "",
            false,
            "",
            "당근 서버 공고와 내 프로필을 비교해서 적합도와 부족한 점을 알려 주세요",
        ),
        ("status", "a1", "", false, "", "토스 지원 현황을 정리하고 다음에 할 일을 알려 주세요"),
        ("reply", "o1", "", false, "", "김푸시 님의 제안 “커피챗 어때요”에 보낼 답장 초안을 써 주세요"),
        ("boost", "p1", "", false, "d1", "토스 백엔드 공고에 맞춰 이력서 점수를 올려 주세요"),
        (
            "match",
            "",
            "판교",
            true,
            "",
            "판교 조건으로 공고를 찾아 주세요. 적합도 7점 이상인 공고만 보여 주세요",
        ),
    ];
    for (key, ids, chips, only_fit, doc, text) in cases {
        let mut w = world(|r| {
            let rows = if r.url.contains("HUB_PROFILE") {
                json!([{ "id": "hub1", "title": "허브 프로필" }])
            } else if r.url.contains("/sources") {
                json!([{ "id": "d1", "fileName": "이력서.pdf" }])
            } else if r.url.contains("/me/bookmarks") {
                json!([
                    { "id": "p1", "company": "토스", "title": "백엔드", "location": "서울", "careerMin": 3, "careerMax": 5 },
                    { "id": "p2", "company": "당근", "title": "서버", "location": "서울", "careerMin": 0, "careerMax": Json::Null }
                ])
            } else if r.url.contains("/applications") {
                json!([{ "id": "a1", "revision": 1, "jobId": "j1", "company": "토스", "title": "백엔드", "stage": "INTERVIEW", "appliedAt": "2026-11-01T00:00:00Z", "createdAt": "2026-10-01T00:00:00Z" }])
            } else if r.url.contains("/me/offers") {
                json!([{ "id": "o1", "status": "SENT", "message": "커피챗 어때요", "createdAt": "2026-12-02T00:00:00Z", "sender": { "displayName": "김푸시" }, "posting": Json::Null }])
            } else if r.url.contains("/me/posting-views") {
                json!([])
            } else {
                return empty();
            };
            reply(200, json!({ "data": rows, "page": { "nextCursor": Json::Null, "hasMore": false } }))
        });
        thread(&mut w, "b1", 1.0);
        let args = [s("b1"), s(key), s(ids), s(""), s(chips), Value::Bool(only_fit), s(doc), s(""), s(""), n(1.0)];
        let started: shapes::DoneShapes = ask(&mut w, "chatQuickStart", &args);
        assert!(started.ok, "{key}");
        let _: shapes::ChatView = ask(&mut w, "chatQuickStartSend", &[s("b1"), s(key), n(1.0)]);
        thread(&mut w, "b1", 2.0);
        let posted = streams(&w);
        assert_eq!(posted.last().expect(key).body["text"], text, "{key}");
    }
}

#[test]
fn a_quick_start_sent_without_its_pick_list_does_not_watch_the_time_zone() {
    let hub = json!({
        "data": [{ "id": "hub1", "title": "기본 프로필" }],
        "page": { "nextCursor": Json::Null, "hasMore": false }
    });
    let mut w = world(move |r| {
        if r.url.contains("/documents") && r.url.contains("HUB_PROFILE") {
            reply(200, hub.clone())
        } else {
            empty()
        }
    });
    thread(&mut w, "b1", 1.0);
    let args = [
        s("b1"),
        s("link"),
        s(""),
        s("https://toss.im/jobs/1"),
        s(""),
        Value::Bool(false),
        s(""),
        s(""),
        s(""),
        n(1.0),
    ];
    w.store.take_topics();
    let started: shapes::DoneShapes = ask(&mut w, "chatQuickStart", &args);
    assert!(started.ok);
    assert!(!w.store.take_topics().contains(&crate::app::ZONE_TOPIC.to_string()));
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
    let reads = RefCell::new(0);
    let mut w = world(refreshing(refreshed.clone(), move |_| {
        *reads.borrow_mut() += 1;
        let mut turns = vec![turn("t1", "안녕", "끝났어요", 1.0)];
        if *reads.borrow() > 1 {
            turns.insert(0, turn("t2", "계속", "이어서 했어요", 2.0));
        }
        page(turns, None, Json::Null)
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
    assert_eq!(texts(&answered(&w, reread)), ["user:안녕", "bot:끝났어요", "user:계속", "bot:이어서 했어요"]);
}

#[test]
fn a_status_run_silent_for_45_seconds_resumes_and_a_failed_resume_plans_the_next() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "해 줘");
    let id = thread(&mut w, "b1", 1.0);
    let v = push(
        &mut w,
        id,
        frame(json!({ "type": "status", "text": "읽는 중", "phase": "working", "since": AT }), 1.0, "job-1"),
    );
    assert!(v.running);
    let started_at = match &w.app.chat().sessions.of("b1").state.run {
        crate::features::chat::Run::Running { started_at, .. } => *started_at,
        other => panic!("running: {other:?}"),
    };
    w.now += 45_000.0;
    let v: shapes::ChatView = ask(&mut w, "chatReconnectTick", &[s("b1")]);
    assert_eq!(v.link, "resume");
    assert!(v.running);
    let again = thread(&mut w, "b1", 2.0);
    let v = push(&mut w, again, cut());
    assert_eq!((v.link.as_str(), v.delay_ms, v.running), ("resume", 2_000.0, true));
    let after = match &w.app.chat().sessions.of("b1").state.run {
        crate::features::chat::Run::Running { started_at, .. } => *started_at,
        other => panic!("running: {other:?}"),
    };
    assert_eq!(after, started_at);
}

#[test]
fn a_stream_silent_for_45_seconds_resumes_from_the_last_seq_and_joins_the_text() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let id = thread(&mut w, "b1", 1.0);
    let _ = push(
        &mut w,
        id,
        raw(json!({ "type": "user_message", "id": "server-1", "text": "안녕", "masked": false })),
    );
    let v = push(&mut w, id, token("첫 답", 1.0));
    assert_eq!(texts(&v), ["user:안녕", "bot:첫 답"]);
    w.now += 45_000.0;
    let v: shapes::ChatView = ask(&mut w, "chatReconnectTick", &[s("b1")]);
    assert_eq!(v.link, "resume");
    let again = thread(&mut w, "b1", 2.0);
    assert_eq!(streams(&w).last().unwrap().path, "/bots/b1/stream?after=1");
    let _ = push(&mut w, again, token(" 이어서", 2.0));
    let v = push(&mut w, again, done_frame(3.0));
    assert_eq!(texts(&v), ["user:안녕", "bot:첫 답 이어서"]);
    assert!(!v.running);
}

pub fn gated(open: Rc<RefCell<bool>>, fail: Rc<RefCell<bool>>, rest: impl Fn(&Request) -> Outcome + 'static) -> World {
    let session = json!({ "accessToken": "old", "refreshToken": "r1", "accessExpiresAt": NOW + 600_000.0 }).to_string();
    World::new(&[("session", session)], move |r| {
        if r.url.ends_with("/auth/refresh") {
            if !*open.borrow() {
                return None;
            }
            if *fail.borrow() {
                return Some(crate::shared::testing::offline("offline"));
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

#[test]
fn a_frame_with_a_turn_on_its_own_post_stream_accepts_the_send() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "해 줘");
    let id = thread(&mut w, "b1", 1.0);
    let v = push(
        &mut w,
        id,
        frame(json!({ "type": "status", "text": "읽는 중", "phase": "working", "since": AT }), 1.0, "job-1"),
    );
    assert!(v.rows.iter().any(|r| r.kind == "user" && r.text == "해 줘"));
    assert!(!v.rows.iter().any(|r| r.kind == "sending"));
}

#[test]
fn a_keepalive_or_a_frame_without_a_turn_does_not_accept_the_send() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "해 줘");
    let id = thread(&mut w, "b1", 1.0);
    let keepalive = push(&mut w, id, frame(json!({ "type": "notice", "text": "" }), 1.0, "job-1"));
    assert!(keepalive.rows.iter().any(|r| r.kind == "sending" && r.text == "해 줘"));
    let no_turn = push(
        &mut w,
        id,
        raw(json!({ "type": "status", "text": "읽는 중", "phase": "working", "since": AT, "seq": 2.0, "at": AT })),
    );
    assert!(no_turn.rows.iter().any(|r| r.kind == "sending" && r.text == "해 줘"));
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
    assert_eq!((v.running, v.stop_error.as_str()), (true, "다른 곳에서 시작한 작업이라 멈출 수 없어요"));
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
    assert_eq!(
        w.paths().iter().filter(|p| p.contains("cursor=")).count(),
        1 + crate::features::chat::constants::WANT_PAGES
    );
}

fn refusal(code: &str, details: Json, status: u16) -> Outcome {
    reply(status, json!({ "error": { "code": code, "message": "막혔어요", "details": details } }))
}

fn granting(r: &Request) -> Outcome {
    match (r.method.as_str(), r.url.replace(BASE, "").as_str()) {
        ("PUT", "/me/consents") => reply(200, json!({ "data": {} })),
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
        ("sending", "이것도 봐 줘", "이력서")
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
        [("sending", "서류 봐 줘", "이력서")]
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
    assert_eq!((held.consent, held.running, held.link.as_str(), held.flushable), (true, true, "closed", false));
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
            (
                "PUT".to_string(),
                "/me/consents".to_string(),
                json!({ "aiTransfer": true, "aiTransferVersion": "2.0" })
            ),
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
    assert_eq!((v.consent, v.running), (true, true));
}

#[test]
fn a_busy_queue_says_how_long_to_wait_and_the_consent_read_says_whether_it_is_off() {
    let mut w = world(|r| {
        if r.url.ends_with("/me/consents") {
            reply(200, json!({ "data": {} }))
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

#[test]
fn find_marks_every_hit_word_by_word_and_stresses_the_current_one_in_its_message() {
    use crate::shared::utils::constants::WORD_JOINER;
    use crate::shared::utils::text::keep_hangul_words;
    let mut w = world(|_| page(vec![turn("t1", "토스 공고", "토스는 토스트가 아니에요", 1.0)], None, Json::Null));
    thread(&mut w, "b1", 0.0);
    let marked: shapes::MarkedView = ask(&mut w, "chatMarked", &[s("b1"), s("토스"), s("a-t1"), n(1.0), n(0.0), n(0.0)]);
    let joined = |parts: &[shapes::Part]| parts.iter().map(|p| p.text.clone()).collect::<String>();
    assert_eq!(joined(&marked.rows[0].marked.parts), keep_hangul_words("토스 공고"));
    assert_eq!(joined(&marked.rows[1].blocks[0].lines[0].parts), keep_hangul_words("토스는 토스트가 아니에요"));
    let plain = |parts: &[shapes::Part]| parts.iter().map(|p| (p.text.replace(WORD_JOINER, ""), p.mark)).collect::<Vec<_>>();
    assert_eq!(plain(&marked.rows[0].marked.parts), [("토스".to_string(), 1.0), (" 공고".to_string(), 0.0)]);
    assert_eq!(
        plain(&marked.rows[1].blocks[0].lines[0].parts),
        [
            ("토스".to_string(), 1.0),
            ("는 ".to_string(), 0.0),
            ("토스".to_string(), 2.0),
            ("트가 아니에요".to_string(), 0.0)
        ]
    );
}

pub const CARDS: [(&str, &str, &str); 2] = [
    (
        "1.0",
        include_str!("../../a2ui/fixtures/v1.0/choice-single.json"),
        include_str!("../../a2ui/fixtures/v1.0/choice-single-answered.json"),
    ),
    (
        "v0.9.1",
        include_str!("../../a2ui/fixtures/choice-single.json"),
        include_str!("../../a2ui/fixtures/choice-single-answered.json"),
    ),
];

fn card(raw: &str) -> Json {
    serde_json::from_str(raw).unwrap()
}

fn surface(c: &Json) -> String {
    c["surfaceId"].as_str().unwrap().to_string()
}

struct Waiting {
    w: World,
    v: shapes::ChatView,
    surface: String,
}

fn waiting_on(raw: &str, answer: impl Fn(&Request) -> Option<Outcome> + 'static) -> Waiting {
    let c = card(raw);
    let session = json!({ "accessToken": "old", "refreshToken": "r1", "accessExpiresAt": NOW + 600_000.0 }).to_string();
    let mut w = World::new(&[("session", session)], move |r| {
        if r.url.contains("/approvals/") {
            return answer(r);
        }
        Some(if r.url.ends_with("/stream/cancel") {
            reply(409, json!({ "error": { "code": "CONFLICT", "message": "nothing runs" } }))
        } else if r.method == "DELETE" {
            status(204)
        } else {
            empty()
        })
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "분석해 줘");
    let stream = thread(&mut w, "b1", 1.0);
    push(
        &mut w,
        stream,
        frame(
            json!({ "type": "a2ui", "kind": c["kind"], "surfaceId": c["surfaceId"], "messages": c["messages"] }),
            1.0,
            "job-1",
        ),
    );
    let v = push(
        &mut w,
        stream,
        frame(json!({ "type": "done", "operation": null, "awaiting": "choice" }), 2.0, "job-1"),
    );
    Waiting { w, v, surface: surface(&c) }
}

fn open_code_stream(answer: impl Fn(&Request) -> Option<Outcome> + 'static) -> (World, u64, String) {
    use crate::shared::infra::mock::{open_code_event, OPEN_CODE_SURFACE_ID};

    let card = open_code_event(1, AT);
    let session = json!({ "accessToken": "old", "refreshToken": "r1", "accessExpiresAt": NOW + 600_000.0 }).to_string();
    let mut w = World::new(&[("session", session)], move |r| {
        if r.url.contains("/approvals/") {
            return answer(r);
        }
        Some(if r.url.ends_with("/stream/cancel") {
            reply(409, json!({ "error": { "code": "CONFLICT", "message": "nothing runs" } }))
        } else if r.method == "DELETE" {
            status(204)
        } else {
            empty()
        })
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "포트폴리오 사이트 만들어 줘");
    let stream = thread(&mut w, "b1", 1.0);
    push(
        &mut w,
        stream,
        frame(
            json!({ "type": "status", "text": "답을 기다리고 있어요", "phase": "waiting", "since": AT, "for": "answer", "cardId": OPEN_CODE_SURFACE_ID }),
            1.0,
            "job-1",
        ),
    );
    push(
        &mut w,
        stream,
        frame(
            json!({ "type": "a2ui", "kind": "choice", "surfaceId": card["surfaceId"], "messages": card["messages"] }),
            2.0,
            "job-1",
        ),
    );
    (w, stream, OPEN_CODE_SURFACE_ID.into())
}

fn open_code_waiting(answer: impl Fn(&Request) -> Option<Outcome> + 'static) -> Waiting {
    let (mut w, stream, surface) = open_code_stream(answer);
    let v = push(&mut w, stream, done_frame(3.0));
    Waiting { w, v, surface }
}

fn choice_of(v: &shapes::ChatView) -> Option<shapes::A2uiChoice> {
    v.rows
        .iter()
        .find(|r| r.kind == "surface")?
        .card
        .first()?
        .nodes
        .iter()
        .find(|n| n.r#type == "PushChoice")?
        .choice
        .first()
        .cloned()
}

fn answer_card(w: &mut World, surface: &str, option: &str) -> shapes::ChatView {
    ask(w, "chatAnswer", &[s("b1"), s(surface), s(option), Vec::<String>::new().to_value()])
}

fn approvals(w: &World) -> usize {
    w.paths().iter().filter(|p| p.contains("/approvals/")).count()
}

#[test]
fn a_chat_reopened_on_a_waiting_card_still_answers_it_unless_that_turn_failed_was_stopped_or_the_card_was_answered() {
    for (version, raw, answered_raw) in CARDS {
        let stored = |status: &str, raw: &str| {
            let c = card(raw);
            let mut t = turn("t1", "분석해 줘", "", 1.0);
            t["status"] = json!(status);
            t["events"] = json!([{ "type": "a2ui", "kind": c["kind"], "surfaceId": c["surfaceId"], "messages": c["messages"], "seq": 1, "at": AT }]);
            t["assistant"] = Json::Null;
            t
        };
        let reopened = |t: Json| {
            let mut w = world(move |r| {
                if r.url.contains("/approvals/") {
                    reply(200, json!({ "data": {} }))
                } else {
                    page(vec![t.clone()], None, Json::Null)
                }
            });
            let id = thread(&mut w, "b1", 0.0);
            let v = answered(&w, id);
            (w, v)
        };
        let surface = surface(&card(raw));
        let (mut w, v) = reopened(stored("DONE", raw));
        assert_eq!(
            (v.answerable.as_str(), v.awaiting, v.status.as_str(), v.failed),
            (surface.as_str(), false, "", true),
            "{version}"
        );
        assert!(choice_of(&v).unwrap().live);
        answer_card(&mut w, &surface, "ready");
        thread(&mut w, "b1", 1.0);
        let last = w.calls.last().unwrap();
        assert_eq!(
            (last.method.as_str(), last.path.clone(), last.body.clone()),
            ("POST", format!("/bots/b1/approvals/{surface}"), json!({ "optionId": "ready" }))
        );
        for t in [stored("FAILED", raw), stored("CANCELLED", raw), stored("DONE", answered_raw)] {
            assert_eq!(reopened(t).1.answerable, "", "{version}");
        }
    }
}

#[test]
fn the_card_waiting_for_an_answer_is_the_one_the_view_lets_answer() {
    for (version, raw, _) in CARDS {
        let t = waiting_on(raw, |_| Some(reply(202, json!({ "data": {} }))));
        assert_eq!(t.v.answerable, t.surface, "{version}");
        assert!(choice_of(&t.v).unwrap().live);
    }
}

#[test]
fn the_open_code_card_renders_both_options_and_is_answerable_when_done_has_no_awaiting() {
    use crate::shared::utils::text::keep_hangul_words;

    let t = open_code_waiting(|_| Some(reply(202, json!({ "data": {} }))));
    let choice = choice_of(&t.v).expect("the open_code card");
    let options: Vec<(&str, String)> = choice.questions[0].options.iter().map(|o| (o.id.as_str(), o.label.clone())).collect();
    assert_eq!(options, [("code", keep_hangul_words("Code로 만들기")), ("close", keep_hangul_words("닫기"))]);
    assert_eq!(t.v.answerable, t.surface);
    assert!(choice.live);
}

#[test]
fn tapping_code_answers_the_open_code_card_and_closes_it() {
    let mut t = open_code_waiting(|_| Some(reply(202, json!({ "data": { "status": "APPROVED", "optionId": "code" } }))));
    let closed = answer_card(&mut t.w, &t.surface, "code");
    let choice = choice_of(&closed).expect("the answered card");
    assert_eq!((choice.open, choice.live), (false, false));
    assert!(choice.questions[0].options.iter().find(|o| o.id == "code").is_some_and(|o| o.on));
    thread(&mut t.w, "b1", 2.0);
    let approval = t.w.calls.iter().rev().find(|c| c.path.contains("/approvals/")).unwrap();
    assert_eq!(
        (approval.method.as_str(), approval.path.as_str(), approval.body.clone()),
        ("POST", format!("/bots/b1/approvals/{}", t.surface).as_str(), json!({ "optionId": "code" }))
    );
}

#[test]
fn tapping_close_answers_the_open_code_card_and_closes_it() {
    let mut t = open_code_waiting(|_| Some(reply(202, json!({ "data": { "status": "APPROVED", "optionId": "close" } }))));
    let closed = answer_card(&mut t.w, &t.surface, "close");
    let choice = choice_of(&closed).expect("the answered card");
    assert_eq!((choice.open, choice.live), (false, false));
    assert!(choice.questions[0].options.iter().find(|o| o.id == "close").is_some_and(|o| o.on));
    thread(&mut t.w, "b1", 2.0);
    let approval = t.w.calls.iter().rev().find(|c| c.path.contains("/approvals/")).unwrap();
    assert_eq!((approval.method.as_str(), approval.body.clone()), ("POST", json!({ "optionId": "close" })));
}

#[test]
fn a_done_after_the_open_code_card_was_closed_does_not_make_it_answerable() {
    let (mut w, stream, surface) = open_code_stream(|_| Some(reply(202, json!({ "data": {} }))));
    push(
        &mut w,
        stream,
        frame(
            json!({
                "type": "a2ui",
                "kind": "choice",
                "surfaceId": surface,
                "messages": [{
                    "version": "1.0",
                    "updateDataModel": {
                        "surfaceId": surface,
                        "path": "/",
                        "value": { "open": false, "picked": ["close"], "selected": { "q": ["close"] } }
                    }
                }]
            }),
            3.0,
            "job-1",
        ),
    );
    let v = push(&mut w, stream, done_frame(4.0));
    assert_eq!(v.answerable, "");
    assert!(!choice_of(&v).expect("the closed card").open);
}

#[test]
fn an_answer_closes_the_card_at_once_posts_it_and_a_202_follows_the_resumed_run_after_the_last_frame() {
    for (_, raw, _) in CARDS {
        let mut t = waiting_on(raw, |_| Some(reply(202, json!({ "data": { "status": "APPROVED", "optionId": "ready" } }))));
        let closed = answer_card(&mut t.w, &t.surface, "ready");
        let c = choice_of(&closed).unwrap();
        assert_eq!((c.open, c.live), (false, false));
        assert_eq!((closed.running, closed.sending, closed.answerable.as_str()), (true, true, ""));
        let id = thread(&mut t.w, "b1", 2.0);
        let approval = t.w.calls.iter().rev().find(|c| c.path.contains("/approvals/")).unwrap();
        assert_eq!((approval.method.as_str(), approval.body.clone()), ("POST", json!({ "optionId": "ready" })));
        assert_eq!(streams(&t.w).last().unwrap().path, "/bots/b1/stream?after=2");
        assert_eq!(push(&mut t.w, id, token("분석을 시작해요", 3.0)).rows.last().unwrap().text, "분석을 시작해요");
    }
}

#[test]
fn a_200_ends_the_run_and_only_the_waiting_card_answers_once() {
    for (_, raw, _) in CARDS {
        let mut t = waiting_on(raw, |_| Some(reply(200, json!({ "data": {} }))));
        assert!(!answer_card(&mut t.w, "other", "ready").sending);
        answer_card(&mut t.w, &t.surface, "ready");
        assert_eq!(answer_card(&mut t.w, &t.surface, "cancel").answerable, "");
        let id = thread(&mut t.w, "b1", 2.0);
        let v = answered(&t.w, id);
        assert_eq!((v.running, v.sending), (false, false));
        assert_eq!(approvals(&t.w), 1);
    }
}

#[test]
fn a_refused_answer_reopens_the_card_with_fo_mobiles_words_without_sending_again() {
    for (code_status, code, text) in [
        (410, "APPROVAL_EXPIRED", "시간이 지나서 답할 수 없어요. 다시 보내 주세요."),
        (400, "VALIDATION_ERROR", "작업을 이어가지 못했어요. 다시 보내 주세요."),
        (404, "NOT_FOUND", "작업을 이어가지 못했어요. 다시 보내 주세요."),
    ] {
        for (_, raw, _) in CARDS {
            let mut t = waiting_on(raw, move |_| Some(reply(code_status, json!({ "error": { "code": code, "message": "no" } }))));
            answer_card(&mut t.w, &t.surface, "ready");
            let id = thread(&mut t.w, "b1", 2.0);
            let v = answered(&t.w, id);
            let c = choice_of(&v).unwrap();
            assert_eq!((c.open, c.live), (true, true));
            assert_eq!(
                (v.answerable.clone(), v.running, v.rows.last().unwrap().text.as_str()),
                (t.surface.clone(), false, text)
            );
            assert_eq!(approvals(&t.w), 1);
        }
    }
}

#[test]
fn what_the_person_picks_in_a_card_is_kept_and_drawn_in_its_view() {
    for (_, raw, _) in CARDS {
        let mut t = waiting_on(raw, |_| Some(reply(202, json!({ "data": {} }))));
        let edits = vec![shapes::A2uiEdit {
            path: "/selected".into(),
            kind: "json".into(),
            value: r#"{"q":["cancel"]}"#.into(),
        }];
        let v: shapes::ChatView = ask(&mut t.w, "chatCardEdit", &[s("b1"), s(&t.surface), edits.to_value()]);
        let options: Vec<(String, bool)> = choice_of(&v).unwrap().questions[0].options.iter().map(|o| (o.id.clone(), o.on)).collect();
        assert_eq!(options, [("ready".to_string(), false), ("cancel".to_string(), true)]);
    }
}

#[test]
fn a_message_sent_while_the_card_waits_closes_it_with_no_pick() {
    for (_, raw, _) in CARDS {
        let mut t = waiting_on(raw, |_| Some(reply(202, json!({ "data": {} }))));
        let v = send(&mut t.w, "b1", "다른 회사로 해 줘");
        let c = choice_of(&v).unwrap();
        assert_eq!((c.open, c.live), (false, false));
        assert_eq!(
            c.questions[0].options.iter().map(|o| (o.on, o.dim)).collect::<Vec<_>>(),
            [(false, true), (false, true)]
        );
        assert_eq!(
            (v.answerable.as_str(), v.running, v.rows.last().unwrap().text.as_str()),
            ("", true, "다른 회사로 해 줘")
        );
        thread(&mut t.w, "b1", 2.0);
        assert_eq!(streams(&t.w).last().unwrap().body, json!({ "text": "다른 회사로 해 줘" }));
    }
}

#[test]
fn an_answer_lost_to_the_network_reopens_the_card_with_the_lost_connection_words() {
    for (_, raw, _) in CARDS {
        let mut t = waiting_on(raw, |_| Some(crate::shared::testing::offline("Load failed")));
        answer_card(&mut t.w, &t.surface, "ready");
        let id = thread(&mut t.w, "b1", 2.0);
        let v = answered(&t.w, id);
        assert_eq!(v.answerable, t.surface);
        let last = v.rows.last().unwrap();
        assert_eq!(
            (last.kind.as_str(), last.text.as_str()),
            ("notice", "작업 중 문제가 생겼어요. 연결이 끊겼어요. 다시 해 볼까요?")
        );
    }
}

fn held(answer: Outcome) -> (Rc<RefCell<bool>>, impl Fn(&Request) -> Option<Outcome>) {
    let open = Rc::new(RefCell::new(false));
    let gate = open.clone();
    (open, move |_: &Request| gate.borrow().then(|| answer.clone()))
}

#[test]
fn a_stop_while_the_answer_is_out_lets_a_late_202_go_and_the_run_stays_stopped() {
    for (_, raw, _) in CARDS {
        let (open, route) = held(reply(202, json!({ "data": {} })));
        let mut t = waiting_on(raw, route);
        answer_card(&mut t.w, &t.surface, "ready");
        let posted = thread(&mut t.w, "b1", 2.0);
        let stopped: shapes::ChatView = ask(&mut t.w, "chatStop", &[s("b1")]);
        assert!(!stopped.running);
        let before = streams(&t.w).len();
        *open.borrow_mut() = true;
        t.w.settle();
        let v = answered(&t.w, posted);
        assert_eq!((streams(&t.w).len(), v.running), (before, false));
    }
}

#[test]
fn a_clear_while_the_answer_is_out_keeps_the_cleared_chat_and_the_late_reply_changes_nothing() {
    for (_, raw, _) in CARDS {
        let (open, route) = held(reply(410, json!({ "error": { "code": "APPROVAL_EXPIRED", "message": "no" } })));
        let mut t = waiting_on(raw, route);
        answer_card(&mut t.w, &t.surface, "ready");
        let posted = thread(&mut t.w, "b1", 2.0);
        let cleared: shapes::ChatView = ask(&mut t.w, "chatClear", &[s("b1")]);
        let before = streams(&t.w).len();
        *open.borrow_mut() = true;
        t.w.settle();
        let v = answered(&t.w, posted);
        assert_eq!(streams(&t.w).len(), before);
        assert!(v.rows.is_empty() && v.version >= cleared.version);
        let next = thread(&mut t.w, "b1", 3.0);
        let next = answered(&t.w, next);
        assert!(next.rows.is_empty() && !next.running);
    }
}

pub fn tool_action_body(id: &str) -> Json {
    json!({
        "type": "approval",
        "id": id,
        "kind": "TOOL_ACTION",
        "title": "사이트에서 제출해요",
        "summary": "사이트에서 제출해요",
        "toolName": "update_application_stage",
        "args": {
            "i": 3,
            "label": "지원하기",
            "url": "https://example.co.kr/apply/123",
            "fields": [
                { "label": "이름", "value": "김푸시", "kind": "text" },
                { "label": "이력서", "value": "이력서.pdf", "kind": "file" },
                { "label": "비밀번호", "value": "••••", "kind": "secret" }
            ]
        },
        "options": [
            { "id": "approve", "label": "실행" },
            { "id": "reject", "label": "닫기" }
        ],
        "rows": [
            { "label": "사이트", "value": "https://example.co.kr/apply/123" },
            { "label": "누를 버튼", "value": "지원하기" },
            { "label": "이름", "value": "김푸시" },
            { "label": "이력서", "value": "이력서.pdf" },
            { "label": "비밀번호", "value": "••••" },
            { "label": "되돌릴 수 없어요", "value": "누르면 사이트에 바로 보내져요. 보낸 뒤에는 여기서 취소할 수 없어요." }
        ]
    })
}

fn stage_action_body(id: &str, note: Option<&str>) -> Json {
    let mut rows = vec![
        json!({ "label": "지원", "value": "백엔드 엔지니어" }),
        json!({ "label": "단계", "value": "서류 심사 → 면접" }),
    ];
    if let Some(note) = note {
        rows.push(json!({ "label": "메모", "value": note }));
    }
    json!({
        "type": "approval",
        "id": id,
        "kind": "TOOL_ACTION",
        "title": "지원 단계를 바꿔요",
        "summary": "지원 단계를 바꿔요",
        "toolName": "update_application_stage",
        "args": {
            "application_id": "9f1c0b6e-1f6a-4b1e-9a7f-0b0a1f2f3c4d",
            "stage": "INTERVIEW",
            "note": note,
        },
        "options": [
            { "id": "approve", "label": "실행" },
            { "id": "reject", "label": "닫기" }
        ],
        "rows": rows,
    })
}

fn action_waiting(body: Json, answer: impl Fn(&Request) -> Option<Outcome> + 'static) -> (World, u64, String) {
    let id = body["id"].as_str().unwrap().to_string();
    let session = json!({ "accessToken": "old", "refreshToken": "r1", "accessExpiresAt": NOW + 600_000.0 }).to_string();
    let mut w = World::new(&[("session", session)], move |r| {
        if r.url.contains("/approvals/") {
            return answer(r);
        }
        Some(if r.url.ends_with("/stream/cancel") {
            reply(409, json!({ "error": { "code": "CONFLICT", "message": "nothing runs" } }))
        } else if r.method == "DELETE" {
            status(204)
        } else {
            empty()
        })
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "지원해 줘");
    let stream = thread(&mut w, "b1", 1.0);
    push(&mut w, stream, frame(body, 1.0, "job-1"));
    let v = push(
        &mut w,
        stream,
        frame(json!({ "type": "done", "operation": null, "awaiting": "approval" }), 2.0, "job-1"),
    );
    assert_eq!(v.answerable, id);
    (w, stream, id)
}

fn tool_waiting(answer: impl Fn(&Request) -> Option<Outcome> + 'static) -> (World, u64, String) {
    action_waiting(tool_action_body("card-1"), answer)
}

fn stage_waiting(answer: impl Fn(&Request) -> Option<Outcome> + 'static) -> (World, u64, String) {
    action_waiting(stage_action_body("card-stage", Some("면접 일정 조율")), answer)
}

fn evidence_body(id: &str) -> Json {
    json!({
        "type": "choice",
        "id": id,
        "kind": "EVIDENCE_DRAFT",
        "title": "프로젝트를 경력에 넣을까요?",
        "options": [
            { "id": "add", "label": "넣기" },
            { "id": "edit", "label": "고치기" },
            { "id": "skip", "label": "안 넣기" }
        ],
        "evidenceId": "evidence-1",
        "summary": "한 단락 요약"
    })
}

fn evidence_waiting(answer: impl Fn(&Request) -> Option<Outcome> + 'static) -> (World, u64, String) {
    let session = json!({ "accessToken": "old", "refreshToken": "r1", "accessExpiresAt": NOW + 600_000.0 }).to_string();
    let mut w = World::new(&[("session", session)], move |r| {
        if r.url.contains("/approvals/") {
            return answer(r);
        }
        Some(if r.url.ends_with("/stream/cancel") {
            reply(409, json!({ "error": { "code": "CONFLICT", "message": "nothing runs" } }))
        } else if r.method == "DELETE" {
            status(204)
        } else {
            empty()
        })
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "정리해 줘");
    let stream = thread(&mut w, "b1", 1.0);
    push(&mut w, stream, frame(evidence_body("card-e1"), 1.0, "job-1"));
    let v = push(
        &mut w,
        stream,
        frame(json!({ "type": "done", "operation": null, "awaiting": "choice" }), 2.0, "job-1"),
    );
    assert!(v.rows.iter().any(|r| r.kind == "evidence"));
    assert_eq!(v.answerable, "card-e1");
    (w, stream, "card-e1".into())
}

fn answer_evidence(w: &mut World, id: &str, option: &str) -> shapes::ChatView {
    ask(w, "chatEvidenceAnswer", &[s("b1"), s(id), s(option), Vec::<String>::new().to_value()])
}

#[test]
fn an_evidence_draft_409_is_resolved_without_an_error_row() {
    let (mut w, _stream, id) = evidence_waiting(|_| Some(reply(409, json!({ "error": { "code": "APPROVAL_ALREADY_RESOLVED", "message": "no" } }))));
    let v = answer_evidence(&mut w, &id, "add");
    assert!(v.sending);
    let posted = thread(&mut w, "b1", 2.0);
    let v = answered(&w, posted);
    let row = v.rows.iter().find(|r| r.kind == "evidence").unwrap();
    assert_eq!(row.evidence.as_ref().unwrap().answer, "resolved");
    assert!(!v.rows.iter().any(|r| r.kind == "notice"));
    assert_eq!(approvals(&w), 1);
}

#[test]
fn an_evidence_draft_add_202_follows_the_resumed_run_and_shows_the_next_bot_turn() {
    let (mut w, _stream, id) = evidence_waiting(|_| {
        Some(reply(
            202,
            json!({ "data": { "id": "card-e1", "status": "APPROVED", "optionId": "add", "jobId": "job-2" } }),
        ))
    });
    let before = streams(&w).len();
    let v = answer_evidence(&mut w, &id, "add");
    assert!(v.sending);
    let posted = thread(&mut w, "b1", 2.0);
    assert_eq!(streams(&w).len(), before + 1);
    assert_eq!(streams(&w).last().unwrap().path, "/bots/b1/stream?after=2");
    let v = push(&mut w, posted, frame(json!({ "type": "token", "text": "이력서에 넣을까요?" }), 3.0, "job-2"));
    let row = v.rows.iter().find(|r| r.kind == "evidence").unwrap();
    assert_eq!(row.evidence.as_ref().unwrap().answer, "added");
    assert_eq!(v.rows.last().unwrap().text, "이력서에 넣을까요?");
}

#[test]
fn an_evidence_draft_skip_200_shows_skipped_without_a_new_turn() {
    let (mut w, _stream, id) = evidence_waiting(|_| Some(reply(200, json!({ "data": { "id": "card-e1", "status": "APPROVED", "optionId": "skip" } }))));
    let before = streams(&w).len();
    let v = answer_evidence(&mut w, &id, "skip");
    assert!(v.sending);
    let posted = thread(&mut w, "b1", 2.0);
    let v = answered(&w, posted);
    let row = v.rows.iter().find(|r| r.kind == "evidence").unwrap();
    assert_eq!(row.evidence.as_ref().unwrap().answer, "skipped");
    assert_eq!(streams(&w).len(), before);
}

#[test]
fn a_tool_action_409_is_resolved_without_an_error_row() {
    let (mut w, _stream, id) = tool_waiting(|_| Some(reply(409, json!({ "error": { "code": "APPROVAL_ALREADY_RESOLVED", "message": "no" } }))));
    answer_card(&mut w, &id, "approve");
    let posted = thread(&mut w, "b1", 2.0);
    let v = answered(&w, posted);
    let row = v.rows.iter().find(|r| r.kind == "toolAction").unwrap();
    assert_eq!(row.tool_action.as_ref().unwrap().answered, "resolved");
    assert!(!v.rows.iter().any(|r| r.kind == "notice"));
    assert_eq!(approvals(&w), 1);
}

#[test]
fn a_stage_change_approval_shows_the_server_rows_and_posts_approve() {
    let (mut w, _stream, id) = stage_waiting(|_| {
        Some(reply(
            202,
            json!({ "data": { "id": "card-stage", "status": "APPROVED", "optionId": "approve", "jobId": "job-2" } }),
        ))
    });
    let v = answer_card(&mut w, &id, "approve");
    let row = v.rows.iter().find(|r| r.kind == "toolAction").unwrap();
    let card = row.tool_action.as_ref().unwrap();
    assert_eq!(
        card.rows.iter().map(|row| (row.label.as_str(), row.value.as_str())).collect::<Vec<_>>(),
        [("지원", "백엔드 엔지니어"), ("단계", "서류 심사 → 면접"), ("메모", "면접 일정 조율"),]
    );
    assert_eq!(card.answered, "approved");
    thread(&mut w, "b1", 2.0);
    assert_eq!(approvals(&w), 1);
}

#[test]
fn a_stage_change_409_is_resolved_without_an_error_row() {
    let (mut w, _stream, id) = stage_waiting(|_| Some(reply(409, json!({ "error": { "code": "APPROVAL_ALREADY_RESOLVED", "message": "no" } }))));
    answer_card(&mut w, &id, "approve");
    let posted = thread(&mut w, "b1", 2.0);
    let v = answered(&w, posted);
    let row = v.rows.iter().find(|r| r.kind == "toolAction").unwrap();
    assert_eq!(row.tool_action.as_ref().unwrap().answered, "resolved");
    assert!(!v.rows.iter().any(|r| r.kind == "notice"));
    assert_eq!(approvals(&w), 1);
}

#[test]
fn a_stage_change_reject_409_is_resolved_without_an_error_row() {
    let (mut w, _stream, id) = stage_waiting(|_| Some(reply(409, json!({ "error": { "code": "APPROVAL_ALREADY_RESOLVED", "message": "no" } }))));
    answer_card(&mut w, &id, "reject");
    let posted = thread(&mut w, "b1", 2.0);
    let v = answered(&w, posted);
    let row = v.rows.iter().find(|r| r.kind == "toolAction").unwrap();
    assert_eq!(row.tool_action.as_ref().unwrap().answered, "resolved");
    assert!(!v.rows.iter().any(|r| r.kind == "notice"));
    assert_eq!(approvals(&w), 1);
}

#[test]
fn a_tool_action_reject_reads_the_status_from_the_202_and_follows_the_resumed_run() {
    let (mut w, _stream, id) = tool_waiting(|_| {
        Some(reply(
            202,
            json!({ "data": { "id": "card-1", "status": "REJECTED", "optionId": "reject", "jobId": "job-2" } }),
        ))
    });
    let closed = answer_card(&mut w, &id, "reject");
    let row = closed.rows.iter().find(|r| r.kind == "toolAction").unwrap();
    assert_eq!(row.tool_action.as_ref().unwrap().answered, "rejected");
    let posted = thread(&mut w, "b1", 2.0);
    assert_eq!(streams(&w).last().unwrap().path, "/bots/b1/stream?after=2");
    let v = push(&mut w, posted, token("다시 시작해요", 3.0));
    let row = v.rows.iter().find(|r| r.kind == "toolAction").unwrap();
    assert_eq!(row.tool_action.as_ref().unwrap().answered, "rejected");
}

#[test]
fn a_tool_action_reject_without_a_job_ends_the_run_and_shows_rejected() {
    let (mut w, _stream, id) = tool_waiting(|_| Some(reply(200, json!({ "data": { "id": "card-1", "status": "REJECTED", "optionId": "reject" } }))));
    answer_card(&mut w, &id, "reject");
    let posted = thread(&mut w, "b1", 2.0);
    let v = answered(&w, posted);
    assert!(!v.running);
    let row = v.rows.iter().find(|r| r.kind == "toolAction").unwrap();
    assert_eq!(row.tool_action.as_ref().unwrap().answered, "rejected");
}

#[test]
fn a_renewal_that_fails_before_the_resend_still_sends_it_once_more_with_the_stored_token_and_its_key() {
    let (mut w, open, fail) = refused_once(|_| empty());
    *open.borrow_mut() = true;
    *fail.borrow_mut() = true;
    thread(&mut w, "b1", 2.0);
    let calls = streams(&w);
    assert_eq!(calls.len(), 2);
    assert_eq!(header(calls[1], "Authorization").as_deref(), Some("Bearer old"));
    assert_eq!(header(calls[1], "Idempotency-Key"), header(calls[0], "Idempotency-Key"));
}

#[test]
fn a_token_renewal_that_fails_still_sends_with_the_stored_token_never_a_run_stuck_thinking() {
    let mut w = gated(Rc::new(RefCell::new(true)), Rc::new(RefCell::new(true)), |_| empty());
    thread(&mut w, "b1", 0.0);
    w.now = NOW + 600_000.0;
    send(&mut w, "b1", "해 줘");
    let id = thread(&mut w, "b1", 1.0);
    assert!(w.streaming(id));
    assert_eq!(header(streams(&w)[0], "Authorization").as_deref(), Some("Bearer old"));
    let v = push(&mut w, id, status(401));
    assert_eq!((v.link.as_str(), v.running), ("resend", true));
}

#[test]
fn a_renewal_refused_by_the_server_signs_out_so_the_send_posts_nothing_into_the_next_session() {
    let session = json!({ "accessToken": "old", "refreshToken": "r1", "accessExpiresAt": NOW + 600_000.0 }).to_string();
    let mut w = World::new(&[("session", session)], |r| {
        Some(if r.url.ends_with("/auth/refresh") {
            reply(401, json!({ "error": { "code": "UNAUTHORIZED", "message": "no" } }))
        } else {
            empty()
        })
    });
    thread(&mut w, "b1", 0.0);
    w.now = NOW + 600_000.0;
    send(&mut w, "b1", "해 줘");
    thread(&mut w, "b1", 1.0);
    assert!(streams(&w).is_empty());
    assert_eq!(w.paths().last().unwrap(), "POST /auth/refresh");
}

#[test]
fn a_renewal_that_fails_while_resuming_reattaches_with_the_stored_token_and_a_failed_reread_ends_with_an_error() {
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
    let again = thread(&mut w, "b1", 2.0);
    let calls = streams(&w);
    assert_eq!((calls.len(), calls[1].path.as_str()), (2, "/bots/b1/stream?after=1"));
    assert_eq!(header(calls[1], "Authorization").as_deref(), Some("Bearer old"));
    assert_eq!(push(&mut w, again, status(204)).link, "reload");
    *down.borrow_mut() = true;
    let reread = thread(&mut w, "b1", 3.0);
    let v = answered(&w, reread);
    assert_eq!((v.link.as_str(), v.running, v.rows.last().unwrap().kind.as_str()), ("closed", false, "notice"));
}

#[test]
fn a_stream_of_the_account_that_signed_out_never_writes_into_the_next_accounts_chat_with_the_same_bot() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "이전 계정");
    let old = thread(&mut w, "b1", 1.0);
    w.app.auth.sessions.clear(&mut w.store).unwrap();
    let session = json!({ "accessToken": "next", "refreshToken": "r2", "accessExpiresAt": NOW + 600_000.0 }).to_string();
    w.store.set("session", &session).unwrap();
    let opened = thread(&mut w, "b1", 0.0);
    assert!(answered(&w, opened).rows.is_empty());
    send(&mut w, "b1", "다음 계정");
    let new = thread(&mut w, "b1", 1.0);
    push(&mut w, old, token("이전 계정의 답", 1.0));
    let next: shapes::ChatView = ask(&mut w, "chatFlush", &[s("b1")]);
    assert_eq!(texts(&next), ["user:다음 계정"]);
    assert_eq!(
        texts(&push(&mut w, new, token("다음 계정의 답", 1.0))),
        ["user:다음 계정", "bot:다음 계정의 답"]
    );
}

#[test]
fn a_send_waiting_on_a_token_refresh_still_posts_when_the_previous_stream_ends() {
    let (open, fail) = (Rc::new(RefCell::new(false)), Rc::new(RefCell::new(false)));
    let mut w = gated(open.clone(), fail, |_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "첫 번째");
    let old = thread(&mut w, "b1", 1.0);
    push(&mut w, old, done_frame(1.0));
    w.now += 600_000.0;
    send(&mut w, "b1", "두 번째");
    thread(&mut w, "b1", 2.0);
    assert_eq!(w.paths().last().map(String::as_str), Some("POST /auth/refresh"));
    push(&mut w, old, status(204));
    *open.borrow_mut() = true;
    w.settle();
    let posts: Vec<_> = streams(&w).into_iter().filter(|c| c.path == "/bots/b1/messages/stream").collect();
    assert_eq!(posts.len(), 2);
    assert_eq!(posts[1].body, json!({ "text": "두 번째" }));
    assert_eq!(header(posts[1], "Idempotency-Key").as_deref(), Some("key-2"));
}

#[test]
fn a_send_replayed_before_the_transcript_loads_posts_after_it() {
    let mut w = world(|_| empty());
    send(&mut w, "b1", "안녕");
    thread(&mut w, "b1", 1.0);
    let posts: Vec<_> = streams(&w).into_iter().filter(|c| c.path == "/bots/b1/messages/stream").collect();
    assert_eq!(posts.len(), 1);
    assert_eq!(posts[0].body, json!({ "text": "안녕" }));
}

#[test]
fn a_failed_send_marks_its_bubble_and_retry_posts_the_same_body_once_with_the_same_key() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let id = thread(&mut w, "b1", 1.0);
    let failed = push(&mut w, id, cut());
    assert!(failed.rows.iter().any(|r| r.kind == "failed"));
    let key = header(streams(&w)[0], "Idempotency-Key").unwrap();
    let retried: shapes::ChatView = ask(&mut w, "chatResend", &[s("b1")]);
    assert!(retried.sending);
    thread(&mut w, "b1", 2.0);
    let calls = streams(&w);
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[1].body, json!({ "text": "안녕" }));
    assert_eq!(header(calls[1], "Idempotency-Key").as_deref(), Some(key.as_str()));
    thread(&mut w, "b1", 2.0);
    assert_eq!(streams(&w).len(), 2);
}

fn mock_api(request: &Request) -> Outcome {
    let path = request.url.replace(BASE, "");
    let path = path.trim_start_matches('/');
    let path = path.split('?').next().unwrap_or(path);
    Outcome::Response(crate::shared::infra::mock::response(&request.method, path, &[], None, NOW))
}

fn mock_post(bot: &str, text: &str) -> Request {
    let mut request = Request::get(&format!("{BASE}/bots/{bot}/messages/stream"));
    request.method = "POST".into();
    request.body = json!({ "text": text }).to_string().into_bytes();
    request
}

fn deliver_mock_send(w: &mut World, id: u64, bot: &str, text: &str) {
    for message in crate::shared::infra::mock::frames(&mock_post(bot, text), w.now) {
        w.deliver(id, Outcome::Message(message));
    }
    w.deliver(id, status(204));
    w.settle();
}

fn reopen_with_transcript(w: &mut World, bot: &str) -> shapes::ChatView {
    let before = w.paths().len();
    let id = thread(w, bot, 0.0);
    assert!(
        w.paths()[before..].iter().any(|path| path == &format!("GET /bots/{bot}/transcript?limit=30")),
        "reopening reads the transcript"
    );
    answered(w, id)
}

#[test]
fn a_generic_mock_bot_keeps_each_sent_message_and_its_reply() {
    let mut w = world(mock_api);
    thread(&mut w, "musinsa", 0.0);

    send(&mut w, "musinsa", "첫 번째");
    let first = thread(&mut w, "musinsa", 1.0);
    deliver_mock_send(&mut w, first, "musinsa", "첫 번째");
    let after_first = answered(&w, first);
    assert_eq!(after_first.link.as_str(), "closed");
    let rows = texts(&after_first);
    assert_eq!(
        &rows[rows.len() - 2..],
        [
            "user:첫 번째",
            "bot:자기소개서 초안을 다듬었어요. 성과를 숫자로 바꾼 문장 세 개를 봐 주세요. 마음에 드는 문장을 골라 주시면 이어서 고칠게요.",
        ]
    );
    let reload = thread(&mut w, "musinsa", 2.0);
    let after_first_reload = answered(&w, reload);
    assert_eq!(texts(&after_first_reload), rows);
    assert_eq!(texts(&reopen_with_transcript(&mut w, "musinsa")), rows);

    w.now += 1.0;
    send(&mut w, "musinsa", "두 번째");
    let second = thread(&mut w, "musinsa", 3.0);
    deliver_mock_send(&mut w, second, "musinsa", "두 번째");
    let after_second = answered(&w, second);
    assert_eq!(after_second.link.as_str(), "closed");
    let rows = texts(&after_second);
    assert_eq!(
        &rows[rows.len() - 4..],
        [
            "user:첫 번째",
            "bot:자기소개서 초안을 다듬었어요. 성과를 숫자로 바꾼 문장 세 개를 봐 주세요. 마음에 드는 문장을 골라 주시면 이어서 고칠게요.",
            "user:두 번째",
            "bot:자기소개서 초안을 다듬었어요. 성과를 숫자로 바꾼 문장 세 개를 봐 주세요. 마음에 드는 문장을 골라 주시면 이어서 고칠게요.",
        ]
    );
    let reload = thread(&mut w, "musinsa", 4.0);
    let after_second_reload = answered(&w, reload);
    assert_eq!(texts(&after_second_reload), rows);
    assert_eq!(texts(&reopen_with_transcript(&mut w, "musinsa")), rows);
}

#[test]
fn an_old_turn_with_the_same_text_does_not_accept_a_failed_send_and_try_again_posts_it() {
    let transcript = Rc::new(RefCell::new(vec![turn("t1", "네", "이전 답", 1.0)]));
    let seen = transcript.clone();
    let mut w = world(move |r| {
        if r.url.contains("/transcript") {
            return page(seen.borrow().clone(), None, Json::Null);
        }
        empty()
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "네");
    let id = thread(&mut w, "b1", 1.0);
    let failed = push(&mut w, id, cut());
    assert!(failed.rows.iter().any(|r| r.kind == "failed" && r.text == "네"));

    let reread = thread(&mut w, "b1", 0.0);
    let v = answered(&w, reread);
    assert!(
        v.rows.iter().any(|r| r.kind == "failed" && r.text == "네"),
        "the old turn must not accept the failed send: {:?}",
        texts(&v)
    );

    let before = streams(&w).len();
    let retried: shapes::ChatView = ask(&mut w, "chatResend", &[s("b1")]);
    assert!(retried.rows.iter().any(|r| r.kind == "sending" && r.text == "네"));
    thread(&mut w, "b1", 2.0);
    let calls = streams(&w);
    assert_eq!(calls.len(), before + 1, "Try again posts the message");
    assert_eq!(calls.last().unwrap().body, json!({ "text": "네" }));
}

#[test]
fn two_equal_unsent_messages_and_one_new_turn_accept_one_and_leave_the_other_failed() {
    let transcript = Rc::new(RefCell::new(Vec::<Json>::new()));
    let seen = transcript.clone();
    let mut w = world(move |r| {
        if r.url.contains("/transcript") {
            return page(seen.borrow().clone(), None, Json::Null);
        }
        empty()
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "네");
    let first = thread(&mut w, "b1", 1.0);
    assert!(push(&mut w, first, cut()).rows.iter().any(|r| r.kind == "failed"));
    send(&mut w, "b1", "네");
    let second = thread(&mut w, "b1", 2.0);
    assert_eq!(push(&mut w, second, cut()).rows.iter().filter(|r| r.kind == "failed").count(), 2);

    *transcript.borrow_mut() = vec![turn("t1", "네", "답", 1.0)];
    let reread = thread(&mut w, "b1", 0.0);
    let v = answered(&w, reread);
    assert_eq!(
        v.rows.iter().filter(|r| r.kind == "failed" && r.text == "네").count(),
        1,
        "one local message stays failed: {:?}",
        texts(&v)
    );
    assert_eq!(
        v.rows.iter().filter(|r| r.kind == "user" && r.text == "네").count(),
        1,
        "one turn accepts one local message: {:?}",
        texts(&v)
    );
    assert_eq!(w.app.chat().sessions.of("b1").failed_sends.len(), 1);
}

#[test]
fn a_429_does_not_accept_the_send_from_an_old_turn_with_the_same_text() {
    let mut w = world(|r| {
        if r.url.contains("/transcript") {
            return page(vec![turn("t1", "네", "이전 답", 1.0)], None, Json::Null);
        }
        empty()
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "네");
    let id = thread(&mut w, "b1", 1.0);
    let v = push(&mut w, id, refusal("RATE_LIMITED", json!({}), 429));
    assert!(
        v.rows.iter().any(|r| r.kind == "failed" && r.text == "네"),
        "the old turn must not accept the 429 send: {:?}",
        texts(&v)
    );
}

#[test]
fn a_masked_user_message_event_leaves_one_bubble_with_the_masked_text() {
    let transcript = Rc::new(RefCell::new(Vec::<Json>::new()));
    let seen = transcript.clone();
    let mut w = world(move |r| {
        if r.url.contains("/transcript") {
            return page(seen.borrow().clone(), None, Json::Null);
        }
        empty()
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "900101-1234567");
    let id = thread(&mut w, "b1", 1.0);
    let v = push(
        &mut w,
        id,
        raw(json!({ "type": "user_message", "id": "server-1", "text": "900101-1******", "masked": true })),
    );
    assert_eq!(texts(&v), ["user:900101-1******"]);

    *transcript.borrow_mut() = vec![turn("t1", "900101-1******", "확인했어요", 1.0)];
    let reread = thread(&mut w, "b1", 0.0);
    let v = answered(&w, reread);
    assert_eq!(texts(&v), ["user:900101-1******", "bot:확인했어요"]);
}

#[test]
fn a_transcript_turn_with_masked_text_accepts_the_failed_send_and_leaves_one_bubble() {
    let transcript = Rc::new(RefCell::new(Vec::<Json>::new()));
    let seen = transcript.clone();
    let mut w = world(move |r| {
        if r.url.contains("/transcript") {
            return page(seen.borrow().clone(), None, Json::Null);
        }
        empty()
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "900101-1234567");
    let id = thread(&mut w, "b1", 1.0);
    assert!(push(&mut w, id, cut()).rows.iter().any(|r| r.kind == "failed"));

    *transcript.borrow_mut() = vec![turn("t1", "900101-1******", "확인했어요", 1.0)];
    let reread = thread(&mut w, "b1", 0.0);
    let v = answered(&w, reread);
    assert_eq!(texts(&v), ["user:900101-1******", "bot:확인했어요"]);
    assert!(!v.rows.iter().any(|r| r.kind == "failed"));
}

#[test]
fn a_message_sent_before_the_history_is_read_is_posted_even_when_an_old_turn_has_the_same_text() {
    let mut w = world(|r| {
        if r.url.contains("/transcript") {
            return page(vec![turn("t1", "네", "이전 답", 1.0)], None, Json::Null);
        }
        empty()
    });
    send(&mut w, "b1", "네");
    let _ = thread(&mut w, "b1", 0.0);
    thread(&mut w, "b1", 1.0);
    assert!(
        streams(&w).iter().any(|call| call.path.ends_with("/messages/stream")),
        "the message is posted: {:?}",
        w.paths()
    );
}

#[test]
fn a_message_that_failed_before_posting_stays_failed_with_an_old_turn_of_the_same_text_and_try_again_posts() {
    let transcript = Rc::new(RefCell::new(vec![turn("t1", "네", "이전 답", 1.0)]));
    let seen = transcript.clone();
    let open = Rc::new(RefCell::new(false));
    let mut w = gated(open.clone(), Rc::new(RefCell::new(false)), move |r| {
        if r.url.contains("/transcript") {
            return page(seen.borrow().clone(), None, Json::Null);
        }
        empty()
    });
    thread(&mut w, "b1", 0.0);
    w.now = NOW + 600_000.0;
    send(&mut w, "b1", "네");
    let id = thread(&mut w, "b1", 1.0);
    w.abandon(id);
    w.now += 15_000.0;
    let failed: shapes::ChatView = ask(&mut w, "chatReconnectTick", &[s("b1")]);
    assert!(failed.rows.iter().any(|r| r.kind == "failed" && r.text == "네"));

    *open.borrow_mut() = true;
    let retried: shapes::ChatView = ask(&mut w, "chatResend", &[s("b1")]);
    assert!(retried.rows.iter().any(|r| r.kind == "sending" && r.text == "네"));
    thread(&mut w, "b1", 2.0);
    assert!(
        streams(&w).iter().any(|call| call.path.ends_with("/messages/stream")),
        "Try again posts the message: {:?}",
        w.paths()
    );
}

#[test]
fn two_retries_of_the_same_failed_message_post_it_once() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "네");
    let id = thread(&mut w, "b1", 1.0);
    let failed = push(&mut w, id, cut());
    assert!(failed.rows.iter().any(|r| r.kind == "failed" && r.text == "네"));

    let Start::Flow(first) = start(&mut w.app, &mut w.store, "chatResend", &[s("b1"), s("local-1")]).unwrap().unwrap() else {
        panic!("chatResend is a flow")
    };
    let _first = w.spawn_boxed(first);
    let Start::Flow(second) = start(&mut w.app, &mut w.store, "chatResend", &[s("b1"), s("local-1")]).unwrap().unwrap() else {
        panic!("chatResend is a flow")
    };
    let _second = w.spawn_boxed(second);
    w.settle();

    let before = streams(&w).len();
    thread(&mut w, "b1", 2.0);
    let calls = streams(&w);
    assert_eq!(calls.len(), before + 1, "two retries post the message once");
    assert_eq!(calls.last().unwrap().body, json!({ "text": "네" }));
    assert!(w.app.chat().sessions.of("b1").failed_sends.is_empty());
}

#[test]
fn a_replaced_streams_failed_message_keeps_the_turns_it_knew() {
    let transcript = Rc::new(RefCell::new(Vec::<Json>::new()));
    let seen = transcript.clone();
    let mut w = world(move |r| {
        if r.url.contains("/transcript") {
            return page(seen.borrow().clone(), None, Json::Null);
        }
        empty()
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "네");
    let first = thread(&mut w, "b1", 1.0);
    push(
        &mut w,
        first,
        raw(json!({ "type": "user_message", "id": "server-1", "text": "네", "masked": false })),
    );
    push(&mut w, first, frame(json!({ "type": "token", "text": "첫 답" }), 1.0, "t1"));
    push(&mut w, first, frame(json!({ "type": "done", "operation": null }), 2.0, "t1"));
    push(&mut w, first, status(204));

    *transcript.borrow_mut() = vec![turn("t1", "네", "첫 답", 1.0)];
    send(&mut w, "b1", "네");
    let second = thread(&mut w, "b1", 2.0);
    w.app.chat().sessions.of("b1").send_seq += 1;
    let failed = push(&mut w, second, status(500));
    assert!(failed.rows.iter().any(|r| r.kind == "failed" && r.text == "네"));
    let known = w.app.chat().sessions.of("b1").failed_sends.last().unwrap().body.known_turns.clone().unwrap();
    assert!(known.contains("t1"), "the failed body keeps the turns known at send time");

    let before = streams(&w).len();
    let retried: shapes::ChatView = ask(&mut w, "chatResend", &[s("b1")]);
    assert!(retried.rows.iter().any(|r| r.kind == "sending" && r.text == "네"));
    thread(&mut w, "b1", 3.0);
    assert_eq!(streams(&w).len(), before + 1, "the retry posts the second message");
}

#[test]
fn a_failed_upload_keeps_the_turns_known_when_the_message_was_sent() {
    let transcript = Rc::new(RefCell::new(Vec::<Json>::new()));
    let seen = transcript.clone();
    let uploads = Rc::new(RefCell::new(0));
    let attempts = uploads.clone();
    let mut w = world(move |r| {
        if r.url.contains("/sources") {
            *attempts.borrow_mut() += 1;
            if *attempts.borrow() == 1 {
                return reply(500, json!({ "error": { "code": "INTERNAL", "message": "down" } }));
            }
            return reply(201, json!({ "data": { "id": "s9" } }));
        }
        if r.url.contains("/transcript") {
            return page(seen.borrow().clone(), None, Json::Null);
        }
        empty()
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "네");
    let first = thread(&mut w, "b1", 1.0);
    push(
        &mut w,
        first,
        raw(json!({ "type": "user_message", "id": "server-1", "text": "네", "masked": false })),
    );
    push(&mut w, first, frame(json!({ "type": "token", "text": "첫 답" }), 1.0, "t1"));
    push(&mut w, first, frame(json!({ "type": "done", "operation": null }), 2.0, "t1"));
    push(&mut w, first, status(204));

    *transcript.borrow_mut() = vec![turn("t1", "네", "첫 답", 1.0)];
    stage_file(&mut w, "b1");
    send(&mut w, "b1", "네");
    let _upload = thread(&mut w, "b1", 2.0);
    let failed = w.app.chat().sessions.of("b1").failed_sends.last().cloned().expect("the upload failed");
    assert!(failed.body.known_turns.is_none(), "an upload that never posted has no known set");

    let before = streams(&w).len();
    let retried: shapes::ChatView = ask(&mut w, "chatResend", &[s("b1")]);
    assert!(retried.rows.iter().any(|r| r.kind == "sending" && r.text == "네"));
    thread(&mut w, "b1", 3.0);
    let calls = streams(&w);
    assert_eq!(calls.len(), before + 1, "the retry uploads and posts the message");
    assert_eq!(
        calls.last().unwrap().body,
        json!({ "text": "네", "attachments": [{ "kind": "file", "id": "s9" }] })
    );
}

#[test]
fn an_unreadable_upload_gives_the_text_back_and_leaves_no_failed_row() {
    let mut w = world(|r| {
        if r.url.contains("/sources") {
            return reply(
                422,
                json!({ "error": { "code": "UNREADABLE_SOURCE", "message": "no text", "details": { "field": "file", "textQuality": "UNREADABLE" } } }),
            );
        }
        empty()
    });
    thread(&mut w, "b1", 0.0);
    stage_file(&mut w, "b1");
    send(&mut w, "b1", "봐 줘");
    let id = thread(&mut w, "b1", 1.0);
    let v = answered(&w, id);
    assert!(w.app.chat().sessions.of("b1").failed_sends.is_empty());
    assert!(!v.rows.iter().any(|r| r.id == "local-1"));
    assert_eq!(v.returned, "봐 줘");
    assert!(v.rows.iter().any(|r| r.kind == "notice" && r.text.contains("글자를 읽을 수 없는 파일")));
}

#[test]
fn a_reason_for_an_unreadable_upload_shows_the_servers_sentence_on_the_line() {
    let mut w = world(|r| {
        if r.url.contains("/sources") {
            return reply(
                422,
                json!({ "error": { "code": "UNREADABLE_SOURCE", "message": "잠긴 파일이에요.", "details": { "reason": "LOCKED_OR_DAMAGED" } } }),
            );
        }
        empty()
    });
    thread(&mut w, "b1", 0.0);
    stage_file(&mut w, "b1");
    send(&mut w, "b1", "봐 줘");
    let id = thread(&mut w, "b1", 1.0);
    let v = answered(&w, id);
    assert!(v.rows.iter().any(|r| r.kind == "notice" && r.text == "잠긴 파일이에요."));
}

#[test]
fn a_sent_bubble_and_its_stream_body_show_the_number_hidden_from_the_start() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    let v = send(&mut w, "b1", "번호 500101-1234567");
    assert!(v.rows.iter().any(|r| r.kind == "sending" && r.text == "번호 500101-1******"));
    thread(&mut w, "b1", 1.0);
    assert!(streams(&w).iter().any(|c| c.body["text"] == "번호 500101-1******"));
    assert!(!w.calls.iter().any(|c| c.body.to_string().contains("1234567")));
}

#[test]
fn a_cancelled_send_keeps_its_known_turns_and_posts_when_the_chat_opens_again() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "네");
    let first = thread(&mut w, "b1", 1.0);
    push(
        &mut w,
        first,
        raw(json!({ "type": "user_message", "id": "server-1", "text": "네", "masked": false })),
    );
    push(&mut w, first, frame(json!({ "type": "token", "text": "첫 답" }), 1.0, "t1"));
    push(&mut w, first, frame(json!({ "type": "done", "operation": null }), 2.0, "t1"));
    push(&mut w, first, status(204));

    send(&mut w, "b1", "네");
    let second = thread(&mut w, "b1", 2.0);
    w.abandon(second);
    let session = w.app.chat().sessions.of("b1");
    assert!(session.send_interrupted);
    let known = session.sending.as_ref().unwrap().known_turns.clone().unwrap();
    assert!(known.contains("t1"));

    let before = streams(&w).len();
    thread(&mut w, "b1", 3.0);
    let calls = streams(&w);
    assert_eq!(calls.len(), before + 1, "the reopened chat posts the interrupted message");
    assert_eq!(calls.last().unwrap().body, json!({ "text": "네" }));
}

#[test]
fn a_retry_cancelled_while_it_reads_keeps_the_failed_row() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "네");
    let id = thread(&mut w, "b1", 1.0);
    let failed = push(&mut w, id, cut());
    assert!(failed.rows.iter().any(|r| r.kind == "failed" && r.text == "네"));

    let Start::Flow(flow) = start(&mut w.app, &mut w.store, "chatResend", &[s("b1"), s("local-1")]).unwrap().unwrap() else {
        panic!("chatResend is a flow")
    };
    let retry = w.spawn_boxed(flow);
    w.abandon(retry);

    let session = w.app.chat().sessions.of("b1");
    assert_eq!(session.failed_sends.len(), 1, "the cancelled retry leaves the failed row");
    let view = session.view("ko", w.now, "");
    assert!(view.rows.iter().any(|r| r.kind == "failed" && r.text == "네"));
}

#[test]
fn a_retry_flow_that_goes_stale_does_not_put_the_message_into_a_cleared_chat() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "네");
    let id = thread(&mut w, "b1", 1.0);
    let failed = push(&mut w, id, cut());
    assert!(failed.rows.iter().any(|r| r.kind == "failed" && r.text == "네"));

    let Start::Flow(flow) = start(&mut w.app, &mut w.store, "chatResend", &[s("b1"), s("local-1")]).unwrap().unwrap() else {
        panic!("chatResend is a flow")
    };
    let retry = w.spawn_boxed(flow);
    w.app.chat().sessions.cleared("b1");
    w.deliver(retry, status(200));
    w.settle();

    let session = w.app.chat().sessions.of("b1");
    assert!(session.failed_sends.is_empty(), "the cleared chat stays empty");
    assert!(!session.view("ko", w.now, "").rows.iter().any(|r| r.text == "네"));
}

#[test]
fn a_failed_message_without_known_turns_is_posted_again_not_dropped() {
    let transcript = Rc::new(RefCell::new(vec![turn("t1", "네", "첫 답", 1.0)]));
    let seen = transcript.clone();
    let mut w = world(move |r| {
        if r.url.contains("/transcript") {
            return page(seen.borrow().clone(), None, Json::Null);
        }
        empty()
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "네");
    let id = thread(&mut w, "b1", 1.0);
    let failed = push(&mut w, id, cut());
    assert!(failed.rows.iter().any(|r| r.kind == "failed" && r.text == "네"));
    w.app.chat().sessions.of("b1").failed_sends[0].body.known_turns = None;

    let before = streams(&w).len();
    let retried: shapes::ChatView = ask(&mut w, "chatResend", &[s("b1")]);
    assert!(retried.rows.iter().any(|r| r.kind == "sending" && r.text == "네"));
    thread(&mut w, "b1", 2.0);
    assert_eq!(streams(&w).len(), before + 1, "an unknown set never means the old turn is the message");
}

#[test]
fn a_retry_does_not_take_an_earlier_turn_with_the_same_text_answered_in_this_visit() {
    let transcript = Rc::new(RefCell::new(Vec::<Json>::new()));
    let seen = transcript.clone();
    let mut w = world(move |r| {
        if r.url.contains("/transcript") {
            return page(seen.borrow().clone(), None, Json::Null);
        }
        empty()
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "네");
    let first = thread(&mut w, "b1", 1.0);
    push(
        &mut w,
        first,
        raw(json!({ "type": "user_message", "id": "server-1", "text": "네", "masked": false })),
    );
    push(&mut w, first, frame(json!({ "type": "token", "text": "첫 답" }), 1.0, "t1"));
    push(&mut w, first, frame(json!({ "type": "done", "operation": null }), 2.0, "t1"));
    let answered_first = push(&mut w, first, status(204));
    assert!(answered_first.rows.iter().any(|r| r.kind == "user" && r.text == "네"));

    *transcript.borrow_mut() = vec![turn("t1", "네", "첫 답", 1.0)];
    send(&mut w, "b1", "네");
    let second = thread(&mut w, "b1", 2.0);
    let failed = push(&mut w, second, cut());
    assert!(failed.rows.iter().any(|r| r.kind == "failed" && r.text == "네"));
    let key = header(streams(&w)[1], "Idempotency-Key").unwrap();
    let before = streams(&w).len();

    let retried: shapes::ChatView = ask(&mut w, "chatResend", &[s("b1")]);
    assert!(
        retried.rows.iter().any(|r| r.kind == "sending" && r.text == "네"),
        "the retry must post the second message, not accept the first turn: {:?}",
        texts(&retried)
    );
    thread(&mut w, "b1", 3.0);
    let calls = streams(&w);
    assert_eq!(calls.len(), before + 1, "exactly one new POST");
    assert_eq!(calls.last().unwrap().body, json!({ "text": "네" }));
    assert_eq!(header(calls.last().unwrap(), "Idempotency-Key").as_deref(), Some(key.as_str()));
}

#[test]
fn a_retry_after_an_offline_reopen_does_not_take_the_first_turn_of_the_same_text() {
    let transcript = Rc::new(RefCell::new(Vec::<Json>::new()));
    let online = Rc::new(RefCell::new(true));
    let seen = transcript.clone();
    let connected = online.clone();
    let mut w = world(move |r| {
        if r.url.contains("/transcript") {
            if !*connected.borrow() {
                return crate::shared::testing::offline("offline");
            }
            return page(seen.borrow().clone(), None, Json::Null);
        }
        empty()
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "네");
    let first = thread(&mut w, "b1", 1.0);
    push(
        &mut w,
        first,
        raw(json!({ "type": "user_message", "id": "server-1", "text": "네", "masked": false })),
    );
    push(&mut w, first, frame(json!({ "type": "token", "text": "첫 답" }), 1.0, "t1"));
    push(&mut w, first, frame(json!({ "type": "done", "operation": null }), 2.0, "t1"));
    push(&mut w, first, status(204));

    *transcript.borrow_mut() = vec![turn("t1", "네", "첫 답", 1.0)];
    send(&mut w, "b1", "네");
    let second = thread(&mut w, "b1", 2.0);
    let failed = push(&mut w, second, cut());
    assert!(failed.rows.iter().any(|r| r.kind == "failed" && r.text == "네"));
    let key = header(streams(&w)[1], "Idempotency-Key").unwrap();

    *online.borrow_mut() = false;
    let _offline = thread(&mut w, "b1", 0.0);
    assert_eq!(
        w.app.chat().sessions.of("b1").failed_sends.len(),
        1,
        "the failed message survives an offline reopen"
    );

    *online.borrow_mut() = true;
    let reopened = thread(&mut w, "b1", 0.0);
    let v = answered(&w, reopened);
    assert!(
        v.rows.iter().any(|r| r.kind == "failed" && r.text == "네"),
        "the first turn must not accept the failed message: {:?}",
        texts(&v)
    );

    let before = streams(&w).len();
    let retried: shapes::ChatView = ask(&mut w, "chatResend", &[s("b1")]);
    assert!(retried.rows.iter().any(|r| r.kind == "sending" && r.text == "네"));
    thread(&mut w, "b1", 3.0);
    let calls = streams(&w);
    assert_eq!(calls.len(), before + 1, "exactly one new POST");
    assert_eq!(calls.last().unwrap().body, json!({ "text": "네" }));
    assert_eq!(header(calls.last().unwrap(), "Idempotency-Key").as_deref(), Some(key.as_str()));
}

#[test]
fn a_retry_accepts_the_second_turn_when_the_transcript_already_holds_it() {
    let transcript = Rc::new(RefCell::new(Vec::<Json>::new()));
    let seen = transcript.clone();
    let mut w = world(move |r| {
        if r.url.contains("/transcript") {
            return page(seen.borrow().clone(), None, Json::Null);
        }
        empty()
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "네");
    let first = thread(&mut w, "b1", 1.0);
    push(
        &mut w,
        first,
        raw(json!({ "type": "user_message", "id": "server-1", "text": "네", "masked": false })),
    );
    push(&mut w, first, frame(json!({ "type": "token", "text": "첫 답" }), 1.0, "t1"));
    push(&mut w, first, frame(json!({ "type": "done", "operation": null }), 2.0, "t1"));
    push(&mut w, first, status(204));

    *transcript.borrow_mut() = vec![turn("t1", "네", "첫 답", 1.0)];
    send(&mut w, "b1", "네");
    let second = thread(&mut w, "b1", 2.0);
    let failed = push(&mut w, second, cut());
    assert!(failed.rows.iter().any(|r| r.kind == "failed" && r.text == "네"));

    *transcript.borrow_mut() = vec![turn("t1", "네", "첫 답", 1.0), turn("t2", "네", "둘째 답", 2.0)];
    let before = streams(&w).len();
    let retried: shapes::ChatView = ask(&mut w, "chatResend", &[s("b1")]);
    assert_eq!(streams(&w).len(), before, "no second POST when the server has it");
    assert!(
        !retried.rows.iter().any(|r| r.kind == "failed" && r.text == "네"),
        "the stored second turn accepts the row: {:?}",
        texts(&retried)
    );
    assert!(
        w.app.chat().sessions.of("b1").claimed_turns.contains("t2"),
        "the second turn, not the first, is the one claimed"
    );
}

fn unread_turn() -> Json {
    json!({
        "id": "t1", "status": "DONE", "createdAt": AT,
        "user": { "messageId": "m1", "text": "봐 줘", "attachments": [
            { "kind": "file", "id": "s9", "title": "이력서.pdf", "unreadReason": "CONSENT_REQUIRED" }
        ] },
        "answer": null,
        "events": [{ "type": "token", "text": "읽을 수 없어요", "seq": 1, "at": AT }],
        "assistant": { "messageId": "a1", "text": "읽을 수 없어요", "sources": [] }
    })
}

#[test]
fn a_turn_with_a_file_reads_the_transcript_once_after_it_ends() {
    let reads = Rc::new(RefCell::new(0));
    let seen = reads.clone();
    let mut w = world(move |r| {
        if r.url.contains("/sources") {
            reply(201, json!({ "data": { "id": "s9" } }))
        } else if r.url.contains("/transcript") {
            *seen.borrow_mut() += 1;
            if *seen.borrow() == 1 {
                page(vec![], None, Json::Null)
            } else {
                page(vec![unread_turn()], None, Json::Null)
            }
        } else {
            empty()
        }
    });
    thread(&mut w, "b1", 0.0);
    stage_file(&mut w, "b1");
    send(&mut w, "b1", "봐 줘");
    let id = thread(&mut w, "b1", 1.0);
    assert_eq!(streams(&w).len(), 1);
    push(&mut w, id, frame(json!({ "type": "token", "text": "읽을 수 없어요" }), 1.0, "j1"));
    push(&mut w, id, frame(json!({ "type": "done", "operation": null }), 2.0, "j1"));
    let v = push(&mut w, id, status(204));
    assert_eq!(*reads.borrow(), 2, "one read after the file turn");
    let row = v.rows.iter().find(|r| r.kind == "user").expect("the user's row");
    assert_eq!(row.files.len(), 1);
    assert_eq!(row.files[0].reason, "CONSENT_REQUIRED");
    assert!(row.files[0].notice);
}

#[test]
fn a_turn_without_a_file_does_not_read_the_transcript_again() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let id = thread(&mut w, "b1", 1.0);
    push(&mut w, id, frame(json!({ "type": "token", "text": "네" }), 1.0, "j1"));
    push(&mut w, id, frame(json!({ "type": "done", "operation": null }), 2.0, "j1"));
    push(&mut w, id, status(204));
    assert_eq!(w.paths().iter().filter(|p| p.contains("/transcript")).count(), 1, "only the first read");
}

#[test]
fn an_older_unread_turn_does_not_mark_a_newer_bubble_with_the_same_text() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    let s = w.app.chat().sessions.of("b1");
    for id in ["local-1", "local-2"] {
        s.state.items.push(crate::features::chat::ChatItem::User {
            id: id.into(),
            text: "같은 말".into(),
            chips: None,
            attachments: vec![],
        });
    }
    let page = crate::features::chat::api::transcript(&json!({
        "data": [
            { "id": "t2", "status": "DONE", "createdAt": AT, "user": { "messageId": "m2", "text": "같은 말", "attachments": [] }, "answer": null, "events": [], "assistant": null },
            { "id": "t1", "status": "DONE", "createdAt": AT, "user": { "messageId": "m1", "text": "같은 말", "attachments": [{ "kind": "file", "id": "f1", "title": "이력서.pdf", "unreadReason": "CONSENT_REQUIRED" }] }, "answer": null, "events": [], "assistant": null }
        ],
        "page": { "nextCursor": null, "hasMore": false },
        "live": null
    }))
    .expect("a transcript");
    s.apply_unread(&page.turns);
    let reason = |item: &crate::features::chat::ChatItem| match item {
        crate::features::chat::ChatItem::User { attachments, .. } => attachments.first().and_then(|a| a.unread_reason.clone()),
        _ => None,
    };
    assert_eq!(reason(&s.state.items[0]).as_deref(), Some("CONSENT_REQUIRED"), "the older bubble");
    assert_eq!(reason(&s.state.items[1]), None, "the newer bubble");
}

#[test]
fn a_resumed_file_turn_reads_the_transcript_once() {
    let reads = Rc::new(RefCell::new(0));
    let seen = reads.clone();
    let mut w = world(move |r| {
        if r.url.contains("/sources") {
            reply(201, json!({ "data": { "id": "s9" } }))
        } else if r.url.contains("/transcript") {
            *seen.borrow_mut() += 1;
            if *seen.borrow() == 1 {
                page(vec![], None, Json::Null)
            } else {
                page(vec![unread_turn()], None, Json::Null)
            }
        } else {
            empty()
        }
    });
    thread(&mut w, "b1", 0.0);
    stage_file(&mut w, "b1");
    send(&mut w, "b1", "봐 줘");
    let id = thread(&mut w, "b1", 1.0);
    assert_eq!(streams(&w).len(), 1);
    push(&mut w, id, frame(json!({ "type": "token", "text": "읽는 중" }), 1.0, "j1"));
    assert!(w.app.chat().sessions.of("b1").unread_file_turn);
    push(&mut w, id, cut());
    assert_eq!(*reads.borrow(), 1, "no read while the turn reconnects");
    assert!(w.app.chat().sessions.of("b1").unread_file_turn, "the read waits for the end");
    let id = thread(&mut w, "b1", 2.0);
    assert_eq!(streams(&w).len(), 2, "the stream resumes");
    push(&mut w, id, frame(json!({ "type": "done", "operation": null }), 2.0, "j1"));
    push(&mut w, id, status(204));
    assert_eq!(*reads.borrow(), 2, "one read when the resumed turn ends");
    assert!(!w.app.chat().sessions.of("b1").unread_file_turn);
}

#[test]
fn a_file_send_refused_before_acceptance_reads_nothing_more() {
    let mut w = world(|r| {
        if r.url.contains("/sources") {
            reply(201, json!({ "data": { "id": "s9" } }))
        } else {
            empty()
        }
    });
    thread(&mut w, "b1", 0.0);
    stage_file(&mut w, "b1");
    send(&mut w, "b1", "봐 줘");
    let id = thread(&mut w, "b1", 1.0);
    assert_eq!(streams(&w).len(), 1);
    push(
        &mut w,
        id,
        reply(403, json!({ "error": { "code": "CONSENT_REQUIRED", "message": "consent", "details": {} } })),
    );
    assert_eq!(w.paths().iter().filter(|p| p.contains("/transcript")).count(), 1, "only the first read");
    assert!(!w.app.chat().sessions.of("b1").unread_file_turn);
}

#[test]
fn a_follow_stream_404_reloads_the_finished_answer_once() {
    let reads = RefCell::new(0);
    let mut w = world(move |_| {
        *reads.borrow_mut() += 1;
        let saved = *reads.borrow() > 1;
        page(if saved { vec![turn("job-1", "계속", "끝났어요", 2.0)] } else { vec![] }, None, Json::Null)
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "계속");
    let id = thread(&mut w, "b1", 1.0);
    let _ = push(
        &mut w,
        id,
        raw(json!({ "type": "user_message", "id": "server-1", "text": "계속", "masked": false })),
    );
    push(&mut w, id, token("하는 중", 1.0));
    let v = push(&mut w, id, cut());
    assert_eq!(v.link, "resume");
    let follow = thread(&mut w, "b1", 2.0);
    let v = push(&mut w, follow, status(404));
    assert_eq!(v.link, "reload");
    let reread = thread(&mut w, "b1", 3.0);
    let v = answered(&w, reread);
    assert_eq!(texts(&v), ["user:계속", "bot:끝났어요"]);
    assert!(!v.running);
    assert_eq!(streams(&w).len(), 2);
}

#[test]
fn a_retry_after_five_minutes_loads_the_finished_chat_without_sending() {
    let mode = Rc::new(RefCell::new("empty"));
    let seen = mode.clone();
    let mut w = world(move |_| {
        if *seen.borrow() == "finished" {
            page(vec![turn("job-1", "계속", "끝났어요", 2.0)], None, Json::Null)
        } else {
            empty()
        }
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "계속");
    let id = thread(&mut w, "b1", 1.0);
    let _ = push(
        &mut w,
        id,
        raw(json!({ "type": "user_message", "id": "server-1", "text": "계속", "masked": false })),
    );
    push(&mut w, id, token("하는 중", 1.0));
    let session = w.app.chat().sessions.of("b1");
    session.dispatch(&crate::features::chat::ChatAction::Closed {
        reason: crate::features::chat::CloseReason::Ended,
        at: NOW,
    });
    session.dispatch(&crate::features::chat::ChatAction::Closed {
        reason: crate::features::chat::CloseReason::Ended,
        at: NOW + 300_000.0,
    });
    let v = session.view("ko", NOW + 300_000.0, "");
    assert!(v.rows.iter().any(|r| r.retry && r.error_code == "STREAM_LOST"));
    *mode.borrow_mut() = "finished";
    let before = streams(&w).len();
    let v: shapes::ChatView = ask(&mut w, "chatRetryAnswer", &[s("b1"), s("job-1")]);
    assert!(!v.rows.iter().any(|r| r.retry));
    assert_eq!(texts(&v), ["user:계속", "bot:끝났어요"]);
    assert_eq!(streams(&w).len(), before, "retry loads the chat and sends nothing");
}

#[test]
fn a_taken_message_without_a_numbered_frame_retries_the_chat_read_with_the_same_delays() {
    let mode = Rc::new(RefCell::new("online"));
    let seen = mode.clone();
    let mut w = world(move |r| {
        if r.url.contains("/transcript") && *seen.borrow() == "offline" {
            return reply(500, json!({ "error": { "code": "INTERNAL", "message": "down" } }));
        }
        empty()
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "계속");
    let id = thread(&mut w, "b1", 1.0);
    let _ = push(
        &mut w,
        id,
        raw(json!({ "type": "user_message", "id": "server-1", "text": "계속", "masked": false })),
    );
    let v = push(&mut w, id, cut());
    assert_eq!((v.link.as_str(), v.delay_ms), ("resume", 1_000.0));
    assert_eq!(texts(&v), ["user:계속"]);
    *mode.borrow_mut() = "offline";
    let retry = thread(&mut w, "b1", 2.0);
    let v = answered(&w, retry);
    assert_eq!((v.link.as_str(), v.delay_ms), ("resume", 2_000.0));
    assert_eq!(texts(&v), ["user:계속"]);
    let retry = thread(&mut w, "b1", 3.0);
    let v = answered(&w, retry);
    assert_eq!((v.link.as_str(), v.delay_ms), ("resume", 4_000.0));
    let retry = thread(&mut w, "b1", 4.0);
    let v = answered(&w, retry);
    assert_eq!((v.link.as_str(), v.delay_ms), ("resume", 8_000.0));
    assert_eq!(streams(&w).len(), 1, "a taken message is not sent again");
    w.now += 300_000.0;
    let retry = thread(&mut w, "b1", 5.0);
    let v = answered(&w, retry);
    assert_eq!(v.link, "closed");
    assert!(v.rows.iter().any(|r| r.retry && r.error_code == "STREAM_LOST"));
    assert!(v.rows.iter().any(|r| r.kind == "user" && r.text == "계속"));
    assert!(!v.rows.iter().any(|r| r.text.contains("down")), "no load error over the chat");
    assert_eq!(streams(&w).len(), 1);
}

#[test]
fn a_stream_gone_after_a_reload_uses_the_delays_instead_of_loading_again() {
    let mut w = world(|_| page(vec![turn("t1", "안녕", "", 1.0)], None, json!({ "turnId": "t1", "lastSeq": 2 })));
    let first = thread(&mut w, "b1", 0.0);
    assert_eq!(streams(&w).len(), 1);
    let v = push(&mut w, first, status(404));
    assert_eq!(v.link, "reload");
    let second = thread(&mut w, "b1", 1.0);
    assert_eq!(streams(&w).len(), 2);
    let v = push(&mut w, second, status(404));
    assert_eq!((v.link.as_str(), v.delay_ms), ("resume", 1_000.0));
    let third = thread(&mut w, "b1", 2.0);
    assert_eq!(streams(&w).len(), 3);
    let v = push(&mut w, third, status(204));
    assert_eq!((v.link.as_str(), v.delay_ms), ("resume", 2_000.0));
    assert_eq!(
        w.paths().iter().filter(|p| p.contains("/transcript")).count(),
        2,
        "the chat is loaded once, then only the stream is retried"
    );
    w.now += 300_000.0;
    let fourth = thread(&mut w, "b1", 3.0);
    let v = push(&mut w, fourth, status(404));
    assert_eq!(v.link, "closed");
    assert!(v.rows.iter().any(|r| r.retry && r.error_code == "STREAM_LOST"));
}

#[test]
fn a_scanned_file_uploads_multipart_and_shows_the_server_notice() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let route_seen = seen.clone();
    let mut w = world(move |r| {
        route_seen.borrow_mut().push(r.clone());
        if r.url.ends_with("/sources") {
            reply(
                201,
                json!({"data": {"id": "s1", "fileName": "scan.txt", "originalRemovedReason": "RESIDENT_NUMBER"}}),
            )
        } else {
            empty()
        }
    });
    w.now = 1_797_916_800_000.0;
    w.native = Box::new(|r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        let body = match call["op"].as_str().unwrap_or_default() {
            "pdfText" => json!({
                "ok": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true}],
            }),
            "readScan" => json!({
                "ok": true,
                "scan": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true, "scanned": true, "blank": false, "text": "회의록"}],
            }),
            "writeUpload" => json!({
                "ok": true,
                "path": "app:/tmp/picked/upload-chat.multipart",
                "contentType": "multipart/form-data; boundary=B",
            }),
            "deleteTemp" => json!({"ok": true}),
            other => panic!("unexpected native op {other}"),
        };
        Some(Outcome::Response(exact_runner::Response {
            status: 200,
            headers: vec![],
            body: body.to_string().into_bytes(),
        }))
    });
    let attached: shapes::Uploaded = ask(
        &mut w,
        "chatAttach",
        &[s("b1"), s("app:/tmp/picked/1.pdf"), s("이력서.pdf"), s("application/pdf"), n(3.0)],
    );
    assert!(attached.ok);
    let staged = w.app.library().stage.peek("b1").to_vec();
    assert_eq!(staged.len(), 1, "staged count");
    assert!(staged[0].file.is_some(), "staged file");
    assert!(staged[0].scan.is_some(), "staged scan");
    let _ = send(&mut w, "b1", "검토해 줘");
    let _ = thread(&mut w, "b1", 1.0);
    assert_eq!(w.app.chat().sessions.of("b1").notice, "주민등록번호를 가리고 글자만 저장했어요.");
    let requests = seen.borrow();
    let upload = requests.iter().find(|r| r.url.ends_with("/sources")).expect("an upload request");
    assert_eq!(upload.body_from.as_deref(), Some("app:/tmp/picked/upload-chat.multipart"));
    assert_eq!(
        upload.headers.iter().find(|(name, _)| name == "Content-Type").map(|(_, value)| value.as_str()),
        Some("multipart/form-data; boundary=B")
    );
}

#[test]
fn the_accept_time_of_a_scan_message_starts_when_the_upload_answers() {
    let mut w = world(|r| {
        if r.url.ends_with("/sources") {
            reply(201, json!({"data": {"id": "s1", "fileName": "scan.txt"}}))
        } else {
            empty()
        }
    });
    w.native = Box::new(|r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        let body = match call["op"].as_str().unwrap_or_default() {
            "pdfText" => json!({"ok": true, "pageCount": 1, "pages": [{"index": 0, "chars": 0, "picture": true}]}),
            "readScan" => json!({"ok": true, "scan": true, "pageCount": 1, "pages": [{"index": 0, "chars": 0, "text": "회의록"}]}),
            "writeUpload" => json!({"ok": true, "path": "app:/tmp/picked/upload-chat.multipart", "contentType": "multipart/form-data; boundary=B"}),
            "deleteTemp" => return None,
            other => panic!("unexpected native op {other}"),
        };
        Some(Outcome::Response(exact_runner::Response {
            status: 200,
            headers: vec![],
            body: body.to_string().into_bytes(),
        }))
    });
    let attached: shapes::Uploaded = ask(
        &mut w,
        "chatAttach",
        &[s("b1"), s("app:/tmp/picked/1.pdf"), s("이력서.pdf"), s("application/pdf"), n(3.0)],
    );
    assert!(attached.ok);
    let _ = send(&mut w, "b1", "검토해 줘");
    let _ = thread(&mut w, "b1", 1.0);
    let now = w.now;
    assert_eq!(
        w.app.chat().sessions.of("b1").sending_accept_at,
        now + crate::features::chat::constants::SEND_ACCEPT_MS
    );
    assert!(streams(&w).is_empty());
}

#[test]
fn an_upload_whose_body_file_is_refused_asks_to_try_again() {
    let mut w = world(|r| {
        if r.url.contains("/sources") {
            exact_runner::Outcome::Failed {
                kind: exact_runner::FailureKind::Refused,
                message: "exactBodyFrom app:/tmp/picked/1.pdf: denied".into(),
            }
        } else {
            empty()
        }
    });
    thread(&mut w, "b1", 0.0);
    stage_file(&mut w, "b1");
    send(&mut w, "b1", "봐 줘");
    let id = thread(&mut w, "b1", 1.0);
    let v = answered(&w, id);
    assert_eq!(
        texts(&v),
        ["failed:봐 줘".to_string(), "notice:파일을 올리지 못했어요. 다시 시도해 주세요.".into()]
    );
}

const BODY: &str = "app:/tmp/picked/upload-1.multipart";
const NEW_BODY: &str = "app:/tmp/picked/upload-2.multipart";

#[derive(Default)]
struct ScanLog {
    ops: Vec<Json>,
    uploads: Vec<Option<String>>,
    keys: Vec<Option<String>>,
    second_text: Option<&'static str>,
    held: Option<&'static str>,
}

impl ScanLog {
    fn count(&self, op: &str) -> usize {
        self.ops.iter().filter(|call| call["op"] == op).count()
    }
}

fn scan_send(upload_statuses: &'static [u16]) -> (World, Rc<RefCell<ScanLog>>, u64) {
    let log = Rc::new(RefCell::new(ScanLog::default()));
    let seen = log.clone();
    let mut w = world(move |r| {
        if r.url.contains("/sources") {
            let mut log = seen.borrow_mut();
            log.uploads.push(r.body_from.clone());
            log.keys
                .push(r.headers.iter().find(|(name, _)| name == "Idempotency-Key").map(|(_, value)| value.clone()));
            match upload_statuses.get(log.uploads.len() - 1) {
                Some(status) => reply(*status, json!({"error": {"code": "INTERNAL", "message": "down"}})),
                None => reply(201, json!({"data": {"id": "s1", "fileName": "scan.txt"}})),
            }
        } else {
            empty()
        }
    });
    w.now = 1_797_916_800_000.0;
    let native = log.clone();
    w.native = Box::new(move |r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        let mut log = native.borrow_mut();
        if log.held.is_some_and(|op| call["op"] == op) {
            return None;
        }
        log.ops.push(call.clone());
        let written = log.count("writeUpload");
        let text = match log.second_text {
            Some(text) if log.count("readScan") > 1 => text,
            _ => "회의록",
        };
        let body = match call["op"].as_str().unwrap_or_default() {
            "pdfText" => json!({"ok": true, "pageCount": 1, "pages": [{"index": 0, "chars": 0, "picture": true}]}),
            "readScan" if text.is_empty() => json!({"ok": false, "error": "read"}),
            "readScan" => json!({"ok": true, "scan": true, "pageCount": 1, "pages": [{"index": 0, "chars": 0, "text": text}]}),
            "writeUpload" => json!({"ok": true, "path": if written == 1 { BODY } else { NEW_BODY }, "contentType": "multipart/form-data; boundary=B"}),
            "deleteTemp" | "cancelScan" => json!({"ok": true}),
            other => panic!("unexpected native op {other}"),
        };
        Some(Outcome::Response(exact_runner::Response {
            status: 200,
            headers: vec![],
            body: body.to_string().into_bytes(),
        }))
    });
    let attached: shapes::Uploaded = ask(
        &mut w,
        "chatAttach",
        &[s("b1"), s("app:/tmp/picked/1.pdf"), s("이력서.pdf"), s("application/pdf"), n(3.0)],
    );
    assert!(attached.ok);
    w.stored.insert(BODY.into(), b"body".to_vec());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "검토해 줘");
    let id = thread(&mut w, "b1", 1.0);
    (w, log, id)
}

fn resend(w: &mut World) -> u64 {
    let _: shapes::ChatView = ask(w, "chatResend", &[s("b1")]);
    thread(w, "b1", 2.0)
}

#[test]
fn a_retry_after_a_failed_scan_upload_sends_the_same_body_and_deletes_it_once() {
    let (mut w, log, _) = scan_send(&[503]);
    assert_eq!(log.borrow().count("deleteTemp"), 0);
    resend(&mut w);
    let log = log.borrow();
    assert_eq!(log.uploads, [Some(BODY.to_string()), Some(BODY.to_string())]);
    assert_eq!((log.count("deleteTemp"), log.count("readScan"), log.count("writeUpload")), (1, 1, 1));
}

#[test]
fn a_body_file_gone_at_retry_is_read_again_once_and_the_message_goes_out_once() {
    let (mut w, log, _) = scan_send(&[503]);
    w.stored.remove(BODY);
    resend(&mut w);
    let log = log.borrow();
    assert_eq!(log.uploads, [Some(BODY.to_string()), Some(NEW_BODY.to_string())]);
    assert_eq!((log.count("pdfText"), log.count("readScan"), log.count("writeUpload")), (2, 2, 2));
    assert_eq!(streams(&w).len(), 1);
}

#[test]
fn a_scan_read_again_uploads_with_a_new_key_and_keeps_it_for_the_next_try() {
    let (mut w, log, _) = scan_send(&[503, 503]);
    w.stored.remove(BODY);
    resend(&mut w);
    w.stored.insert(NEW_BODY.into(), b"body".to_vec());
    resend(&mut w);
    let keys = log.borrow().keys.clone();
    assert_eq!(keys.len(), 3, "{keys:?}");
    assert_ne!(keys[0], keys[1]);
    assert_eq!(keys[1], keys[2]);
}

#[test]
fn a_second_reading_that_fails_leaves_the_message_failed_without_another_try() {
    let (mut w, log, _) = scan_send(&[503]);
    w.stored.remove(BODY);
    log.borrow_mut().second_text = Some("");
    let id = resend(&mut w);
    let v = answered(&w, id);
    assert!(v.rows.iter().any(|r| r.kind == "failed" && r.retryable));
    assert!(texts(&v).iter().any(|t| t.starts_with("failed:")), "{:?}", texts(&v));
    let log = log.borrow();
    assert_eq!((log.count("readScan"), log.uploads.len()), (2, 1));
    assert!(streams(&w).is_empty());
}

#[test]
fn a_number_found_only_in_the_second_reading_sends_the_masked_text_without_the_pdf() {
    let (mut w, log, _) = scan_send(&[503]);
    w.stored.remove(BODY);
    log.borrow_mut().second_text = Some("주민 900101-1234567");
    resend(&mut w);
    let log = log.borrow();
    let written: Vec<&Json> = log.ops.iter().filter(|call| call["op"] == "writeUpload").collect();
    assert!(written[0].get("filePath").is_some());
    assert!(written[1].get("filePath").is_none());
    assert!(!written[1]["text"].as_str().unwrap().contains("1234567"));
    assert!(log.uploads.iter().all(|from| from.as_deref() != Some("app:/tmp/picked/1.pdf")));
}

#[test]
fn a_message_that_fails_after_its_upload_is_retried_without_a_second_upload() {
    let (mut w, log, id) = scan_send(&[]);
    let v = push(&mut w, id, cut());
    assert!(v.rows.iter().any(|r| r.kind == "failed"), "{:?}", texts(&v));
    resend(&mut w);
    assert_eq!(log.borrow().uploads.len(), 1);
    let calls = streams(&w);
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].body, calls[1].body);
    assert_eq!(calls[0].body["attachments"], json!([{"kind": "file", "id": "s1"}]));
    assert_eq!(header(calls[0], "Idempotency-Key"), header(calls[1], "Idempotency-Key"));
}

fn stopped_during_the_second_reading(held: &'static str) -> (World, Rc<RefCell<ScanLog>>) {
    let (mut w, log, _) = scan_send(&[503]);
    w.stored.remove(BODY);
    log.borrow_mut().held = Some(held);
    resend(&mut w);
    let during: shapes::ChatView = ask(&mut w, "chatLocal", &[s("b1")]);
    assert!(during.reading);
    let v: shapes::ChatView = ask(&mut w, "chatStop", &[s("b1")]);
    assert!(v.rows.iter().any(|r| r.kind == "failed" && r.retryable), "{:?}", texts(&v));
    assert!(!v.running && !v.reading);
    assert!(w.app.chat().sessions.of("b1").sending.is_none());
    (w, log)
}

#[test]
fn a_stop_during_the_second_reading_cancels_it_and_sends_nothing() {
    let (w, log) = stopped_during_the_second_reading("readScan");
    let log = log.borrow();
    assert_eq!((log.count("cancelScan"), log.uploads.len()), (1, 1));
    assert!(w.calls.iter().all(|c| !c.path.ends_with("/stream/cancel")));
    assert!(streams(&w).is_empty());
}

#[test]
fn a_late_body_file_after_a_stop_is_deleted_and_changes_nothing() {
    let (mut w, log) = stopped_during_the_second_reading("writeUpload");
    let version = w.app.chat().sessions.of("b1").version;
    log.borrow_mut().held = None;
    w.settle();
    assert_eq!(w.app.chat().sessions.of("b1").version, version);
    let log = log.borrow();
    let deleted: Vec<&Json> = log.ops.iter().filter(|call| call["op"] == "deleteTemp").collect();
    assert_eq!((deleted.len(), log.uploads.len()), (1, 1));
    assert_eq!(deleted[0]["path"], NEW_BODY);
}

#[test]
fn a_retry_after_a_stop_reads_once_more_and_sends_one_masked_message() {
    let (mut w, log) = stopped_during_the_second_reading("readScan");
    {
        let mut log = log.borrow_mut();
        log.held = None;
        log.second_text = Some("주민 900101-1234567");
    }
    resend(&mut w);
    let log = log.borrow();
    let written = log.ops.iter().rev().find(|call| call["op"] == "writeUpload").unwrap();
    assert!(written.get("filePath").is_none());
    assert!(!written["text"].as_str().unwrap().contains("1234567"));
    assert_eq!((log.uploads.len(), streams(&w).len()), (2, 1));
}

#[test]
fn a_second_failed_upload_can_be_retried_again() {
    let (mut w, log, _) = scan_send(&[503, 503]);
    resend(&mut w);
    resend(&mut w);
    assert_eq!(log.borrow().uploads.len(), 3);
    assert_eq!(streams(&w).len(), 1);
}

fn staged_scan() -> (World, Rc<RefCell<ScanLog>>) {
    let (w, log, _) = scan_send(&[]);
    log.borrow_mut().ops.clear();
    let mut w = w;
    attach_scan(&mut w);
    (w, log)
}

fn attach_scan(w: &mut World) {
    let attached: shapes::Uploaded = ask(
        w,
        "chatAttach",
        &[s("b1"), s("app:/tmp/picked/1.pdf"), s("이력서.pdf"), s("application/pdf"), n(3.0)],
    );
    assert!(attached.ok);
}

fn deleted(log: &ScanLog) -> Vec<String> {
    log.ops
        .iter()
        .filter(|call| call["op"] == "deleteTemp")
        .map(|call| call["path"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn taking_the_chip_off_deletes_its_body_file() {
    let (mut w, log) = staged_scan();
    let staged: shapes::Staged = ask(&mut w, "chatStaged", &[s("b1")]);
    let done: shapes::DoneShapes = ask(&mut w, "chatUnstage", &[s("b1"), s(&staged.items[0].key)]);
    assert!(done.ok);
    assert_eq!(deleted(&log.borrow()), [BODY]);
}

#[test]
fn a_second_scan_deletes_only_the_body_file_of_the_first() {
    let (mut w, log) = staged_scan();
    attach_scan(&mut w);
    assert_eq!(deleted(&log.borrow()), [BODY]);
    assert_eq!(w.app.library().stage.peek("b1").len(), 1);
}

#[test]
fn a_sent_scan_is_deleted_only_after_its_upload() {
    let (_, log, _) = scan_send(&[]);
    let log = log.borrow();
    assert_eq!((deleted(&log), log.uploads.len()), (vec![BODY.to_string()], 1));
    let (_, log, _) = scan_send(&[503]);
    assert!(deleted(&log.borrow()).is_empty());
}

#[test]
fn a_change_of_account_deletes_a_staged_body_file_and_a_failed_one() {
    let (mut w, log, _) = scan_send(&[503]);
    attach_scan(&mut w);
    w.app.library().sync(7);
    let sessions = std::mem::take(&mut w.app.chat().sessions).forgotten();
    w.app.chat().sessions = sessions;
    thread(&mut w, "b1", 3.0);
    let mut paths = deleted(&log.borrow());
    paths.sort();
    assert_eq!(paths, [BODY, NEW_BODY]);
}

#[test]
fn clearing_the_chat_deletes_the_body_file_of_a_failed_message() {
    let (mut w, log, _) = scan_send(&[503]);
    w.app.chat().sessions.cleared("b1");
    thread(&mut w, "b1", 3.0);
    assert_eq!(deleted(&log.borrow()), [BODY]);
}

#[test]
fn a_failed_message_found_in_the_transcript_deletes_its_body_file() {
    let (mut w, log, _) = scan_send(&[503]);
    let session = w.app.chat().sessions.of("b1");
    let local = session.failed_sends[0].id.clone();
    session.accept_sending(&local, 2.0, Some(200));
    thread(&mut w, "b1", 3.0);
    assert_eq!(deleted(&log.borrow()), [BODY]);
}

#[test]
fn a_second_reading_puts_the_replaced_path_on_the_list() {
    let (mut w, log, _) = scan_send(&[503, 503]);
    w.stored.remove(BODY);
    resend(&mut w);
    assert!(deleted(&log.borrow()).is_empty());
    thread(&mut w, "b1", 3.0);
    assert_eq!(deleted(&log.borrow()), [BODY]);
}

fn masked_send(w: &mut World, at: f64) -> shapes::ChatView {
    stage_file(w, "b1");
    send(w, "b1", "봐 줘");
    let id = thread(w, "b1", at);
    push(w, id, done_frame(1.0))
}

fn masked_world() -> World {
    let mut w = world(|r| {
        if r.url.contains("/sources") {
            reply(201, json!({"data": {"id": "s1", "originalRemovedReason": "RESIDENT_NUMBER"}}))
        } else {
            empty()
        }
    });
    thread(&mut w, "b1", 0.0);
    w
}

#[test]
fn two_masked_files_show_the_notice_twice_and_only_in_their_own_chat() {
    let mut w = masked_world();
    let first = masked_send(&mut w, 1.0);
    let second = masked_send(&mut w, 2.0);
    assert!(!first.notice.is_empty() && second.notice == first.notice);
    assert_eq!(second.notice_seq, first.notice_seq + 1.0);
    let other: shapes::ChatView = ask(&mut w, "chatReconnectTick", &[s("b2")]);
    assert_eq!(other.notice, "");
}

#[test]
fn a_dismissed_notice_stays_away_and_an_old_dismissal_keeps_a_newer_one() {
    let mut w = masked_world();
    let first = masked_send(&mut w, 1.0);
    let second = masked_send(&mut w, 2.0);
    let _: shapes::DoneShapes = ask(&mut w, "chatNoticeSeen", &[s("b1"), n(first.notice_seq)]);
    let kept: shapes::ChatView = ask(&mut w, "chatReconnectTick", &[s("b1")]);
    assert_eq!(kept.notice, second.notice);
    let _: shapes::DoneShapes = ask(&mut w, "chatNoticeSeen", &[s("b1"), n(second.notice_seq)]);
    let gone: shapes::ChatView = ask(&mut w, "chatReconnectTick", &[s("b1")]);
    assert_eq!((gone.notice.as_str(), gone.notice_seq), ("", second.notice_seq));
    w.app.chat().sessions.cleared("b1");
    assert_eq!(w.app.chat().sessions.of("b1").notice, "");
    assert!(masked_send(&mut w, 3.0).notice_seq > second.notice_seq);
}

fn upload_held() -> (World, u64, Rc<std::cell::Cell<bool>>) {
    let mut w = world(|r| {
        if r.url.contains("/sources") {
            reply(201, json!({"data": {"id": "s1"}}))
        } else {
            empty()
        }
    });
    thread(&mut w, "b1", 0.0);
    stage_file(&mut w, "b1");
    let holding = Rc::new(std::cell::Cell::new(true));
    let flag = holding.clone();
    let at = w.calls.len();
    w.hold = Box::new(move |i| flag.get() && i == at);
    send(&mut w, "b1", "봐 줘");
    let id = thread(&mut w, "b1", 1.0);
    (w, id, holding)
}

fn uploads(w: &World) -> usize {
    w.calls.iter().filter(|c| c.path.starts_with("/sources")).count()
}

#[test]
fn a_stopped_upload_is_not_taken_up_again_when_the_read_is_replaced() {
    let (mut w, old, holding) = upload_held();
    let _: shapes::ChatView = ask(&mut w, "chatStop", &[s("b1")]);
    w.abandon(old);
    holding.set(false);
    thread(&mut w, "b1", 2.0);
    assert_eq!((uploads(&w), streams(&w).len()), (1, 0));
}

fn stopped_upload() -> (World, u64, Rc<std::cell::Cell<bool>>) {
    let (mut w, old, holding) = upload_held();
    let v: shapes::ChatView = ask(&mut w, "chatStop", &[s("b1")]);
    assert!(v.stopped_unsent && !v.running);
    assert!(v.rows.iter().any(|r| r.kind == "failed" && r.retryable), "{:?}", texts(&v));
    assert_eq!(v.rows.len(), 1, "{:?}", texts(&v));
    assert!(w.calls.iter().all(|c| !c.path.ends_with("/stream/cancel")));
    (w, old, holding)
}

fn let_the_upload_answer(w: &mut World, holding: &Rc<std::cell::Cell<bool>>) {
    holding.set(false);
    w.settle();
}

#[test]
fn a_stop_during_an_upload_without_a_scan_fails_the_row_and_a_late_answer_sends_nothing() {
    let (mut w, _, holding) = stopped_upload();
    let_the_upload_answer(&mut w, &holding);
    let session = w.app.chat().sessions.of("b1");
    assert_eq!(session.failed_sends.len(), 1);
    assert_eq!(session.failed_sends[0].body.attachments, [("file".to_string(), "s1".to_string())]);
    assert!(session.failed_sends[0].body.file.is_none() && session.sending.is_none());
    assert!(streams(&w).is_empty());
}

#[test]
fn a_retry_after_the_late_answer_sends_one_message_without_a_second_upload() {
    let (mut w, _, holding) = stopped_upload();
    let local = w.app.chat().sessions.of("b1").failed_sends[0].id.clone();
    let_the_upload_answer(&mut w, &holding);
    resend(&mut w);
    let calls = streams(&w);
    assert_eq!((uploads(&w), calls.len()), (1, 1));
    assert_eq!(calls[0].body["attachments"], json!([{"kind": "file", "id": "s1"}]));
    assert!(header(calls[0], "Idempotency-Key").is_some());
    assert_eq!(w.app.chat().sessions.of("b1").sending_id, local);
}

#[test]
fn a_retry_before_the_late_answer_sends_one_message_only() {
    let (mut w, old, holding) = stopped_upload();
    w.abandon(old);
    holding.set(false);
    resend(&mut w);
    assert_eq!((uploads(&w), streams(&w).len()), (2, 1));
}

#[test]
fn a_new_send_after_a_stop_is_not_changed_by_the_old_uploads_late_answer() {
    let (mut w, _, holding) = stopped_upload();
    send(&mut w, "b1", "다음");
    thread(&mut w, "b1", 2.0);
    let_the_upload_answer(&mut w, &holding);
    let session = w.app.chat().sessions.of("b1");
    assert_eq!(session.failed_sends.len(), 1);
    assert_eq!(session.failed_sends[0].body.text, "봐 줘");
    let calls = streams(&w);
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].body["text"], "다음");
    assert!(calls[0].body["attachments"].as_array().is_none_or(Vec::is_empty), "{}", calls[0].body);
}

#[test]
fn a_stop_during_a_scan_upload_keeps_the_body_until_the_late_201_and_a_late_503_keeps_it() {
    for status in [201u16, 503] {
        let mut w = world(move |r| {
            if r.url.contains("/sources") {
                reply(status, json!({"data": {"id": "s1"}, "error": {"code": "INTERNAL", "message": "down"}}))
            } else {
                empty()
            }
        });
        let deletes = Rc::new(RefCell::new(0));
        let seen = deletes.clone();
        w.native = Box::new(move |r| {
            let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
            if call["op"] == "deleteTemp" {
                *seen.borrow_mut() += 1;
            }
            Some(Outcome::Response(exact_runner::Response {
                status: 200,
                headers: vec![],
                body: json!({"ok": true}).to_string().into_bytes(),
            }))
        });
        thread(&mut w, "b1", 0.0);
        w.app.library().stage.stage(
            "b1",
            Staged {
                kind: "picked".into(),
                id: "file".into(),
                title: "a.pdf".into(),
                file: Some(crate::features::files::Picked {
                    path: "app:/tmp/picked/1.pdf".into(),
                    name: "a.pdf".into(),
                    mime_type: "application/pdf".into(),
                    size: 3.0,
                }),
                scan: Some(crate::features::files::ScannedUpload {
                    body_path: BODY.into(),
                    content_type: "multipart/form-data; boundary=B".into(),
                }),
            },
        );
        w.stored.insert(BODY.into(), b"body".to_vec());
        let holding = Rc::new(std::cell::Cell::new(true));
        let flag = holding.clone();
        let at = w.calls.len();
        w.hold = Box::new(move |i| flag.get() && i == at);
        send(&mut w, "b1", "봐 줘");
        thread(&mut w, "b1", 1.0);
        let _: shapes::ChatView = ask(&mut w, "chatStop", &[s("b1")]);
        assert_eq!(*deletes.borrow(), 0);
        let_the_upload_answer(&mut w, &holding);
        assert_eq!(*deletes.borrow(), usize::from(status == 201), "status {status}");
        assert_eq!(w.app.chat().sessions.of("b1").failed_sends[0].body.scan.is_some(), status == 503);
        assert!(streams(&w).is_empty());
    }
}

#[test]
fn a_late_answer_after_the_chat_was_cleared_changes_nothing() {
    let (mut w, _, holding) = stopped_upload();
    w.app.chat().sessions.cleared("b1");
    let_the_upload_answer(&mut w, &holding);
    let session = w.app.chat().sessions.of("b1");
    assert!(session.failed_sends.is_empty() && session.sending.is_none() && session.state.items.is_empty());
}

#[test]
fn a_stop_of_a_server_run_still_asks_the_chat_again() {
    let mut w = world(|r| {
        if r.url.ends_with("/stream/cancel") {
            reply(200, json!({"data": {"status": "CANCELLED", "resumable": false}}))
        } else {
            empty()
        }
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "오래 걸리는 일");
    let id = thread(&mut w, "b1", 1.0);
    push(&mut w, id, token("네", 1.0));
    let v: shapes::ChatView = ask(&mut w, "chatStop", &[s("b1")]);
    assert!(!v.stopped_unsent && !v.running);
}

fn error_lines(v: &shapes::ChatView) -> Vec<String> {
    v.rows.iter().filter(|r| r.kind == "notice").map(|r| r.text.clone()).collect()
}

fn failing_uploads(statuses: &'static [u16]) -> (World, Rc<RefCell<usize>>) {
    let count = Rc::new(RefCell::new(0));
    let seen = count.clone();
    let mut w = world(move |r| {
        if r.url.contains("/sources") {
            *seen.borrow_mut() += 1;
            match statuses.get(*seen.borrow() - 1) {
                Some(status) if *status != 201 => reply(*status, json!({"error": {"code": "INTERNAL", "message": "down"}})),
                _ => reply(201, json!({"data": {"id": "s1"}})),
            }
        } else {
            empty()
        }
    });
    thread(&mut w, "b1", 0.0);
    (w, count)
}

fn send_file(w: &mut World, text: &str, step: f64) -> shapes::ChatView {
    stage_file(w, "b1");
    send(w, "b1", text);
    let id = thread(w, "b1", step);
    answered(w, id)
}

#[test]
fn a_retry_that_fails_too_shows_only_the_line_of_the_second_failure() {
    let (mut w, _) = failing_uploads(&[503, 413]);
    let first = error_lines(&send_file(&mut w, "봐 줘", 1.0));
    assert_eq!(first.len(), 1);
    let id = resend(&mut w);
    let second = error_lines(&answered(&w, id));
    assert_eq!(second.len(), 1, "{second:?}");
    assert_ne!(second, first);
}

#[test]
fn a_retry_that_works_takes_the_line_of_the_first_try_away() {
    let (mut w, _) = failing_uploads(&[503]);
    let first = error_lines(&send_file(&mut w, "봐 줘", 1.0));
    assert_eq!(first.len(), 1);
    let id = resend(&mut w);
    push(&mut w, id, token("네", 1.0));
    let lines = error_lines(&push(&mut w, id, done_frame(2.0)));
    assert!(!lines.contains(&first[0]), "{lines:?}");
    assert_eq!(streams(&w).len(), 1);
}

#[test]
fn a_retry_of_one_failed_message_keeps_the_line_of_the_other() {
    let (mut w, _) = failing_uploads(&[503, 413, 503]);
    send_file(&mut w, "첫째", 1.0);
    let both = error_lines(&send_file(&mut w, "둘째", 2.0));
    assert_eq!(both.len(), 2, "{both:?}");
    let first = w.app.chat().sessions.of("b1").failed_sends[0].id.clone();
    let _: shapes::ChatView = ask(&mut w, "chatResend", &[s("b1"), s(&first)]);
    let id = thread(&mut w, "b1", 3.0);
    let after = answered(&w, id);
    let lines = error_lines(&after);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines.contains(&both[1]));
    let ids: std::collections::HashSet<&str> = after.rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids.len(), after.rows.len());
}

const PICKED: &str = "app:/tmp/picked/1.pdf";

#[test]
fn a_sent_files_picked_copy_goes_only_after_its_upload() {
    let (mut w, _, holding) = upload_held();
    assert!(w.removed_picks.is_empty());
    holding.set(false);
    w.settle();
    thread(&mut w, "b1", 2.0);
    assert_eq!(w.removed_picks, [picked().path]);
}

#[test]
fn a_picked_copy_goes_when_its_chip_is_taken_off_or_replaced() {
    let (mut w, _) = staged_scan();
    w.removed_picks.clear();
    attach_scan(&mut w);
    assert_eq!(w.removed_picks, [PICKED]);
    let staged: shapes::Staged = ask(&mut w, "chatStaged", &[s("b1")]);
    let _: shapes::DoneShapes = ask(&mut w, "chatUnstage", &[s("b1"), s(&staged.items[0].key)]);
    assert_eq!(w.removed_picks, [PICKED, PICKED]);
}

#[test]
fn a_failed_message_keeps_its_picked_copy_until_it_is_sent_or_cleared() {
    let (mut w, _, _) = scan_send(&[503]);
    thread(&mut w, "b1", 3.0);
    assert!(w.removed_picks.is_empty());
    resend(&mut w);
    thread(&mut w, "b1", 4.0);
    assert_eq!(w.removed_picks, [PICKED]);
    let (mut w, _, _) = scan_send(&[503]);
    w.app.chat().sessions.cleared("b1");
    thread(&mut w, "b1", 3.0);
    assert_eq!(w.removed_picks, [PICKED]);
}

#[test]
fn a_refused_attach_deletes_its_picked_copy() {
    let mut w = world(|_| empty());
    let refused: shapes::Uploaded = ask(&mut w, "chatAttach", &[s("b1"), s(PICKED), s("a.heic"), s("image/heic"), n(3.0)]);
    assert!(!refused.ok);
    assert_eq!(w.removed_picks, [PICKED]);
}

fn refusing(status: u16) -> World {
    world(move |r| {
        if r.url.contains("/sources") {
            reply(status, json!({"error": {"code": "NOPE", "message": "no"}}))
        } else {
            empty()
        }
    })
}

fn send_with_file(w: &mut World, bot: &str, text: &str, at: f64) -> shapes::ChatView {
    stage_file(w, bot);
    send(w, bot, text);
    let id = thread(w, bot, at);
    answered(w, id)
}

fn seen(w: &mut World, bot: &str, seq: f64) {
    let _: shapes::DoneShapes = ask(w, "chatReturnedSeen", &[s(bot), n(seq)]);
}

fn returned(w: &mut World, bot: &str) -> String {
    let now = w.now;
    w.app.chat().sessions.of(bot).view("ko", now, "").returned
}

#[test]
fn a_file_refused_for_good_takes_the_message_out_and_gives_its_text_back_once() {
    for status in [400, 413, 415, 422] {
        let mut w = refusing(status);
        thread(&mut w, "b1", 0.0);
        let v = send_with_file(&mut w, "b1", "봐 줘", 1.0);
        assert!(!v.rows.iter().any(|r| r.id == "local-1" || r.retry), "{status}");
        assert_eq!(v.rows.iter().filter(|r| r.kind == "notice").count(), 1);
        assert_eq!(v.returned, "봐 줘");
        assert!(v.returned_seq > 0.0);
        assert!(w.app.chat().sessions.of("b1").failed_sends.is_empty());
        assert!(w.app.library().stage.peek("b1").is_empty());
        assert_eq!(returned(&mut w, "b2"), "");
        seen(&mut w, "b1", v.returned_seq);
        thread(&mut w, "b1", 2.0);
        assert_eq!(returned(&mut w, "b1"), "");
        assert_eq!(w.removed_picks, [PICKED]);
    }
}

#[test]
fn a_server_error_or_a_lost_connection_keeps_the_failed_row_and_gives_nothing_back() {
    for mut w in [
        refusing(503),
        refusing(408),
        refusing(429),
        world(|r| if r.url.contains("/sources") { cut() } else { empty() }),
    ] {
        thread(&mut w, "b1", 0.0);
        let v = send_with_file(&mut w, "b1", "봐 줘", 1.0);
        assert!(v.rows.iter().any(|r| r.kind == "failed" && r.retryable));
        assert_eq!(v.returned, "");
    }
}

#[test]
fn two_refused_texts_join_and_the_one_already_taken_does_not_come_again() {
    let mut w = refusing(415);
    thread(&mut w, "b1", 0.0);
    let first = send_with_file(&mut w, "b1", "첫째", 1.0);
    let both = send_with_file(&mut w, "b1", "둘째", 2.0);
    assert_eq!(both.returned, "첫째\n둘째");
    assert!(both.returned_seq > first.returned_seq);
    seen(&mut w, "b1", first.returned_seq);
    assert_eq!(returned(&mut w, "b1"), "둘째");
}

#[test]
fn clearing_the_chat_or_changing_the_account_drops_the_returned_text() {
    let mut w = refusing(415);
    thread(&mut w, "b1", 0.0);
    send_with_file(&mut w, "b1", "봐 줘", 1.0);
    let _: shapes::ChatView = ask(&mut w, "chatClear", &[s("b1")]);
    assert_eq!(returned(&mut w, "b1"), "");
    let mut w = refusing(415);
    thread(&mut w, "b1", 0.0);
    send_with_file(&mut w, "b1", "봐 줘", 1.0);
    w.app.auth.sessions.clear(&mut w.store).unwrap();
    thread(&mut w, "b1", 2.0);
    assert_eq!(returned(&mut w, "b1"), "");
}

#[test]
fn a_send_lost_before_any_answer_shows_the_failed_message_alone() {
    let mut w = world(|_| empty());
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "네");
    let id = thread(&mut w, "b1", 1.0);
    let v = push(&mut w, id, cut());
    assert_eq!(texts(&v), ["failed:네"]);
    assert!(v.rows[0].retryable);
}

type Server = Rc<RefCell<(Vec<Json>, bool)>>;

fn server() -> (Server, World) {
    let server: Server = Rc::new(RefCell::new((vec![], false)));
    let seen = server.clone();
    let mut w = world(move |r| {
        let (turns, down) = seen.borrow().clone();
        if r.method == "DELETE" {
            reply(200, json!({ "data": {} }))
        } else if down && r.url.contains("/transcript") {
            status(500)
        } else {
            page(turns, None, Json::Null)
        }
    });
    thread(&mut w, "b1", 0.0);
    (server, w)
}

fn cut_after_the_answer_began(w: &mut World, text: &str, turn: &str, step: f64) -> shapes::ChatView {
    send(w, "b1", text);
    let id = thread(w, "b1", step);
    push(w, id, frame(json!({ "type": "token", "text": "반쯤" }), 1.0, turn));
    push(w, id, cut());
    let resumed = thread(w, "b1", step + 0.1);
    push(w, resumed, status(204));
    let reread = thread(w, "b1", step + 0.2);
    answered(w, reread)
}

#[test]
fn a_sent_text_the_server_never_saved_stays_as_a_failed_row_and_the_partial_answer_goes() {
    let (_, mut w) = server();
    let v = cut_after_the_answer_began(&mut w, "안녕", "job-1", 1.0);
    assert_eq!(texts(&v), ["failed:안녕"]);
    assert!(v.rows[0].retryable);
    let key = header(streams(&w)[0], "Idempotency-Key").unwrap();
    let _: shapes::ChatView = ask(&mut w, "chatResend", &[s("b1")]);
    thread(&mut w, "b1", 2.0);
    let last = *streams(&w).last().unwrap();
    assert_eq!((last.method.as_str(), header(last, "Idempotency-Key")), ("POST", Some(key)));
}

#[test]
fn a_turn_the_server_holds_shows_once() {
    let (server, mut w) = server();
    server.borrow_mut().0 = vec![turn("job-1", "안녕", "답", 1.0)];
    let v = cut_after_the_answer_began(&mut w, "안녕", "job-1", 1.0);
    assert_eq!(texts(&v).iter().filter(|row| row.ends_with(":안녕")).count(), 1, "{:?}", texts(&v));
    assert!(!v.rows.iter().any(|r| r.kind == "failed"));
}

#[test]
fn a_finished_turn_or_a_cleared_chat_does_not_come_back_as_unsent() {
    let (_, mut w) = server();
    send(&mut w, "b1", "끝난 말");
    let id = thread(&mut w, "b1", 1.0);
    push(&mut w, id, token("답", 1.0));
    push(&mut w, id, done_frame(2.0));
    let reopened = thread(&mut w, "b1", 0.0);
    assert!(!answered(&w, reopened).rows.iter().any(|r| r.kind == "failed"));

    let (server, mut w) = server();
    server.borrow_mut().1 = true;
    cut_after_the_answer_began(&mut w, "지운 말", "job-2", 1.0);
    let _: shapes::ChatView = ask(&mut w, "chatClear", &[s("b1")]);
    server.borrow_mut().1 = false;
    let reopened = thread(&mut w, "b1", 0.0);
    assert!(answered(&w, reopened).rows.is_empty());
}

#[test]
fn a_failed_read_after_the_cut_keeps_the_row_and_the_next_read_decides() {
    let (server, mut w) = server();
    server.borrow_mut().1 = true;
    let v = cut_after_the_answer_began(&mut w, "안녕", "job-1", 1.0);
    assert!(texts(&v).contains(&"user:안녕".to_string()), "{:?}", texts(&v));
    server.borrow_mut().1 = false;
    let reopened = thread(&mut w, "b1", 0.0);
    assert_eq!(texts(&answered(&w, reopened)), ["failed:안녕"]);
}

#[test]
fn two_unsaved_sends_stay_in_their_order() {
    let (_, mut w) = server();
    cut_after_the_answer_began(&mut w, "첫째", "job-1", 1.0);
    let v = cut_after_the_answer_began(&mut w, "둘째", "job-2", 2.0);
    assert_eq!(texts(&v), ["failed:첫째", "failed:둘째"]);
}

#[test]
fn a_turn_still_running_on_the_server_is_not_an_unsent_row() {
    let reads = Rc::new(RefCell::new(0));
    let counted = reads.clone();
    let mut w = world(move |r| {
        if r.url.contains("/transcript") {
            *counted.borrow_mut() += 1;
        }
        let live = if *counted.borrow() > 1 {
            json!({ "turnId": "job-1", "lastSeq": 1 })
        } else {
            Json::Null
        };
        page(vec![], None, live)
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "안녕");
    let id = thread(&mut w, "b1", 1.0);
    push(&mut w, id, token("반쯤", 1.0));
    push(&mut w, id, cut());
    let resumed = thread(&mut w, "b1", 1.1);
    push(&mut w, resumed, status(204));
    thread(&mut w, "b1", 1.2);
    assert_eq!(*reads.borrow(), 2);
    let v = w.app.chat().sessions.of("b1").view("ko", w.now, "");
    assert!(!v.rows.iter().any(|r| r.kind == "failed"), "{:?}", texts(&v));
}

fn upload_keys(w: &World) -> Vec<String> {
    w.calls
        .iter()
        .filter(|c| c.path.contains("/sources"))
        .filter_map(|c| header(c, "Idempotency-Key"))
        .collect()
}

#[test]
fn a_second_try_of_a_message_with_a_file_uploads_it_with_the_same_key_and_another_file_gets_a_new_one() {
    let mut w = world(|r| if r.url.contains("/sources") { cut() } else { empty() });
    thread(&mut w, "b1", 0.0);
    stage_file(&mut w, "b1");
    send(&mut w, "b1", "검토해 줘");
    thread(&mut w, "b1", 1.0);
    let _: shapes::ChatView = ask(&mut w, "chatResend", &[s("b1")]);
    thread(&mut w, "b1", 2.0);
    stage_file(&mut w, "b1");
    send(&mut w, "b1", "다른 파일");
    thread(&mut w, "b1", 3.0);
    let keys = upload_keys(&w);
    assert_eq!(keys.len(), 3, "{keys:?}");
    assert_eq!(keys[0], keys[1]);
    assert_ne!(keys[2], keys[0]);
}

fn kept_world(turns: Vec<Json>, stored: std::collections::BTreeMap<String, Vec<u8>>) -> World {
    let mut w = world(move |r| {
        if r.url.contains("/sources") {
            cut()
        } else {
            page(turns.clone(), None, Json::Null)
        }
    });
    w.app.user_id = "u1".into();
    w.stored = stored;
    w.now = 1_797_916_800_000.0;
    thread(&mut w, "b1", 0.0);
    w
}

fn signed_in_as(w: &mut World, user_id: &str) {
    let present = crate::shared::infra::secret::Sessions::load(&w.store).expect("signed in");
    let session = crate::shared::api::session::Session {
        user_id: user_id.into(),
        ..present
    };
    w.app.auth.sessions.save(&mut w.store, &session).unwrap();
}

fn started_again(user_id: &str, stored: std::collections::BTreeMap<String, Vec<u8>>) -> World {
    let mut w = world(|_| empty());
    w.stored = stored;
    w.now = 1_797_916_800_000.0;
    signed_in_as(&mut w, user_id);
    w.app.take_user(&w.store);
    w
}

#[test]
fn an_app_started_again_knows_its_account_from_the_session_and_shows_its_rows() {
    let stored = closed_before_an_answer("보낸 글").stored.clone();
    let mut mine = started_again("u1", stored.clone());
    thread(&mut mine, "b1", 0.0);
    assert_eq!(rows_now(&mut mine).len(), 1);

    let mut other = started_again("u2", stored.clone());
    thread(&mut other, "b1", 0.0);
    assert!(rows_now(&mut other).is_empty());
    assert!(!chat_file(&other).contains("보낸 글"));

    let mut unknown = started_again("", stored);
    thread(&mut unknown, "b1", 0.0);
    assert!(rows_now(&mut unknown).is_empty());
    assert!(chat_file(&unknown).contains("보낸 글"));
    let session = crate::shared::api::session::Session {
        access_token: "new".into(),
        refresh_token: "r2".into(),
        access_expires_at: unknown.now + 600_000.0,
        user_id: "u1".into(),
    };
    unknown.app.auth.sessions.renew(&mut unknown.store, session.clone()).unwrap();
    unknown
        .app
        .auth
        .sessions
        .renew(
            &mut unknown.store,
            crate::shared::api::session::Session {
                user_id: String::new(),
                ..session
            },
        )
        .unwrap();
    unknown.app.take_user(&unknown.store);
    assert_eq!(unknown.app.user_id, "u1");
    thread(&mut unknown, "b1", 0.0);
    assert_eq!(rows_now(&mut unknown).len(), 1);
}

fn closed_before_an_answer(text: &str) -> World {
    let mut w = kept_world(vec![], Default::default());
    send(&mut w, "b1", text);
    thread(&mut w, "b1", 1.0);
    w
}

fn rows_now(w: &mut World) -> Vec<String> {
    texts(&{
        let now = w.now;
        w.app.chat().sessions.of("b1").view("ko", now, "")
    })
}

fn chat_file(w: &World) -> String {
    String::from_utf8(w.stored.get("app:/data/drafts/u1.chat.json").cloned().unwrap_or_default()).unwrap()
}

#[test]
fn a_sent_text_is_on_the_phone_before_the_post_and_comes_back_after_a_close_with_its_key() {
    let w = closed_before_an_answer("안녕");
    let key = header(streams(&w)[0], "Idempotency-Key").unwrap();
    assert!(chat_file(&w).contains("안녕"));
    let mut again = kept_world(vec![], w.stored.clone());
    assert_eq!(rows_now(&mut again), ["failed:안녕"]);
    assert!(streams(&again).is_empty(), "nothing is sent by itself");
    let _: shapes::ChatView = ask(&mut again, "chatResend", &[s("b1")]);
    thread(&mut again, "b1", 2.0);
    assert_eq!(header(streams(&again)[0], "Idempotency-Key"), Some(key));
}

#[test]
fn a_text_the_server_saved_is_not_restored_and_one_turn_settles_one_of_two_equal_texts() {
    let mut w = closed_before_an_answer("네");
    send(&mut w, "b1", "네");
    thread(&mut w, "b1", 2.0);
    let mut one = kept_world(vec![turn("t1", "네", "답", 1.0)], w.stored.clone());
    assert_eq!(rows_now(&mut one).iter().filter(|row| *row == "failed:네").count(), 1);
    let w = closed_before_an_answer("안녕");
    let mut saved = kept_world(vec![turn("t2", "안녕", "답", 1.0)], w.stored.clone());
    assert_eq!(rows_now(&mut saved), ["user:안녕", "bot:답"]);
    assert!(!chat_file(&saved).contains("안녕"), "{}", chat_file(&saved));
}

#[test]
fn texts_closed_while_held_or_while_a_file_uploads_are_on_the_phone() {
    let mut w = kept_world(vec![], Default::default());
    send(&mut w, "b1", "첫째");
    send(&mut w, "b1", "둘째");
    assert!(chat_file(&w).contains("첫째") && chat_file(&w).contains("둘째"), "{}", chat_file(&w));
    let mut w = kept_world(vec![], Default::default());
    stage_file(&mut w, "b1");
    send(&mut w, "b1", "파일 글");
    assert!(chat_file(&w).contains("파일 글"), "{}", chat_file(&w));
    thread(&mut w, "b1", 1.0);
    assert!(chat_file(&w).contains("파일 글"), "{}", chat_file(&w));
}

#[test]
fn a_resident_number_is_only_written_masked_and_goes_again_masked_with_the_same_key() {
    let w = closed_before_an_answer("번호 900101-1234567");
    assert!(
        chat_file(&w).contains("900101-1******") && !chat_file(&w).contains("1234567"),
        "{}",
        chat_file(&w)
    );
    let key = header(streams(&w)[0], "Idempotency-Key").unwrap();
    let mut again = kept_world(vec![], w.stored.clone());
    let _: shapes::ChatView = ask(&mut again, "chatResend", &[s("b1")]);
    thread(&mut again, "b1", 2.0);
    assert_eq!(streams(&again)[0].body, json!({ "text": "번호 900101-1******" }));
    assert_eq!(header(streams(&again)[0], "Idempotency-Key"), Some(key));
}

#[test]
fn a_restored_row_answered_409_keeps_its_key_and_is_not_sent_again_by_itself() {
    let w = closed_before_an_answer("안녕");
    let key = header(streams(&w)[0], "Idempotency-Key").unwrap();
    let mut again = kept_world(vec![], w.stored.clone());
    for step in [2.0, 3.0] {
        let _: shapes::ChatView = ask(&mut again, "chatResend", &[s("b1")]);
        let id = thread(&mut again, "b1", step);
        let sent = streams(&again).len();
        push(
            &mut again,
            id,
            reply(409, json!({ "error": { "code": "IDEMPOTENCY_CONFLICT", "message": "conflict" } })),
        );
        assert_eq!(streams(&again).len(), sent);
    }
    let keys: Vec<_> = streams(&again).iter().map(|call| header(call, "Idempotency-Key")).collect();
    assert_eq!(keys, [Some(key.clone()), Some(key)]);
}

#[test]
fn another_account_gets_nothing_back_and_a_broken_file_stops_neither_a_send_nor_the_chat() {
    let w = closed_before_an_answer("안녕");
    let mut other = world(|_| empty());
    other.app.user_id = "u2".into();
    other.stored = w.stored.clone();
    thread(&mut other, "b1", 0.0);
    assert!(rows_now(&mut other).is_empty());
    let mut stored = w.stored.clone();
    stored.insert("app:/data/drafts/u1.chat.json".into(), b"not json".to_vec());
    let mut broken = kept_world(vec![], stored);
    assert!(rows_now(&mut broken).is_empty());
    send(&mut broken, "b1", "그래도 가요");
    thread(&mut broken, "b1", 1.0);
    assert_eq!(streams(&broken).len(), 1);
}

#[test]
fn a_first_read_before_the_account_is_known_deletes_no_kept_text() {
    let w = closed_before_an_answer("안녕");
    let mut again = world(|_| empty());
    again.stored = w.stored.clone();
    thread(&mut again, "b1", 0.0);
    again.app.user_id = "u1".into();
    thread(&mut again, "b1", 0.0);
    assert_eq!(rows_now(&mut again), ["failed:안녕"]);
    assert!(chat_file(&again).contains("안녕"), "{}", chat_file(&again));
}

fn as_user(user: &str, stored: std::collections::BTreeMap<String, Vec<u8>>) -> World {
    let mut w = world(|_| empty());
    w.app.user_id = user.into();
    w.stored = stored;
    thread(&mut w, "b1", 0.0);
    w
}

#[test]
fn another_account_removes_the_texts_and_its_own_survive_its_first_draft() {
    let a = closed_before_an_answer("갑의 글");
    let mut b = as_user("u2", a.stored.clone());
    assert!(chat_file(&b).is_empty(), "{}", chat_file(&b));
    send(&mut b, "b1", "을의 글");
    b.run(crate::app::drafts::SaveDraft::new("s1", "초안"));
    assert!(
        b.stored
            .get("app:/data/drafts/u2.chat.json")
            .is_some_and(|file| String::from_utf8_lossy(file).contains("을의 글")),
        "{:?}",
        b.stored.keys()
    );
}

fn with_uploads(stored: std::collections::BTreeMap<String, Vec<u8>>) -> World {
    let mut w = world(|r| {
        if r.url.contains("/sources") {
            reply(201, json!({ "data": { "id": "s9" } }))
        } else {
            empty()
        }
    });
    w.app.user_id = "u1".into();
    w.stored = stored;
    thread(&mut w, "b1", 0.0);
    w
}

#[test]
fn a_text_with_a_file_leaves_the_phone_when_accepted_or_cleared() {
    let mut w = with_uploads(Default::default());
    stage_file(&mut w, "b1");
    send(&mut w, "b1", "파일 글");
    let id = thread(&mut w, "b1", 1.0);
    assert!(chat_file(&w).contains("파일 글"));
    push(&mut w, id, token("답", 1.0));
    push(&mut w, id, done_frame(2.0));
    thread(&mut w, "b1", 2.0);
    assert!(!chat_file(&w).contains("파일 글"), "accepted: {}", chat_file(&w));

    let mut w = kept_world(vec![], Default::default());
    stage_file(&mut w, "b1");
    send(&mut w, "b1", "파일 글");
    thread(&mut w, "b1", 1.0);
    let mut again = kept_world(vec![], w.stored.clone());
    assert!(chat_file(&again).contains("파일 글"));
    let _: shapes::ChatView = ask(&mut again, "chatClear", &[s("b1")]);
    assert!(!chat_file(&again).contains("파일 글"), "cleared: {}", chat_file(&again));
}

const DAY: f64 = 86_400_000.0;

fn field(w: &mut World) -> String {
    ask::<shapes::ChatDraft>(w, "chatDraft", &[s("b1")]).text
}

fn typed(w: &mut World, text: &str) {
    let _: shapes::Done = ask(w, "chatSaveDraft", &[s("b1"), s(text)]);
}

fn closed_during_an_upload(texts: &[&str]) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut w = kept_world(vec![], Default::default());
    for (at, text) in texts.iter().enumerate() {
        w.now += 1.0;
        stage_file(&mut w, "b1");
        send(&mut w, "b1", text);
        thread(&mut w, "b1", at as f64 + 1.0);
    }
    w.stored.clone()
}

fn returned_now(w: &mut World) -> String {
    let now = w.now;
    w.app.chat().sessions.of("b1").view("ko", now, "").returned
}

#[test]
fn the_field_is_saved_masked_and_comes_back_and_a_sent_one_does_not() {
    let mut w = kept_world(vec![], Default::default());
    typed(&mut w, "번호 900101-1234567");
    assert!(!chat_file(&w).contains("1234567"), "{}", chat_file(&w));
    let mut again = kept_world(vec![], w.stored.clone());
    assert_eq!(field(&mut again), "번호 900101-1******");
    let saved = chat_file(&again);
    again.now += DAY;
    assert_eq!(field(&mut again), "번호 900101-1******");
    assert_eq!(chat_file(&again), saved);
    send(&mut again, "b1", "번호 900101-1******");
    typed(&mut again, "");
    assert_eq!(field(&mut kept_world(vec![], again.stored.clone())), "");
    typed(&mut again, "쓰다 지움");
    typed(&mut again, "");
    assert!(!chat_file(&again).contains("쓰다 지움"));
}

#[test]
fn a_text_with_a_file_that_the_server_lacks_goes_to_the_empty_field_and_stays_there_after_a_close() {
    let mut again = kept_world(vec![], closed_during_an_upload(&["파일 글"]));
    assert_eq!(returned_now(&mut again), "파일 글");
    assert!(rows_now(&mut again).is_empty());
    assert!(
        chat_file(&again).contains("chat:b1:draft") && !chat_file(&again).contains("\"files\":true"),
        "{}",
        chat_file(&again)
    );
    let mut third = kept_world(vec![], again.stored.clone());
    assert_eq!((field(&mut third), returned_now(&mut third)), ("파일 글".into(), String::new()));
}

#[test]
fn two_returned_texts_go_by_age_in_front_of_the_newer_draft() {
    let stored = closed_during_an_upload(&["첫째", "둘째"]);
    let mut again = world(|_| empty());
    again.app.user_id = "u1".into();
    again.now = 1_797_916_800_000.0;
    again.stored = stored;
    typed(&mut again, "새 초안");
    thread(&mut again, "b1", 0.0);
    assert_eq!(returned_now(&mut again), "첫째\n둘째");
    assert!(chat_file(&again).contains("첫째\\n둘째\\n새 초안"), "{}", chat_file(&again));
    let seq = {
        let now = again.now;
        again.app.chat().sessions.of("b1").view("ko", now, "").returned_seq
    };
    let _: shapes::DoneShapes = ask(&mut again, "chatReturnedSeen", &[s("b1"), n(seq), s("첫째\n둘째\n새 초안")]);
    assert_eq!(field(&mut kept_world(vec![], again.stored.clone())), "첫째\n둘째\n새 초안");
}

#[test]
fn a_text_the_server_saved_does_not_go_back_to_the_field_and_an_old_one_does() {
    let mut saved = kept_world(vec![turn("t1", "파일 글", "답", 1.0)], closed_during_an_upload(&["파일 글"]));
    assert_eq!(returned_now(&mut saved), "");
    assert!(!chat_file(&saved).contains("파일 글"), "{}", chat_file(&saved));

    let w = closed_before_an_answer("오래된 글");
    let mut late = world(|_| empty());
    late.app.user_id = "u1".into();
    late.stored = w.stored.clone();
    late.now = w.now + 30.0 * DAY;
    thread(&mut late, "b1", 0.0);
    assert_eq!(returned_now(&mut late), "오래된 글");
    assert!(rows_now(&mut late).is_empty());
}

#[test]
fn a_deleted_bot_or_account_leaves_no_text_and_an_expired_session_keeps_them() {
    let mut w = closed_before_an_answer("보낸 글");
    typed(&mut w, "초안 글");
    let stored = w.stored.clone();

    let mut bot = kept_world(vec![], stored.clone());
    bot.spawn_boxed(crate::features::chat::forgetting(
        "b1".into(),
        crate::app::steps::Steps::new(vec![], |_, _, _, _| {
            Ok(shapes::Reply {
                ok: true,
                code: String::new(),
                title: String::new(),
                body: String::new(),
            }
            .to_value())
        }),
    ));
    bot.settle();
    assert!(
        !chat_file(&bot).contains("보낸 글") && !chat_file(&bot).contains("초안 글"),
        "{}",
        chat_file(&bot)
    );

    let mut account = kept_world(vec![], stored.clone());
    assert_eq!(account.run(crate::features::auth::AccountDeleted::default()), Reply::SignedOut);
    assert!(chat_file(&account).is_empty());

    let mut expired = kept_world(vec![], stored);
    expired.app.auth.sessions.clear(&mut expired.store).unwrap();
    assert!(chat_file(&expired).contains("보낸 글"));
}

#[test]
fn a_draft_asked_for_before_the_user_is_known_is_not_lost() {
    let mut w = kept_world(vec![], Default::default());
    typed(&mut w, "남은 글");
    let mut cold = world(|_| empty());
    cold.stored = w.stored.clone();
    assert_eq!(field(&mut cold), "");
    cold.app.user_id = "u1".into();
    assert_eq!(field(&mut cold), "남은 글");
    assert!(chat_file(&cold).contains("남은 글"), "{}", chat_file(&cold));
}

#[test]
fn a_file_sent_without_text_returns_no_line_and_leaves_the_phone() {
    let mut again = kept_world(vec![], closed_during_an_upload(&["", "파일 글", ""]));
    assert_eq!(returned_now(&mut again), "파일 글");
    let file = chat_file(&again);
    assert!(file.contains("\"text\":\"파일 글\"") && file.matches("chat:b1:").count() == 1, "{file}");
}

fn silent_reader(w: &mut World, silent_at: &'static str, how: usize) {
    w.native = Box::new(move |r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        let answer = |status: u16, body: Vec<u8>| Outcome::Response(exact_runner::Response { status, headers: vec![], body });
        Some(match call["op"].as_str().unwrap_or_default() {
            op if op == silent_at => match how {
                0 => answer(500, br#"{"ok":true}"#.to_vec()),
                1 => answer(200, b"{".to_vec()),
                _ => Outcome::Failed {
                    kind: exact_runner::FailureKind::Unsupported,
                    message: "no answer".into(),
                },
            },
            "pdfText" => answer(200, br#"{"ok":true,"pageCount":1,"pages":[{"index":0,"chars":0,"picture":true}]}"#.to_vec()),
            _ => answer(200, br#"{"ok":true}"#.to_vec()),
        })
    });
}

fn silences() -> impl Iterator<Item = (&'static str, usize)> {
    ["pdfText", "readScan"].into_iter().flat_map(|op| (0..3).map(move |how| (op, how)))
}

#[test]
fn when_the_reader_gives_no_answer_nothing_is_attached_to_the_chat() {
    for (silent_at, how) in silences() {
        let uploads = Rc::new(RefCell::new(0));
        let seen = uploads.clone();
        let mut w = world(move |r| {
            *seen.borrow_mut() += u32::from(r.url.contains("/sources"));
            empty()
        });
        silent_reader(&mut w, silent_at, how);
        let attached: shapes::Uploaded = ask(
            &mut w,
            "chatAttach",
            &[s("b1"), s("app:/tmp/picked/1.pdf"), s("이력서.pdf"), s("application/pdf"), n(3.0)],
        );
        assert_eq!(
            (attached.ok, attached.error_title.as_str()),
            (false, "글자를 읽을 수 없는 파일이에요"),
            "{silent_at} {how}"
        );
        let staged: shapes::Staged = ask(&mut w, "chatStaged", &[s("b1")]);
        assert!(staged.items.is_empty() && *uploads.borrow() == 0, "{silent_at} {how}");
        assert!(w.removed_picks.iter().any(|path| path == "app:/tmp/picked/1.pdf"), "{silent_at} {how}");
    }
}

#[test]
fn when_the_reader_gives_no_answer_at_a_retry_nothing_is_sent_and_the_message_stays_to_try_again() {
    for (silent_at, how) in silences() {
        let (mut w, log, _) = scan_send(&[503]);
        w.stored.remove(BODY);
        silent_reader(&mut w, silent_at, how);
        let id = resend(&mut w);
        let v = answered(&w, id);
        assert_eq!(log.borrow().uploads.len(), 1, "{silent_at} {how}");
        assert!(streams(&w).is_empty(), "{silent_at} {how}");
        let kept: Vec<_> = w.app.chat().sessions.of("b1").failed_sends.iter().map(|f| f.body.text.clone()).collect();
        assert_eq!(kept, ["검토해 줘"], "{silent_at} {how}");
        assert!(v.rows.iter().any(|r| r.kind == "failed" && r.retryable), "{silent_at} {how}");
        assert!(
            v.rows.iter().any(|r| r.kind == "notice" && r.text.contains("글자를 읽을 수 없는 파일")),
            "{silent_at} {how}"
        );
        assert!(w.removed_picks.is_empty(), "{silent_at} {how}");
    }
}

#[test]
fn a_refused_handover_done_goes_out_once_and_the_card_is_not_done() {
    let mut w = world(|r| {
        if r.url.contains("/operations/") {
            return reply(409, json!({ "error": { "code": "CONFLICT", "message": "no" } }));
        }
        empty()
    });
    thread(&mut w, "b1", 0.0);
    send(&mut w, "b1", "해 줘");
    let id = thread(&mut w, "b1", 1.0);
    let operation = json!({
        "id": "op-1", "type": "BROWSER_HANDOVER", "status": "NEEDS_INPUT",
        "inputRequest": { "code": "HANDOVER", "message": "마치면 눌러 주세요", "fields": [{ "name": "done", "label": "done", "type": "BOOLEAN" }] }
    });
    push(&mut w, id, frame(json!({ "type": "done", "operation": operation }), 1.0, "job-1"));
    let _: shapes::ChatView = ask(&mut w, "chatHandover", &[s("b1"), s("op-1")]);

    let sent: Vec<_> = w
        .calls
        .iter()
        .filter(|c| c.path == "/operations/op-1/input")
        .map(|c| (c.method.clone(), c.body.clone()))
        .collect();
    assert_eq!(sent, [("POST".to_string(), json!({ "fields": { "done": true } }))]);
    let card = w.app.chat().sessions.of("b1").state.items.iter().find_map(|item| match item {
        ChatItem::Handover { status, error, .. } => Some((*status, error.is_empty())),
        _ => None,
    });
    assert_eq!(card, Some((HandoverStatus::Waiting, false)));
}

#[test]
fn a_chat_left_while_its_file_uploads_has_no_accept_limit_when_it_opens_again() {
    let session = json!({ "accessToken": "old", "refreshToken": "r1", "accessExpiresAt": NOW + 600_000.0 }).to_string();
    let mut w = World::new(&[("session", session)], |r| (!r.url.contains("/sources")).then(empty));
    thread(&mut w, "b1", 0.0);
    stage_file(&mut w, "b1");
    send(&mut w, "b1", "봐 줘");
    let first = thread(&mut w, "b1", 1.0);
    w.abandon(first);
    let second = thread(&mut w, "b1", 2.0);
    w.now += 60_000.0;
    let v: shapes::ChatView = ask(&mut w, "chatReconnectTick", &[s("b1")]);
    assert!(v.rows.iter().any(|r| r.kind == "sending" && r.text == "봐 줘"), "{:?}", texts(&v));
    assert!(w.app.chat().sessions.of("b1").failed_sends.is_empty(), "{second}");
}
