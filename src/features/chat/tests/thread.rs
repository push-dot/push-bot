use std::sync::Arc;

use serde_json::{json, Value as Json};

use crate::features::a2ui::{surface_view, CardInput, EditKind, ModelEdit, PressKind, ViewInput};
use crate::features::chat::{
    code_session_status_label, credit_refusal, elapsed_text, empty_chat, error_text, event_of, header_of, reduce, reduce_with, restore_turns,
    restore_turns_with, run_outcome, thread_of, tool_status_label, turn_failed, ChatAction, ChatItem, ChatState, CreditRefusal, Edits, EvidenceAnswer,
    EvidenceDraftCard, Mascot, RowKind, Run, RunOutcome, ServerError, SourceLink, ToolActionArgs, ToolActionCard, ToolActionOption, ToolActionRow, ToolAnswer,
    ToolItem, ToolState, VaultCard,
};
use crate::features::files::{upload_failure_of, UploadPurpose};
use crate::shared::api::contract::{Attachment, Turn, TurnAssistant, TurnUser};
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::text::keep_hangul_words;

use super::reducer::run;

const AT: &str = "2026-11-25T21:00:00Z";

fn frame(body: Json, seq: f64, turn: &str) -> ChatAction {
    let mut event = body;
    let fields = event.as_object_mut().unwrap();
    fields.insert("seq".into(), json!(seq));
    fields.insert("at".into(), json!(AT));
    fields.insert("turn".into(), json!(turn));
    ChatAction::Frame(event_of(&event).unwrap())
}

fn send(id: &str, text: &str, at: f64) -> ChatAction {
    ChatAction::Send {
        id: id.into(),
        text: text.into(),
        at,
        chips: None,
    }
}

fn view(s: &ChatState) -> crate::features::chat::ThreadView {
    thread_of("ko", s, 0.0, &Edits::new(), false)
}

fn tool_row(s: &ChatState) -> crate::features::chat::ToolRowView {
    view(s)
        .rows
        .into_iter()
        .find(|r| r.kind == RowKind::Tool)
        .and_then(|r| r.tool)
        .expect("tool row")
}

fn turn(id: &str, user: (&str, &str), events: Vec<Json>, assistant: Option<TurnAssistant>) -> Turn {
    Turn {
        id: id.into(),
        status: "DONE".into(),
        created_at: AT.into(),
        user: Some(TurnUser {
            message_id: user.0.into(),
            text: user.1.into(),
            attachments: vec![],
        }),
        answer: None,
        events,
        assistant,
    }
}

