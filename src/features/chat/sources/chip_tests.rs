use exact_runner::{Outcome, Value};
use serde_json::{json, Value as Json};

use super::session_tests::{ask, empty, frame, push, s, send, thread};
use crate::app::world::{World, NOW};
use crate::shapes::{self, ContractValue};
use crate::shared::testing::reply;

const WAITING: &str = "Code에 보내기 · 확인을 기다리는 중";
const CARD: &str = "card-code";

fn waiting_status() -> Json {
    json!({ "type": "status", "text": WAITING, "phase": "waiting", "since": "2026-11-25T21:00:00Z", "for": "answer", "cardId": CARD })
}

fn tool(state: &str, status: &str, summary: &str) -> Json {
    json!({ "type": "tool", "name": "open_code_session", "state": state, "status": status, "summary": summary, "label": "코드 세션을 여는 중" })
}

fn card() -> Json {
    json!({
        "type": "approval", "id": CARD, "kind": "TOOL_ACTION", "title": "이 내용을 Code에 보내요",
        "summary": "이 내용을 Code에 보내요", "toolName": "open_code_session",
        "args": { "i": 0, "label": "", "url": "", "fields": [] },
        "options": [{ "id": "approve", "label": "Code에 보내기" }, { "id": "reject", "label": "닫기" }],
        "rows": [{ "label": "제목", "value": "이력서 검토" }]
    })
}

struct Chat {
    w: World,
    stream: u64,
    seq: f64,
}

impl Chat {
    fn with_an_open_card() -> (Chat, shapes::ChatView) {
        let session = json!({ "accessToken": "old", "refreshToken": "r1", "accessExpiresAt": NOW + 600_000.0 }).to_string();
        let mut w = World::new(&[("session", session)], |r| {
            Some(if r.url.contains("/approvals/") {
                let status = if String::from_utf8_lossy(&r.body).contains("approve") {
                    "APPROVED"
                } else {
                    "REJECTED"
                };
                reply(202, json!({ "data": { "id": CARD, "status": status, "jobId": "job-1" } }))
            } else {
                empty()
            })
        });
        thread(&mut w, "b1", 0.0);
        send(&mut w, "b1", "Code에 보내 줘");
        let stream = thread(&mut w, "b1", 1.0);
        let mut chat = Chat { w, stream, seq: 0.0 };
        chat.hears(tool("run", "running", ""));
        chat.hears(waiting_status());
        let v = chat.hears(card());
        chat.hears(json!({ "type": "done", "operation": null, "awaiting": "approval" }));
        (chat, v)
    }

    fn hears(&mut self, body: Json) -> shapes::ChatView {
        self.seq += 1.0;
        let outcome: Outcome = frame(body, self.seq, "job-1");
        push(&mut self.w, self.stream, outcome)
    }

    fn answers(&mut self, option: &str) -> shapes::ChatView {
        let v = ask(&mut self.w, "chatAnswer", &[s("b1"), s(CARD), s(option), Vec::<String>::new().to_value()]);
        self.stream = thread(&mut self.w, "b1", 2.0);
        assert!(self.w.paths().iter().any(|path| path.contains("/approvals/")));
        v
    }
}

fn tools(v: &shapes::ChatView) -> Vec<String> {
    v.rows
        .iter()
        .flat_map(|row| row.tool.iter().map(|tool| format!("{} {}", tool.state, tool.line)))
        .collect()
}

#[test]
fn an_open_card_keeps_saying_that_it_waits() {
    let (_, v) = Chat::with_an_open_card();
    assert_eq!(v.status, WAITING);
    assert_eq!(tools(&v), [" 코드 세션을 여는 중"]);
}

#[test]
fn an_answered_card_no_longer_says_it_waits_even_when_the_wait_is_heard_again() {
    for option in ["approve", "reject"] {
        let (mut chat, _) = Chat::with_an_open_card();
        assert_ne!(chat.answers(option).status, WAITING, "{option}");
        assert_ne!(chat.hears(waiting_status()).status, WAITING, "{option}");
    }
}

#[test]
fn a_card_the_person_closed_leaves_no_row_about_opening_the_session() {
    let (mut chat, _) = Chat::with_an_open_card();
    chat.answers("reject");
    let v = chat.hears(tool("err", "cancelled", "취소"));
    assert!(tools(&v).is_empty(), "{:?}", tools(&v));
}

#[test]
fn an_approved_card_shows_what_happened_to_the_session() {
    for (state, status, summary, row) in [
        ("ok", "done", "코드 세션을 열었어요", "done 코드 세션을 열었어요"),
        ("err", "failed", "코드 세션을 열지 못했어요", "failed 코드 세션을 열지 못했어요"),
    ] {
        let (mut chat, _) = Chat::with_an_open_card();
        chat.answers("approve");
        let v = chat.hears(tool(state, status, summary));
        assert_eq!(tools(&v), [row]);
    }
}
