use std::cell::Cell;
use std::rc::Rc;

use exact_runner::{Outcome, Request, Value};
use serde_json::{json, Value as Json};

use super::session_tests::{answered, done_frame, empty, frame, n, page, push, s, send, stage_file, status, texts, thread, token, turn, world, CARDS};
use super::start;
use crate::app::runtime::Start;
use crate::app::world::World;
use crate::shapes::ContractValue;
use crate::shared::testing::reply;

fn by_account(rest: impl Fn(&Request) -> Outcome + 'static) -> impl Fn(&Request) -> Outcome {
    move |r| {
        let next = r.headers.iter().any(|(k, v)| k == "Authorization" && v == "Bearer next");
        match next {
            true if r.url.contains("/transcript") => page(vec![turn("n1", "다음 계정", "네", 1.0)], Some("c1"), Json::Null),
            true if r.url.contains("/me/bookmarks") => list(&["p-new"]),
            true => empty(),
            false if r.url.ends_with("/auth/refresh") => reply(200, json!({ "data": { "accessToken": "renewed", "refreshToken": "r9", "expiresIn": 900 } })),
            false => rest(r),
        }
    }
}

fn list(ids: &[&str]) -> Outcome {
    let data: Vec<Json> = ids
        .iter()
        .map(|id| json!({ "id": id, "company": "토스", "title": id, "location": "서울" }))
        .collect();
    reply(200, json!({ "data": data, "page": { "nextCursor": null, "hasMore": false } }))
}

fn begin(w: &mut World, source: &str, args: &[Value]) {
    let Start::Flow(flow) = start(&mut w.app, &mut w.store, source, args).unwrap().unwrap() else {
        panic!("{source} is a flow")
    };
    w.spawn_boxed(flow);
    w.settle();
}

fn streaming(w: &mut World) -> u64 {
    thread(w, "b1", 0.0);
    send(w, "b1", "이전 계정");
    thread(w, "b1", 1.0)
}

fn expire(w: &mut World) {
    w.now += 600_000.0;
}

fn next_chat(w: &mut World) -> (crate::shapes::ChatView, usize, usize, usize) {
    let s = w.app.chat().sessions.of("b1");
    (s.view("ko", w.now, ""), s.older_rows().len(), s.older_pages, w.calls.len())
}

fn switch(w: &mut World) {
    w.app.auth.sessions.clear(&mut w.store).unwrap();
    let next = json!({ "accessToken": "next", "refreshToken": "r2", "accessExpiresAt": w.now + 600_000.0 }).to_string();
    w.store.set("session", &next).unwrap();
}

fn late_after_switch(name: &str, rest: impl Fn(&Request) -> Outcome + 'static, prep: impl FnOnce(&mut World), late: impl FnOnce(&mut World)) {
    late_into(name, rest, prep, late, |_| {});
}

fn late_into(
    name: &str,
    rest: impl Fn(&Request) -> Outcome + 'static,
    prep: impl FnOnce(&mut World),
    late: impl FnOnce(&mut World),
    next: impl FnOnce(&mut World),
) {
    let mut w = world(by_account(rest));
    prep(&mut w);
    let from = w.calls.len();
    w.hold = Box::new(move |c| c >= from);
    late(&mut w);
    let until = w.calls.len();
    assert!(until > from, "{name}: the old account's request went out");
    w.hold = Box::new(move |c| c >= from && c < until);
    switch(&mut w);
    let opened = thread(&mut w, "b1", 0.0);
    assert_eq!(texts(&answered(&w, opened)), ["user:다음 계정", "bot:네"], "{name}");
    next(&mut w);
    let before = next_chat(&mut w);
    w.hold = Box::new(|_| false);
    w.settle();
    let after = next_chat(&mut w);
    assert_eq!(after, before, "{name}: the late reply changed the next account's chat");
}

