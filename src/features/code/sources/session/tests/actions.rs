use super::*;

#[test]
fn a_publish_pending_frame_parses_its_id_files_and_totals() {
    let frame = frame_of(
        "ko",
        r#"{"type":"publish_pending","publishId":"p1","seq":2,"files":[{"path":"src/a.rs","status":"modified","added":2,"removed":1}],"totals":{"files":1,"added":2,"removed":1}}"#,
    );
    match frame {
        Some(Frame::PublishPending { seq, id, files, totals }) => {
            assert_eq!(seq, 2.0);
            assert_eq!(id, "p1");
            assert_eq!(files.len(), 1);
            assert_eq!(totals.added, 2.0);
        }
        _ => panic!("publish_pending did not parse"),
    }
}

#[test]
fn publish_pending_merges_into_the_card_and_get_replaces_it() {
    let mut view = View::fresh("s1");
    view.has_publish = true;
    view.publish = PublishWire {
        id: "p1".into(),
        title: "기존 제목".into(),
        ..PublishWire::default()
    };
    let frame = Frame::PublishPending {
        seq: 2.0,
        id: "p1".into(),
        files: vec![PublishFileWire {
            path: "src/a.rs".into(),
            status: "modified".into(),
            added: 2.0,
            removed: 1.0,
        }],
        totals: PublishTotalsWire {
            files: 1.0,
            added: 2.0,
            removed: 1.0,
        },
    };
    assert!(!apply_frame("ko", 0.0, crate::shared::utils::time::KOREA, &mut view, frame));
    assert_eq!(view.publish.status, "PENDING");
    assert_eq!(view.publish.title, "기존 제목");
    assert_eq!(view.publish.files.len(), 1);
    assert_eq!(view.seq, 2.0);

    let body = json!({ "id": "p1", "status": "PUBLISHED", "title": "새 제목", "publishedAs": "user" });
    apply_publish(&mut view, Ok(Some(body)));
    assert_eq!(view.publish.status, "PUBLISHED");
    assert_eq!(view.publish.title, "새 제목");
    assert_eq!(view.publish.published_as, "user");
    assert!(view.has_publish);

    let missing = crate::shared::api::errors::failure_from(404, Some(&json!({ "error": { "code": "NO_PUBLISH" } })), "");
    apply_publish(&mut view, Err(missing));
    assert!(!view.has_publish);
    assert_eq!(view.publish.id, "");
}

#[test]
fn an_action_pending_frame_inserts_once_and_keeps_the_first() {
    let mut view = View::fresh("s1");
    let first = Frame::ActionPending {
        seq: 1.0,
        action: ActionWire {
            id: "a1".into(),
            kind: "merge".into(),
            status: "PENDING".into(),
            title: "첫 제안".into(),
            ..ActionWire::default()
        },
    };
    assert!(!apply_frame("ko", 0.0, crate::shared::utils::time::KOREA, &mut view, first));
    assert_eq!(view.actions.len(), 1);
    let duplicate = Frame::ActionPending {
        seq: 2.0,
        action: ActionWire {
            id: "a1".into(),
            kind: "merge".into(),
            status: "PENDING".into(),
            title: "바뀐 제안".into(),
            ..ActionWire::default()
        },
    };
    apply_frame("ko", 0.0, crate::shared::utils::time::KOREA, &mut view, duplicate);
    assert_eq!(view.actions.len(), 1);
    assert_eq!(view.actions[0].title, "첫 제안");
    assert_eq!(view.seq, 2.0);
}

#[test]
fn apply_actions_replaces_the_list_and_keeps_it_on_failure() {
    let mut view = View::fresh("s1");
    view.actions.push(ActionWire {
        id: "old".into(),
        ..ActionWire::default()
    });
    apply_actions(&mut view, Ok(Some(json!([{ "id": "a2", "type": "issue", "status": "PENDING" }]))));
    assert_eq!(view.actions.len(), 1);
    assert_eq!(view.actions[0].id, "a2");
    let failure = crate::shared::api::errors::failure_from(500, None, "");
    apply_actions(&mut view, Err(failure));
    assert_eq!(view.actions.len(), 1);
    assert_eq!(view.actions[0].id, "a2");
}

