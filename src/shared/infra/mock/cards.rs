use exact_runner::Message;
use serde_json::{json, Value};

use crate::shared::utils::time::iso_string;

fn site_submit_field(label: &str, value: &str, kind: &str) -> Value {
    json!({ "label": label, "value": value, "kind": kind })
}

pub(super) fn site_submit_fields(count: usize) -> Vec<Value> {
    match count {
        4 => vec![
            site_submit_field("이름", "김푸시", "text"),
            site_submit_field("희망 직무", "백엔드", "select"),
            site_submit_field("이력서", "이력서.pdf", "file"),
            site_submit_field("비밀번호", "••••", "secret"),
        ],
        7 => vec![
            site_submit_field("이름", "김푸시", "text"),
            site_submit_field("희망 직무", "백엔드", "select"),
            site_submit_field("경력", "3년", "text"),
            site_submit_field("이메일", "push@example.co.kr", "text"),
            site_submit_field("전화번호", "010-1234-5678", "text"),
            site_submit_field("이력서", "이력서.pdf", "file"),
            site_submit_field("비밀번호", "••••", "secret"),
        ],
        _ => vec![],
    }
}

fn site_submit_rows(fields: &[Value]) -> Vec<Value> {
    let mut rows = vec![
        json!({ "label": "사이트", "value": "https://example.co.kr/apply/123" }),
        json!({ "label": "누를 버튼", "value": "지원하기" }),
    ];
    rows.extend(fields.iter().map(|field| json!({ "label": field["label"], "value": field["value"] })));
    rows.push(json!({
        "label": "되돌릴 수 없어요",
        "value": "누르면 사이트에 바로 보내져요. 보낸 뒤에는 여기서 취소할 수 없어요."
    }));
    rows
}

pub(super) const SITE_SUBMIT_TITLE: &str = "사이트에서 제출해요";
pub(super) const SITE_SUBMIT_SUMMARY: &str = "지원서를 보내기 전에 한 번 더 확인해 주세요.";

fn site_submit_card(id: &str, i: i64, fields: Vec<Value>, with_rows: bool, summary: &str) -> Value {
    let rows = with_rows.then(|| site_submit_rows(&fields));
    let mut card = json!({
        "type": "approval",
        "id": id,
        "kind": "TOOL_ACTION",
        "title": SITE_SUBMIT_TITLE,
        "summary": summary,
        "toolName": "site_submit",
        "args": {
            "i": i,
            "label": "지원하기",
            "url": "https://example.co.kr/apply/123",
            "fields": fields,
        },
        "options": [
            { "id": "approve", "label": "실행" },
            { "id": "reject", "label": "닫기" }
        ],
    });
    if let Some(rows) = rows {
        card["rows"] = json!(rows);
    }
    card
}

pub(super) fn site_submit_turn(id: &str, i: i64, fields: Vec<Value>, with_rows: bool, summary: &str, now: f64) -> Value {
    let at = iso_string(now);
    let mut card = site_submit_card(id, i, fields, with_rows, summary);
    card["seq"] = json!(1);
    card["at"] = json!(&at);
    json!({
        "id": format!("turn-{id}"),
        "status": "DONE",
        "createdAt": &at,
        "user": { "messageId": format!("turn-{id}-u"), "text": "지원서를 내 줘", "attachments": [] },
        "answer": null,
        "events": [card],
        "assistant": null
    })
}

pub(super) fn site_submit_frames(at: &str) -> Vec<Message> {
    let frames = vec![
        site_submit_card("mock-site-4", 3, site_submit_fields(4), true, SITE_SUBMIT_SUMMARY),
        site_submit_card("mock-site-7", 7, site_submit_fields(7), true, SITE_SUBMIT_SUMMARY),
        site_submit_card("mock-site-0", 0, site_submit_fields(0), true, SITE_SUBMIT_SUMMARY),
        site_submit_card("mock-site-no-rows", 3, site_submit_fields(4), false, SITE_SUBMIT_TITLE),
        json!({ "type": "done", "operation": null, "awaiting": "approval" }),
    ];
    frames
        .into_iter()
        .enumerate()
        .map(|(i, mut frame)| {
            let fields = frame.as_object_mut().expect("an object");
            fields.insert("seq".into(), json!(i as f64 + 1.0));
            fields.insert("at".into(), json!(at));
            fields.insert("turn".into(), json!("mock-site-submit-turn"));
            Message {
                data: frame.to_string(),
                ..Message::default()
            }
        })
        .collect()
}

fn evidence_choice(id: &str, evidence_id: &str, summary: &str) -> Value {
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
        "evidenceId": evidence_id,
        "summary": summary
    })
}

pub(super) fn evidence_turn(now: f64) -> Value {
    let at = iso_string(now);
    let mut event = evidence_choice(
        "mock-evidence-1",
        "mock-career-1",
        "Code 세션에서 로그인 흐름을 고쳤어요. 저장소: example.com/ada/app PR: https://example.com/ada/app/pull/7 바뀐 파일 2개: src/a.ts, src/b.ts",
    );
    event["seq"] = json!(1);
    event["at"] = json!(&at);
    json!({
        "id": "turn-push-evidence",
        "status": "DONE",
        "createdAt": &at,
        "user": { "messageId": "turn-push-evidence-u", "text": "Code 결과 정리해 줘", "attachments": [] },
        "answer": null,
        "events": [event],
        "assistant": null
    })
}