#[test]
fn a_transcript_read_by_the_account_that_signed_out_never_opens_the_next_accounts_chat() {
    late_after_switch(
        "opening",
        |_| page(vec![turn("o1", "이전 계정", "이전 답", 1.0)], None, Json::Null),
        |_| {},
        |w| {
            thread(w, "b1", 0.0);
        },
    );
}

#[test]
fn a_failed_reread_of_the_account_that_signed_out_never_fails_the_next_accounts_chat() {
    let reads = Rc::new(Cell::new(0));
    let counted = reads.clone();
    late_after_switch(
        "reload",
        move |r| match r.url.contains("/transcript") {
            true if counted.replace(counted.get() + 1) > 0 => reply(500, json!({ "error": { "code": "X", "message": "no" } })),
            _ => empty(),
        },
        |w| {
            let id = streaming(w);
            push(w, id, status(204));
        },
        |w| {
            thread(w, "b1", 2.0);
        },
    );
}

#[test]
fn a_renewed_token_for_the_old_accounts_resume_never_follows_a_run_in_the_next_accounts_chat() {
    late_after_switch(
        "follow",
        |_| empty(),
        |w| {
            let id = streaming(w);
            push(w, id, token("하는 중", 1.0));
            push(w, id, frame(json!({ "type": "token", "text": "" }), 2.0, "job-1"));
            push(w, id, super::session_tests::cut());
        },
        |w| {
            expire(w);
            thread(w, "b1", 2.0);
        },
    );
}

#[test]
fn a_renewed_token_for_the_old_accounts_resend_never_posts_into_the_next_accounts_chat() {
    late_after_switch(
        "resend",
        |_| empty(),
        |w| {
            let id = streaming(w);
            push(w, id, status(401));
        },
        |w| {
            thread(w, "b1", 2.0);
        },
    );
}

#[test]
fn a_renewed_token_for_the_old_accounts_send_never_posts_into_the_next_accounts_chat() {
    late_after_switch(
        "send",
        |_| empty(),
        |w| {
            thread(w, "b1", 0.0);
        },
        |w| {
            expire(w);
            send(w, "b1", "이전 계정");
            thread(w, "b1", 1.0);
        },
    );
}

fn next_streams(w: &mut World) -> u64 {
    send(w, "b1", "다음 계정의 글");
    let id = thread(w, "b1", 1.0);
    assert_eq!(w.app.chat().sessions.of("b1").stream, 1);
    id
}

#[test]
fn a_late_send_of_the_old_account_posts_nothing_while_the_next_account_streams_with_the_same_count() {
    late_into(
        "send while the next account streams",
        |_| empty(),
        |w| {
            let id = streaming(w);
            push(w, id, done_frame(1.0));
        },
        |w| {
            expire(w);
            send(w, "b1", "이전 계정의 글");
            thread(w, "b1", 2.0);
        },
        |w| {
            next_streams(w);
        },
    );
}

#[test]
fn a_late_resend_of_the_old_account_posts_nothing_while_the_next_account_must_resend_with_the_same_count() {
    late_into(
        "resend while the next account must resend",
        |_| empty(),
        |w| {
            let id = streaming(w);
            push(w, id, status(401));
        },
        |w| {
            thread(w, "b1", 2.0);
        },
        |w| {
            let id = next_streams(w);
            push(w, id, status(401));
        },
    );
}

#[test]
fn a_late_card_answer_of_the_old_account_follows_nothing_while_the_next_account_streams_with_the_same_count() {
    let c: Json = serde_json::from_str(CARDS[0].1).unwrap();
    let surface = c["surfaceId"].as_str().unwrap().to_string();
    late_into(
        "card answer while the next account streams",
        |r| match r.url.contains("/approvals/") {
            true => reply(202, json!({ "data": {} })),
            false => empty(),
        },
        |w| {
            let id = streaming(w);
            let a2ui = json!({ "type": "a2ui", "kind": c["kind"], "surfaceId": c["surfaceId"], "messages": c["messages"] });
            push(w, id, frame(a2ui, 1.0, "job-1"));
            push(w, id, frame(json!({ "type": "done", "operation": null, "awaiting": "choice" }), 2.0, "job-1"));
        },
        |w| {
            begin(w, "chatAnswer", &[s("b1"), s(&surface), s("ready"), Vec::<String>::new().to_value()]);
            thread(w, "b1", 2.0);
        },
        |w| {
            next_streams(w);
        },
    );
}