#[test]
fn action_failures_stay_pending_with_korean_except_a_github_call_failure() {
    let mut view = View::fresh("s1");
    view.actions.push(ActionWire {
        id: "a1".into(),
        status: "PENDING".into(),
        ..ActionWire::default()
    });
    let conflict = crate::shared::api::errors::failure_from(409, Some(&json!({ "error": { "code": "CHECKS_FAILING", "message": "checks failed" } })), "");
    set_action_failure("ko", &mut view, "a1", true, &conflict);
    assert_eq!(view.actions[0].client_error, "체크가 끝나야 머지할 수 있어요.");
    assert_eq!(view.actions[0].status, "PENDING");
    let failed = crate::shared::api::errors::failure_from(
        502,
        Some(&json!({ "error": { "code": "GITHUB_CALL_FAILED", "message": "GitHub call failed" } })),
        "",
    );
    set_action_failure("ko", &mut view, "a1", true, &failed);
    assert_eq!(view.actions[0].status, "FAILED");
    assert_eq!(view.actions[0].error.message, "GitHub에서 처리하지 못했어요.");
    assert_eq!(view.actions[0].client_error, "");
}

#[test]
fn attachments_are_added_to_create_and_message_bodies_only_when_non_empty() {
    let ids = vec!["a".to_string(), "b".to_string()];
    let create = with_attachments(json!({ "title": "t", "text": "x" }), &ids);
    assert_eq!(create["attachments"], json!(["a", "b"]));
    let message = with_attachments(json!({ "text": "x" }), &ids);
    assert_eq!(message["attachments"], json!(["a", "b"]));
    assert!(with_attachments(json!({ "text": "x" }), &[]).get("attachments").is_none());
}

#[test]
fn an_attachment_validation_error_is_not_a_model_rejection() {
    let body = serde_json::to_vec(&json!({ "error": { "code": "VALIDATION_ERROR", "details": { "field": "attachments", "id": "att-1" } } })).unwrap();
    let outcome = exact_runner::Outcome::Response(exact_runner::Response {
        status: 400,
        headers: vec![],
        body,
    });
    assert!(!model_rejected_outcome(&outcome));
    let failure = outcome_failure(&outcome).unwrap();
    let (message, id) = send_failure("ko", &failure);
    assert_eq!(message, "보낼 수 없는 파일이 있어요. 표시된 파일을 빼고 다시 올려 주세요.");
    assert_eq!(id, "att-1");
}

#[test]
fn an_attachment_conflict_is_not_no_active_stream() {
    let body = serde_json::to_vec(&json!({ "error": { "code": "ATTACHMENT_IN_USE", "details": { "id": "att-1" } } })).unwrap();
    let outcome = exact_runner::Outcome::Response(exact_runner::Response {
        status: 409,
        headers: vec![],
        body,
    });
    assert!(!ended_no_active_stream(&outcome));
    let failure = outcome_failure(&outcome).unwrap();
    let (message, id) = send_failure("ko", &failure);
    assert_eq!(message, "이미 다른 메시지에 쓴 파일이에요. 파일을 다시 올려 주세요.");
    assert_eq!(id, "att-1");
}

#[test]
fn only_the_no_active_stream_code_reloads_the_session() {
    let outcome = |code: &str| {
        exact_runner::Outcome::Response(exact_runner::Response {
            status: 409,
            headers: vec![],
            body: serde_json::to_vec(&json!({ "error": { "code": code } })).unwrap(),
        })
    };
    assert!(ended_no_active_stream(&outcome("NO_ACTIVE_STREAM")));
    assert!(!ended_no_active_stream(&outcome("ATTACHMENT_IN_USE")));
}

#[test]
fn a_send_413_names_the_total_attachment_limit() {
    let failure = ApiFailure {
        kind: crate::shared::api::errors::ErrorKind::Invalid,
        status: 413,
        code: "PAYLOAD_TOO_LARGE".into(),
        message: String::new(),
        user_message: None,
        details: None,
    };
    assert_eq!(
        send_failure("ko", &failure).0,
        "한 번에 25MB까지 보낼 수 있어요. 파일을 줄여서 다시 보내 주세요."
    );
}

