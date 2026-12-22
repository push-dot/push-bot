use std::sync::Arc;

use serde_json::{json, Value as Json};

use crate::features::a2ui::{surface_view, CardInput, EditKind, ModelEdit, PressKind, ViewInput};
use crate::features::chat::{
    code_session_status_label, elapsed_text, empty_chat, error_text, event_of, header_of, reduce, restore_turns, run_outcome, thread_of, tool_status_label,
    turn_failed, ChatAction, ChatItem, ChatState, Edits, EvidenceAnswer, EvidenceDraftCard, Mascot, RowKind, RunOutcome, ServerError, SourceLink,
    ToolActionArgs, ToolActionCard, ToolActionOption, ToolActionRow, ToolAnswer, ToolItem, ToolState, VaultCard,
};
use crate::features::files::{upload_failure_of, UploadPurpose};
use crate::shared::api::contract::{Attachment, Turn, TurnAssistant, TurnUser};
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::text::keep_hangul_words;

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

#[test]
fn a_send_refused_for_credits_draws_no_line_and_marks_the_chat_out_of_credits() {
    let v = view(&refused("INSUFFICIENT_CREDITS"));
    assert_eq!(v.rows.iter().map(|r| r.kind).collect::<Vec<_>>(), [RowKind::User]);
    assert!(v.credits_out && v.failed);
    assert!(view(&refused("FEATURE_DISABLED")).credits_out);
    assert!(!view(&running()).credits_out);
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
    };
    let user = |text: &str| ChatItem::User {
        id: "u".into(),
        text: text.into(),
        chips: None,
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
