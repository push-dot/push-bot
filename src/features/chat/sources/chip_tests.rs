use exact_runner::{Outcome, Value};
use serde_json::{json, Value as Json};

use super::session_tests::{answered, ask, empty, frame, page, push, s, send, thread, turn, AT};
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

const APPROVE: &str = "Code에 보내기";

fn surface(id: &str) -> Json {
    let real = include_str!("../../a2ui/fixtures/v1.0/approval-tool.json")
        .replace("00000000-0000-4000-8000-00000000c0de", id)
        .replace("실행", APPROVE);
    let real: Json = serde_json::from_str(&real).unwrap();
    json!({ "type": "a2ui", "kind": real["kind"], "surfaceId": id, "messages": real["messages"] })
}

fn stored_surface(id: &str, picked: &[&str]) -> Json {
    let mut card = surface(id);
    card["messages"][2]["updateDataModel"]["value"] = json!({ "open": false, "picked": picked, "selected": { "q": [] } });
    card
}

fn legacy_card() -> Json {
    json!({
        "type": "approval", "id": CARD, "kind": "TOOL_ACTION", "title": "이 내용을 Code에 보내요",
        "summary": "이 내용을 Code에 보내요", "toolName": "open_code_session",
        "args": { "i": 0, "label": "", "url": "", "fields": [] },
        "options": [{ "id": "approve", "label": APPROVE }, { "id": "reject", "label": "닫기" }],
        "rows": [{ "label": "제목", "value": "이력서 검토" }]
    })
}

fn both_cards() -> [Json; 2] {
    [surface(CARD), legacy_card()]
}

fn reopened(mut events: Vec<Json>, option: &str) -> shapes::ChatView {
    for (seq, event) in events.iter_mut().enumerate() {
        event["seq"] = json!(seq + 1);
        event["at"] = json!(AT);
    }
    let mut stored = turn("job-1", "Code에 보내 줘", "", 1.0);
    stored["events"] = Json::Array(events);
    stored["assistant"] = Json::Null;
    stored["answer"] = json!({ "approvalId": CARD, "optionId": option });
    let session = json!({ "accessToken": "old", "refreshToken": "r1", "accessExpiresAt": NOW + 600_000.0 }).to_string();
    let mut w = World::new(&[("session", session)], move |r| {
        Some(if r.url.contains("/transcript") {
            page(vec![stored.clone()], None, Json::Null)
        } else {
            empty()
        })
    });
    let id = thread(&mut w, "b1", 0.0);
    answered(&w, id)
}

struct Chat {
    w: World,
    stream: u64,
    seq: f64,
    turn: &'static str,
}

impl Chat {
    fn with_an_open_card(card: Json) -> (Chat, shapes::ChatView) {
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
        let mut chat = Chat {
            w,
            stream,
            seq: 0.0,
            turn: "job-1",
        };
        chat.hears(tool("run", "running", ""));
        chat.hears(waiting_status());
        let v = chat.hears(card);
        chat.hears(json!({ "type": "done", "operation": null, "awaiting": "approval" }));
        (chat, v)
    }

    fn hears(&mut self, body: Json) -> shapes::ChatView {
        self.seq += 1.0;
        let outcome: Outcome = frame(body, self.seq, self.turn);
        push(&mut self.w, self.stream, outcome)
    }

    fn answers(&mut self, option: &str) -> shapes::ChatView {
        let v = ask(&mut self.w, "chatAnswer", &[s("b1"), s(CARD), s(option), Vec::<String>::new().to_value()]);
        self.stream = thread(&mut self.w, "b1", 2.0);
        self.turn = "job-2";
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
    for card in both_cards() {
        let (_, v) = Chat::with_an_open_card(card);
        assert_eq!(v.status, WAITING);
        assert_eq!(tools(&v), [" 코드 세션을 여는 중"]);
    }
}

#[test]
fn an_answered_card_no_longer_says_it_waits_even_when_the_wait_is_heard_again() {
    for option in ["approve", "reject"] {
        for card in both_cards() {
            let (mut chat, _) = Chat::with_an_open_card(card);
            assert_ne!(chat.answers(option).status, WAITING, "{option}");
            assert_ne!(chat.hears(waiting_status()).status, WAITING, "{option}");
        }
    }
}

#[test]
fn a_card_the_person_closed_leaves_no_row_about_opening_the_session() {
    for card in both_cards() {
        let (mut chat, _) = Chat::with_an_open_card(card);
        let v = chat.answers("reject");
        assert!(tools(&v).is_empty(), "{:?}", tools(&v));
        let v = chat.hears(tool("err", "cancelled", "취소"));
        assert!(tools(&v).is_empty(), "{:?}", tools(&v));
    }
}

#[test]
fn an_approved_card_shows_what_happened_to_the_session() {
    for (state, status, summary, row) in [
        ("ok", "done", "코드 세션을 열었어요", "done 코드 세션을 열었어요"),
        ("err", "failed", "코드 세션을 열지 못했어요", "failed 코드 세션을 열지 못했어요"),
    ] {
        for card in both_cards() {
            let (mut chat, _) = Chat::with_an_open_card(card);
            chat.answers("approve");
            let v = chat.hears(tool(state, status, summary));
            assert_eq!(tools(&v), [row]);
        }
    }
}

#[test]
fn a_closed_card_opened_again_waits_for_nothing_and_shows_no_row() {
    let v = reopened(
        vec![
            tool("run", "running", ""),
            waiting_status(),
            stored_surface(CARD, &["reject"]),
            tool("err", "cancelled", "취소"),
        ],
        "reject",
    );
    assert_eq!((v.status.as_str(), v.answerable.as_str()), ("", ""));
    assert!(tools(&v).is_empty(), "{:?}", tools(&v));
}

#[test]
fn with_two_cards_in_a_turn_only_the_answered_one_loses_its_wait_and_its_row() {
    let other = json!({ "type": "tool", "name": "create_calendar_event", "state": "run", "status": "running", "summary": "", "label": "일정을 추가하는 중" });
    let waits = |id: &str| json!({ "type": "status", "text": format!("{id} 기다려요"), "phase": "waiting", "cardId": id });
    for (first, second, open, row) in [
        (stored_surface("card-a", &["reject"]), surface("card-b"), "card-b", " 일정을 추가하는 중"),
        (surface("card-a"), stored_surface("card-b", &["reject"]), "card-a", " 코드 세션을 여는 중"),
    ] {
        let v = reopened(vec![tool("run", "running", ""), first, other.clone(), second, waits(open)], "reject");
        assert_eq!(v.answerable, open);
        assert_eq!(tools(&v), [row]);
    }
}
