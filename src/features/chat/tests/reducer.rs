use serde_json::{json, Value as Json};

use crate::features::chat::types::date_ms;
use crate::features::chat::{
    empty_chat, empty_chat_in, event_of, reduce, Attachment, Awaiting, ChatAction, ChatItem, ChatState, HandoverStatus, Link, Run, RunNotice, RunStatus,
    ToolItem, ToolState,
};
use crate::shared::utils::time::iso_string;

const T0_ISO: &str = "2026-11-25T21:00:00Z";

fn t0() -> f64 {
    date_ms(T0_ISO)
}

pub fn iso(ms: f64) -> String {
    iso_string(t0() + ms)
}

pub fn ev_in(seq: f64, body: Json, turn: &str) -> ChatAction {
    let mut event = body;
    let fields = event.as_object_mut().unwrap();
    fields.insert("seq".into(), json!(seq));
    fields.insert("at".into(), json!(iso(seq * 1_000.0)));
    fields.insert("turn".into(), json!(turn));
    ChatAction::Frame(event_of(&event).unwrap())
}

fn ev(seq: f64, body: Json) -> ChatAction {
    ev_in(seq, body, "turn-1")
}

pub fn send() -> ChatAction {
    ChatAction::Send {
        id: "u1".into(),
        text: "안녕".into(),
        at: t0(),
        chips: None,
    }
}

pub fn run(actions: &[ChatAction], from: ChatState) -> ChatState {
    actions.iter().fold(from, |s, a| reduce(&s, a))
}

