use super::*;

#[test]
fn a_long_title_is_cut_between_words_and_says_so() {
    assert_eq!(
        title_of("Answer in two sentences what this repository does"),
        "Answer in two sentences what this…"
    );
    assert_eq!(
        title_of("이 저장소가 하는 일을 두 문장으로 알려 주고 테스트를 돌리는 방법도 함께 알려 주세요"),
        "이 저장소가 하는 일을 두 문장으로 알려 주고 테스트를 돌리는 방법도…"
    );
    assert_eq!(title_of(&"가".repeat(41)), format!("{}…", "가".repeat(40)));
    assert_eq!(title_of(&"a".repeat(40)), "a".repeat(40));
}

#[test]
fn an_english_picture_keeps_its_untranslated_format() {
    let attachment = AttachmentWire {
        id: "a1".into(),
        name: "a.png".into(),
        media_type: "image/png".into(),
        kind: "image".into(),
        size_bytes: 10.0,
        created_at: String::new(),
        original_removed_reason: None,
    };
    let shown = attachment_shape_in("en", &attachment);
    assert_eq!((shown.kind.as_str(), shown.format.as_str()), ("Image", "image"));
}

#[test]
fn a_kept_painted_picture_does_not_ask_for_another_file() {
    let attachment = AttachmentWire {
        id: "a1".into(),
        name: "a.png".into(),
        media_type: "image/png".into(),
        kind: "image".into(),
        size_bytes: 10.0,
        created_at: String::new(),
        original_removed_reason: Some("CARD".into()),
    };
    assert_eq!(attachment_shape_in("ko", &attachment).notice, "사진에서 카드 번호를 가렸어요.");
}

#[test]
fn forgetting_a_session_drops_its_slot() {
    let mut desk = Desk::default();
    desk.slot("s1").view.id = "s1".into();
    desk.slot("s2").view.id = "s2".into();
    desk.forget_session("s1");
    assert!(!desk.slots.contains_key("s1"));
    assert!(desk.slots.contains_key("s2"));
}

#[test]
fn a_fenced_code_reply_is_one_code_block_on_the_finished_line_path() {
    let message = MessageWire {
        id: "m1".into(),
        role: "assistant".into(),
        body: FENCED.into(),
        attachments: Vec::new(),
    };
    let mut view = View::fresh("s1");
    apply_saved("ko", 0.0, crate::shared::utils::time::KOREA, &mut view, vec![message], Vec::new());
    assert_eq!(view.lines[0].blocks.len(), 1);
    assert_eq!(view.lines[0].blocks[0].kind, BlockKind::Code);
    assert_eq!(line_texts(&view.lines[0].blocks), FENCED_BODY);
    assert!(view.lines[0].paragraphs.is_empty());
}

#[test]
fn a_fenced_code_reply_is_one_code_block_on_the_live_path() {
    let mut view = View::fresh("s1");
    for (seq, text) in ["```text\n", "NPM_INSTALL_EXIT=0 left-pad\n", "```"].into_iter().enumerate() {
        apply_frame(
            "ko",
            0.0,
            crate::shared::utils::time::KOREA,
            &mut view,
            Frame::Token {
                seq: seq as f64 + 1.0,
                text: text.into(),
            },
        );
    }
    let live = md_blocks(&view.live);
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].kind, BlockKind::Code);
    assert_eq!(line_texts(&live), ["NPM_INSTALL_EXIT=0 left-pad"]);
}

#[test]
fn a_fenced_code_reply_with_a_blank_line_stays_one_code_block_in_paragraphs() {
    let parts = md_paragraphs("앞\n\n```text\nfirst\n\nsecond\n```");
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[1].len(), 1);
    assert_eq!(parts[1][0].kind, BlockKind::Code);
    assert_eq!(line_texts(&parts[1]), ["first", "", "second"]);
}

#[test]
fn a_plan_title_is_the_first_hash_heading() {
    assert_eq!(plan_heading("# 포트폴리오\n\n## 공고 요건"), Some("포트폴리오".into()));
    assert_eq!(plan_heading("본문만 있어요"), None);
    assert_eq!(plan_heading("## 작은 제목"), None);
    assert_eq!(plan_heading("# 닫힌 제목 #"), Some("닫힌 제목".into()));
}