fn raw_fixture(name: &str) -> Json {
    let path = format!("{}/features/a2ui/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn shown_card(name: &str, text: &str) -> (ChatState, Json) {
    let f = raw_fixture(name);
    let body = json!({ "type": "a2ui", "kind": f["kind"], "surfaceId": f["surfaceId"], "messages": f["messages"] });
    (reduce(&reduce(&empty_chat(), &send("u1", text, 0.0)), &frame(body, 1.0, "j1")), f)
}

#[test]
fn stored_frames_replay_into_the_same_rows_the_stream_drew_with_the_reply_sources() {
    let s = restore_turns(
        &[
            turn(
                "t2",
                ("m2", "정리해 줘"),
                vec![
                    json!({ "type": "tool", "name": "read", "state": "err", "summary": "읽기", "result": { "error": "읽지 못했어요" }, "seq": 1, "at": AT }),
                    json!({ "type": "token", "text": "정리했어요", "seq": 2, "at": AT }),
                ],
                Some(TurnAssistant {
                    message_id: "a2".into(),
                    text: "정리했어요".into(),
                    sources: vec![Attachment {
                        kind: "file".into(),
                        id: "f1".into(),
                        title: "이력서.pdf".into(),
                        unread_reason: None,
                    }],
                }),
            ),
            turn(
                "t1",
                ("m1", "안녕"),
                vec![json!({ "type": "cancelled", "resumable": false, "seq": 1, "at": AT })],
                None,
            ),
        ],
        None,
    );
    let rows = view(&s).rows;
    let shown: Vec<String> = rows.iter().map(|r| format!("{:?}:{}", r.kind, r.text)).collect();
    assert_eq!(
        shown,
        [
            "User:안녕",
            "Notice:중지했어요. 고치던 내용은 반영하지 않았어요.",
            "User:정리해 줘",
            "Bot:정리했어요"
        ]
    );
    assert_eq!(
        rows.last().unwrap().sources,
        [SourceLink {
            key: "file-f1".into(),
            title: keep_hangul_words("이력서"),
            path: "/materials/file/f1".into()
        }]
    );
    assert!(matches!(s.run, crate::features::chat::Run::Idle { .. }));
}

#[test]
fn a_stored_file_without_an_unread_reason_still_gives_its_message_a_chip_label() {
    let turn = Turn {
        id: "t1".into(),
        status: "DONE".into(),
        created_at: AT.into(),
        user: Some(TurnUser {
            message_id: "m1".into(),
            text: "봐 줘".into(),
            attachments: vec![Attachment {
                kind: "file".into(),
                id: "f1".into(),
                title: "normal-resume.pdf".into(),
                unread_reason: None,
            }],
        }),
        answer: None,
        events: vec![],
        assistant: None,
    };
    let state = restore_turns(&[turn], None);
    let row = view(&state).rows.into_iter().find(|r| r.kind == RowKind::User).expect("the user row");
    assert_eq!(row.label, "normal-resume");
    assert!(row.files.is_empty());
}

#[test]
fn an_unreadable_upload_uses_the_chat_sentence() {
    assert_eq!(
        error_text("ko", "UNREADABLE_SOURCE", None),
        "글자를 읽을 수 없는 파일이에요. 글자를 선택할 수 있는 PDF나 Word 파일로 올려 주세요."
    );
    assert_eq!(
        error_text("en", "UNREADABLE_SOURCE", None),
        "We can't read the text in this file. Upload a PDF or Word file with text you can select."
    );
}

#[test]
fn names_show_as_fo_mobile_display_name_a_file_card_without_its_extension_a_sent_message_with_its_chips() {
    let sent = reduce(
        &empty_chat(),
        &ChatAction::Send {
            id: "u1".into(),
            text: "봐 줘".into(),
            at: 0.0,
            chips: Some(vec!["resume.pdf".into(), "토스 공고".into()]),
        },
    );
    let file = json!({ "type": "file", "name": "이력서_토스.pdf", "mime": "application/pdf", "fileId": "f7", "documentId": null, "downloadUrl": "/a" });
    let done = reduce(&sent, &frame(file, 1.0, "j1"));
    let rows: Vec<(RowKind, String, String)> = view(&done).rows.into_iter().map(|r| (r.kind, r.text, r.label)).collect();
    assert_eq!(
        rows,
        [
            (RowKind::User, "봐 줘".into(), "resume, 토스 공고".into()),
            (RowKind::File, "이력서_토스.pdf".into(), "이력서_토스".into())
        ]
    );
    assert_eq!(view(&reduce(&empty_chat(), &send("u1", "봐 줘", 0.0))).rows[0].label, "");
}

#[test]
fn a_code_session_event_in_the_transcript_draws_a_card_with_status_and_repo() {
    let s = restore_turns(
        &[turn(
            "t1",
            ("m1", "코드 고쳐 줘"),
            vec![json!({
                "type": "codeSession",
                "sessionId": "cs9",
                "title": "API 버그",
                "status": "archived",
                "repo": { "owner": "acme", "name": "api", "ref": "main" },
                "createdAt": AT,
                "seq": 1,
                "at": AT
            })],
            Some(TurnAssistant {
                message_id: "a1".into(),
                text: "Code로 이어갈게요".into(),
                sources: vec![],
            }),
        )],
        None,
    );
    let shown = view(&s);
    let row = shown.rows.iter().find(|r| r.kind == RowKind::CodeSession).expect("code card");
    assert_eq!(row.text, "API 버그");
    assert_eq!(row.session_id, "cs9");
    assert_eq!(row.code_status, "archived");
    assert_eq!(row.label, "보관됨");
    assert_eq!(row.repo_label, "acme/api @ main");
}

#[test]
fn a_streamed_answer_keeps_one_parsed_entry_however_many_frames_it_takes_and_the_last_frame_is_drawn() {
    let other = reduce(
        &reduce(&empty_chat(), &send("u0", "짧게", 0.0)),
        &frame(json!({ "type": "token", "text": "먼저 그린 답" }), 1.0, "j0"),
    );
    let drawn_before = view(&other).rows.last().unwrap().blocks.clone();
    let mut s = reduce(&empty_chat(), &send("u1", "길게 답해 줘", 0.0));
    for seq in 1..=600 {
        s = reduce(&s, &frame(json!({ "type": "token", "text": "경력 요건을 비교했어요. " }), f64::from(seq), "j1"));
        view(&s);
    }
    assert!(Arc::ptr_eq(&view(&other).rows.last().unwrap().blocks, &drawn_before));
    let last: String = view(&s).rows.last().unwrap().blocks[0].lines[0].parts.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(last, keep_hangul_words("경력 요건을 비교했어요. ".repeat(600).trim()));
}

#[test]
fn a_frame_that_leaves_a_card_alone_reuses_its_drawn_view_one_that_changes_its_edits_or_the_run_draws_it_again() {
    let (shown, f) = shown_card("choice-single", "골라 줘");
    let card_in = |s: &ChatState, edits: &Edits| {
        thread_of("ko", s, 0.0, edits, false)
            .rows
            .into_iter()
            .find(|r| r.kind == RowKind::Surface)
            .unwrap()
            .card[0]
            .clone()
    };
    let first = card_in(&shown, &Edits::new());
    let later = reduce(&shown, &frame(json!({ "type": "token", "text": "골라 주세요" }), 2.0, "j1"));
    assert!(Arc::ptr_eq(&card_in(&later, &Edits::new()), &first));
    let edit = ModelEdit {
        path: "/selected".into(),
        kind: EditKind::Json,
        value: "{\"q\":[\"ready\"]}".into(),
    };
    let surface_id = f["surfaceId"].as_str().unwrap().to_string();
    let edited = card_in(&later, &[(surface_id.clone(), vec![edit.clone()])].into());
    assert!(!Arc::ptr_eq(&edited, &first));
    let expected = surface_view(&ViewInput {
        card: CardInput {
            surface_id,
            kind: f["kind"].as_str().unwrap().into(),
            messages: f["messages"].to_string(),
        },
        edits: vec![edit],
        interactive: false,
        busy: true,
        newest_result: String::new(),
        language: "ko".into(),
    });
    assert_eq!(*edited, expected);
}

#[test]
fn a_bot_bubble_is_read_without_markdown_marks_its_label_is_the_answers_plain_words() {
    let s = reduce(
        &reduce(&empty_chat(), &send("u1", "봐 줘", 0.0)),
        &frame(json!({ "type": "token", "text": "**토스** 공고는 [여기](/postings/p1)에 있어요" }), 1.0, "j1"),
    );
    let row = view(&s).rows.pop().unwrap();
    assert_eq!((row.kind, row.label.as_str()), (RowKind::Bot, "토스 공고는 여기에 있어요"));
}

#[test]
fn a_split_bot_reply_keeps_the_whole_text_and_groups_its_paragraphs_for_bubbles() {
    let s = reduce(
        &reduce(&empty_chat(), &send("u1", "봐 줘", 0.0)),
        &frame(json!({ "type": "token", "text": "first\n\nsecond\n\nthird" }), 1.0, "j1"),
    );
    let row = view(&s).rows.pop().unwrap();
    assert_eq!(row.text, "first\n\nsecond\n\nthird");
    assert_eq!(row.paragraphs.len(), 3);
    let single = reduce(
        &reduce(&empty_chat(), &send("u1", "봐 줘", 0.0)),
        &frame(json!({ "type": "token", "text": "first\nsecond" }), 1.0, "j1"),
    );
    let row = view(&single).rows.pop().unwrap();
    assert_eq!(row.text, "first\nsecond");
    assert!(row.paragraphs.is_empty());
}

#[test]
fn a_cards_send_waits_while_messages_are_queued_as_fo_mobiles_run_surface_action_does() {
    let (shown, _) = shown_card("result-save-failed", "저장해 줘");
    let idle = reduce(&shown, &frame(json!({ "type": "done", "operation": null }), 2.0, "j1"));
    let retry_of = |queued: bool| {
        let row = thread_of("ko", &idle, 0.0, &Edits::new(), queued)
            .rows
            .into_iter()
            .find(|r| r.kind == RowKind::Surface)
            .unwrap();
        let card = row.card[0].clone();
        card.nodes.iter().find(|n| n.node_type == "PushDocument").unwrap().document[0].actions[0]
            .press
            .clone()
    };
    assert_eq!(retry_of(false).effect.effect_type, "send");
    assert_eq!(retry_of(true).kind, PressKind::Ignore);
}

#[test]
fn a_reply_with_no_stored_tokens_still_shows_its_text() {
    let reply = TurnAssistant {
        message_id: "a1".into(),
        text: "답".into(),
        sources: vec![],
    };
    let rows = view(&restore_turns(&[turn("t1", ("m1", "안녕"), vec![], Some(reply))], None)).rows;
    assert_eq!(rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["m1", "t1:reply"]);
}

fn running() -> ChatState {
    reduce(&empty_chat(), &send("u1", "해 줘", 0.0))
}

fn with_frame(body: Json) -> ChatState {
    reduce(&running(), &frame(body, 1.0, "j"))
}

fn status(text: &str, phase: &str, extra: Json) -> crate::features::chat::ThreadView {
    let mut body = json!({ "type": "status", "text": text, "phase": phase, "since": AT });
    body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    view(&with_frame(body))
}

#[test]
fn the_mascot_and_status_line_follow_the_run_phase() {
    let v = view(&running());
    assert_eq!((v.running, v.status.as_str(), v.mascot, v.link), (true, "생각 중", Mascot::Think, "open"));
    let working = status("공고 읽는 중…", "working", json!({}));
    assert_eq!((working.status.as_str(), working.mascot), ("공고 읽는 중", Mascot::Work));
    let queued = status("대기", "queued", json!({ "ahead": 2 }));
    assert_eq!((queued.status.as_str(), queued.mascot), ("순서를 기다리는 중 · 앞에 작업 2개", Mascot::Idle));
    assert_eq!(
        status("답을 기다려요", "waiting", json!({ "for": "answer", "cardId": "c1" })).mascot,
        Mascot::Help
    );
    let idle = view(&empty_chat());
    assert_eq!(
        (idle.running, idle.status.as_str(), idle.mascot, idle.link),
        (false, "", Mascot::Idle, "closed")
    );
}

#[test]
fn a_busy_queue_names_the_wait_and_a_billing_lock_says_why() {
    assert_eq!(error_text("ko", "QUEUE_BUSY", None), "지금 요청이 많아요. 잠시 뒤에 다시 보내 주세요.");
    assert_eq!(
        error_text("ko", "QUEUE_BUSY", Some(&json!({ "retryAfterSec": 8.2 }))),
        "지금 요청이 많아요. 9초 뒤에 다시 보내 주세요."
    );
    assert_eq!(
        error_text("ko", "QUEUE_BUSY", Some(&json!({ "retryAfterSec": 30, "reason": "BILLING_LOCKED" }))),
        "결제 정보를 정리하고 있어요. 30초 뒤에 다시 보내 주세요."
    );
    assert_eq!(
        error_text("ko", "QUEUE_BUSY", Some(&json!({ "retryAfterSec": 0 }))),
        "지금 요청이 많아요. 잠시 뒤에 다시 보내 주세요."
    );
}

#[test]
fn elapsed_time_reads_in_seconds_then_minutes_and_seconds() {
    assert_eq!(
        [0.0, 12.0, 59.0, 60.0, 65.0, 3600.0].map(|s| elapsed_text("ko", s)),
        ["0초", "12초", "59초", "1분 0초", "1분 5초", "60분 0초"]
    );
}

#[test]
fn a_running_chat_reports_its_seconds_from_the_run_start_an_idle_one_none() {
    let running = reduce(&empty_chat(), &send("u1", "해 줘", 1_000.0));
    assert_eq!(thread_of("ko", &running, 13_900.0, &Edits::new(), false).elapsed, 12.0);
    assert_eq!(thread_of("ko", &running, 500.0, &Edits::new(), false).elapsed, 0.0);
    assert_eq!(thread_of("ko", &empty_chat(), 5_000.0, &Edits::new(), false).elapsed, -1.0);
}

fn refused(code: &str) -> ChatState {
    with_frame(json!({ "type": "error", "error": { "code": code, "message": "no" } }))
}

fn refused_with(code: &str, details: Json) -> ChatState {
    with_frame(json!({ "type": "error", "error": { "code": code, "message": "no", "details": details } }))
}

#[test]
fn an_upload_that_lost_its_body_is_not_counted_as_a_failed_step() {
    assert!(!view(&refused("UPLOAD_NO_BODY")).failed);
}

#[test]
fn a_send_refused_for_credits_draws_no_line_and_marks_the_chat_out_of_credits() {
    let v = view(&refused("INSUFFICIENT_CREDITS"));
    assert_eq!(v.rows.iter().map(|r| r.kind).collect::<Vec<_>>(), [RowKind::User]);
    assert!(v.credits_out && v.failed);
    assert!(!v.credits_held);
    assert!(view(&refused("FEATURE_DISABLED")).credits_out);
    assert!(!view(&running()).credits_out);
}

#[test]
fn a_credit_refusal_reads_its_reason_in_ko_and_en() {
    let running = json!({ "reason": "RUNNING_TURNS", "resetAt": "2026-12-31T03:00:00Z" });
    assert_eq!(credit_refusal(Some(&running)), CreditRefusal::RunningTurns);
    assert_eq!(credit_refusal(Some(&json!({ "reason": "BALANCE" }))), CreditRefusal::Balance);
    assert_eq!(credit_refusal(Some(&json!({ "reason": "SOMETHING_ELSE" }))), CreditRefusal::Balance);
    assert_eq!(credit_refusal(None), CreditRefusal::Balance);
    assert_eq!(error_text("ko", "INSUFFICIENT_CREDITS", Some(&running)), "다른 답변이 끝나면 다시 보내 주세요.");
    assert_eq!(
        error_text("en", "INSUFFICIENT_CREDITS", Some(&running)),
        "Send it again when your other answers are done."
    );
    for details in [json!({ "reason": "BALANCE" }), json!({}), json!({ "reason": "SOMETHING_ELSE" })] {
        assert_eq!(error_text("ko", "INSUFFICIENT_CREDITS", Some(&details)), "이번 달 크레딧을 모두 썼어요.");
        assert_eq!(
            error_text("en", "INSUFFICIENT_CREDITS", Some(&details)),
            "You've used all your credits this month."
        );
    }
    assert_eq!(error_text("ko", "INSUFFICIENT_CREDITS", None), "이번 달 크레딧을 모두 썼어요.");
    assert_eq!(error_text("en", "INSUFFICIENT_CREDITS", None), "You've used all your credits this month.");
}

#[test]
fn a_sample_posting_refusal_uses_our_text_and_has_no_retry_in_ko_and_en() {
    for (language, expected) in [
        ("ko", "예시 공고라서 지원할 수 없어요."),
        ("en", "This is a sample posting, so you can't apply."),
    ] {
        assert_eq!(error_text(language, "SAMPLE_POSTING", None), expected);
        let s = with_frame(json!({ "type": "error", "error": { "code": "SAMPLE_POSTING", "message": "server says no", "userMessage": "server user" } }));
        let v = thread_of(language, &s, 0.0, &Edits::new(), false);
        let row = v.rows.last().unwrap();
        assert_eq!(row.kind, RowKind::Notice);
        assert_eq!(row.text, expected);
        assert!(!row.retry);
    }
}

#[test]
fn only_a_balance_credit_refusal_hides_the_line_and_locks_the_chat() {
    let running = view(&refused_with("INSUFFICIENT_CREDITS", json!({ "reason": "RUNNING_TURNS" })));
    assert_eq!(running.rows.iter().map(|r| r.kind).collect::<Vec<_>>(), [RowKind::User, RowKind::Notice]);
    let row = running.rows.last().unwrap();
    assert_eq!(row.text, "다른 답변이 끝나면 다시 보내 주세요.");
    assert!(row.retry);
    assert!(!running.credits_out);
    assert!(running.credits_held);
    for details in [json!({ "reason": "BALANCE" }), json!({}), json!({ "reason": "SOMETHING_ELSE" })] {
        let v = view(&refused_with("INSUFFICIENT_CREDITS", details));
        assert_eq!(v.rows.iter().map(|r| r.kind).collect::<Vec<_>>(), [RowKind::User]);
        assert!(v.credits_out);
        assert!(!v.credits_held);
    }
    let feature = view(&refused_with("FEATURE_DISABLED", json!({ "reason": "RUNNING_TURNS" })));
    assert!(feature.credits_out);
    assert!(!feature.credits_held);
}

#[test]
fn files_read_off_is_its_own_row_with_fo_mobile_words() {
    let v = view(&refused("FILES_READ_OFF"));
    let last = v.rows.last().unwrap();
    let read_off = catalog_text("ko", "chat.error.readOff", &[]);
    assert_eq!((last.kind, last.text.as_str()), (RowKind::ReadOff, read_off.as_str()));
    assert!(v.failed);
}

#[test]
fn a_busy_queue_or_an_upload_refusal_does_not_light_the_lamp_red_a_stop_does_not_either() {
    assert!(!view(&refused("QUEUE_BUSY")).failed);
    assert!(!view(&refused("UPLOAD_FAILED")).failed);
    assert!(!view(&reduce(&running(), &ChatAction::Stopped { resumable: true })).failed);
    assert!(status("답을 기다려요", "waiting", json!({ "for": "answer", "cardId": "c1" })).failed);
}

#[test]
fn a_run_that_ends_on_a_card_says_what_it_waits_for_with_a_tail_that_counts_from_the_line() {
    let done = |awaiting: &str| {
        thread_of(
            "ko",
            &with_frame(json!({ "type": "done", "operation": null, "awaiting": awaiting })),
            9_000.0,
            &Edits::new(),
            false,
        )
    };
    let approval = done("approval");
    assert_eq!(
        (approval.awaiting, approval.running, approval.status.as_str(), approval.mascot, approval.elapsed),
        (true, false, "확인을 기다리고 있어요", Mascot::Help, 0.0)
    );
    assert_eq!(done("choice").status, "답을 기다리고 있어요");
    assert!(!approval.failed);
    let card = with_frame(json!({ "type": "a2ui", "kind": "choice", "surfaceId": "c1", "messages": [] }));
    let card = reduce(&card, &frame(json!({ "type": "done", "operation": null, "awaiting": "choice" }), 2.0, "j"));
    let v = view(&card);
    assert_eq!((v.awaiting, v.answerable.as_str(), v.failed), (true, "c1", true));
    let plain = view(&with_frame(json!({ "type": "done", "operation": null })));
    assert_eq!((plain.awaiting, plain.status.as_str(), plain.elapsed), (false, "", -1.0));
}

#[test]
fn a_tool_activity_row_shows_the_server_label_status_elapsed_and_summary() {
    let started = "2026-11-25T21:00:01Z";
    let ended = "2026-11-25T21:00:04.200Z";
    let sent = reduce(&empty_chat(), &send("u1", "공고 읽어 줘", 0.0));
    let s = reduce(
        &reduce(
            &sent,
            &frame(
                json!({ "type": "tool", "name": "read_posting", "state": "run", "summary": "공고 읽는 중", "label": "공고 읽기", "status": "running", "startedAt": started }),
                1.0,
                "j1",
            ),
        ),
        &frame(
            json!({ "type": "tool", "name": "read_posting", "state": "ok", "summary": "공고 읽음", "label": "공고 읽기", "status": "done", "startedAt": started, "endedAt": ended }),
            2.0,
            "j1",
        ),
    );
    let rows = view(&s).rows;
    let row = rows.iter().find(|r| r.kind == RowKind::Tool).expect("tool row");
    let tool = row.tool.as_ref().expect("tool view");
    assert_eq!(
        (
            tool.label.as_str(),
            tool.status.as_str(),
            tool.elapsed.as_str(),
            tool.summary.as_str(),
            tool.line.as_str()
        ),
        ("공고 읽기", "완료", "3.2초", "공고 읽음", "공고 읽음 · 3.2초")
    );
    let old = reduce(
        &reduce(&empty_chat(), &send("u1", "읽어 줘", 0.0)),
        &frame(json!({ "type": "tool", "name": "read", "state": "ok", "summary": "읽음" }), 1.0, "j1"),
    );
    assert!(view(&old).rows.iter().all(|r| r.kind != RowKind::Tool));
}

#[test]
fn a_running_tool_row_reads_as_the_label_only() {
    let sent = reduce(&empty_chat(), &send("u1", "공고 읽어 줘", 0.0));
    let s = reduce(
        &sent,
        &frame(
            json!({ "type": "tool", "name": "read_posting", "state": "run", "summary": "공고 읽는 중", "label": "공고 읽기", "status": "running", "startedAt": "2026-11-25T21:00:01Z" }),
            1.0,
            "j1",
        ),
    );
    let tool = tool_row(&s);
    assert_eq!(tool.line, "공고 읽기");
    assert_eq!(tool.status, "진행 중");
}

#[test]
fn a_waiting_tool_row_reads_as_the_label_only() {
    let sent = reduce(&empty_chat(), &send("u1", "제출해 줘", 0.0));
    let s = reduce(
        &sent,
        &frame(
            json!({ "type": "tool", "name": "site_submit", "state": "wait", "summary": "승인 기다리는 중", "label": "사이트 제출", "status": "waiting", "startedAt": "2026-11-25T21:00:01Z" }),
            1.0,
            "j1",
        ),
    );
    let tool = tool_row(&s);
    assert_eq!(tool.line, "사이트 제출");
    assert_eq!(tool.status, "대기");
}

#[test]
fn a_finished_tool_row_under_a_second_drops_the_time() {
    let sent = reduce(&empty_chat(), &send("u1", "공고 읽어 줘", 0.0));
    let s = reduce(
        &reduce(
            &sent,
            &frame(
                json!({ "type": "tool", "name": "read_posting", "state": "run", "summary": "공고 읽는 중", "label": "공고 읽기", "status": "running", "startedAt": "2026-12-21T01:02:03.100Z" }),
                1.0,
                "j1",
            ),
        ),
        &frame(
            json!({ "type": "tool", "name": "read_posting", "state": "ok", "summary": "공고 읽음", "label": "공고 읽기", "status": "done", "startedAt": "2026-12-21T01:02:03.100Z", "endedAt": "2026-12-21T01:02:03.500Z" }),
            2.0,
            "j1",
        ),
    );
    let tool = tool_row(&s);
    assert_eq!(tool.line, "공고 읽음");
    assert_eq!(tool.elapsed, "");
}

#[test]
fn a_finished_tool_row_of_one_point_two_seconds_appends_the_time() {
    let sent = reduce(&empty_chat(), &send("u1", "공고 읽어 줘", 0.0));
    let s = reduce(
        &reduce(
            &sent,
            &frame(
                json!({ "type": "tool", "name": "read_posting", "state": "run", "summary": "공고 읽는 중", "label": "공고 읽기", "status": "running", "startedAt": "2026-12-21T01:02:03.456Z" }),
                1.0,
                "j1",
            ),
        ),
        &frame(
            json!({ "type": "tool", "name": "read_posting", "state": "ok", "summary": "공고 읽음", "label": "공고 읽기", "status": "done", "startedAt": "2026-12-21T01:02:03.456Z", "endedAt": "2026-12-21T01:02:04.656Z" }),
            2.0,
            "j1",
        ),
    );
    let tool = tool_row(&s);
    assert_eq!(tool.line, "공고 읽음 · 1.2초");
    assert_eq!(tool.elapsed, "1.2초");
}

#[test]
fn a_failed_tool_row_keeps_the_failure_status_beside_the_summary() {
    let sent = reduce(&empty_chat(), &send("u1", "공고 읽어 줘", 0.0));
    let s = reduce(
        &reduce(
            &sent,
            &frame(
                json!({ "type": "tool", "name": "read_posting", "state": "run", "summary": "공고 읽는 중", "label": "공고 읽기", "status": "running", "startedAt": "2026-11-25T21:00:01Z" }),
                1.0,
                "j1",
            ),
        ),
        &frame(
            json!({ "type": "tool", "name": "read_posting", "state": "err", "summary": "공고를 읽지 못했어요", "label": "공고 읽기", "status": "failed", "startedAt": "2026-11-25T21:00:01Z", "endedAt": "2026-11-25T21:00:02Z", "result": { "error": "NOT_FOUND" } }),
            2.0,
            "j1",
        ),
    );
    let tool = tool_row(&s);
    assert_eq!(tool.line, "공고를 읽지 못했어요 · 1.0초");
    assert_eq!(tool.status, "실패");
}

#[test]
fn a_finished_tool_row_falls_back_to_the_label_when_the_summary_is_empty() {
    let sent = reduce(&empty_chat(), &send("u1", "공고 읽어 줘", 0.0));
    let s = reduce(
        &sent,
        &frame(
            json!({ "type": "tool", "name": "read_posting", "state": "ok", "summary": "", "label": "공고 읽기", "status": "done", "startedAt": "2026-11-25T21:00:01Z", "endedAt": "2026-11-25T21:00:04.200Z" }),
            1.0,
            "j1",
        ),
    );
    let tool = tool_row(&s);
    assert_eq!(tool.line, "공고 읽기 · 3.2초");
}

#[test]
fn a_turn_failure_counts_only_after_the_last_message() {
    let error = ChatItem::Error {
        id: "e".into(),
        error: ServerError {
            code: "X".into(),
            message: String::new(),
            user_message: String::new(),
            details: None,
        },
        retry: false,
        retry_turn: None,
    };
    let user = |text: &str| ChatItem::User {
        id: "u".into(),
        text: text.into(),
        chips: None,
        attachments: vec![],
    };
    assert!(!turn_failed(&[error, user("다시")]));
    let tool = ChatItem::Tool(ToolItem {
        id: "t".into(),
        name: "r".into(),
        action: "r".into(),
        state: ToolState::Err,
        target: None,
        result: None,
        extra: None,
        warning: None,
        error: Some("안 돼요".into()),
        label: None,
        status: "failed".into(),
        status_explicit: true,
        summary: "r".into(),
        started_at: None,
        ended_at: None,
    });
    assert!(turn_failed(&[user("해 줘"), tool]));
}

#[test]
fn upload_refusals_read_as_the_files_words() {
    for (code, status, details) in [
        ("UPLOAD_FAILED", 500, None),
        ("UPLOAD_REJECTED", 400, None),
        ("UPLOAD_TOO_LARGE", 413, None),
        ("UPLOAD_QUOTA", 413, Some(json!({"reason": "UPLOAD_QUOTA"}))),
    ] {
        let f = ApiFailure {
            kind: ErrorKind::Unknown,
            status,
            code: "X".into(),
            message: String::new(),
            user_message: None,
            details: details.clone().and_then(|d| d.as_object().cloned()),
        };
        let notice = upload_failure_of("ko", &f, UploadPurpose::Chat);
        assert_eq!(error_text("ko", code, details.as_ref()), format!("{}. {}", notice.title, notice.body));
    }
    let details = json!({"limitBytes": 1073741824, "usedBytes": 1073741824});
    let f = ApiFailure {
        kind: ErrorKind::Unknown,
        status: 413,
        code: "STORAGE_QUOTA_EXCEEDED".into(),
        message: String::new(),
        user_message: None,
        details: details.as_object().cloned(),
    };
    assert_eq!(upload_failure_of("ko", &f, UploadPurpose::Chat).title, "저장 공간이 가득 찼어요");
    assert_eq!(
        error_text("ko", "UPLOAD_QUOTA", Some(&details)),
        "저장 공간이 가득 찼어요. 1.0GB 중 1.0GB를 쓰고 있어요. 파일을 지우고 다시 올려 주세요."
    );
}

#[test]
fn a_company_colour_takes_the_ink_that_reads_on_it() {
    use crate::shared::utils::ink::ink_for;
    assert_eq!([ink_for("#191F28"), ink_for("#FEE500")], ["#FFFFFF", "#000000"]);
}

#[test]
fn the_header_pill_is_named_as_fo_mobiles_profile_label_the_spoken_name_then_profile() {
    use crate::shared::api::contract::{Bot, BotColor, BotDetail, BotKind};
    let bot = |display_name: &str, kind| BotDetail {
        bot: Bot {
            id: "b".into(),
            kind,
            display_name: display_name.into(),
            company_name: String::new(),
            color: Some(BotColor::Teal),
            posting_id: None,
            notifications_muted: false,
            revision: 0.0,
            created_at: String::new(),
            last_activity_at: String::new(),
            last_message: None,
            unread: false,
            activity: None,
            outcome: None,
        },
        posting: None,
        fit: None,
        material_count: None,
        allowed_sites: None,
    };
    assert_eq!(header_of("ko", &bot("모아페이", BotKind::Company)).profile_label, "모아페이 Bot 프로필 보기");
    assert_eq!(header_of("ko", &bot("Push Bot", BotKind::Push)).profile_label, "Push Bot 프로필 보기");
}

fn tool_card(rows: Option<Vec<ToolActionRow>>) -> ToolActionCard {
    ToolActionCard {
        id: "card-1".into(),
        title: "사이트에서 제출해요".into(),
        summary: "사이트에서 제출해요".into(),
        tool: "update_application_stage".into(),
        args: ToolActionArgs {
            i: 3,
            label: "지원하기".into(),
            url: "https://example.co.kr/apply/123".into(),
            fields: vec![],
        },
        options: vec![ToolActionOption {
            id: "approve".into(),
            label: "실행".into(),
        }],
        rows,
        foot: String::new(),
    }
}

fn approval_event(id: &str) -> Json {
    json!({
        "type": "approval",
        "id": id,
        "kind": "TOOL_ACTION",
        "title": "사이트에서 제출해요",
        "summary": "지원서를 보내기 전에 한 번 더 확인해 주세요.",
        "toolName": "update_application_stage",
        "args": {
            "i": 3,
            "label": "지원하기",
            "url": "https://example.co.kr/apply/123",
            "fields": [{ "label": "이름", "value": "김푸시", "kind": "text" }],
        },
        "options": [
            { "id": "approve", "label": "실행" },
            { "id": "reject", "label": "닫기" }
        ],
        "rows": [
            { "label": "사이트", "value": "https://example.co.kr/apply/123" },
            { "label": "누를 버튼", "value": "지원하기" },
            { "label": "이름", "value": "김푸시" },
            { "label": "되돌릴 수 없어요", "value": "누르면 사이트에 바로 보내져요. 보낸 뒤에는 여기서 취소할 수 없어요." }
        ],
        "seq": 1,
        "at": AT,
    })
}

fn tool_event(seq: f64, status: Option<&str>) -> Json {
    let mut event = json!({
        "type": "tool",
        "name": "update_application_stage",
        "state": "err",
        "summary": "사이트에 보내지 못했어요",
        "label": "사이트에 보내는 중",
        "seq": seq,
        "at": AT,
    });
    if let Some(status) = status {
        event["status"] = json!(status);
    }
    event
}

fn approval_after_tool(seq: f64) -> Json {
    let mut event = approval_event("card-1");
    event["seq"] = json!(seq);
    event
}

#[test]
fn a_rejected_approval_marks_only_its_unmarked_failed_tool_step_cancelled() {
    let mut answered = turn("t1", ("u1", "지원해 줘"), vec![tool_event(1.0, None), approval_after_tool(2.0)], None);
    answered.answer = Some(json!({ "id": "card-1", "status": "REJECTED" }));
    let v = view(&restore_turns(&[answered], None));
    let row = v.rows.iter().find(|r| r.kind == RowKind::Tool).unwrap();
    assert_eq!(row.tool.as_ref().unwrap().status, "취소");

    let mut explicit = turn("t1", ("u1", "지원해 줘"), vec![tool_event(1.0, Some("failed")), approval_after_tool(2.0)], None);
    explicit.answer = Some(json!({ "id": "card-1", "status": "REJECTED" }));
    let v = view(&restore_turns(&[explicit], None));
    let row = v.rows.iter().find(|r| r.kind == RowKind::Tool).unwrap();
    assert_eq!(row.tool.as_ref().unwrap().status, "실패");
}

#[test]
fn a_declined_card_does_not_cancel_a_later_failed_step_of_the_same_tool() {
    let mut first = turn("t1", ("u1", "지원해 줘"), vec![tool_event(1.0, None), approval_after_tool(2.0)], None);
    first.answer = Some(json!({ "id": "card-1", "status": "REJECTED" }));
    let second = turn("t2", ("u2", "다시"), vec![tool_event(1.0, None)], None);
    let v = view(&restore_turns(&[second, first], None));
    let statuses: Vec<&str> = v.rows.iter().filter_map(|row| row.tool.as_ref().map(|tool| tool.status.as_str())).collect();
    assert_eq!(statuses, ["취소", "실패"]);

    let state = restore_turns(
        &[turn("t1", ("u1", "지원해 줘"), vec![tool_event(1.0, None), approval_after_tool(2.0)], None)],
        None,
    );
    let answered = reduce(
        &state,
        &ChatAction::Answer {
            surface_id: "card-1".into(),
            picked: vec!["reject".into()],
            at: 0.0,
        },
    );
    let sent = reduce(
        &answered,
        &ChatAction::Send {
            id: "local-2".into(),
            text: "다시".into(),
            at: 1.0,
            chips: None,
        },
    );
    let with_tool = reduce(&sent, &ChatAction::Frame(event_of(&tool_event(2.0, None)).unwrap()));
    let tool = with_tool
        .items
        .iter()
        .rev()
        .find_map(|item| match item {
            ChatItem::Tool(tool) => Some(tool),
            _ => None,
        })
        .unwrap();
    assert_eq!(tool.status, "failed");
}

#[test]
fn rejecting_a_tool_card_cancels_its_failed_step_before_and_after_the_answer() {
    let state = restore_turns(
        &[turn("t1", ("u1", "지원해 줘"), vec![tool_event(1.0, None), approval_after_tool(2.0)], None)],
        None,
    );
    let answered = reduce(
        &state,
        &ChatAction::Answer {
            surface_id: "card-1".into(),
            picked: vec!["reject".into()],
            at: 0.0,
        },
    );
    let tool = answered
        .items
        .iter()
        .find_map(|item| match item {
            ChatItem::Tool(tool) => Some(tool),
            _ => None,
        })
        .unwrap();
    assert_eq!(tool.status, "cancelled");

    let approval_only = restore_turns(&[turn("t1", ("u1", "지원해 줘"), vec![approval_after_tool(1.0)], None)], None);
    let answered = reduce(
        &approval_only,
        &ChatAction::AnswerStatus {
            id: "card-1".into(),
            status: "REJECTED".into(),
        },
    );
    let opened = reduce_with(
        &answered,
        &ChatAction::Follow {
            turn: Some("t1".into()),
            after: None,
            at: 0.0,
            send: false,
        },
        true,
    );
    let with_tool = reduce_with(&opened, &ChatAction::Frame(event_of(&tool_event(2.0, None)).unwrap()), true);
    let tool = with_tool
        .items
        .iter()
        .find_map(|item| match item {
            ChatItem::Tool(tool) => Some(tool),
            _ => None,
        })
        .unwrap();
    assert_eq!(tool.status, "cancelled");
}

#[test]
fn a_restored_tool_action_is_answerable_until_the_transcript_answers_it() {
    let open = turn("t1", ("u1", "지원해 줘"), vec![approval_event("card-1")], None);
    let v = view(&restore_turns(&[open], None));
    assert_eq!(v.answerable, "card-1");
    let row = v.rows.iter().find(|r| r.kind == RowKind::ToolAction).unwrap();
    assert!(row.tool_action.as_ref().unwrap().answerable);

    for status in ["APPROVED", "REJECTED", "RESOLVED", "EXPIRED"] {
        let mut answered = turn("t1", ("u1", "지원해 줘"), vec![approval_event("card-1")], None);
        answered.answer = Some(json!({ "id": "card-1", "status": status }));
        let v = view(&restore_turns(&[answered], None));
        assert_eq!(v.answerable, "", "{status}");
        let row = v.rows.iter().find(|r| r.kind == RowKind::ToolAction).unwrap();
        assert!(!row.tool_action.as_ref().unwrap().answerable, "{status}");
    }

    for status in ["RESOLVED", "EXPIRED"] {
        let mut closed = turn("t1", ("u1", "지원해 줘"), vec![approval_event("card-1")], None);
        closed.status = status.into();
        let v = view(&restore_turns(&[closed], None));
        assert_eq!(v.answerable, "", "{status}");
    }
}

#[test]
fn a_restored_tool_action_keeps_the_option_the_server_stored() {
    let mut rejected = turn("t1", ("u1", "Code에 보내 줘"), vec![approval_event("card-1")], None);
    rejected.answer = Some(json!({ "approvalId": "card-1", "optionId": "reject" }));
    let v = view(&restore_turns(&[rejected], None));
    assert_eq!(v.answerable, "");
    let row = v.rows.iter().find(|r| r.kind == RowKind::ToolAction).unwrap();
    let tool = row.tool_action.as_ref().unwrap();
    assert_eq!(tool.answered, "rejected");
    assert!(!tool.answerable);

    let mut approved = turn("t1", ("u1", "Code에 보내 줘"), vec![approval_event("card-1")], None);
    approved.answer = Some(json!({ "approvalId": "card-1", "optionId": "approve" }));
    let v = view(&restore_turns(&[approved], None));
    let row = v.rows.iter().find(|r| r.kind == RowKind::ToolAction).unwrap();
    assert_eq!(row.tool_action.as_ref().unwrap().answered, "approved");

    let mut status_only = turn("t1", ("u1", "지원해 줘"), vec![approval_event("card-1")], None);
    status_only.answer = Some(json!({ "id": "card-1", "status": "REJECTED" }));
    let v = view(&restore_turns(&[status_only], None));
    let row = v.rows.iter().find(|r| r.kind == RowKind::ToolAction).unwrap();
    assert_eq!(row.tool_action.as_ref().unwrap().answered, "");
}

#[test]
fn a_tool_action_row_shows_the_host_and_marks_only_the_fields_between_button_and_warning() {
    let card = tool_card(Some(vec![
        ToolActionRow {
            label: "사이트".into(),
            value: "https://example.co.kr/apply/123".into(),
        },
        ToolActionRow {
            label: "누를 버튼".into(),
            value: "지원하기".into(),
        },
        ToolActionRow {
            label: "이름".into(),
            value: "김푸시".into(),
        },
        ToolActionRow {
            label: "비밀번호".into(),
            value: "••••".into(),
        },
        ToolActionRow {
            label: "되돌릴 수 없어요".into(),
            value: "누르면 사이트에 바로 보내져요. 보낸 뒤에는 여기서 취소할 수 없어요.".into(),
        },
    ]));
    let s = ChatState {
        items: vec![ChatItem::ToolAction { card, answer: None }],
        ..empty_chat()
    };
    let v = view(&s);
    let row = v.rows.iter().find(|r| r.kind == RowKind::ToolAction).unwrap();
    let t = row.tool_action.as_ref().unwrap();
    assert_eq!(
        t.rows.iter().map(|r| r.value.as_str()).collect::<Vec<_>>(),
        [
            "example.co.kr",
            "지원하기",
            "김푸시",
            "••••",
            "누르면 사이트에 바로 보내져요. 보낸 뒤에는 여기서 취소할 수 없어요."
        ]
    );
    assert_eq!(t.rows.iter().map(|r| r.field_index).collect::<Vec<_>>(), [-1, -1, 0, 1, -1]);
    assert_eq!(t.field_count, 2);
    assert!(t.has_rows);
}

#[test]
fn an_english_thinking_line_shows_the_thinking_mascot() {
    let v = status("Thinking", "thinking", json!({}));
    assert_eq!((v.status.as_str(), v.mascot), ("생각 중", Mascot::Think));
}

fn card_of(labels: [&str; 3]) -> crate::features::chat::ToolActionView {
    let row = |label: &str| ToolActionRow {
        label: label.into(),
        value: "server value".into(),
    };
    let s = ChatState {
        items: vec![ChatItem::ToolAction {
            card: tool_card(Some(labels.iter().map(|label| row(label)).collect())),
            answer: None,
        }],
        ..empty_chat()
    };
    view(&s).rows.into_iter().find_map(|r| r.tool_action).unwrap()
}

#[test]
fn an_english_button_row_opens_the_numbered_fields() {
    assert_eq!(card_of(["Button to click", "Name", "되돌릴 수 없어요"]).field_count, 1);
}

#[test]
fn an_english_warning_row_closes_the_numbered_fields() {
    assert_eq!(card_of(["누를 버튼", "Name", "This can't be undone"]).field_count, 1);
}

#[test]
fn a_form_field_called_site_keeps_what_will_be_sent() {
    assert_eq!(card_of(["누를 버튼", "Site", "되돌릴 수 없어요"]).rows[1].value, "server value");
}

#[test]
fn an_english_site_row_shows_the_real_host() {
    assert_eq!(card_of(["Site", "Name", "Other"]).rows[0].value, "example.co.kr");
}

#[test]
fn an_english_secret_use_card_names_the_site() {
    let card = VaultCard {
        id: "vault-1".into(),
        flow: "secretUse".into(),
        kind: "saved".into(),
        site_name: "LinkedIn".into(),
        ..VaultCard::default()
    };
    let s = ChatState {
        items: vec![ChatItem::Vault(card)],
        ..empty_chat()
    };
    let row = thread_of("en", &s, 0.0, &Edits::new(), false)
        .rows
        .into_iter()
        .find(|r| r.kind == RowKind::Vault)
        .unwrap();
    assert_eq!(row.vault.title, "Use the info saved from LinkedIn?");
}

#[test]
fn site_action_cards_are_hidden_while_site_actions_are_off() {
    let mut tool = tool_card(None);
    tool.tool = "site_submit".into();
    let login = VaultCard {
        id: "vault-login".into(),
        request_id: "r1".into(),
        flow: "secureInput".into(),
        kind: "login".into(),
        label: "사람인 로그인".into(),
        status: "pending".into(),
        ..VaultCard::default()
    };
    let s = ChatState {
        items: vec![ChatItem::ToolAction { card: tool, answer: None }, ChatItem::Vault(login)],
        ..empty_chat()
    };
    assert!(view(&s).rows.is_empty());
}

#[test]
fn an_unparseable_site_url_keeps_the_row_value() {
    let mut card = tool_card(Some(vec![ToolActionRow {
        label: "사이트".into(),
        value: "https://example.co.kr/apply/123".into(),
    }]));
    card.args.url = "not a url".into();
    let s = ChatState {
        items: vec![ChatItem::ToolAction { card, answer: None }],
        ..empty_chat()
    };
    let v = view(&s);
    let t = v.rows.iter().find(|r| r.kind == RowKind::ToolAction).unwrap().tool_action.as_ref().unwrap();
    assert_eq!(t.rows[0].value, "https://example.co.kr/apply/123");
}

#[test]
fn a_new_message_does_not_close_an_evidence_draft_card() {
    let card = EvidenceDraftCard {
        id: "approval-1".into(),
        title: "프로젝트를 경력에 넣을까요?".into(),
        summary: "한 단락 요약".into(),
        evidence_id: "evidence-1".into(),
        options: vec![
            ToolActionOption {
                id: "add".into(),
                label: "넣기".into(),
            },
            ToolActionOption {
                id: "edit".into(),
                label: "고치기".into(),
            },
            ToolActionOption {
                id: "skip".into(),
                label: "안 넣기".into(),
            },
        ],
    };
    let s = ChatState {
        items: vec![ChatItem::EvidenceDraft { card, answer: None }],
        ..empty_chat()
    };
    let s = reduce(&s, &send("u2", "새 메시지", 1.0));
    let v = view(&s);
    let row = v.rows.iter().find(|r| r.kind == RowKind::EvidenceDraft).unwrap();
    let evidence = row.evidence.as_ref().unwrap();
    assert_eq!(evidence.id, "approval-1");
    assert_eq!(evidence.answer, "");
    assert!(evidence.answerable);
    let answered = reduce(
        &s,
        &ChatAction::EvidenceAnswered {
            id: "approval-1".into(),
            option: "add".into(),
        },
    );
    let v = view(&answered);
    let row = v.rows.iter().find(|r| r.kind == RowKind::EvidenceDraft).unwrap();
    assert_eq!(row.evidence.as_ref().unwrap().answer, "added");
    assert!(!row.evidence.as_ref().unwrap().answerable);
    assert_eq!(EvidenceAnswer::Edited.as_str(), "edited");
}

#[test]
fn a_tool_action_without_rows_falls_back_to_its_summary() {
    let s = ChatState {
        items: vec![ChatItem::ToolAction {
            card: tool_card(None),
            answer: Some(ToolAnswer::Rejected),
        }],
        ..empty_chat()
    };
    let v = view(&s);
    let t = v.rows.iter().find(|r| r.kind == RowKind::ToolAction).unwrap().tool_action.as_ref().unwrap();
    assert!(!t.has_rows);
    assert!(t.rows.is_empty());
    assert_eq!(t.summary, "사이트에서 제출해요");
    assert_eq!(t.answered, "rejected");
}

#[test]
fn run_outcomes_unify_the_four_endings_and_their_legacy_statuses() {
    assert_eq!(run_outcome("succeeded"), Some(RunOutcome::Succeeded));
    assert_eq!(run_outcome("interrupted"), Some(RunOutcome::Interrupted));
    assert_eq!(run_outcome("cancelled"), Some(RunOutcome::Cancelled));
    assert_eq!(run_outcome("failed"), Some(RunOutcome::Failed));
    assert_eq!(run_outcome("completed"), Some(RunOutcome::Succeeded));
    assert_eq!(run_outcome("waiting_input"), Some(RunOutcome::Interrupted));
    assert_eq!(run_outcome("idle"), None);
    assert_eq!(code_session_status_label("ko", "cancelled"), "취소됨");
    assert_eq!(code_session_status_label("ko", "idle"), "대기");
    assert_eq!(code_session_status_label("ko", "succeeded"), "완료");
    assert_eq!(tool_status_label("ko", "done"), "완료");
    assert_eq!(tool_status_label("ko", "waiting"), "대기");
    assert_eq!(tool_status_label("ko", "failed"), "실패");
    assert_eq!(tool_status_label("ko", "cancelled"), "취소");
    assert_eq!(tool_status_label("en", "cancelled"), "Canceled");
}

#[test]
fn english_header_copy_comes_from_the_catalog() {
    use crate::shared::api::contract::{Bot, BotColor, BotDetail, BotKind};
    let bot = |display_name: &str, kind| BotDetail {
        bot: Bot {
            id: "b".into(),
            kind,
            display_name: display_name.into(),
            company_name: String::new(),
            color: Some(BotColor::Teal),
            posting_id: None,
            notifications_muted: false,
            revision: 0.0,
            created_at: String::new(),
            last_activity_at: String::new(),
            last_message: None,
            unread: false,
            activity: None,
            outcome: None,
        },
        posting: None,
        fit: None,
        material_count: None,
        allowed_sites: None,
    };
    let header = header_of("en", &bot("모아페이", BotKind::Company));
    assert_eq!(header.profile_label, "View 모아페이 Bot profile");
    assert_eq!(header.placeholder, "Ask 모아페이 Bot");
    assert_eq!(header.clear_title, "Delete your conversation with 모아페이 Bot?");
}

fn turn_with(id: &str, status: &str, user: &str, answer: Option<&str>, events: Vec<Json>) -> Turn {
    Turn {
        id: id.into(),
        status: status.into(),
        created_at: AT.into(),
        user: Some(TurnUser {
            message_id: format!("m-{id}"),
            text: user.into(),
            attachments: vec![],
        }),
        answer: None,
        events,
        assistant: answer.map(|text| TurnAssistant {
            message_id: format!("a-{id}"),
            text: text.into(),
            sources: vec![],
        }),
    }
}

fn no_answer(items: &[ChatItem]) -> Vec<&ChatItem> {
    items
        .iter()
        .filter(|item| matches!(item, ChatItem::Error { error, .. } if error.code == "NO_ANSWER"))
        .collect()
}

#[test]
fn a_done_with_tools_only_gets_one_no_answer_row_with_a_retry_button() {
    let s = run(
        &[
            send("u1", "해 줘", 0.0),
            frame(json!({ "type": "tool", "name": "read", "state": "ok", "summary": "읽음" }), 1.0, "t1"),
            frame(json!({ "type": "done", "operation": null }), 2.0, "t1"),
        ],
        empty_chat(),
    );
    let errors = no_answer(&s.items);
    assert_eq!(errors.len(), 1);
    assert!(matches!(errors[0], ChatItem::Error { retry: true, retry_turn: Some(turn), .. } if turn == "t1"));
    assert!(matches!(s.run, Run::Idle { .. }));
}

#[test]
fn a_live_failed_turn_keeps_the_server_error_text_and_gets_one_retry_row() {
    let s = run(
        &[
            send("u1", "해 줘", 0.0),
            frame(
                json!({ "type": "error", "error": { "code": "TURN_FAILED", "message": "서버 오류", "userMessage": "서버 오류" } }),
                1.0,
                "t1",
            ),
            frame(json!({ "type": "done", "operation": null }), 2.0, "t1"),
        ],
        empty_chat(),
    );
    let errors: Vec<_> = s.items.iter().filter(|item| matches!(item, ChatItem::Error { .. })).collect();
    assert_eq!(errors.len(), 1);
    assert!(matches!(errors[0], ChatItem::Error { retry: true, retry_turn: Some(turn), .. } if turn == "t1"));
    let v = view(&s);
    let row = v.rows.iter().find(|r| r.retry).expect("the retry row");
    assert_eq!(row.text, "서버 오류");
}

#[test]
fn a_live_error_with_its_own_action_keeps_it_and_gets_no_retry_row() {
    let s = run(
        &[
            send("u1", "해 줘", 0.0),
            frame(
                json!({ "type": "error", "error": { "code": "NEEDS_PERSON", "message": "사람이 필요해요", "userMessage": "사람이 필요해요" } }),
                1.0,
                "t1",
            ),
        ],
        empty_chat(),
    );
    let errors: Vec<_> = s.items.iter().filter(|item| matches!(item, ChatItem::Error { .. })).collect();
    assert_eq!(errors.len(), 1);
    assert!(matches!(errors[0], ChatItem::Error { retry: false, .. }));
}

#[test]
fn a_done_without_any_user_message_adds_no_no_answer_row() {
    let s = run(&[frame(json!({ "type": "done", "operation": null }), 1.0, "t1")], empty_chat());
    assert!(no_answer(&s.items).is_empty());
}

#[test]
fn a_done_with_a_file_or_a_code_session_has_no_no_answer_row() {
    for frame_body in [
        json!({ "type": "file", "name": "a.pdf", "mime": "application/pdf", "fileId": "f1", "downloadUrl": "u" }),
        json!({ "type": "codeSession", "sessionId": "c1", "title": "Code", "status": "ready", "createdAt": AT }),
    ] {
        let s = run(
            &[
                send("u1", "해 줘", 0.0),
                frame(frame_body, 1.0, "t1"),
                frame(json!({ "type": "done", "operation": null }), 2.0, "t1"),
            ],
            empty_chat(),
        );
        assert!(no_answer(&s.items).is_empty());
    }
}

#[test]
fn a_stopped_turn_keeps_its_notice_and_has_no_no_answer_row() {
    let s = run(
        &[send("u1", "해 줘", 0.0), frame(json!({ "type": "cancelled", "resumable": false }), 1.0, "t1")],
        empty_chat(),
    );
    assert!(no_answer(&s.items).is_empty());
    assert!(s.items.iter().any(|item| matches!(item, ChatItem::Notice { .. })));
}

#[test]
fn a_restored_newest_turn_without_an_answer_gets_the_error_and_an_older_one_does_not() {
    let newest = turn_with("t2", "DONE", "두 번째", None, vec![]);
    let older = turn_with("t1", "DONE", "첫 번째", None, vec![]);
    let s = restore_turns(&[newest, older.clone()], None);
    let errors = no_answer(&s.items);
    assert_eq!(errors.len(), 1);
    assert!(matches!(errors[0], ChatItem::Error { retry_turn: Some(turn), .. } if turn == "t2"));

    let answered_newest = turn_with(
        "t2",
        "DONE",
        "두 번째",
        Some("네"),
        vec![json!({ "type": "token", "text": "네", "seq": 1, "at": AT })],
    );
    let s = restore_turns(&[answered_newest, older], None);
    assert!(no_answer(&s.items).is_empty());
}

#[test]
fn a_failed_turn_with_fixed_text_keeps_one_error_row_and_gets_the_button() {
    let failed = turn_with(
        "t1",
        "FAILED",
        "해 줘",
        Some("잠시 뒤에 다시 시도해 주세요."),
        vec![
            json!({ "type": "token", "text": "잠시 뒤에 다시 시도해 주세요.", "seq": 1, "at": AT }),
            json!({ "type": "error", "error": { "code": "TURN_FAILED", "message": "잠시 뒤에 다시 시도해 주세요.", "userMessage": "잠시 뒤에 다시 시도해 주세요." }, "seq": 2, "at": AT }),
        ],
    );
    let s = restore_turns(&[failed], None);
    let errors: Vec<_> = s.items.iter().filter(|item| matches!(item, ChatItem::Error { .. })).collect();
    assert_eq!(errors.len(), 1);
    assert!(matches!(errors[0], ChatItem::Error { retry: true, retry_turn: Some(turn), .. } if turn == "t1"));
}

#[test]
fn a_pending_turn_without_live_keeps_the_working_row_and_backs_off_rereads() {
    let pending = turn_with("t1", "PENDING", "해 줘", None, vec![]);
    let first = restore_turns(&[pending.clone()], None);
    assert!(matches!(first.run, Run::Running { .. }));
    assert_eq!(first.liveness.reread_ms, 2_000.0);
    assert_eq!(first.liveness.reread_key, 1.0);
    assert!(no_answer(&first.items).is_empty());
    let second = restore_turns_with(&[pending.clone()], None, first.liveness.reread_ms, first.liveness.clone());
    assert_eq!(second.liveness.reread_ms, 4_000.0);
    let third = restore_turns_with(&[pending.clone()], None, second.liveness.reread_ms, second.liveness.clone());
    assert_eq!(third.liveness.reread_ms, 8_000.0);
    let fourth = restore_turns_with(&[pending], None, third.liveness.reread_ms, third.liveness.clone());
    assert_eq!(fourth.liveness.reread_ms, 15_000.0);
}

#[test]
fn a_late_frame_of_the_old_turn_does_not_land_under_the_new_message() {
    let first = run(
        &[
            send("u1", "첫 번째", 0.0),
            frame(json!({ "type": "token", "text": "옛날 답", "seq": 1 }), 1.0, "t1"),
            frame(json!({ "type": "done", "operation": null }), 2.0, "t1"),
        ],
        empty_chat(),
    );
    let second = reduce(
        &first,
        &ChatAction::Send {
            id: "u2".into(),
            text: "두 번째".into(),
            at: 3_000.0,
            chips: None,
        },
    );
    let late = reduce(&second, &frame(json!({ "type": "token", "text": "늦은 답", "seq": 3 }), 3.0, "t1"));
    assert_eq!(late, second);
    let fresh = reduce(&late, &frame(json!({ "type": "token", "text": "새 답", "seq": 1 }), 4.0, "t2"));
    assert!(texts_of(&fresh).contains(&"새 답".to_string()));
}

fn texts_of(s: &ChatState) -> Vec<String> {
    s.items
        .iter()
        .filter_map(|item| match item {
            ChatItem::AgentText { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_no_answer_copy_comes_from_the_english_catalog() {
    assert_eq!(catalog_text("en", "chat.error.noAnswer", &[]), "No answer came back. Try again.");
}

fn cut_off(language: &str, message: &str, answer: &str) -> Vec<(String, String, bool)> {
    let error = json!({ "type": "error", "error": { "code": "TURN_INTERRUPTED", "message": message } });
    let token = json!({ "type": "token", "text": answer });
    let live = run(
        &[send("u1", "해 줘", 0.0), frame(token.clone(), 1.0, "t1"), frame(error.clone(), 2.0, "t1")],
        empty_chat(),
    );
    let stamped = |mut event: Json, seq: u32| {
        event["seq"] = json!(seq);
        event["at"] = json!(AT);
        event
    };
    let events = vec![stamped(token, 1), stamped(error, 2)];
    let stored = restore_turns(&[turn_with("t1", "FAILED", "해 줘", Some(answer), events)], None);
    let rows = |s: &ChatState| {
        thread_of(language, s, 0.0, &Edits::new(), false)
            .rows
            .into_iter()
            .filter(|r| r.kind == RowKind::Notice)
            .map(|r| (r.text, r.retry_turn, r.retry))
            .collect::<Vec<_>>()
    };
    assert_eq!(rows(&live), rows(&stored));
    rows(&live)
}

#[test]
fn a_cut_off_answer_that_says_so_has_a_retry_row_without_a_second_sentence() {
    for (language, said) in [
        ("ko", "답이 중간에 끊겼어요. 한 번 더 보내 주세요."),
        ("en", "The reply was cut off. Please send it again."),
    ] {
        let rows = cut_off(language, said, &format!("앞부분\n\n{said}\n"));
        assert_eq!(rows, [(String::new(), "t1".to_string(), true)]);
    }
}

#[test]
fn a_cut_off_answer_without_the_sentence_keeps_the_apps_own_and_hides_the_technical_line() {
    for language in ["ko", "en"] {
        for message in ["the reply stopped partway; send the message again", ""] {
            let rows = cut_off(language, message, "앞부분");
            assert_eq!(rows, [(catalog_text(language, "chat.error.default", &[]), "t1".to_string(), true)]);
        }
    }
}