pub fn texts(s: &ChatState) -> Vec<String> {
    s.items
        .iter()
        .filter_map(|i| match i {
            ChatItem::AgentText { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn types(s: &ChatState) -> Vec<&'static str> {
    s.items.iter().map(ChatItem::type_name).collect()
}

#[test]
fn updates_a_running_tool_in_place_when_it_finishes() {
    let s = run(
        &[
            send(),
            ev(
                1.0,
                json!({ "type": "tool", "name": "read_posting", "state": "run", "summary": "공고 읽는 중" }),
            ),
            ev(2.0, json!({ "type": "token", "text": "읽고 있어요" })),
            ev(
                3.0,
                json!({ "type": "tool", "name": "read_posting", "state": "ok", "summary": "공고 읽음", "resultLine": "필수 3 · 우대 2" }),
            ),
        ],
        empty_chat(),
    );
    assert_eq!(types(&s), ["user", "tool", "agentText"]);
    let ChatItem::Tool(tool) = &s.items[1] else { panic!() };
    assert_eq!(
        (tool.state, tool.action.as_str(), tool.result.as_deref()),
        (ToolState::Ok, "공고 읽음", Some("필수 3 · 우대 2"))
    );
}

#[test]
fn a_profile_change_line_offers_its_undo_and_the_next_tokens_start_a_new_line() {
    let s = run(
        &[
            send(),
            ev(
                1.0,
                json!({ "type": "tool", "name": "update_my_profile", "state": "run", "summary": "프로필 고치는 중" }),
            ),
            ev(
                2.0,
                json!({ "type": "tool", "name": "update_my_profile", "state": "ok", "summary": "프로필 고침", "result": { "changeId": "c1" } }),
            ),
            ev(3.0, json!({ "type": "token", "text": "고쳤어요" })),
        ],
        empty_chat_in("ko"),
    );
    let undos: Vec<(&str, String)> = s
        .items
        .iter()
        .map(|i| match i {
            ChatItem::AgentText { undo, .. } => ("agentText", undo.clone().unwrap_or_default()),
            other => (other.type_name(), String::new()),
        })
        .collect();
    assert_eq!(
        undos,
        [
            ("user", String::new()),
            ("tool", String::new()),
            ("agentText", "c1".into()),
            ("agentText", String::new())
        ]
    );
    assert_eq!(texts(&s), ["프로필을 고쳤어요.", "고쳤어요"]);
    let failed = run(
        &[
            send(),
            ev(
                1.0,
                json!({ "type": "tool", "name": "update_my_profile", "state": "err", "summary": "x", "result": { "changeId": "c2", "error": "no" } }),
            ),
        ],
        empty_chat_in("ko"),
    );
    assert!(!failed.items.iter().any(|i| matches!(i, ChatItem::AgentText { .. })));
    let blank = run(
        &[
            send(),
            ev(
                1.0,
                json!({ "type": "tool", "name": "update_my_profile", "state": "ok", "summary": "x", "result": { "changeId": "" } }),
            ),
        ],
        empty_chat(),
    );
    assert!(!blank.items.iter().any(|i| matches!(i, ChatItem::AgentText { .. })));
}

#[test]
fn takes_the_run_start_from_the_status_frame_so_a_reopened_chat_shows_the_real_elapsed_time() {
    let follow = ChatAction::Follow {
        turn: Some("turn-1".into()),
        after: Some(0.0),
        at: t0() + 9_000.0,
        send: false,
    };
    let s = run(
        &[
            follow,
            ev(1.0, json!({ "type": "status", "text": "강화 중", "phase": "working", "since": iso(5_000.0) })),
        ],
        empty_chat(),
    );
    let Run::Running { started_at, status, .. } = &s.run else { panic!() };
    assert_eq!(
        (*started_at, status.clone()),
        (
            t0() + 5_000.0,
            Some(RunStatus {
                text: "강화 중".into(),
                ahead: None
            })
        )
    );
    let queued = reduce(
        &s,
        &ev(
            2.0,
            json!({ "type": "status", "text": "대기 중", "phase": "queued", "since": iso(5_000.0), "ahead": 2 }),
        ),
    );
    let Run::Running { started_at, status, .. } = &queued.run else { panic!() };
    assert_eq!(
        (*started_at, status.clone()),
        (
            t0() + 5_000.0,
            Some(RunStatus {
                text: "대기 중".into(),
                ahead: Some(2.0)
            })
        )
    );
    let waiting = reduce(
        &s,
        &ev(
            2.0,
            json!({ "type": "status", "text": "답을 기다려요", "phase": "waiting", "since": iso(20_000.0), "for": "answer", "cardId": "a1" }),
        ),
    );
    let Run::Running { started_at, waiting_on, .. } = &waiting.run else {
        panic!()
    };
    assert_eq!((*started_at, waiting_on.as_deref()), (t0() + 5_000.0, Some("a1")));
}

#[test]
fn a_later_status_in_the_same_turn_keeps_the_earlier_start_and_a_new_send_starts_again() {
    let s = run(
        &[
            send(),
            ev(1.0, json!({ "type": "status", "text": "생각 중", "phase": "thinking", "since": iso(0.0) })),
            ev(2.0, json!({ "type": "status", "text": "답하는 중", "phase": "working", "since": iso(4_000.0) })),
        ],
        empty_chat(),
    );
    let Run::Running { started_at, .. } = &s.run else { panic!("running") };
    assert_eq!(*started_at, t0());
    let next = reduce(
        &s,
        &crate::features::chat::ChatAction::Send {
            id: "u2".into(),
            text: "다음".into(),
            at: t0() + 10_000.0,
            chips: None,
        },
    );
    let Run::Running { started_at, .. } = &next.run else { panic!("next") };
    assert_eq!(*started_at, t0() + 10_000.0);
}

#[test]
fn appends_streamed_tokens_to_the_last_agent_line_only() {
    let s = run(
        &[
            send(),
            ev(1.0, json!({ "type": "token", "text": "좋" })),
            ev(2.0, json!({ "type": "status", "text": "생각 중", "phase": "thinking", "since": iso(0.0) })),
            ev(3.0, json!({ "type": "token", "text": "아요" })),
            ev(4.0, json!({ "type": "tool", "name": "read_resume", "state": "ok", "summary": "이력서 읽음" })),
            ev(5.0, json!({ "type": "token", "text": "다음" })),
        ],
        empty_chat(),
    );
    assert_eq!(texts(&s), ["좋아요", "다음"]);
    assert_eq!(s.items.iter().find(|i| matches!(i, ChatItem::AgentText { .. })).unwrap().id(), "turn-1:1");
}

#[test]
fn keeps_earlier_items_as_they_were_when_appending_tokens() {
    let s = run(&[send()], empty_chat());
    let user = s.items[0].clone();
    let s = reduce(&s, &ev(1.0, json!({ "type": "token", "text": "안녕" })));
    let mid = s.items[1].clone();
    let s = reduce(&s, &ev(2.0, json!({ "type": "token", "text": "하세요" })));
    assert_eq!(s.items[0], user);
    assert_ne!(s.items[1], mid);
    assert_eq!(texts(&s), ["안녕하세요"]);
}

#[test]
fn cancel_ends_the_run_with_one_notice_line_and_the_next_send_clears_it() {
    let s = run(
        &[
            send(),
            ev(1.0, json!({ "type": "tool", "name": "fit", "state": "run", "summary": "적합도 계산 중" })),
            ev(2.0, json!({ "type": "cancelled", "resumable": false })),
            ChatAction::Stopped { resumable: true },
        ],
        empty_chat(),
    );
    assert_eq!(s.run, Run::Idle { interrupted: true });
    assert_eq!(s.items.iter().filter(|i| matches!(i, ChatItem::Notice { .. })).count(), 1);
    assert!(matches!(
        s.items.last(),
        Some(ChatItem::Notice {
            notice: RunNotice::Stopped { resumable: true },
            ..
        })
    ));
    let again = ChatAction::Send {
        id: "u2".into(),
        text: "안녕".into(),
        at: t0(),
        chips: None,
    };
    assert!(matches!(reduce(&s, &again).run, Run::Running { .. }));
}

#[test]
fn done_adds_the_worked_line_with_elapsed_seconds_and_attaches_sources() {
    let sources = vec![Attachment {
        kind: "posting".into(),
        id: "p1".into(),
        title: "백엔드 개발자".into(),
        unread_reason: None,
    }];
    let s = run(
        &[
            send(),
            ev(1.0, json!({ "type": "token", "text": "끝" })),
            ev(
                72.0,
                json!({ "type": "done", "operation": null, "sources": [{ "kind": "posting", "id": "p1", "title": "백엔드 개발자" }] }),
            ),
        ],
        empty_chat(),
    );
    assert_eq!(s.run, Run::Idle { interrupted: false });
    assert_eq!(s.link, Link::Closed);
    assert!(matches!(s.items.last(), Some(ChatItem::Worked { seconds, .. }) if *seconds == 72.0));
    assert!(matches!(&s.items[1], ChatItem::AgentText { sources: Some(got), .. } if *got == sources));
}

#[test]
fn done_that_awaits_an_answer_pauses_on_the_card_the_server_named_else_the_last_card_of_the_run() {
    let card = |seq: f64, id: &str| ev(seq, json!({ "type": "a2ui", "kind": "approval", "surfaceId": id, "messages": [] }));
    let named = run(
        &[
            send(),
            card(1.0, "a1"),
            card(2.0, "a2"),
            ev(
                3.0,
                json!({ "type": "status", "text": "답을 기다려요", "phase": "waiting", "since": iso(0.0), "for": "answer", "cardId": "a1" }),
            ),
            ev(4.0, json!({ "type": "done", "operation": null, "awaiting": "approval" })),
        ],
        empty_chat(),
    );
    assert_eq!(
        named.run,
        Run::Awaiting {
            awaiting: Some(Awaiting::Approval),
            surface_id: Some("a1".into())
        }
    );
    let unnamed = run(
        &[
            send(),
            card(1.0, "a1"),
            card(2.0, "a2"),
            ev(3.0, json!({ "type": "done", "operation": null, "awaiting": "choice" })),
        ],
        empty_chat(),
    );
    assert_eq!(
        unnamed.run,
        Run::Awaiting {
            awaiting: Some(Awaiting::Choice),
            surface_id: Some("a2".into())
        }
    );
}

#[test]
fn a_done_without_awaiting_keeps_the_open_card_the_waiting_status_named() {
    use crate::shared::infra::mock::{open_code_event, OPEN_CODE_SURFACE_ID};

    let s = run(
        &[
            send(),
            ev(
                1.0,
                json!({ "type": "status", "text": "답을 기다리고 있어요", "phase": "waiting", "since": iso(0.0), "for": "answer", "cardId": OPEN_CODE_SURFACE_ID }),
            ),
            ev(2.0, open_code_event(2, T0_ISO)),
            ev(3.0, json!({ "type": "done", "operation": null })),
        ],
        empty_chat(),
    );
    assert_eq!(
        s.run,
        Run::Awaiting {
            awaiting: None,
            surface_id: Some(OPEN_CODE_SURFACE_ID.into())
        }
    );
}

#[test]
fn a_done_without_awaiting_goes_idle_when_the_waiting_card_was_answered_or_closed() {
    use crate::shared::infra::mock::{open_code_event, OPEN_CODE_SURFACE_ID};

    let waiting = || {
        ev(
            1.0,
            json!({ "type": "status", "text": "답을 기다리고 있어요", "phase": "waiting", "since": iso(0.0), "for": "answer", "cardId": OPEN_CODE_SURFACE_ID }),
        )
    };
    let done = || ev(4.0, json!({ "type": "done", "operation": null }));
    let answered = run(
        &[
            send(),
            waiting(),
            ev(2.0, open_code_event(2, T0_ISO)),
            ChatAction::Answer {
                surface_id: OPEN_CODE_SURFACE_ID.into(),
                picked: vec!["code".into()],
                at: t0(),
            },
            done(),
        ],
        empty_chat(),
    );
    assert_eq!(answered.run, Run::Idle { interrupted: false });

    let closed = run(
        &[
            send(),
            waiting(),
            ev(2.0, open_code_event(2, T0_ISO)),
            ev(
                3.0,
                json!({
                    "type": "a2ui",
                    "kind": "choice",
                    "surfaceId": OPEN_CODE_SURFACE_ID,
                    "messages": [{
                        "version": "1.0",
                        "updateDataModel": {
                            "surfaceId": OPEN_CODE_SURFACE_ID,
                            "path": "/",
                            "value": { "open": false, "picked": ["code"], "selected": { "q": ["code"] } }
                        }
                    }]
                }),
            ),
            done(),
        ],
        empty_chat(),
    );
    assert_eq!(closed.run, Run::Idle { interrupted: false });
}

#[test]
fn merges_later_frames_of_the_same_card_into_one_surface() {
    let s = run(
        &[
            send(),
            ev(
                1.0,
                json!({ "type": "a2ui", "kind": "approval", "surfaceId": "a1", "messages": [{ "createSurface": { "surfaceId": "a1" } }, { "updateComponents": 1 }] }),
            ),
            ev(
                2.0,
                json!({ "type": "a2ui", "kind": "approval", "surfaceId": "a1", "messages": [{ "createSurface": { "surfaceId": "a1" } }, { "updateDataModel": 2 }] }),
            ),
        ],
        empty_chat(),
    );
    let surfaces: Vec<&ChatItem> = s.items.iter().filter(|i| matches!(i, ChatItem::Surface { .. })).collect();
    assert_eq!(
        surfaces,
        [&ChatItem::Surface {
            id: "a1".into(),
            kind: "approval".into(),
            messages: vec![
                json!({ "createSurface": { "surfaceId": "a1" } }),
                json!({ "updateComponents": 1 }),
                json!({ "updateDataModel": 2 })
            ],
        }]
    );
}

#[test]
fn error_ends_the_run_and_shows_the_server_error() {
    let s = run(
        &[
            send(),
            ev(
                1.0,
                json!({ "type": "error", "error": { "code": "CREDITS_SHORT", "message": "not enough credits" } }),
            ),
        ],
        empty_chat(),
    );
    assert_eq!(s.run, Run::Idle { interrupted: false });
    assert_eq!(s.link, Link::Closed);
    assert!(matches!(s.items.last(), Some(ChatItem::Error { error, .. }) if error.code == "CREDITS_SHORT"));
}

fn handover_operation(code: &str) -> Json {
    json!({
        "id": "op-1",
        "type": "BROWSER_HANDOVER",
        "status": "NEEDS_INPUT",
        "inputRequest": { "code": code, "message": "브라우저에서 마치면 눌러 주세요", "fields": [{ "name": "done", "label": "done", "type": "BOOLEAN" }] }
    })
}

#[test]
fn a_done_operation_waiting_for_handover_adds_one_card_and_tracks_its_answer() {
    let waiting = run(
        &[send(), ev(1.0, json!({ "type": "done", "operation": handover_operation("HANDOVER") }))],
        empty_chat(),
    );
    assert_eq!(types(&waiting), ["user", "worked", "handover"]);
    let sending = reduce(&waiting, &ChatAction::HandoverSend { operation_id: "op-1".into() });
    assert!(matches!(
        sending.items.last(),
        Some(ChatItem::Handover {
            status: HandoverStatus::Sending,
            ..
        })
    ));
    assert_eq!(reduce(&sending, &ChatAction::HandoverSend { operation_id: "op-1".into() }), sending);
    let done = reduce(&sending, &ChatAction::HandoverDone { operation_id: "op-1".into() });
    assert!(matches!(
        done.items.last(),
        Some(ChatItem::Handover {
            status: HandoverStatus::Done,
            ..
        })
    ));
    assert_eq!(reduce(&done, &ChatAction::HandoverDone { operation_id: "op-1".into() }), done);
}

#[test]
fn only_the_handover_input_code_adds_a_card_and_expiry_keeps_its_message() {
    let other = run(
        &[
            send(),
            ev(1.0, json!({ "type": "done", "operation": handover_operation("IMPORT_DETAILS_REQUIRED") })),
        ],
        empty_chat(),
    );
    assert!(!other.items.iter().any(|item| matches!(item, ChatItem::Handover { .. })));
    let expired = run(
        &[
            send(),
            ev(1.0, json!({ "type": "done", "operation": handover_operation("HANDOVER") })),
            ChatAction::HandoverFailed {
                operation_id: "op-1".into(),
                message: "브라우저 단계 시간이 지났어요.".into(),
                expired: true,
            },
        ],
        empty_chat(),
    );
    assert!(matches!(
        expired.items.last(),
        Some(ChatItem::Handover { status: HandoverStatus::Expired, error, .. }) if error == "브라우저 단계 시간이 지났어요."
    ));
    let retried = reduce(
        &expired,
        &ChatAction::HandoverFailed {
            operation_id: "op-1".into(),
            message: "다시 시도해 주세요.".into(),
            expired: false,
        },
    );
    assert!(matches!(
        retried.items.last(),
        Some(ChatItem::Handover {
            status: HandoverStatus::Expired,
            ..
        })
    ));
}

#[test]
fn ignores_a_frame_it_already_applied_and_anything_after_the_run_ended() {
    let once = run(
        &[
            send(),
            ev(1.0, json!({ "type": "token", "text": "안" })),
            ev(2.0, json!({ "type": "token", "text": "녕" })),
        ],
        empty_chat(),
    );
    assert_eq!(reduce(&once, &ev(2.0, json!({ "type": "token", "text": "녕" }))), once);
    assert_eq!(reduce(&once, &ev(1.0, json!({ "type": "token", "text": "안" }))), once);
    let ended = reduce(&once, &ev(3.0, json!({ "type": "done", "operation": null })));
    assert_eq!(reduce(&ended, &ev(4.0, json!({ "type": "token", "text": "늦게" }))), ended);
}

#[test]
fn follows_a_live_run_from_the_transcript_seq_without_repeating_what_the_transcript_holds() {
    let restored = ChatState {
        items: vec![ChatItem::AgentText {
            id: "turn-1:3".into(),
            text: "변경 후 ".into(),
            sources: None,
            undo: None,
            message_id: None,
        }],
        ..empty_chat()
    };
    let s = run(
        &[
            ChatAction::Follow {
                turn: Some("turn-1".into()),
                after: Some(5.0),
                at: t0(),
                send: false,
            },
            ev(5.0, json!({ "type": "token", "text": "중복" })),
            ev(6.0, json!({ "type": "token", "text": "역할" })),
            ev(7.0, json!({ "type": "done", "operation": null })),
        ],
        restored,
    );
    assert_eq!(texts(&s), ["변경 후 역할"]);
}

#[test]
fn a_code_session_frame_adds_a_card_and_updates_the_same_session_again() {
    let card = ev(
        1.0,
        json!({
            "type": "codeSession",
            "sessionId": "cs1",
            "title": "버그 수정",
            "status": "ready",
            "createdAt": "2026-12-03T00:00:00Z"
        }),
    );
    let s = run(&[send(), card.clone()], empty_chat());
    assert!(matches!(
        s.items.last(),
        Some(ChatItem::CodeSession { session_id, title, status, .. })
            if session_id == "cs1" && title == "버그 수정" && status == "ready"
    ));
    let updated = ev(
        2.0,
        json!({
            "type": "codeSession",
            "sessionId": "cs1",
            "title": "버그 수정",
            "status": "failed",
            "createdAt": "2026-12-03T00:00:00Z"
        }),
    );
    let s2 = reduce(&s, &updated);
    assert_eq!(s2.items.len(), 2);
    assert!(matches!(
        s2.items.last(),
        Some(ChatItem::CodeSession { ref status, .. }) if status == "failed"
    ));
}

fn vault_frame(request_id: &str, status: &str) -> Json {
    json!({ "type": "request_secure_input", "requestId": request_id, "kind": "login", "label": "사람인 로그인", "site": { "domain": "saramin.co.kr", "name": "사람인" }, "mode": "persistent", "identity": false, "status": status, "expiresAt": "2026-11-25T21:10:00Z" })
}

fn vault_status(s: &ChatState, request_id: &str) -> Option<String> {
    s.items.iter().find_map(|i| match i {
        ChatItem::Vault(card) if card.request_id == request_id => Some(card.status.clone()),
        _ => None,
    })
}

#[test]
fn a_vault_request_is_one_card_and_a_repeat_frame_moves_its_status() {
    let opened = run(
        &[
            send(),
            ChatAction::Follow {
                turn: None,
                after: None,
                at: t0(),
                send: true,
            },
        ],
        empty_chat(),
    );
    let s = run(&[ev(1.0, vault_frame("r1", "pending")), ev(2.0, vault_frame("r1", "done"))], opened);
    assert_eq!(s.items.iter().filter(|i| matches!(i, ChatItem::Vault(_))).count(), 1);
    assert_eq!(vault_status(&s, "r1").as_deref(), Some("done"));
}

#[test]
fn a_vault_frame_never_starts_or_stops_a_run() {
    let before = run(
        &[ChatAction::Follow {
            turn: Some("turn-1".into()),
            after: None,
            at: t0(),
            send: false,
        }],
        empty_chat(),
    );
    let after = reduce(&before, &ev(1.0, vault_frame("r1", "pending")));
    assert_eq!(after.run, before.run);
    assert_eq!(reduce(&after, &ev(2.0, vault_frame("r1", "expired"))).run, before.run);
}

#[test]
fn an_answered_card_does_not_go_back_to_pending_when_a_reload_lists_it_open() {
    let card = |status: &str| crate::features::chat::VaultCard {
        id: "vault-r1".into(),
        request_id: "r1".into(),
        flow: "secureInput".into(),
        kind: "login".into(),
        status: status.into(),
        ..Default::default()
    };
    let s = run(
        &[
            ChatAction::Vault(vec![card("pending")]),
            ChatAction::VaultStatus {
                request_id: "r1".into(),
                status: "done".into(),
            },
            ChatAction::Vault(vec![card("pending")]),
        ],
        empty_chat(),
    );
    assert_eq!(vault_status(&s, "r1").as_deref(), Some("done"));
    assert_eq!(s.items.len(), 1);
}

fn pending_vault(request_id: &str) -> crate::features::chat::VaultCard {
    crate::features::chat::VaultCard {
        id: format!("vault-{request_id}"),
        request_id: request_id.into(),
        flow: "secureInput".into(),
        kind: "login".into(),
        status: "pending".into(),
        ..Default::default()
    }
}

#[test]
fn a_stored_user_message_replaces_only_the_local_bubble_of_its_own_send() {
    let s = run(
        &[
            ChatAction::Send {
                id: "local-1".into(),
                text: "my password is qa-pass-1234".into(),
                at: t0(),
                chips: None,
            },
            ChatAction::Send {
                id: "local-2".into(),
                text: "두 번째".into(),
                at: t0(),
                chips: None,
            },
            ChatAction::UserMessage {
                local: "local-1".into(),
                id: "server-1".into(),
                text: "my password is ••••".into(),
                masked: true,
            },
        ],
        empty_chat(),
    );
    let users: Vec<(&str, &str)> = s
        .items
        .iter()
        .filter_map(|i| match i {
            ChatItem::User { id, text, .. } => Some((id.as_str(), text.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(users, [("server-1", "my password is ••••"), ("local-2", "두 번째")]);
}

#[test]
fn a_stored_user_message_moves_the_runs_after_marker_to_the_server_id() {
    let s = run(
        &[
            ChatAction::Send {
                id: "local-1".into(),
                text: "my password is qa-pass-1234".into(),
                at: t0(),
                chips: None,
            },
            ChatAction::UserMessage {
                local: "local-1".into(),
                id: "server-1".into(),
                text: "my password is ••••".into(),
                masked: true,
            },
        ],
        empty_chat(),
    );
    assert!(matches!(s.run, Run::Running { after, .. } if after.as_deref() == Some("server-1")));
}

#[test]
fn a_new_message_closes_a_pending_vault_card_like_other_stale_cards() {
    let s = run(
        &[
            ChatAction::Vault(vec![pending_vault("r1")]),
            ChatAction::Send {
                id: "local-1".into(),
                text: "다른 거 해 줘".into(),
                at: t0(),
                chips: None,
            },
        ],
        empty_chat(),
    );
    assert_eq!(vault_status(&s, "r1").as_deref(), Some("expired"));
}

#[test]
fn the_stale_close_of_an_awaiting_vault_request_expires_it() {
    let s = run(
        &[
            ChatAction::Vault(vec![pending_vault("r1")]),
            ChatAction::Answer {
                surface_id: "r1".into(),
                picked: vec![],
                at: t0(),
            },
        ],
        empty_chat(),
    );
    assert_eq!(vault_status(&s, "r1").as_deref(), Some("expired"));
}

#[test]
fn a_password_in_chat_leaves_a_notice_that_points_to_the_secure_card() {
    let s = run(
        &[
            ChatAction::Follow {
                turn: Some("turn-1".into()),
                after: None,
                at: t0(),
                send: false,
            },
            ev(1.0, json!({ "type": "secret_in_chat", "messageId": "m1" })),
        ],
        empty_chat_in("ko"),
    );
    let notices: Vec<_> = s
        .items
        .iter()
        .filter_map(|i| match i {
            ChatItem::Notice {
                notice: RunNotice::Failed { text },
                ..
            } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(notices, ["비밀번호가 보여서 메시지에서 지웠어요. 비밀번호는 보안 입력 카드로 입력해 주세요."]);
}

#[test]
fn a_tool_run_and_its_ok_event_merge_into_one_activity_row() {
    let started = "2026-11-25T21:00:01Z";
    let s = run(
        &[
            send(),
            ev(
                1.0,
                json!({ "type": "tool", "name": "read_posting", "state": "run", "summary": "공고 읽는 중", "label": "공고 읽기", "status": "running", "startedAt": started }),
            ),
            ev(
                2.0,
                json!({ "type": "tool", "name": "read_posting", "state": "ok", "summary": "공고 읽음", "label": "공고 읽기", "status": "done", "startedAt": started, "endedAt": "2026-11-25T21:00:04.200Z" }),
            ),
        ],
        empty_chat(),
    );
    let tools: Vec<_> = s
        .items
        .iter()
        .filter_map(|i| match i {
            ChatItem::Tool(tool) => Some(tool),
            _ => None,
        })
        .collect();
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0].label.as_deref(), Some("공고 읽기"));
    assert_eq!(tools[0].status, "done");
    assert_eq!(tools[0].summary, "공고 읽음");
}

#[test]
fn a_tool_row_measures_elapsed_from_the_server_timestamps() {
    let s = run(
        &[
            send(),
            ev(
                1.0,
                json!({ "type": "tool", "name": "read_posting", "state": "run", "summary": "공고 읽는 중", "label": "공고 읽기", "status": "running", "startedAt": "2026-11-25T21:00:01Z" }),
            ),
            ev(
                2.0,
                json!({ "type": "tool", "name": "read_posting", "state": "ok", "summary": "공고 읽음", "label": "공고 읽기", "status": "done", "startedAt": "2026-11-25T21:00:01Z", "endedAt": "2026-11-25T21:00:04.200Z" }),
            ),
        ],
        empty_chat(),
    );
    let ChatItem::Tool(tool) = &s.items[1] else { panic!() };
    assert_eq!(tool.elapsed_seconds(), Some(3.2));
}

#[test]
fn tool_elapsed_reads_millisecond_iso_timestamps_and_the_old_second_precision() {
    let tool = |started: &str, ended: &str| ToolItem {
        id: "tool-turn-1:1".into(),
        name: "read_posting".into(),
        action: "공고 읽는 중".into(),
        state: ToolState::Ok,
        target: None,
        result: None,
        extra: None,
        warning: None,
        error: None,
        label: Some("공고 읽기".into()),
        status: "done".into(),
        status_explicit: true,
        summary: "공고 읽음".into(),
        started_at: Some(started.into()),
        ended_at: Some(ended.into()),
    };
    assert_eq!(tool("2026-12-21T01:02:03.456Z", "2026-12-21T01:02:04.656Z").elapsed_seconds(), Some(1.2));
    assert_eq!(tool("2026-12-21T01:02:03.100Z", "2026-12-21T01:02:03.600Z").elapsed_seconds(), Some(0.5));
    assert_eq!(tool("2026-12-21T01:02:03Z", "2026-12-21T01:02:05Z").elapsed_seconds(), Some(2.0));
    assert_eq!(tool("2026-12-21T01:02:03.456Z", "2026-12-21T01:02:03.456Z").elapsed_seconds(), Some(0.0));
}

#[test]
fn a_failed_tool_event_marks_the_activity_row_failed() {
    let s = run(
        &[
            send(),
            ev(
                1.0,
                json!({ "type": "tool", "name": "read_posting", "state": "run", "summary": "공고 읽는 중", "label": "공고 읽기", "status": "running", "startedAt": "2026-11-25T21:00:01Z" }),
            ),
            ev(
                2.0,
                json!({ "type": "tool", "name": "read_posting", "state": "err", "summary": "공고를 읽지 못했어요", "label": "공고 읽기", "status": "failed", "startedAt": "2026-11-25T21:00:01Z", "endedAt": "2026-11-25T21:00:02Z", "result": { "error": "NOT_FOUND" } }),
            ),
        ],
        empty_chat(),
    );
    let ChatItem::Tool(tool) = &s.items[1] else { panic!() };
    assert_eq!(tool.status, "failed");
    assert_eq!(tool.state, ToolState::Err);
    assert_eq!(tool.error.as_deref(), Some("NOT_FOUND"));
}

#[test]
fn an_old_tool_event_without_a_label_keeps_the_legacy_item_but_no_activity_row() {
    let s = run(
        &[send(), ev(1.0, json!({ "type": "tool", "name": "read", "state": "ok", "summary": "읽음" }))],
        empty_chat(),
    );
    assert!(s.items.iter().any(|i| matches!(i, ChatItem::Tool(_))));
    assert!(!s.items.iter().any(|i| matches!(i, ChatItem::Tool(tool) if tool.label.is_some())));
}

#[test]
fn a_waiting_update_joins_the_same_tool_row_and_the_finish_keeps_the_run_start() {
    let s = run(
        &[
            send(),
            ev(
                1.0,
                json!({ "type": "tool", "name": "site_submit", "state": "run", "summary": "제출 준비", "label": "사이트 제출", "status": "running", "startedAt": "2026-11-25T21:00:01Z" }),
            ),
            ev(
                2.0,
                json!({ "type": "tool", "name": "site_submit", "state": "wait", "summary": "승인 기다리는 중", "label": "사이트 제출", "status": "waiting", "startedAt": "2026-11-25T21:00:02Z" }),
            ),
            ev(
                3.0,
                json!({ "type": "tool", "name": "site_submit", "state": "ok", "summary": "제출했어요", "label": "사이트 제출", "status": "done", "startedAt": "2026-11-25T21:00:01Z", "endedAt": "2026-11-25T21:00:03.500Z" }),
            ),
        ],
        empty_chat(),
    );
    let tools: Vec<_> = s
        .items
        .iter()
        .filter_map(|i| match i {
            ChatItem::Tool(tool) => Some(tool),
            _ => None,
        })
        .collect();
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0].status, "done");
    assert_eq!(tools[0].elapsed_seconds(), Some(2.5));
}

#[test]
fn the_same_tool_in_a_later_turn_starts_its_own_row() {
    let run_event = json!({ "type": "tool", "name": "read_posting", "state": "run", "summary": "공고 읽는 중", "label": "공고 읽기", "status": "running", "startedAt": "2026-11-25T21:00:01Z" });
    let s = run(
        &[send(), ev_in(1.0, run_event.clone(), "turn-1"), ev_in(2.0, run_event, "turn-2")],
        empty_chat(),
    );
    let tools: Vec<_> = s
        .items
        .iter()
        .filter_map(|i| match i {
            ChatItem::Tool(tool) => Some(tool),
            _ => None,
        })
        .collect();
    assert_eq!(tools.len(), 2);
    assert_ne!(tools[0].id, tools[1].id);
}