#[test]
fn only_a_titled_bot_plan_becomes_a_plan_line() {
    let message = |body: &str| MessageWire {
        id: "m1".into(),
        role: "user".into(),
        body: body.into(),
        attachments: Vec::new(),
    };
    let mut view = View::fresh("s1");
    view.from_bot_plan = true;
    view.title = "세션 제목".into();
    apply_saved(
        "ko",
        0.0,
        crate::shared::utils::time::KOREA,
        &mut view,
        vec![message("본문만 있어요")],
        Vec::new(),
    );
    assert!(!view.lines[0].plan);
    assert_eq!(view.lines[0].plan_title, "");

    let mut view = View::fresh("s1");
    view.from_bot_plan = true;
    view.title = "세션 제목".into();
    apply_saved(
        "ko",
        0.0,
        crate::shared::utils::time::KOREA,
        &mut view,
        vec![message("# 포트폴리오\n\n본문")],
        Vec::new(),
    );
    assert!(view.lines[0].plan);
    assert_eq!(view.lines[0].plan_title, "포트폴리오");
}

#[test]
fn the_model_id_is_added_to_create_and_message_bodies() {
    let create = with_model(json!({ "title": "t", "text": "x" }), "anthropic/claude-sonnet-5-5");
    assert_eq!(create["model"], json!("anthropic/claude-sonnet-5-5"));
    let message = with_model(json!({ "text": "x" }), "anthropic/claude-sonnet-5-5");
    assert_eq!(message["model"], json!("anthropic/claude-sonnet-5-5"));
    assert!(with_model(json!({ "text": "x" }), "").get("model").is_none());
}

#[test]
fn three_finished_runs_show_each_answer_once() {
    let mut messages = TWO_TURNS.to_vec();
    messages.extend([("user", "q3"), ("assistant", "a3")]);
    let view = reopened(
        &messages,
        &[("token", "a1"), ("done", ""), ("token", "a2"), ("done", ""), ("token", "a3"), ("done", "")],
    );
    assert_eq!((view.lines.len(), view.live.as_str()), (6, ""));
}

#[test]
fn a_working_run_shows_only_its_own_text() {
    let view = reopened(
        &TWO_TURNS,
        &[("token", "a1"), ("done", ""), ("token", "a2"), ("done", ""), ("token", "a3 so far")],
    );
    assert_eq!(view.live, "a3 so far");
}