#[test]
fn a_card_answer_of_the_account_that_signed_out_never_reopens_or_follows_in_the_next_accounts_chat() {
    let c: Json = serde_json::from_str(CARDS[0].1).unwrap();
    let surface = c["surfaceId"].as_str().unwrap().to_string();
    for answer in [
        reply(202, json!({ "data": {} })),
        reply(410, json!({ "error": { "code": "APPROVAL_EXPIRED", "message": "no" } })),
    ] {
        let c = c.clone();
        let surface = surface.clone();
        late_after_switch(
            "answering",
            move |r| match r.url.contains("/approvals/") {
                true => answer.clone(),
                false => empty(),
            },
            move |w| {
                let id = streaming(w);
                let a2ui = json!({ "type": "a2ui", "kind": c["kind"], "surfaceId": c["surfaceId"], "messages": c["messages"] });
                push(w, id, frame(a2ui, 1.0, "job-1"));
                push(w, id, frame(json!({ "type": "done", "operation": null, "awaiting": "choice" }), 2.0, "job-1"));
            },
            move |w| {
                begin(w, "chatAnswer", &[s("b1"), s(&surface), s("ready"), Vec::<String>::new().to_value()]);
                thread(w, "b1", 2.0);
            },
        );
    }
}

#[test]
fn an_upload_of_the_account_that_signed_out_never_sends_or_fails_in_the_next_accounts_chat() {
    for code in [201, 500] {
        late_after_switch(
            "uploading",
            move |r| match r.url.contains("/sources") {
                true => reply(code, json!({ "data": { "id": "s9" }, "error": { "code": "X", "message": "no" } })),
                false => empty(),
            },
            |w| {
                thread(w, "b1", 0.0);
                stage_file(w, "b1");
            },
            |w| {
                send(w, "b1", "이전 계정");
                thread(w, "b1", 1.0);
            },
        );
    }
}

#[test]
fn a_stop_clear_or_consent_of_the_account_that_signed_out_never_lands_in_the_next_accounts_chat() {
    for source in ["chatStop", "chatClear", "chatGrant"] {
        late_after_switch(
            source,
            |r| match r.method.as_str() {
                "GET" => empty(),
                _ => reply(200, json!({ "data": { "status": "CANCELLED", "resumable": false } })),
            },
            |w| {
                streaming(w);
            },
            move |w| begin(w, source, &[s("b1")]),
        );
    }
}

#[test]
fn an_older_page_or_quick_start_of_the_account_that_signed_out_never_lands_in_the_next_accounts_chat() {
    late_after_switch(
        "older",
        |r| match r.url.contains("cursor=") {
            true => page(vec![turn("o0", "이전 계정의 옛 대화", "옛 답", 1.0)], None, Json::Null),
            false => page(vec![turn("o1", "이전 계정", "이전 답", 1.0)], Some("c1"), Json::Null),
        },
        |w| {
            thread(w, "b1", 0.0);
        },
        |w| begin(w, "chatOlder", &[s("b1"), n(0.0), n(1.0), s("")]),
    );
    late_after_switch(
        "quick start",
        |_| empty(),
        |w| {
            thread(w, "b1", 0.0);
        },
        |w| {
            let args = [
                s("b1"),
                s("link"),
                s(""),
                s("https://toss.im/x"),
                s(""),
                Value::Bool(false),
                s("d1"),
                s(""),
                s(""),
                n(1.0),
            ];
            begin(w, "chatQuickStart", &args);
        },
    );
}