#[test]
fn attachment_labels_are_short_korean_sizes() {
    assert_eq!(kind_label("ko", "image"), "이미지");
    assert_eq!(kind_label("ko", "pdf"), "PDF");
    assert_eq!(kind_label("ko", "text"), "텍스트");
    assert_eq!(size_label(500.0), "500B");
    assert_eq!(size_label(2048.0), "2KB");
    assert_eq!(size_label(5.0 * 1024.0 * 1024.0), "5.0MB");
}

#[test]
fn a_stream_403_with_model_not_allowed_is_recognized() {
    let body = serde_json::to_vec(&json!({ "error": { "code": "MODEL_NOT_ALLOWED", "details": { "requiredPlan": "ULTRA" } } })).unwrap();
    let outcome = exact_runner::Outcome::Response(exact_runner::Response {
        status: 403,
        headers: vec![],
        body,
    });
    assert!(model_rejected_outcome(&outcome));
    let invalid = exact_runner::Outcome::Response(exact_runner::Response {
        status: 400,
        headers: vec![],
        body: serde_json::to_vec(&json!({ "error": { "code": "VALIDATION_ERROR" } })).unwrap(),
    });
    assert!(model_rejected_outcome(&invalid));
    let other = exact_runner::Outcome::Response(exact_runner::Response {
        status: 403,
        headers: vec![],
        body: serde_json::to_vec(&json!({ "error": { "code": "NOPE" } })).unwrap(),
    });
    assert!(!model_rejected_outcome(&other));
}

#[test]
fn a_live_code_limit_error_uses_the_approved_text_not_the_server_message() {
    let frame = frame_of(
        "ko",
        r#"{"type":"error","code":"CODE_LIMIT_REACHED","message":"server says no","details":{"limit":"FIVE_HOURS","reason":"USED","opensAt":"2026-12-23T11:20:00Z","keySource":"CREDITS"}}"#,
    )
    .unwrap();
    let mut view = View::fresh_in("ko", "s1");
    apply_frame("ko", limit_now(), crate::shared::utils::time::KOREA, &mut view, frame);
    assert_eq!(view.error_code, "CODE_LIMIT_REACHED");
    assert_eq!(view.error_limit, "FIVE_HOURS");
    assert_eq!(view.error_reason, "USED");
    assert_eq!(view.error_opens_at, "2026-12-23T11:20:00Z");
    assert_eq!(view.error_key_source, "CREDITS");
    assert_eq!(view.error, "5시간 한도를 다 썼어요. 오후 8:20에 다시 쓸 수 있어요.");
    assert!(!view.error.contains("server says no"));
}

#[test]
fn a_live_running_refusal_uses_text_7_and_an_unknown_limit_uses_text_9() {
    let running = frame_of(
        "en",
        r#"{"type":"error","code":"CODE_LIMIT_REACHED","message":"no","details":{"limit":"WEEK","reason":"RUNNING","opensAt":null,"keySource":"CREDITS"}}"#,
    )
    .unwrap();
    let mut view = View::fresh_in("en", "s1");
    apply_frame("en", limit_now(), crate::shared::utils::time::KOREA, &mut view, running);
    assert_eq!(view.error, "Send this again when your other Code run finishes.");
    let unknown = frame_of(
        "en",
        r#"{"type":"error","code":"CODE_LIMIT_REACHED","message":"no","details":{"limit":"MONTH","reason":"USED","opensAt":"2026-12-23T11:20:00Z","keySource":"CREDITS"}}"#,
    )
    .unwrap();
    let mut view = View::fresh_in("en", "s1");
    apply_frame("en", limit_now(), crate::shared::utils::time::KOREA, &mut view, unknown);
    assert_eq!(view.error, "You've reached your Code limit. You can continue when it resets.");
}