#[test]
fn a_cancelled_run_keeps_no_step_text() {
    let mut view = View::fresh_in("ko", "s1");
    let status = frame_of("ko", r#"{"type":"status","phase":"plugins","seq":1}"#).unwrap();
    apply_frame("ko", limit_now(), crate::shared::utils::time::KOREA, &mut view, status);
    assert!(!view.note.is_empty());
    let cancelled = frame_of("ko", r#"{"type":"cancelled","seq":2}"#).unwrap();
    apply_frame("ko", limit_now(), crate::shared::utils::time::KOREA, &mut view, cancelled);
    assert_eq!((view.status.as_str(), view.note.as_str()), ("cancelled", ""));
}

#[test]
fn a_cancelled_last_run_keeps_its_partial_text() {
    let view = reopened(
        &[("user", "q1"), ("assistant", "a1"), ("user", "q2")],
        &[("token", "a1"), ("done", ""), ("token", "part"), ("cancelled", "")],
    );
    assert_eq!(view.live, "part");
}

#[test]
fn a_cancelled_last_run_saved_as_the_last_answer_stands_once() {
    let view = reopened(
        &[("user", "q1"), ("assistant", "part one\npart two")],
        &[("token", "part one"), ("token", "part two"), ("cancelled", "")],
    );
    assert_eq!((view.lines.len(), view.live.as_str()), (2, ""));
}

#[test]
fn a_failed_last_run_keeps_its_partial_text() {
    let view = reopened(
        &[("user", "q1"), ("assistant", "a1"), ("user", "q2")],
        &[("token", "a1"), ("done", ""), ("token", "part"), ("error", "")],
    );
    assert_eq!(view.live, "part");
}

#[test]
fn an_answer_that_differs_from_its_tokens_by_a_line_break_stands_once() {
    let view = reopened(
        &[("user", "q1"), ("assistant", "one\ntwo")],
        &[("token", "one"), ("token", "two"), ("done", "")],
    );
    assert_eq!((view.lines.len(), view.live.as_str()), (2, ""));
}

#[test]
fn a_network_blocked_status_adds_a_log_line_and_does_not_replace_the_status_note() {
    let mut view = View::fresh("s1");
    assert!(!apply_frame(
        "ko",
        0.0,
        crate::shared::utils::time::KOREA,
        &mut view,
        Frame::NetworkBlocked { seq: 1.0 }
    ));
    assert_eq!(view.lines.len(), 1);
    assert_eq!(view.lines[0].body, "허용되지 않은 주소라 막았어요");
    assert_eq!(view.lines[0].id, "network-blocked-1");
    assert!(view.note.is_empty());

    assert!(!apply_frame(
        "ko",
        0.0,
        crate::shared::utils::time::KOREA,
        &mut view,
        Frame::Status {
            seq: 2.0,
            note: "계획을 세우는 중".into(),
            purchased: false,
        }
    ));
    assert_eq!(view.note, "계획을 세우는 중");
    assert_eq!(view.lines.len(), 1);
    assert_eq!(view.lines[0].body, "허용되지 않은 주소라 막았어요");

    apply_frame("ko", 0.0, crate::shared::utils::time::KOREA, &mut view, Frame::NetworkBlocked { seq: 1.0 });
    assert_eq!(view.lines.len(), 1);
}

#[test]
fn a_saved_network_blocked_event_adds_the_same_log_line() {
    let mut view = View::fresh("s1");
    let events = vec![EventWire {
        seq: 3.0,
        kind: "status".into(),
        text: String::new(),
        phase: "network_blocked".into(),
        ..EventWire::default()
    }];
    apply_saved("ko", 0.0, crate::shared::utils::time::KOREA, &mut view, Vec::new(), events);
    assert_eq!(view.lines.len(), 1);
    assert_eq!(view.lines[0].body, "허용되지 않은 주소라 막았어요");
    assert_eq!(view.lines[0].id, "network-blocked-3");
    assert!(view.note.is_empty());
}

#[test]
fn a_live_lost_run_shows_the_servers_sentence_and_drops_the_progress_line() {
    for message in [LOST_KO, LOST_EN] {
        let mut view = View::fresh_in("ko", "s1");
        live(&mut view, json!({ "type": "status", "phase": "plugins", "seq": 1 }));
        assert!(!view.note.is_empty());
        let files = json!([{ "path": "a.rs", "status": "modified", "added": 1, "removed": 0 }]);
        let totals = json!({ "files": 1, "added": 1, "removed": 0 });
        live(
            &mut view,
            json!({ "type": "publish_pending", "publishId": "p1", "seq": 2, "files": files, "totals": totals }),
        );
        live(
            &mut view,
            json!({ "type": "error", "code": "RUN_LOST", "message": message, "details": { "reason": "CHANGES" }, "seq": 3 }),
        );
        assert_eq!((view.error.as_str(), view.note.as_str()), (message, ""));
        assert_eq!((view.status.as_str(), view.running), ("failed", false));
        assert!(view.has_publish);
    }
}

#[test]
fn a_saved_lost_run_shows_the_sentence_until_a_next_run_starts() {
    for message in [LOST_KO, LOST_EN] {
        let mut view = View::fresh_in("ko", "s1");
        apply_saved(
            "ko",
            0.0,
            crate::shared::utils::time::KOREA,
            &mut view,
            Vec::new(),
            vec![lost_event(1.0, message)],
        );
        assert_eq!((view.error_code.as_str(), view.error.as_str()), ("RUN_LOST", message));

        let next = EventWire {
            seq: 2.0,
            kind: "status".into(),
            ..EventWire::default()
        };
        let mut view = View::fresh_in("ko", "s1");
        apply_saved(
            "ko",
            0.0,
            crate::shared::utils::time::KOREA,
            &mut view,
            Vec::new(),
            vec![lost_event(1.0, message), next],
        );
        assert_eq!((view.error_code.as_str(), view.error.as_str()), ("", ""));
    }
}

#[test]
fn a_saved_cancelled_run_with_reason_lost_shows_no_error() {
    let view = reopened(&[("user", "q1")], &[("cancelled", "")]);
    assert_eq!(view.error, "");
}

#[test]
fn the_session_list_prefers_the_run_outcome_over_the_legacy_status() {
    let body = json!([
        { "id": "s1", "title": "취소한 작업", "status": "idle", "outcome": "cancelled" },
        { "id": "s2", "title": "새 작업", "status": "idle", "outcome": null }
    ]);
    let value = list_view_counted("ko", Ok(Some(body))).unwrap().0;
    let parsed = shapes::CodeSessions::from_value(&value).unwrap();
    assert_eq!(parsed.items[0].status, "cancelled");
    assert_eq!(parsed.items[1].status, "idle");
}

#[test]
fn a_session_list_body_that_is_not_an_array_is_malformed() {
    assert_eq!(list_view_counted("ko", Ok(Some(json!({ "items": [] })))).unwrap_err().code, "INVALID_RESPONSE");
    assert_eq!(list_view_counted("ko", Ok(None)).unwrap_err().code, "INVALID_RESPONSE");
}