pub(super) fn a2ui_event(kind: &str, surface_id: &str, component: Value, seq: u64, at: &str) -> Value {
    json!({
        "type": "a2ui",
        "kind": kind,
        "surfaceId": surface_id,
        "messages": [
            { "version": "v0.9.1", "createSurface": { "surfaceId": surface_id, "catalogId": "https://push.app/a2ui/catalogs/push/v1/catalog.json" } },
            { "version": "v0.9.1", "updateComponents": { "surfaceId": surface_id, "components": [component] } },
            { "version": "v0.9.1", "updateDataModel": { "surfaceId": surface_id, "path": "/", "value": {} } }
        ],
        "seq": seq,
        "at": at
    })
}

pub(crate) const OPEN_CODE_SURFACE_ID: &str = "mock-open-code-choice";

pub(crate) fn open_code_event(seq: u64, at: &str) -> Value {
    let id = OPEN_CODE_SURFACE_ID;
    json!({
        "type": "a2ui",
        "kind": "choice",
        "surfaceId": id,
        "messages": [
            { "version": "1.0", "createSurface": { "surfaceId": id, "catalogId": "https://push.app/a2ui/catalogs/push/v1/catalog.json" } },
            { "version": "1.0", "updateComponents": { "surfaceId": id, "components": [{
                "id": "root",
                "component": "PushChoice",
                "questions": [{
                    "id": "q",
                    "title": "이 기획서로 Code에서 만들까요?",
                    "choices": [
                        { "id": "code", "label": "Code로 만들기" },
                        { "id": "close", "label": "닫기" }
                    ]
                }],
                "answer": "pick",
                "open": { "@path": "/open" },
                "picked": { "@path": "/picked" },
                "selected": { "@path": "/selected" }
            }] } },
            { "version": "1.0", "updateDataModel": { "surfaceId": id, "path": "/", "value": {
                "open": true,
                "picked": [],
                "selected": { "q": [] }
            } } }
        ],
        "seq": seq,
        "at": at
    })
}

fn stage_change_card(id: &str) -> Value {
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
            "note": "면접 일정 조율"
        },
        "options": [
            { "id": "approve", "label": "실행" },
            { "id": "reject", "label": "닫기" }
        ],
        "rows": [
            { "label": "지원", "value": "백엔드 엔지니어" },
            { "label": "단계", "value": "서류 심사 → 면접" },
            { "label": "메모", "value": "면접 일정 조율" }
        ]
    })
}

pub(super) fn stage_change_turn(now: f64) -> Value {
    let at = iso_string(now);
    let mut card = stage_change_card("mock-stage-card");
    let fields = card.as_object_mut().expect("an object");
    fields.insert("seq".into(), json!(2));
    fields.insert("at".into(), json!(&at));
    fields.insert("turn".into(), json!("turn-mock-stage-change"));
    json!({
        "id": "turn-mock-stage-change",
        "status": "DONE",
        "createdAt": &at,
        "user": { "messageId": "turn-mock-stage-change-u", "text": "지원 단계를 면접으로 바꿔 줘", "attachments": [] },
        "answer": null,
        "events": [
            { "type": "status", "text": "답을 기다리고 있어요", "phase": "waiting", "since": &at, "for": "answer", "cardId": "mock-stage-card", "seq": 1, "at": &at },
            card,
            { "type": "done", "operation": null, "awaiting": "approval", "seq": 3, "at": &at }
        ],
        "assistant": null
    })
}

pub(super) fn tool_error_turn(now: f64) -> Value {
    let at = iso_string(now);
    let reply = "일정을 불러오지 못했어요. 잠시 뒤에 다시 시도해 주세요.";
    json!({
        "id": "turn-mock-tool-error",
        "status": "DONE",
        "createdAt": &at,
        "user": { "messageId": "turn-mock-tool-error-u", "text": "Show my schedule for this week.", "attachments": [] },
        "answer": null,
        "events": [
            { "type": "tool", "name": "read", "state": "err", "summary": "일정 읽기", "result": { "error": "VALIDATION_ERROR" }, "seq": 1, "at": &at },
            { "type": "token", "text": reply, "seq": 2, "at": &at },
            { "type": "done", "operation": null, "seq": 3, "at": &at }
        ],
        "assistant": { "messageId": "turn-mock-tool-error-a", "text": reply, "sources": [] }
    })
}

pub(super) fn open_code_turn(now: f64) -> Value {
    let at = iso_string(now);
    let plan = "# 포트폴리오 사이트\n\n첫 화면에 이름과 대표 프로젝트를 보여 줘요.";
    json!({
        "id": "turn-mock-open-code",
        "status": "DONE",
        "createdAt": &at,
        "user": { "messageId": "turn-mock-open-code-u", "text": "포트폴리오 사이트 만들어 줘", "attachments": [] },
        "answer": null,
        "events": [
            { "type": "token", "text": plan, "seq": 1, "at": &at },
            { "type": "status", "text": "답을 기다리고 있어요", "phase": "waiting", "since": &at, "for": "answer", "cardId": OPEN_CODE_SURFACE_ID, "seq": 2, "at": &at },
            open_code_event(3, &at),
            { "type": "done", "operation": null, "seq": 4, "at": &at }
        ],
        "assistant": { "messageId": "turn-mock-open-code-a", "text": plan, "sources": [] }
    })
}