#[test]
fn purchased_credits_are_kept_from_running_status_and_done() {
    let status = frame_of("ko", r#"{"type":"status","phase":"running","purchasedCredits":true,"seq":1}"#).unwrap();
    let mut view = View::fresh_in("ko", "s1");
    apply_frame("ko", limit_now(), crate::shared::utils::time::KOREA, &mut view, status);
    assert!(view.purchased_credits);
    let done = frame_of("ko", r#"{"type":"done","purchasedCredits":true,"seq":2}"#).unwrap();
    let mut view = View::fresh_in("ko", "s1");
    apply_frame("ko", limit_now(), crate::shared::utils::time::KOREA, &mut view, done);
    assert!(view.purchased_credits);
}

#[test]
fn a_stored_session_keeps_the_limit_error_and_purchased_credits() {
    let body = json!({"events": [
        {"seq": 1, "kind": "status", "payload": {"type": "status", "phase": "running", "purchasedCredits": true}},
        {"seq": 2, "kind": "error", "payload": {"type": "error", "code": "CODE_LIMIT_REACHED", "message": "server says no", "details": {"limit": "WEEK", "reason": "USED", "opensAt": "2026-12-30T06:20:00Z", "keySource": "CREDITS"}}}
    ]});
    let events = read_events(&body);
    let mut view = View::fresh_in("ko", "s1");
    apply_saved("ko", limit_now(), crate::shared::utils::time::KOREA, &mut view, vec![], events);
    assert!(view.purchased_credits);
    assert_eq!(view.error_code, "CODE_LIMIT_REACHED");
    assert_eq!(view.error_limit, "WEEK");
    assert_eq!(view.error, "주간 한도를 다 썼어요. 12월 30일 오후 3:20에 다시 쓸 수 있어요.");
    assert!(!view.error.contains("server says no"));
}

#[test]
fn a_limit_refusal_before_a_later_run_does_not_stay_on_the_session() {
    let events = stored(json!([
        {"seq": 1, "kind": "error", "payload": {"type": "error", "code": "CODE_LIMIT_REACHED", "message": "no", "details": {"limit": "FIVE_HOURS", "reason": "USED", "opensAt": "2026-12-23T11:20:00Z", "keySource": "CREDITS"}}},
        {"seq": 2, "kind": "status", "payload": {"type": "status", "phase": "running"}},
        {"seq": 3, "kind": "done", "payload": {"type": "done"}}
    ]));
    let mut view = View::fresh_in("ko", "s1");
    apply_saved("ko", limit_now(), crate::shared::utils::time::KOREA, &mut view, vec![], events);
    assert_eq!(view.error_code, "");
    assert_eq!(view.error, "");
    assert_eq!(view.error_limit, "");
    assert!(!view.purchased_credits);
}

#[test]
fn purchased_credits_of_an_old_run_do_not_mark_a_later_run() {
    let events = stored(json!([
        {"seq": 1, "kind": "status", "payload": {"type": "status", "phase": "running", "purchasedCredits": true}},
        {"seq": 2, "kind": "done", "payload": {"type": "done", "purchasedCredits": true}},
        {"seq": 3, "kind": "status", "payload": {"type": "status", "phase": "running"}},
        {"seq": 4, "kind": "done", "payload": {"type": "done"}}
    ]));
    let mut view = View::fresh_in("ko", "s1");
    apply_saved("ko", limit_now(), crate::shared::utils::time::KOREA, &mut view, vec![], events);
    assert!(!view.purchased_credits);
}

#[test]
fn a_refusal_in_the_last_run_still_shows_its_error() {
    let events = stored(json!([
        {"seq": 1, "kind": "status", "payload": {"type": "status", "phase": "running"}},
        {"seq": 2, "kind": "done", "payload": {"type": "done"}},
        {"seq": 3, "kind": "error", "payload": {"type": "error", "code": "CODE_LIMIT_REACHED", "message": "no", "details": {"limit": "WEEK", "reason": "USED", "opensAt": "2026-12-30T06:20:00Z", "keySource": "CREDITS"}}}
    ]));
    let mut view = View::fresh_in("ko", "s1");
    apply_saved("ko", limit_now(), crate::shared::utils::time::KOREA, &mut view, vec![], events);
    assert_eq!(view.error_code, "CODE_LIMIT_REACHED");
    assert_eq!(view.error, "주간 한도를 다 썼어요. 12월 30일 오후 3:20에 다시 쓸 수 있어요.");
}