#[test]
fn a_quick_sheet_read_by_the_account_that_signed_out_never_replaces_the_next_accounts_sheet() {
    let mut w = world(by_account(|r| match r.url.contains("/me/bookmarks") {
        true => list(&["p-old"]),
        false => empty(),
    }));
    w.hold = Box::new(|_| true);
    begin(&mut w, "chatQuick", &[s("b1"), s("boost")]);
    let held = w.calls.len();
    w.hold = Box::new(move |c| c < held);
    switch(&mut w);
    let sheet: crate::shapes::QuickView = super::session_tests::ask(&mut w, "chatQuick", &[s("b1"), s("boost")]);
    assert_eq!(sheet.items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["p-new"]);
    w.hold = Box::new(|_| false);
    w.settle();
    let args = [
        s("b1"),
        s("boost"),
        s("p-new"),
        s(""),
        s(""),
        Value::Bool(false),
        s("hub-profile"),
        s(""),
        s(""),
        n(1.0),
    ];
    let started: crate::shapes::DoneShapes = super::session_tests::ask(&mut w, "chatQuickStart", &args);
    assert!(started.ok, "the next account's sheet still starts from its own postings");
}

fn code_turn() -> Json {
    let mut t = turn("c1", "코드로 만들어 줘", "열었어요", 2.0);
    t["events"] = json!([
        { "type": "codeSession", "sessionId": "cs1", "title": "포트폴리오 사이트", "status": "active", "createdAt": "x", "seq": 1, "at": "x" },
        { "type": "token", "text": "열었어요", "seq": 2, "at": "x" }
    ]);
    t
}

fn code_status_of(w: &mut World) -> (String, String) {
    let v = answered_view(w);
    let row = v.rows.iter().find(|r| r.kind == "codeSession").expect("a code card");
    (row.code_status.clone(), row.label.clone())
}

fn answered_view(w: &mut World) -> crate::shapes::ChatView {
    let id = thread(w, "b1", 0.0);
    answered(w, id)
}

#[test]
fn a_code_card_shows_the_sessions_current_status_not_the_one_it_was_made_with() {
    let mut w = world(|r| match r.url.contains("/code/sessions") {
        true => reply(200, json!({ "data": [{ "id": "cs1", "title": "포트폴리오 사이트", "status": "completed" }] })),
        false => page(vec![code_turn()], None, Json::Null),
    });
    assert_eq!(code_status_of(&mut w), ("completed".to_string(), "완료".to_string()));
}

#[test]
fn a_cancelled_code_card_reads_the_outcome_instead_of_idle() {
    let mut w = world(|r| match r.url.contains("/code/sessions") {
        true => reply(
            200,
            json!({ "data": [{ "id": "cs1", "title": "포트폴리오 사이트", "status": "idle", "outcome": "cancelled" }] }),
        ),
        false => page(vec![code_turn()], None, Json::Null),
    });
    assert_eq!(code_status_of(&mut w), ("cancelled".to_string(), "취소됨".to_string()));
}

#[test]
fn a_failed_sessions_read_leaves_the_card_with_the_status_it_has() {
    let mut w = world(|r| match r.url.contains("/code/sessions") {
        true => reply(500, json!({ "error": { "code": "X", "message": "no" } })),
        false => page(vec![code_turn()], None, Json::Null),
    });
    assert_eq!(code_status_of(&mut w), ("active".to_string(), "진행 중".to_string()));
}

#[test]
fn a_chat_without_a_code_card_never_reads_the_sessions() {
    let reads = Rc::new(Cell::new(0));
    let counted = reads.clone();
    let mut w = world(move |r| {
        if r.url.contains("/code/sessions") {
            counted.set(counted.get() + 1);
        }
        page(vec![turn("o1", "안녕", "네", 1.0)], None, Json::Null)
    });
    answered_view(&mut w);
    assert_eq!(reads.get(), 0);
}
