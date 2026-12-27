use exact_runner::{Message, Outcome, Response, Value};
use serde_json::json;

use super::api::{
    action, action_approve_path, action_discard_path, action_path, actions, approve_path, discard_path, message, messages, pending_action, plugin_action_path,
    plugins, publish, publish_path,
};
use crate::app::flow::{Flow, Reply};
use crate::app::runtime::Start;
use crate::app::world::{signed_in, World, BASE};
use crate::shapes::{self, ContractValue};
use crate::shared::testing::reply;

#[test]
fn a_bot_plan_session_has_a_conversation_and_no_approval() {
    let direct = super::api::session(&json!({"id": "s1", "title": "직접", "status": "idle", "conversationId": null, "approvalId": null})).unwrap();
    assert!(!direct.is_bot_plan());
    let approval = super::api::session(&json!({"id": "s2", "title": "승인", "status": "idle", "conversationId": "c1", "approvalId": "a1"})).unwrap();
    assert!(!approval.is_bot_plan());
    let plan = super::api::session(&json!({"id": "s3", "title": "기획", "status": "idle", "conversationId": "c1", "approvalId": null})).unwrap();
    assert!(plan.is_bot_plan());
    assert_eq!(plan.conversation_id.as_deref(), Some("c1"));
    assert!(plan.approval_id.is_none());
}

#[test]
fn a_session_reads_its_run_outcome_when_the_server_sends_one() {
    let cancelled = super::api::session(&json!({"id": "s1", "title": "취소", "status": "idle", "outcome": "cancelled"})).unwrap();
    assert_eq!(cancelled.outcome.as_deref(), Some("cancelled"));
    let fresh = super::api::session(&json!({"id": "s2", "title": "새 작업", "status": "idle", "outcome": null})).unwrap();
    assert!(fresh.outcome.is_none());
}

#[test]
fn messages_keep_their_attachments_and_default_to_none() {
    let body = json!({"messages": [
        {"id": "m1", "role": "user", "body": "x", "attachments": [
            {"id": "a1", "name": "r.pdf", "mediaType": "application/pdf", "kind": "pdf", "sizeBytes": 1234, "createdAt": "t"}
        ]},
        {"id": "m2", "role": "assistant", "body": "y"}
    ]});
    let items = messages(&body);
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].attachments.len(), 1);
    assert_eq!(items[0].attachments[0].id, "a1");
    assert_eq!(items[0].attachments[0].kind, "pdf");
    assert_eq!(items[0].attachments[0].size_bytes, 1234.0);
    assert!(items[1].attachments.is_empty());
    assert!(message(&json!({"id": "m3", "role": "user", "body": "z"})).unwrap().attachments.is_empty());
}

#[test]
fn a_plugin_list_keeps_install_and_enable_flags() {
    let body = json!([
        {
            "id": "push-app",
            "name": "Push App",
            "description": "tools",
            "kind": "tools",
            "installed": true,
            "enabled": true,
            "ready": true
        },
        {
            "id": "pstack",
            "name": "pstack",
            "description": "skill",
            "kind": "skill",
            "installed": false,
            "enabled": false,
            "ready": false
        },
        { "name": "skipped" }
    ]);
    let items = plugins(&body);
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].id, "push-app");
    assert!(items[0].installed && items[0].enabled && items[0].ready);
    assert_eq!(items[1].id, "pstack");
    assert!(!items[1].installed && !items[1].enabled);
}

#[test]
fn a_plugin_that_added_permissions_carries_its_reapproval_state() {
    let body = json!([{
        "id": "pstack",
        "name": "pstack",
        "description": "skill",
        "kind": "skill",
        "installed": true,
        "enabled": false,
        "ready": false,
        "version": "2.0.0",
        "permissions": ["skills", "hooks"],
        "addedPermissions": ["hooks"],
        "reapprovalRequired": true
    }]);
    let items = plugins(&body);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].version, "2.0.0");
    assert_eq!(items[0].permissions, vec!["skills".to_string(), "hooks".to_string()]);
    assert_eq!(items[0].added_permissions, vec!["hooks".to_string()]);
    assert!(items[0].reapproval_required);
}

#[test]
fn plugin_actions_post_under_the_code_plugins_path() {
    assert_eq!(plugin_action_path("push-app", "install"), "code/plugins/push-app/install");
    assert_eq!(plugin_action_path("pstack", "enable"), "code/plugins/pstack/enable");
    assert_eq!(plugin_action_path("superpowers", "disable"), "code/plugins/superpowers/disable");
    assert_eq!(plugin_action_path("push-app", "uninstall"), "code/plugins/push-app/uninstall");
    assert_eq!(plugin_action_path("a b", "install"), "code/plugins/a%20b/install");
}

#[test]
fn publish_paths_sit_under_their_code_session() {
    assert_eq!(publish_path("s1"), "code/sessions/s1/publish");
    assert_eq!(approve_path("s1"), "code/sessions/s1/publish/approve");
    assert_eq!(discard_path("s1"), "code/sessions/s1/publish/discard");
    assert_eq!(publish_path("a b"), "code/sessions/a%20b/publish");
}

fn start_flow(world: &mut World, source: &str, args: &[Value]) -> Box<dyn Flow> {
    match super::sources::start(&mut world.app, &mut world.store, source, args).unwrap().unwrap() {
        Start::Flow(flow) => flow,
        _ => panic!("not a flow"),
    }
}

fn spawn_code(world: &mut World, source: &str, args: &[Value]) -> u64 {
    let flow = start_flow(world, source, args);
    world.spawn_boxed(flow)
}

#[test]
fn publish_pending_fetches_the_full_publish_after_the_stream() {
    let mut world = World::new(&signed_in(), |request: &exact_runner::Request| {
        let path = request.url.replace(BASE, "");
        if path == "/code/sessions/s1" {
            return Some(reply(
                200,
                json!({ "data": { "id": "s1", "title": "작업", "status": "idle", "messages": [], "events": [] } }),
            ));
        }
        if path == "/code/sessions/s1/publish" {
            return Some(reply(
                200,
                json!({ "data": { "id": "p1", "status": "PENDING", "title": "from get", "files": [], "totals": { "files": 0, "added": 0, "removed": 0 } } }),
            ));
        }
        None
    });
    let thread = start_flow(&mut world, "codeThread", &[Value::str("s1")]);
    world.spawn_boxed(thread);
    world.settle();
    let send = start_flow(&mut world, "codeSend", &[Value::str("s1"), Value::str("안녕"), Value::str("")]);
    world.spawn_boxed(send);
    world.settle();
    let thread = start_flow(&mut world, "codeThread", &[Value::str("s1")]);
    let id = world.spawn_boxed(thread);
    world.settle();
    assert!(world.streaming(id), "thread should be streaming: {:?}", world.paths());
    world.deliver(
        id,
        Outcome::Message(Message {
            data: json!({ "type": "publish_pending", "publishId": "p1", "seq": 1, "files": [], "totals": { "files": 0, "added": 0, "removed": 0 } })
                .to_string(),
            ..Message::default()
        }),
    );
    world.deliver(
        id,
        Outcome::Message(Message {
            data: json!({ "type": "done", "seq": 2 }).to_string(),
            ..Message::default()
        }),
    );
    world.deliver(
        id,
        Outcome::Response(Response {
            status: 204,
            headers: vec![],
            body: vec![],
        }),
    );
    world.settle();
    let publish_reads = world.paths().iter().filter(|path| *path == "GET /code/sessions/s1/publish").count();
    assert_eq!(publish_reads, 2, "{:?}", world.paths());
    let value = super::shape(world.done.remove(&id).unwrap()).unwrap();
    let view = shapes::CodeSessionView::from_value(&value).unwrap();
    assert!(view.has_publish);
    assert_eq!(view.publish.title, "from get");
    assert_eq!(view.publish.status, "PENDING");
}

#[test]
fn a_publish_reads_the_documented_fields() {
    let body = json!({
        "id": "p1",
        "status": "PUBLISHED",
        "repo": "push-bot",
        "branch": "push/code-s1",
        "baseBranch": "develop",
        "commitSha": "abc123",
        "title": "로그인 문구",
        "summary": "문구를 다듬었어요.",
        "files": [
            { "path": "src/a.rs", "status": "modified", "added": 2, "removed": 1 },
            { "path": "src/b.rs", "status": "added", "added": 4, "removed": 0 }
        ],
        "totals": { "files": 2, "added": 6, "removed": 1 },
        "diff": "diff --git a/src/a.rs b/src/a.rs",
        "diffTruncated": true,
        "pullRequest": { "number": 238, "url": "https://github.com/cyjoon/push-bot/pull/238" },
        "publishedAs": "user",
        "error": null,
        "createdAt": "2026-12-16T00:00:00Z",
        "publishedAt": "2026-12-16T00:01:00Z"
    });
    let parsed = publish(&body).unwrap();
    assert_eq!(parsed.id, "p1");
    assert_eq!(parsed.base_branch, "develop");
    assert_eq!(parsed.files.len(), 2);
    assert_eq!(parsed.files[1].status, "added");
    assert_eq!(parsed.totals.added, 6.0);
    assert!(parsed.diff_truncated);
    assert_eq!(parsed.pull_request.number, 238.0);
    assert_eq!(parsed.published_as, "user");
    assert_eq!(parsed.error.code, "");
    assert!(publish(&json!({ "status": "PENDING" })).is_none());
}

#[test]
fn action_paths_sit_under_their_code_session() {
    assert_eq!(action_path("s1", "a1"), "code/sessions/s1/actions/a1");
    assert_eq!(action_approve_path("s1", "a1"), "code/sessions/s1/actions/a1/approve");
    assert_eq!(action_discard_path("s1", "a 1"), "code/sessions/s1/actions/a%201/discard");
}

#[test]
fn an_action_reads_the_documented_fields() {
    let body = json!({
        "id": "act-merge-1",
        "type": "merge",
        "status": "PENDING",
        "repo": "cyjoon/push-bot",
        "target": { "kind": "pull_request", "number": 241, "url": "https://github.com/push-dot/push-bot/pull/241" },
        "title": "feat(code): add publish approval card",
        "body": "승인 카드와 diff 시트를 추가했어요.",
        "merge": {
            "pr": { "number": 241, "url": "https://github.com/push-dot/push-bot/pull/241" },
            "method": "squash",
            "mergeable": "clean",
            "checks": { "state": "success", "passed": 3, "failed": 0, "pending": 0 }
        },
        "result": null,
        "actedAs": null,
        "error": null,
        "createdAt": "2026-12-16T00:00:00Z",
        "decidedAt": null
    });
    let parsed = action(&body).unwrap();
    assert_eq!(parsed.id, "act-merge-1");
    assert_eq!(parsed.kind, "merge");
    assert_eq!(parsed.target.number, 241.0);
    assert_eq!(parsed.merge.pr.number, 241.0);
    assert_eq!(parsed.merge.checks.passed, 3.0);
    assert_eq!(parsed.merge.checks.state, "success");
    assert_eq!(parsed.result.url, "");
    assert_eq!(parsed.acted_as, "");
    assert_eq!(parsed.error.code, "");
    assert_eq!(parsed.client_error, "");
    assert_eq!(actions(&json!([body, { "status": "PENDING" }])).len(), 1);
}

#[test]
fn an_action_pending_event_reads_its_summary() {
    let parsed = pending_action(&json!({
        "actionId": "act-comment-1",
        "actionType": "comment",
        "repo": "cyjoon/push-bot",
        "target": { "kind": "issue", "number": 13, "url": "https://github.com/push-dot/push-bot/issues/13" },
        "title": null
    }))
    .unwrap();
    assert_eq!(parsed.id, "act-comment-1");
    assert_eq!(parsed.kind, "comment");
    assert_eq!(parsed.status, "PENDING");
    assert_eq!(parsed.target.number, 13.0);
    assert_eq!(parsed.title, "");
    assert!(pending_action(&json!({ "actionType": "comment" })).is_none());
}

fn run_draft(world: &mut World, source: &str, args: &[Value]) -> Reply {
    let flow = crate::app::drafts::start(source, args).expect("a draft source");
    let id = world.spawn_boxed(flow);
    world.settle();
    world.done.remove(&id).expect("the draft flow finished")
}

#[test]
fn a_busy_code_session_is_deleted_after_the_wait() {
    let deletes = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen = deletes.clone();
    let mut world = World::new(&signed_in(), move |request: &exact_runner::Request| {
        let path = request.url.replace(BASE, "");
        if path == "/code/sessions/s1" && request.method == "DELETE" {
            seen.set(seen.get() + 1);
            if seen.get() <= 2 {
                return Some(reply(409, json!({ "error": { "code": "SESSION_BUSY", "message": "busy" } })));
            }
            return Some(reply(204, json!({})));
        }
        None
    });
    let delete = start_flow(&mut world, "codeDelete", &[Value::str("s1"), Value::Bool(false), Value::Bool(false)]);
    let id = world.spawn_boxed(delete);
    world.settle();
    world.advance(1000.0);
    world.advance(1000.0);
    let value = super::shape(world.done.remove(&id).unwrap()).unwrap();
    let result = shapes::CodeDeleteResult::from_value(&value).unwrap();
    assert!(result.ok, "{result:?}");
    assert_eq!(deletes.get(), 3);
}

#[test]
fn a_running_code_session_is_cancelled_then_deleted_after_the_wait() {
    let cancels = std::rc::Rc::new(std::cell::Cell::new(0));
    let deletes = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen_cancels = cancels.clone();
    let seen_deletes = deletes.clone();
    let mut world = World::new(&signed_in(), move |request: &exact_runner::Request| {
        let path = request.url.replace(BASE, "");
        if path == "/code/sessions/s1/stream/cancel" && request.method == "POST" {
            seen_cancels.set(seen_cancels.get() + 1);
            return Some(reply(200, json!({ "data": {} })));
        }
        if path == "/code/sessions/s1" && request.method == "DELETE" {
            seen_deletes.set(seen_deletes.get() + 1);
            if seen_deletes.get() == 1 {
                return Some(reply(409, json!({ "error": { "code": "SESSION_BUSY", "message": "busy" } })));
            }
            return Some(reply(204, json!({})));
        }
        None
    });
    let delete = start_flow(&mut world, "codeDelete", &[Value::str("s1"), Value::Bool(true), Value::Bool(false)]);
    let id = world.spawn_boxed(delete);
    world.settle();
    assert_eq!(cancels.get(), 1);
    assert_eq!(deletes.get(), 1);
    world.advance(1000.0);
    let value = super::shape(world.done.remove(&id).unwrap()).unwrap();
    let result = shapes::CodeDeleteResult::from_value(&value).unwrap();
    assert!(result.ok, "{result:?}");
    assert_eq!(deletes.get(), 2);
}

#[test]
fn a_failed_cancel_is_sent_again_before_the_next_delete() {
    let cancels = std::rc::Rc::new(std::cell::Cell::new(0));
    let deletes = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen_cancels = cancels.clone();
    let seen_deletes = deletes.clone();
    let mut world = World::new(&signed_in(), move |request: &exact_runner::Request| {
        let path = request.url.replace(BASE, "");
        if path == "/code/sessions/s1/stream/cancel" && request.method == "POST" {
            seen_cancels.set(seen_cancels.get() + 1);
            if seen_cancels.get() == 1 {
                return Some(reply(500, json!({ "error": { "code": "INTERNAL", "message": "down" } })));
            }
            return Some(reply(200, json!({ "data": {} })));
        }
        if path == "/code/sessions/s1" && request.method == "DELETE" {
            seen_deletes.set(seen_deletes.get() + 1);
            if seen_deletes.get() == 1 {
                return Some(reply(409, json!({ "error": { "code": "SESSION_BUSY", "message": "busy" } })));
            }
            return Some(reply(204, json!({})));
        }
        None
    });
    let delete = start_flow(&mut world, "codeDelete", &[Value::str("s1"), Value::Bool(true), Value::Bool(false)]);
    let id = world.spawn_boxed(delete);
    world.settle();
    let value = super::shape(world.done.remove(&id).unwrap()).unwrap();
    let result = shapes::CodeDeleteResult::from_value(&value).unwrap();
    assert!(result.ok, "{result:?}");
    assert_eq!(cancels.get(), 2);
    assert_eq!(deletes.get(), 2);
}

#[test]
fn a_finished_code_session_cancels_once_then_waits_out_a_busy_answer() {
    let cancels = std::rc::Rc::new(std::cell::Cell::new(0));
    let deletes = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen_cancels = cancels.clone();
    let seen_deletes = deletes.clone();
    let mut world = World::new(&signed_in(), move |request: &exact_runner::Request| {
        let path = request.url.replace(BASE, "");
        if path == "/code/sessions/s1/stream/cancel" && request.method == "POST" {
            seen_cancels.set(seen_cancels.get() + 1);
            return Some(reply(200, json!({ "data": {} })));
        }
        if path == "/code/sessions/s1" && request.method == "DELETE" {
            seen_deletes.set(seen_deletes.get() + 1);
            if seen_deletes.get() <= 2 {
                return Some(reply(409, json!({ "error": { "code": "SESSION_BUSY", "message": "busy" } })));
            }
            return Some(reply(204, json!({})));
        }
        None
    });
    let delete = start_flow(&mut world, "codeDelete", &[Value::str("s1"), Value::Bool(false), Value::Bool(true)]);
    let id = world.spawn_boxed(delete);
    world.settle();
    assert_eq!(cancels.get(), 1);
    assert_eq!(deletes.get(), 2);
    world.advance(1000.0);
    let value = super::shape(world.done.remove(&id).unwrap()).unwrap();
    let result = shapes::CodeDeleteResult::from_value(&value).unwrap();
    assert!(result.ok, "{result:?}");
    assert_eq!(deletes.get(), 3);
}

#[test]
fn a_code_session_that_stays_busy_stops_after_thirty_retries() {
    let deletes = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen = deletes.clone();
    let mut world = World::new(&signed_in(), move |request: &exact_runner::Request| {
        let path = request.url.replace(BASE, "");
        if path == "/code/sessions/s1" && request.method == "DELETE" {
            seen.set(seen.get() + 1);
            return Some(reply(409, json!({ "error": { "code": "SESSION_BUSY", "message": "busy" } })));
        }
        None
    });
    let delete = start_flow(&mut world, "codeDelete", &[Value::str("s1"), Value::Bool(false), Value::Bool(false)]);
    let id = world.spawn_boxed(delete);
    world.settle();
    for _ in 0..30 {
        world.advance(1000.0);
    }
    let value = super::shape(world.done.remove(&id).unwrap()).unwrap();
    let result = shapes::CodeDeleteResult::from_value(&value).unwrap();
    assert!(!result.ok, "{result:?}");
    assert!(result.busy, "{result:?}");
    assert_eq!(deletes.get(), 31);
}

#[test]
fn deleting_a_code_session_clears_its_saved_draft() {
    let mut world = World::new(&signed_in(), |request: &exact_runner::Request| {
        let path = request.url.replace(BASE, "");
        if path == "/code/sessions/s1" && request.method == "DELETE" {
            return Some(reply(204, json!({})));
        }
        None
    });
    assert!(matches!(
        run_draft(&mut world, "codeSaveDraft", &[Value::str("s1"), Value::str("긴 지시")]),
        Reply::Answer(Ok(_))
    ));
    let delete = start_flow(&mut world, "codeDelete", &[Value::str("s1"), Value::Bool(false), Value::Bool(true)]);
    let id = world.spawn_boxed(delete);
    world.settle();
    let value = super::shape(world.done.remove(&id).unwrap()).unwrap();
    let result = shapes::CodeDeleteResult::from_value(&value).unwrap();
    assert!(result.ok, "{result:?}");
    let text = match run_draft(&mut world, "codeDraft", &[Value::str("s1")]) {
        Reply::Answer(Ok(value)) => shapes::CodeDraft::from_value(&value).unwrap().text,
        other => panic!("unexpected draft answer: {other:?}"),
    };
    assert_eq!(text, "");
}

fn session_body(status: &str) -> serde_json::Value {
    json!({ "data": { "id": "s1", "title": "작업", "status": status, "messages": [], "events": [] } })
}

fn code_view(world: &mut World, id: u64) -> shapes::CodeSessionView {
    let value = super::shape(world.done.remove(&id).expect("a code answer")).unwrap();
    shapes::CodeSessionView::from_value(&value).unwrap()
}

fn stream_failure() -> Outcome {
    Outcome::Failed {
        kind: exact_runner::FailureKind::Network,
        message: "offline".into(),
    }
}

fn stream_status(status: u16) -> Outcome {
    Outcome::Response(Response {
        status,
        headers: vec![],
        body: vec![],
    })
}

fn session_route(request: &exact_runner::Request) -> Option<Outcome> {
    let path = request.url.replace(BASE, "");
    match path.as_str() {
        "/code/sessions/s1" => Some(reply(200, session_body("running"))),
        "/code/sessions/s1/publish" => Some(reply(404, json!({ "error": { "code": "NO_PUBLISH", "message": "none" } }))),
        "/code/sessions/s1/actions" => Some(reply(200, json!({ "data": [] }))),
        _ => None,
    }
}

#[test]
fn a_refused_code_send_does_not_resume_and_clears_its_link() {
    let mut world = World::new(&signed_in(), |request: &exact_runner::Request| {
        let path = request.url.replace(BASE, "");
        match path.as_str() {
            "/code/sessions/s1" => Some(reply(200, session_body("idle"))),
            "/code/sessions/s1/publish" => Some(reply(404, json!({ "error": { "code": "NO_PUBLISH", "message": "none" } }))),
            "/code/sessions/s1/actions" => Some(reply(200, json!({ "data": [] }))),
            _ => None,
        }
    });
    let thread = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    code_view(&mut world, thread);
    let send = spawn_code(&mut world, "codeSend", &[Value::str("s1"), Value::str("안녕"), Value::str("")]);
    world.settle();
    code_view(&mut world, send);
    let id = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    assert!(world.streaming(id), "{:?}", world.paths());
    world.deliver(
        id,
        Outcome::Response(Response {
            status: 403,
            headers: vec![],
            body: json!({ "error": { "code": "CONSENT_REQUIRED", "message": "consent" } })
                .to_string()
                .into_bytes(),
        }),
    );
    world.settle();
    let view = code_view(&mut world, id);
    assert_eq!(view.link, "");
    assert!(!view.running);
    assert_eq!(view.error_code, "");
    assert_eq!(view.error, "");
    assert!(view.lines.is_empty());
    assert_eq!(
        world.paths().iter().filter(|path| *path == "GET /code/sessions/s1").count(),
        1,
        "a refused send is not retried"
    );
}

#[test]
fn a_code_run_retries_after_1_2_4_then_8_seconds_for_five_minutes() {
    let mut world = World::new(&signed_in(), session_route);
    let first = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    assert!(world.streaming(first), "{:?}", world.paths());
    world.deliver(
        first,
        Outcome::Message(Message {
            data: json!({ "type": "status", "phase": "plugins", "seq": 0 }).to_string(),
            ..Message::default()
        }),
    );
    world.deliver(first, stream_failure());
    world.settle();
    let view = code_view(&mut world, first);
    assert_eq!((view.link.as_str(), view.delay_ms), ("resume", 1_000.0));
    assert!(!view.note.is_empty());
    assert!(view.running);
    assert_eq!(view.error, "");

    let second = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    world.deliver(second, stream_failure());
    world.settle();
    let view = code_view(&mut world, second);
    assert_eq!((view.link.as_str(), view.delay_ms), ("resume", 2_000.0));

    let third = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    world.deliver(third, stream_failure());
    world.settle();
    let view = code_view(&mut world, third);
    assert_eq!((view.link.as_str(), view.delay_ms), ("resume", 4_000.0));

    let fourth = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    world.deliver(fourth, stream_failure());
    world.settle();
    let view = code_view(&mut world, fourth);
    assert_eq!((view.link.as_str(), view.delay_ms), ("resume", 8_000.0));

    world.advance(60_000.0);
    let fifth = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    world.deliver(fifth, stream_failure());
    world.settle();
    let view = code_view(&mut world, fifth);
    assert_eq!((view.link.as_str(), view.delay_ms), ("resume", 8_000.0));
    assert_eq!(view.error, "", "a minute away is not an error");

    world.advance(240_000.0);
    let sixth = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    world.deliver(sixth, stream_failure());
    world.settle();
    let view = code_view(&mut world, sixth);
    assert_eq!(view.link, "");
    assert!(!view.running);
    assert_eq!(view.error_code, "STREAM_LOST");
    assert_eq!(view.error, "연결이 끊겼어요.");
    assert_eq!(view.note, "");
    assert_eq!(
        world
            .paths()
            .iter()
            .filter(|path| *path == "GET /code/sessions/s1/stream/active?after=0")
            .count(),
        6
    );

    let retry = spawn_code(&mut world, "codeRetrySession", &[Value::str("s1")]);
    world.settle();
    let view = code_view(&mut world, retry);
    assert_eq!((view.link.as_str(), view.delay_ms), ("resume", 0.0));
    assert_eq!(view.error, "");
    let retry_thread = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    let view = code_view(&mut world, retry_thread);
    assert_eq!((view.link.as_str(), view.delay_ms), ("resume", 1_000.0));
    assert_eq!(
        world.paths().iter().filter(|path| *path == "GET /code/sessions/s1").count(),
        2,
        "retry loads the session once"
    );
    assert_eq!(world.paths().iter().filter(|path| path.starts_with("POST ")).count(), 0, "retry sends nothing");
}

#[test]
fn a_code_run_that_ends_while_the_app_is_away_loads_once_and_shows_no_error() {
    let status = std::rc::Rc::new(std::cell::RefCell::new("running"));
    let seen = status.clone();
    let mut world = World::new(&signed_in(), move |request: &exact_runner::Request| {
        let path = request.url.replace(BASE, "");
        match path.as_str() {
            "/code/sessions/s1" => Some(reply(200, session_body(*seen.borrow()))),
            "/code/sessions/s1/publish" => Some(reply(404, json!({ "error": { "code": "NO_PUBLISH", "message": "none" } }))),
            "/code/sessions/s1/actions" => Some(reply(200, json!({ "data": [] }))),
            _ => None,
        }
    });
    let first = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    world.deliver(first, stream_failure());
    world.settle();
    assert_eq!(code_view(&mut world, first).link, "resume");
    *status.borrow_mut() = "idle";
    let second = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    world.deliver(
        second,
        Outcome::Response(Response {
            status: 409,
            headers: vec![],
            body: json!({ "error": { "code": "NO_ACTIVE_STREAM", "message": "gone" } }).to_string().into_bytes(),
        }),
    );
    world.settle();
    let view = code_view(&mut world, second);
    assert!(!view.running);
    assert_eq!(view.link, "");
    assert_eq!(view.error, "");
    assert_eq!(
        world.paths().iter().filter(|path| *path == "GET /code/sessions/s1").count(),
        2,
        "the session is loaded once when the stream is gone"
    );
}

const LOST: &str = "서버가 작업을 놓쳤어요. 쓴 크레딧은 없어요.";

fn lost_body(status: &str) -> serde_json::Value {
    let payload = json!({ "code": "RUN_LOST", "message": LOST, "details": { "reason": "CHANGES" } });
    let events = json!([{ "seq": 1, "kind": "error", "payload": payload }]);
    json!({ "data": { "id": "s1", "title": "작업", "status": status, "outcome": status, "messages": [], "events": events } })
}

fn no_active_stream() -> Outcome {
    reply(409, json!({ "error": { "code": "NO_ACTIVE_STREAM", "message": "gone" } }))
}

fn lost_world(reads: &[serde_json::Value]) -> World {
    let mut reads = reads.to_vec();
    World::new(&signed_in(), move |request: &exact_runner::Request| {
        match request.url.replace(BASE, "").as_str() {
            "/code/sessions/s1" => Some(reply(200, if reads.len() > 1 { reads.remove(0) } else { reads[0].clone() })),
            "/code/sessions/s1/publish" => Some(reply(
                200,
                json!({ "data": { "id": "p1", "status": "PENDING", "title": "변경", "files": [], "totals": { "files": 0, "added": 0, "removed": 0 } } }),
            )),
            "/code/sessions/s1/actions" => Some(reply(200, json!({ "data": [] }))),
            _ => None,
        }
    })
}

fn session_reads(world: &World) -> usize {
    world.paths().iter().filter(|path| *path == "GET /code/sessions/s1").count()
}

#[test]
fn a_reopened_run_the_server_lost_is_read_again_after_no_active_stream() {
    let mut world = lost_world(&[session_body("running"), lost_body("failed")]);
    let first = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    world.deliver(first, no_active_stream());
    world.settle();
    let view = code_view(&mut world, first);
    assert_eq!((view.error.as_str(), view.status.as_str()), (LOST, "failed"));
    assert_eq!((view.running, view.link.as_str()), (false, ""));
    assert!(view.has_publish);
    assert_eq!(session_reads(&world), 2);

    let send = spawn_code(&mut world, "codeSend", &[Value::str("s1"), Value::str("다시"), Value::str("")]);
    world.settle();
    code_view(&mut world, send);
    let next = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    assert!(world.streaming(next), "{:?}", world.paths());
    world.deliver(
        next,
        Outcome::Message(Message {
            data: json!({ "type": "done", "seq": 2 }).to_string(),
            ..Message::default()
        }),
    );
    world.deliver(next, stream_status(204));
    world.settle();
    assert_eq!(code_view(&mut world, next).error, "");
}

#[test]
fn a_live_lost_run_does_not_run_again_when_the_read_is_still_running() {
    let mut world = lost_world(&[session_body("running"), lost_body("running"), lost_body("failed")]);
    let first = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    world.deliver(
        first,
        Outcome::Message(Message {
            data: json!({ "type": "error", "code": "RUN_LOST", "message": LOST, "seq": 1 }).to_string(),
            ..Message::default()
        }),
    );
    world.deliver(first, stream_status(204));
    world.settle();
    let view = code_view(&mut world, first);
    assert_eq!((view.error.as_str(), view.status.as_str(), view.running), (LOST, "failed", false));

    let again = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    world.deliver(again, no_active_stream());
    world.settle();
    let view = code_view(&mut world, again);
    assert_eq!((view.error.as_str(), view.status.as_str(), view.running), (LOST, "failed", false));
    assert_eq!(view.link, "");
    assert_eq!(session_reads(&world), 3);
}

#[test]
fn a_gone_code_stream_loads_the_session_once_then_retries_with_delays() {
    let mut world = World::new(&signed_in(), session_route);
    let first = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    world.deliver(first, stream_status(404));
    world.settle();
    let view = code_view(&mut world, first);
    assert_eq!((view.link.as_str(), view.delay_ms), ("resume", 1_000.0));
    assert_eq!(world.paths().iter().filter(|path| *path == "GET /code/sessions/s1").count(), 2);

    let second = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    world.deliver(second, stream_status(404));
    world.settle();
    let view = code_view(&mut world, second);
    assert_eq!((view.link.as_str(), view.delay_ms), ("resume", 2_000.0));
    assert_eq!(world.paths().iter().filter(|path| *path == "GET /code/sessions/s1").count(), 2);

    let third = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    world.deliver(third, stream_status(204));
    world.settle();
    let view = code_view(&mut world, third);
    assert_eq!((view.link.as_str(), view.delay_ms), ("resume", 4_000.0));
    assert_eq!(world.paths().iter().filter(|path| *path == "GET /code/sessions/s1").count(), 2);
}

#[test]
fn an_approval_card_stays_and_an_approval_is_not_sent_twice_by_itself() {
    let posts = std::rc::Rc::new(std::cell::Cell::new(0));
    let online = std::rc::Rc::new(std::cell::Cell::new(false));
    let seen_posts = posts.clone();
    let seen_online = online.clone();
    let mut world = World::new(&signed_in(), move |request: &exact_runner::Request| {
        let path = request.url.replace(BASE, "");
        if path == "/code/sessions/s1/actions/a1/approve" && request.method == "POST" {
            seen_posts.set(seen_posts.get() + 1);
            if !seen_online.get() {
                return Some(crate::shared::testing::offline("offline"));
            }
            return Some(reply(
                200,
                json!({ "data": { "id": "a1", "type": "merge", "status": "DONE", "actedAs": "user" } }),
            ));
        }
        match path.as_str() {
            "/code/sessions/s1" => Some(reply(200, session_body("running"))),
            "/code/sessions/s1/publish" => Some(reply(404, json!({ "error": { "code": "NO_PUBLISH", "message": "none" } }))),
            "/code/sessions/s1/actions" => Some(reply(200, json!({ "data": [{ "id": "a1", "type": "merge", "status": "PENDING" }] }))),
            _ => None,
        }
    });
    let first = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    world.deliver(
        first,
        Outcome::Message(Message {
            data: json!({ "type": "action_pending", "actionId": "a1", "actionType": "merge", "seq": 1 }).to_string(),
            ..Message::default()
        }),
    );
    world.deliver(first, stream_failure());
    world.settle();
    let view = code_view(&mut world, first);
    assert_eq!(view.link, "resume");
    assert_eq!(view.actions.len(), 1);
    assert_eq!(view.actions[0].id, "a1");

    let approve = spawn_code(&mut world, "codeActionApprove", &[Value::str("s1"), Value::str("a1")]);
    world.settle();
    let view = code_view(&mut world, approve);
    assert_eq!(posts.get(), 1);
    assert_eq!(view.actions[0].status, "PENDING");
    assert!(!view.actions[0].client_error.is_empty());
    world.advance(5_000.0);
    assert_eq!(posts.get(), 1, "a failed approval is not sent again by itself");

    let resumed = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    world.deliver(resumed, stream_failure());
    world.settle();
    let view = code_view(&mut world, resumed);
    assert_eq!(view.actions.len(), 1, "the card is still there after the resume");
    assert_eq!(view.actions[0].id, "a1");

    online.set(true);
    let again = spawn_code(&mut world, "codeActionApprove", &[Value::str("s1"), Value::str("a1")]);
    world.settle();
    let view = code_view(&mut world, again);
    assert_eq!(posts.get(), 2, "the card can be tapped again");
    assert_eq!(view.actions[0].status, "DONE");
}

#[test]
fn code_limits_read_pro_rows_and_null_ends() {
    let wire = super::api::code_limits(&json!({
        "limits": [
            {"limit": "FIVE_HOURS", "usedPercent": 40, "endsAt": "2026-12-23T12:00:00Z"},
            {"limit": "WEEK", "usedPercent": 0, "endsAt": null}
        ],
        "purchasedMicroCredits": 6000,
        "blocked": null
    }));
    assert_eq!(wire.limits.len(), 2);
    assert_eq!(wire.limits[0].limit, "FIVE_HOURS");
    assert_eq!(wire.limits[0].used_percent, 40.0);
    assert_eq!(wire.limits[0].ends_at.as_deref(), Some("2026-12-23T12:00:00Z"));
    assert_eq!(wire.limits[1].limit, "WEEK");
    assert_eq!(wire.limits[1].ends_at, None);
    assert_eq!(wire.purchased_micro_credits, 6000.0);
    assert!(wire.blocked.is_none());
}

#[test]
fn code_limits_read_ultra_and_free() {
    let ultra = super::api::code_limits(&json!({"limits": [{"limit": "WEEK", "usedPercent": 100, "endsAt": "2026-12-30T00:00:00Z"}]}));
    assert_eq!(ultra.limits.len(), 1);
    assert_eq!(ultra.limits[0].limit, "WEEK");
    assert_eq!(ultra.limits[0].used_percent, 100.0);
    let free = super::api::code_limits(&json!({"limits": [], "purchasedMicroCredits": 0, "blocked": null}));
    assert!(free.limits.is_empty());
    assert!(free.blocked.is_none());
}

#[test]
fn an_unknown_limit_name_is_skipped() {
    let wire = super::api::code_limits(&json!({"limits": [
        {"limit": "MONTH", "usedPercent": 50, "endsAt": null},
        {"limit": "WEEK", "usedPercent": 10, "endsAt": null}
    ]}));
    assert_eq!(wire.limits.len(), 1);
    assert_eq!(wire.limits[0].limit, "WEEK");
}

#[test]
fn blocked_reads_used_running_and_null() {
    let used = super::api::code_limits(&json!({"limits": [], "blocked": {
        "limit": "FIVE_HOURS", "reason": "USED", "opensAt": "2026-12-23T12:00:00Z", "keySource": "CREDITS"
    }}));
    let blocked = used.blocked.unwrap();
    assert_eq!(blocked.limit, "FIVE_HOURS");
    assert_eq!(blocked.reason, "USED");
    assert_eq!(blocked.opens_at.as_deref(), Some("2026-12-23T12:00:00Z"));
    assert_eq!(blocked.key_source, "CREDITS");
    let running = super::api::code_limits(&json!({"limits": [], "blocked": {
        "limit": "WEEK", "reason": "RUNNING", "opensAt": null, "keySource": "CREDITS"
    }}));
    let blocked = running.blocked.unwrap();
    assert_eq!(blocked.reason, "RUNNING");
    assert_eq!(blocked.opens_at, None);
    let none = super::api::code_limits(&json!({"limits": [], "blocked": null}));
    assert!(none.blocked.is_none());
}

#[test]
fn own_key_limits_are_read_and_kept_apart() {
    let wire = super::api::code_limits(&json!({
        "limits": [{"limit": "WEEK", "usedPercent": 1, "endsAt": null}],
        "ownKey": {
            "limits": [{"limit": "FIVE_HOURS", "usedPercent": 2, "endsAt": null}],
            "blocked": {"limit": "FIVE_HOURS", "reason": "USED", "opensAt": "2026-12-23T12:00:00Z", "keySource": "OWN_KEY"}
        }
    }));
    assert_eq!(wire.limits.len(), 1);
    let own = wire.own_key.unwrap();
    assert_eq!(own.limits.len(), 1);
    assert_eq!(own.limits[0].limit, "FIVE_HOURS");
    assert_eq!(own.blocked.unwrap().key_source, "OWN_KEY");
}

#[test]
fn code_keys_read_the_saved_keys_and_what_each_company_offers() {
    let wire = super::api::code_keys(&json!({
        "available": false, "reason": "PLAN_REQUIRED", "serverCreditsPer30Min": 12,
        "keys": [{"company": "OPENAI", "last4": "0000", "savedAt": "2026-12-23T12:00:00Z", "status": "REFUSED"}],
        "companies": [{"company": "ANTHROPIC", "models": ["anthropic/claude-sonnet-5-5"], "defaultModel": null, "consentRequired": false, "consentVersion": "1.0"}]
    }));
    assert!(!wire.available);
    assert_eq!(wire.reason.as_deref(), Some("PLAN_REQUIRED"));
    assert_eq!(wire.server_credits_per_30_min, Some(12.0));
    assert_eq!(
        (wire.keys[0].company.as_str(), wire.keys[0].last4.as_str(), wire.keys[0].status.as_str()),
        ("OPENAI", "0000", "REFUSED")
    );
    assert_eq!(wire.companies[0].models, ["anthropic/claude-sonnet-5-5"]);
    assert_eq!(wire.companies[0].default_model, None);
    assert!(!wire.companies[0].consent_required);
    assert_eq!(wire.companies[0].consent_version, "1.0");
}

#[test]
fn an_unknown_company_reason_or_status_and_a_missing_field_still_read() {
    let wire = super::api::code_keys(&json!({
        "available": false, "reason": "SOMETHING_NEW",
        "keys": [{"company": "DEEPSEEK", "last4": "0000", "status": "OK"}, {"company": "ANTHROPIC", "status": "SOMETHING_NEW"}, "text"],
        "companies": [{"company": "DEEPSEEK"}, {"company": "OPENAI"}]
    }));
    assert_eq!(wire.reason.as_deref(), Some("SOMETHING_NEW"));
    assert_eq!(wire.server_credits_per_30_min, None);
    assert_eq!(wire.keys.len(), 1);
    assert_eq!(
        (wire.keys[0].company.as_str(), wire.keys[0].last4.as_str(), wire.keys[0].status.as_str()),
        ("ANTHROPIC", "", "SOMETHING_NEW")
    );
    assert_eq!(wire.companies.len(), 1);
    assert!(wire.companies[0].models.is_empty());
    assert!(wire.companies[0].consent_required);
    let empty = super::api::code_keys(&json!({}));
    assert!(!empty.available && empty.keys.is_empty() && empty.companies.is_empty());
}

fn run_keys(world: &mut World, source: &str, args: &[Value]) -> Value {
    let flow = start_flow(world, source, args);
    let id = world.spawn_boxed(flow);
    world.settle();
    super::shape(world.done.remove(&id).unwrap()).unwrap()
}

fn key_rows(available: bool, reason: serde_json::Value, keys: serde_json::Value) -> shapes::CodeKeys {
    let mut world = World::new(&signed_in(), move |request: &exact_runner::Request| {
        (request.url.replace(BASE, "") == "/me/code-keys")
            .then(|| reply(200, json!({"data": {"available": available, "reason": reason, "keys": keys, "companies": []}})))
    });
    shapes::CodeKeys::from_value(&run_keys(&mut world, "codeKeys", &[])).unwrap()
}

#[test]
fn the_key_page_offers_both_companies_only_while_the_server_allows_it() {
    let none = key_rows(true, serde_json::Value::Null, json!([]));
    assert!(none.shown && none.blocked.is_empty());
    assert_eq!(
        none.rows.iter().map(|r| (r.name.as_str(), r.saved)).collect::<Vec<_>>(),
        [("Anthropic", false), ("OpenAI", false)]
    );
    let off = key_rows(false, json!("NOT_AVAILABLE"), json!([]));
    assert!(!off.shown && off.rows.is_empty() && off.blocked.is_empty());
    let free = key_rows(false, json!("PLAN_REQUIRED"), json!([{"company": "OPENAI", "last4": "0000", "status": "OK"}]));
    assert!(free.shown);
    assert_eq!((free.rows.len(), free.rows[0].last4.as_str()), (1, "0000"));
    assert_eq!(free.blocked, "PRO나 ULTRA에서 다시 쓸 수 있어요.");
    let other = key_rows(
        false,
        json!("SOMETHING_NEW"),
        json!([{"company": "ANTHROPIC", "last4": "1111", "status": "REFUSED"}]),
    );
    assert_eq!(other.blocked, "지금은 이 키를 쓸 수 없어요.");
    assert_eq!(other.rows[0].note, "쓸 수 없는 키예요");
}

#[test]
fn only_a_running_own_key_session_of_that_company_counts_as_using_the_key() {
    let session = |status: &str, source: &str, model: &str| json!([{"id": "s1", "title": "t", "status": status, "keySource": source, "model": model}]);
    for (list, expected) in [
        (session("running", "OWN_KEY", "anthropic/claude-sonnet-5-5"), true),
        (session("idle", "OWN_KEY", "anthropic/claude-sonnet-5-5"), false),
        (session("running", "CREDITS", "anthropic/claude-sonnet-5-5"), false),
        (session("running", "OWN_KEY", "openai/gpt-6-luna"), false),
    ] {
        let body = list.clone();
        let mut world = World::new(&signed_in(), move |request: &exact_runner::Request| {
            (request.url.replace(BASE, "") == "/code/sessions").then(|| reply(200, json!({"data": body})))
        });
        let runs = shapes::CodeKeyRuns::from_value(&run_keys(&mut world, "codeKeyRuns", &[Value::str("ANTHROPIC")])).unwrap();
        assert_eq!(runs.running, expected, "{list}");
    }
}

#[test]
fn deleting_a_key_names_the_company_and_says_when_it_failed() {
    for (status, ok) in [(204, true), (503, false)] {
        let mut world = World::new(&signed_in(), move |request: &exact_runner::Request| {
            (request.url.replace(BASE, "") == "/me/code-keys/OPENAI" && request.method == "DELETE").then(|| reply(status, json!({})))
        });
        let done = shapes::ReplyShapes::from_value(&run_keys(&mut world, "codeKeyDelete", &[Value::str("OPENAI")])).unwrap();
        assert_eq!(done.ok, ok);
        assert_eq!(done.error.is_empty(), ok);
        assert_eq!(world.paths(), ["DELETE /me/code-keys/OPENAI"]);
    }
}

const MADE_UP_KEY: &str = "sk-test-aaaaaaaaaaaaaaaaaaaaaaaa";

fn save_key(status: u16, body: serde_json::Value) -> (World, shapes::CodeKeySaved) {
    let mut world = World::new(&signed_in(), move |request: &exact_runner::Request| {
        (request.url.replace(BASE, "") == "/me/code-keys/ANTHROPIC" && request.method == "PUT").then(|| reply(status, body.clone()))
    });
    let value = run_keys(&mut world, "codeKeySave", &[Value::str("ANTHROPIC"), Value::str(MADE_UP_KEY)]);
    let saved = shapes::CodeKeySaved::from_value(&value).unwrap();
    (world, saved)
}

fn refusal(code: &str, details: serde_json::Value) -> serde_json::Value {
    json!({"error": {"code": code, "message": format!("refused {MADE_UP_KEY}"), "details": details}})
}

#[test]
fn every_save_error_has_its_text_and_none_repeats_the_key() {
    let cases = [
        (422, "CODE_KEY_INVALID", json!({}), "이 키는 쓸 수 없어요. Anthropic에서 키를 확인해 주세요."),
        (
            400,
            "VALIDATION_ERROR",
            json!({"field": "key"}),
            "이 키는 쓸 수 없어요. Anthropic에서 키를 확인해 주세요.",
        ),
        (
            502,
            "CODE_KEY_CHECK_FAILED",
            json!({}),
            "Anthropic에서 답이 없어 키를 확인하지 못했어요. 잠시 뒤에 다시 넣어 주세요.",
        ),
        (
            429,
            "RATE_LIMITED",
            json!({"retryAfterSec": 120}),
            "키를 너무 여러 번 넣었어요. 2분 뒤에 다시 해 주세요.",
        ),
        (429, "RATE_LIMITED", json!({}), "키를 저장하지 못했어요. 키를 다시 넣어 주세요."),
        (
            403,
            "CODE_KEY_NOT_ALLOWED",
            json!({}),
            "Anthropic에서 이 요청을 막아서 키를 저장하지 못했어요. Anthropic 계정의 권한을 확인해 주세요.",
        ),
        (403, "CONSENT_REQUIRED", json!({}), "지금은 이 키를 쓸 수 없어요."),
        (403, "PLAN_REQUIRED", json!({}), "지금은 이 키를 쓸 수 없어요."),
        (403, "FEATURE_DISABLED", json!({}), "지금은 이 키를 쓸 수 없어요."),
        (503, "UNAVAILABLE", json!({}), "키를 저장하지 못했어요. 키를 다시 넣어 주세요."),
    ];
    for (status, code, details, text) in cases {
        let (world, saved) = save_key(status, refusal(code, details));
        assert!(!saved.ok && !saved.terms && !saved.consent, "{code}");
        assert_eq!(saved.error, text, "{code}");
        assert!(!world.app.code_key_saved);
    }
    let terms = save_key(403, refusal("TERMS_UPDATE_REQUIRED", json!({"version": "1.4"}))).1;
    assert!(terms.terms && terms.error.is_empty());
    let consent = save_key(403, refusal("CONNECTION_CONSENT_REQUIRED", json!({"service": "anthropic"}))).1;
    assert!(consent.consent && consent.error.is_empty());
}

#[test]
fn a_saved_key_is_sent_once_and_announced_once() {
    let (mut world, saved) = save_key(200, json!({"data": {"company": "ANTHROPIC", "last4": "0000", "status": "OK"}}));
    assert!(saved.ok && saved.error.is_empty());
    assert_eq!(world.paths(), ["PUT /me/code-keys/ANTHROPIC"]);
    let notice = |world: &mut World| {
        let started = super::sources::start(&mut world.app, &mut world.store, "codeKeyNotice", &[]).unwrap().unwrap();
        let Start::Now(value) = started else { panic!("not an answer") };
        shapes::CodeKeyNotice::from_value(&value).unwrap().text
    };
    assert_eq!(notice(&mut world), "키를 저장했어요");
    assert_eq!(notice(&mut world), "");
}

#[test]
fn an_empty_key_and_an_unknown_company_send_nothing() {
    for args in [["ANTHROPIC", "  "], ["DEEPSEEK", MADE_UP_KEY]] {
        let mut world = World::new(&signed_in(), |_: &exact_runner::Request| None);
        let value = run_keys(&mut world, "codeKeySave", &[Value::str(args[0]), Value::str(args[1])]);
        assert!(!shapes::CodeKeySaved::from_value(&value).unwrap().ok);
        assert!(world.paths().is_empty());
    }
}

#[test]
fn a_typed_key_is_not_kept_after_success_or_failure() {
    for (status, body) in [(200, json!({"data": {}})), (422, refusal("CODE_KEY_INVALID", json!({})))] {
        let (world, _) = save_key(status, body);
        let diagnostics = format!("{:?}", world.app.startup);
        assert!(!diagnostics.contains(MADE_UP_KEY), "{diagnostics}");
        assert!(!world.stored.values().any(|bytes| String::from_utf8_lossy(bytes).contains(MADE_UP_KEY)));
        for name in ["session", "invite", "push-token", "notice", "transfer-notice", "legal", "terms-seen"] {
            assert!(world.store.read(name).ok().flatten().is_none_or(|kept| !kept.contains(MADE_UP_KEY)), "{name}");
        }
    }
}

#[test]
fn a_send_names_the_key_source_only_when_the_person_chose_one() {
    for (chosen, expected) in [("", None), ("OWN_KEY", Some("OWN_KEY")), ("CREDITS", Some("CREDITS"))] {
        let mut world = World::new(&signed_in(), |_: &exact_runner::Request| None);
        let args = [
            Value::str("new"),
            Value::str("x"),
            Value::str("openai/gpt-6-luna"),
            Value::list(vec![]),
            Value::list(vec![]),
            Value::list(vec![]),
            Value::list(vec![]),
            Value::str(chosen),
        ];
        spawn_code(&mut world, "codeSend", &args);
        spawn_code(&mut world, "codeThread", &[Value::str("new")]);
        world.settle();
        let body = &world.calls.iter().find(|call| call.path == "/code/sessions").expect("a create").body;
        assert_eq!(body.get("keySource").and_then(serde_json::Value::as_str), expected, "{body}");
    }
}

#[test]
fn two_models_with_one_family_name_are_told_apart_by_their_id() {
    let companies = json!([{"company": "ANTHROPIC", "models": ["anthropic/claude-sonnet-5-5", "anthropic/claude-sonnet-6", "anthropic/claude-haiku-5-5"], "defaultModel": "anthropic/claude-sonnet-6", "consentRequired": false, "consentVersion": "1.0"}]);
    let mut world = World::new(&signed_in(), move |request: &exact_runner::Request| {
        (request.url.replace(BASE, "") == "/me/code-keys")
            .then(|| reply(200, json!({"data": {"available": true, "reason": null, "keys": [], "companies": companies}})))
    });
    let page = shapes::CodeKeys::from_value(&run_keys(&mut world, "codeKeys", &[])).unwrap();
    let row = &page.rows[0];
    assert_eq!(
        row.models.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(),
        ["claude-sonnet-5-5", "claude-sonnet-6", "Haiku"]
    );
    assert_eq!(row.default_model, "claude-sonnet-6");
}

#[test]
fn a_session_gets_the_limit_of_the_side_that_pays() {
    for (own, expected) in [(false, "CREDITS"), (true, "OWN_KEY")] {
        let block = |source: &str| json!({"limit": "WEEK", "reason": "USED", "opensAt": "2099-01-01T00:00:00Z", "keySource": source});
        let body = json!({"limits": [], "purchasedMicroCredits": 0, "blocked": block("CREDITS"), "ownKey": {"limits": [], "blocked": block("OWN_KEY")}});
        let mut world = World::new(&signed_in(), move |request: &exact_runner::Request| {
            (request.url.replace(BASE, "") == "/me/code-limits").then(|| reply(200, json!({"data": body})))
        });
        let value = run_keys(&mut world, "codeLimits", &[Value::Number(0.0), Value::str("1.3"), Value::Bool(own)]);
        let limits = shapes::CodeLimits::from_value(&value).unwrap();
        assert_eq!(limits.blocked.expect("a block").key_source, expected);
    }
}

#[test]
fn every_key_error_of_a_run_has_its_text() {
    let text = |code: &str, own: bool| super::sources::keys::refusal_text("ko", code, "OPENAI", "", own);
    for code in [
        "CODE_KEY_REFUSED",
        "CODE_KEY_NO_FUNDS",
        "CODE_KEY_RATE_LIMITED",
        "CODE_KEY_DELETED",
        "CODE_KEY_REQUIRED",
        "CODE_KEY_NOT_ALLOWED",
        "CODE_KEY_CALL_LIMIT",
        "CONNECTION_CONSENT_REQUIRED",
        "FEATURE_DISABLED",
    ] {
        let said = text(code, true).expect(code);
        assert!(!said.is_empty() && !said.contains('{') && !said.starts_with("codeKeys."), "{code}: {said}");
    }
    assert_eq!(text("CONNECTION_CONSENT_REQUIRED", false), None);
    assert_eq!(text("FEATURE_DISABLED", false), None);
    assert_eq!(text("CODE_LIMIT_REACHED", true), None);
}

#[test]
fn a_session_says_it_used_a_key_from_the_server_field_or_else_from_its_key_source() {
    for (field, source, expected) in [
        (Some(true), "CREDITS", true),
        (Some(false), "OWN_KEY", false),
        (None, "OWN_KEY", true),
        (None, "CREDITS", false),
    ] {
        let mut session = json!({"id": "s1", "title": "t", "status": "idle", "keySource": source, "messages": [], "events": []});
        if let Some(value) = field {
            session["usedOwnKey"] = json!(value);
        }
        let mut world = World::new(&signed_in(), move |request: &exact_runner::Request| {
            (request.url.replace(BASE, "") == "/code/sessions/s1").then(|| reply(200, json!({"data": session.clone()})))
        });
        spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
        world.settle();
        assert_eq!(world.app.code().used_own_key("s1"), expected, "{field:?} {source}");
    }
}

#[test]
fn a_limit_offers_the_other_side_only_while_it_is_free() {
    let block = |source: &str| json!({"limit": "WEEK", "reason": "USED", "opensAt": "2099-01-01T00:00:00Z", "keySource": source});
    let cases = [
        (false, block("CREDITS"), block("OWN_KEY"), false),
        (false, block("CREDITS"), serde_json::Value::Null, true),
        (true, block("CREDITS"), block("OWN_KEY"), false),
        (true, serde_json::Value::Null, block("OWN_KEY"), true),
    ];
    for (own, credits, key, expected) in cases {
        let body = json!({"limits": [], "purchasedMicroCredits": 0, "blocked": credits, "ownKey": {"limits": [], "blocked": key}});
        let mut world = World::new(&signed_in(), move |request: &exact_runner::Request| {
            (request.url.replace(BASE, "") == "/me/code-limits").then(|| reply(200, json!({"data": body.clone()})))
        });
        let value = run_keys(&mut world, "codeLimits", &[Value::Number(0.0), Value::str("1.3"), Value::Bool(own)]);
        assert_eq!(shapes::CodeLimits::from_value(&value).unwrap().other_side_free, expected, "{own}");
    }
}

fn agree_and_save(consent_status: u16, consent_body: serde_json::Value, key_status: u16, key_body: serde_json::Value) -> (World, shapes::CodeKeySaved) {
    let mut world = World::new(&signed_in(), move |request: &exact_runner::Request| {
        match (request.method.as_str(), request.url.replace(BASE, "").as_str()) {
            ("PUT", "/me/consents/connections/anthropic") => Some(reply(consent_status, consent_body.clone())),
            ("PUT", "/me/code-keys/ANTHROPIC") => Some(reply(key_status, key_body.clone())),
            _ => None,
        }
    });
    let value = run_keys(
        &mut world,
        "codeKeySave",
        &[Value::str("ANTHROPIC"), Value::str(MADE_UP_KEY), Value::Bool(true)],
    );
    let saved = shapes::CodeKeySaved::from_value(&value).unwrap();
    (world, saved)
}

fn assert_key_not_kept(world: &World) {
    let diagnostics = format!("{:?}", world.app.startup);
    assert!(!diagnostics.contains(MADE_UP_KEY), "{diagnostics}");
    assert!(!world.stored.values().any(|bytes| String::from_utf8_lossy(bytes).contains(MADE_UP_KEY)));
    for name in ["session", "invite", "push-token", "notice", "transfer-notice", "legal", "terms-seen"] {
        assert!(world.store.read(name).ok().flatten().is_none_or(|kept| !kept.contains(MADE_UP_KEY)), "{name}");
    }
}

#[test]
fn a_first_key_records_the_agreement_before_the_key_goes_out() {
    let (world, saved) = agree_and_save(200, json!({"data": {}}), 200, json!({"data": {}}));
    assert!(saved.ok && saved.consented);
    assert_eq!(world.paths(), ["PUT /me/consents/connections/anthropic", "PUT /me/code-keys/ANTHROPIC"]);
    assert_eq!(world.calls[0].body["version"], json!("1.0"));
    assert_eq!(world.calls[0].body["language"], json!("ko"));
    assert!(!world.calls[0].body.to_string().contains(MADE_UP_KEY));
    assert_key_not_kept(&world);
}

#[test]
fn a_refused_agreement_sends_no_key() {
    for (status, code, text) in [
        (403, "FEATURE_DISABLED", "지금은 이 키를 쓸 수 없어요."),
        (500, "INTERNAL", "동의를 저장하지 못했어요. 다시 시도해 주세요."),
    ] {
        let (world, saved) = agree_and_save(status, refusal(code, json!({})), 200, json!({"data": {}}));
        assert!(!saved.ok && !saved.consented);
        assert_eq!(saved.error, text, "{code}");
        assert_eq!(world.paths(), ["PUT /me/consents/connections/anthropic"]);
        assert_key_not_kept(&world);
    }
}

#[test]
fn a_key_refused_after_the_agreement_leaves_it_recorded() {
    let (world, saved) = agree_and_save(200, json!({"data": {}}), 422, refusal("CODE_KEY_INVALID", json!({})));
    assert!(!saved.ok && saved.consented);
    assert_eq!(saved.error, "이 키는 쓸 수 없어요. Anthropic에서 키를 확인해 주세요.");
    assert_key_not_kept(&world);
}

#[test]
fn agreeing_from_a_session_records_only_the_agreement() {
    let mut world = World::new(&signed_in(), |request: &exact_runner::Request| {
        (request.method == "PUT").then(|| reply(200, json!({"data": {}})))
    });
    let saved = shapes::CodeKeySaved::from_value(&run_keys(&mut world, "codeKeyAgree", &[Value::str("OPENAI")])).unwrap();
    assert!(saved.ok && saved.consented);
    assert_eq!(world.paths(), ["PUT /me/consents/connections/openai"]);
}

#[test]
fn the_agreement_is_offered_only_for_the_version_the_app_shows() {
    for (version, expected) in [(Some("1.0"), true), (Some("1.1"), false), (None, false)] {
        let mut company = json!({"company": "ANTHROPIC", "models": [], "defaultModel": null, "consentRequired": true});
        if let Some(version) = version {
            company["consentVersion"] = json!(version);
        }
        let mut world = World::new(&signed_in(), move |request: &exact_runner::Request| {
            (request.url.replace(BASE, "") == "/me/code-keys").then(|| {
                reply(
                    200,
                    json!({"data": {"available": true, "reason": null, "keys": [], "companies": [company.clone()]}}),
                )
            })
        });
        let page = shapes::CodeKeys::from_value(&run_keys(&mut world, "codeKeys", &[])).unwrap();
        assert_eq!(page.rows[0].consent_current, expected, "{version:?}");
    }
}

mod sent_once {
    use std::collections::BTreeMap;

    use exact_runner::{Outcome, Request, Value};
    use serde_json::{json, Value as Json};

    use super::{spawn_code, start_flow};
    use crate::app::flow::Reply;
    use crate::app::world::{signed_in, World, BASE};
    use crate::shapes::{self, ContractValue};
    use crate::shared::testing::reply;

    const NUMBER: &str = "900101-1234567";
    const CORRECTED: &str = "900101-1234568";

    fn cut() -> Outcome {
        Outcome::Failed {
            kind: exact_runner::FailureKind::Network,
            message: "cut".into(),
        }
    }

    fn session(messages: &Json) -> Outcome {
        reply(
            200,
            json!({ "data": { "id": "s1", "title": "w", "status": "idle", "messages": messages, "events": [] } }),
        )
    }

    fn said(id: &str, body: &str) -> Json {
        json!({ "id": id, "role": "user", "body": body })
    }

    type Server = std::rc::Rc<std::cell::RefCell<(Json, Option<u16>)>>;

    fn server() -> Server {
        std::rc::Rc::new(std::cell::RefCell::new((json!([]), None)))
    }

    fn world(server: &Server, stored: BTreeMap<String, Vec<u8>>) -> World {
        let server = server.clone();
        let mut world = World::new(&signed_in(), move |request: &Request| {
            let path = request.url.replace(BASE, "");
            let (messages, create) = server.borrow().clone();
            if request.method == "POST" && path == "/code/sessions" {
                return Some(match create {
                    None => cut(),
                    Some(201) => reply(201, json!({ "data": { "id": "s1", "title": "w", "status": "idle" } })),
                    Some(status) => reply(status, json!({ "error": { "code": "X", "message": "x" } })),
                });
            }
            if path == "/code/sessions/s1" {
                return Some(session(&messages));
            }
            Some(reply(404, json!({})))
        });
        world.app.user_id = "u1".into();
        world.now = 1_790_000_000_000.0;
        if !stored.is_empty() {
            for _ in 0..100 {
                world.app.auth.key(&world.store);
            }
        }
        world.stored = stored;
        world
    }

    fn send(world: &mut World, route: &str, text: &str, model: &str) {
        spawn_code(world, "codeSend", &[Value::str(route), Value::str(text), Value::str(model)]);
        world.settle();
        let flow = start_flow(world, "codeThread", &[Value::str(route)]);
        world.spawn_boxed(flow);
        world.settle();
    }

    fn open(world: &mut World, route: &str) -> (u64, shapes::CodeSessionView) {
        let id = spawn_code(world, "codeThread", &[Value::str(route)]);
        world.settle();
        if world.streaming(id) {
            world.deliver(id, crate::app::kit::error(409, "NO_ACTIVE_STREAM"));
            world.settle();
        }
        let value = super::super::shape(world.done.remove(&id).unwrap()).unwrap();
        (id, shapes::CodeSessionView::from_value(&value).unwrap())
    }

    fn keys(world: &World) -> Vec<String> {
        world
            .calls
            .iter()
            .filter(|call| call.method == "POST" && call.path == "/code/sessions")
            .map(|call| call.headers.iter().find(|h| h.0 == "Idempotency-Key").expect("a key").1.clone())
            .collect()
    }

    #[test]
    fn a_new_session_send_cut_goes_again_with_the_same_key() {
        let s = server();
        let mut w = world(&s, BTreeMap::new());
        send(&mut w, "new", "hello", "");
        send(&mut w, "new", "hello", "");
        let keys = keys(&w);
        assert_eq!(keys[0], keys[1]);
    }

    #[test]
    fn a_changed_text_or_model_gets_a_new_key() {
        let s = server();
        let mut w = world(&s, BTreeMap::new());
        send(&mut w, "new", "hello", "");
        send(&mut w, "new", "hello again", "");
        send(&mut w, "new", "hello again", "openai/gpt-6-luna");
        let keys = keys(&w);
        assert!(keys[0] != keys[1] && keys[1] != keys[2], "{keys:?}");
    }

    #[test]
    fn a_reopened_app_keeps_the_key_of_the_cut_send_only_for_the_same_body() {
        let s = server();
        let mut w = world(&s, BTreeMap::new());
        send(&mut w, "new", "hello", "");
        let first = keys(&w)[0].clone();
        let mut same = world(&s, w.stored.clone());
        send(&mut same, "new", "hello", "");
        assert_eq!(keys(&same)[0], first);
        let mut other = world(&s, w.stored.clone());
        send(&mut other, "new", "hello", "openai/gpt-6-luna");
        assert_ne!(keys(&other)[0], first);
    }

    #[test]
    fn a_resident_number_is_not_kept_and_the_restored_masked_text_reuses_the_key() {
        let s = server();
        let mut w = world(&s, BTreeMap::new());
        spawn_code(&mut w, "codeSaveDraft", &[Value::str("new"), Value::str(&format!("id {NUMBER}"))]);
        w.settle();
        send(&mut w, "new", &format!("id {NUMBER}"), "");
        assert!(
            w.stored.values().all(|bytes| !String::from_utf8_lossy(bytes).contains(NUMBER)),
            "{:?}",
            w.stored
        );
        let mut reopened = world(&s, w.stored.clone());
        send(&mut reopened, "new", "id 900101-1******", "");
        assert_eq!(keys(&reopened)[0], keys(&w)[0]);
    }

    #[test]
    fn a_corrected_number_after_reopening_is_not_thrown_away_with_the_old_session() {
        let s = server();
        let mut w = world(&s, BTreeMap::new());
        send(&mut w, "new", &format!("id {NUMBER}"), "");
        s.borrow_mut().0 = json!([said("m1", &format!("id {NUMBER}"))]);
        s.borrow_mut().1 = Some(201);
        let mut reopened = world(&s, w.stored.clone());
        send(&mut reopened, "new", &format!("id {CORRECTED}"), "");
        let (_, view) = open(&mut reopened, "s1");
        assert_eq!(view.sent, 0.0);
    }

    #[test]
    fn an_answer_or_a_sure_refusal_drops_the_key_and_a_server_error_keeps_it() {
        for (status, same) in [(201, false), (422, false), (500, true)] {
            let s = server();
            s.borrow_mut().1 = Some(status);
            let mut w = world(&s, BTreeMap::new());
            send(&mut w, "new", "hello", "");
            let mut reopened = world(&s, w.stored.clone());
            send(&mut reopened, "new", "hello", "");
            assert_eq!(keys(&reopened)[0] == keys(&w)[0], same, "{status}");
        }
    }

    #[test]
    fn signing_out_removes_the_kept_key_and_the_draft() {
        let s = server();
        let mut w = world(&s, BTreeMap::new());
        spawn_code(&mut w, "codeSaveDraft", &[Value::str("new"), Value::str("hello")]);
        w.settle();
        send(&mut w, "new", "hello", "");
        assert_eq!(w.run(crate::features::auth::SignOut::default()), Reply::SignedOut);
        assert!(!w.stored.keys().any(|path| path.starts_with(crate::app::drafts::DIR)), "{:?}", w.stored.keys());
    }

    #[test]
    fn deleting_the_account_removes_the_kept_key_and_the_draft() {
        let s = server();
        let mut w = world(&s, BTreeMap::new());
        spawn_code(&mut w, "codeSaveDraft", &[Value::str("new"), Value::str("hello")]);
        w.settle();
        send(&mut w, "new", "hello", "");
        assert!(w.stored.keys().any(|path| path.ends_with(".send.json")), "{:?}", w.stored.keys());
        assert_eq!(w.run(crate::features::auth::AccountDeleted::default()), Reply::SignedOut);
        assert!(!w.stored.keys().any(|path| path.starts_with(crate::app::drafts::DIR)), "{:?}", w.stored.keys());
    }

    #[test]
    fn a_send_claims_the_folder_so_a_later_draft_keeps_the_key() {
        let s = server();
        let mut w = world(&s, BTreeMap::new());
        w.stored.insert(crate::app::drafts::LAST_USER.into(), br#"{"userId":"other"}"#.to_vec());
        send(&mut w, "new", "hello", "");
        spawn_code(&mut w, "codeSaveDraft", &[Value::str("new"), Value::str("next")]);
        w.settle();
        assert!(w.stored.keys().any(|path| path.ends_with(".send.json")), "{:?}", w.stored.keys());
    }

    #[test]
    fn another_account_does_not_get_the_kept_key() {
        let s = server();
        let mut w = world(&s, BTreeMap::new());
        send(&mut w, "new", "hello", "");
        let mut other = world(&s, w.stored.clone());
        other.app.user_id = "u2".into();
        send(&mut other, "new", "hello", "");
        assert_ne!(keys(&other)[0], keys(&w)[0]);
    }

    fn saved_session_cut(w: &mut World) {
        open(w, "s1");
        spawn_code(w, "codeSend", &[Value::str("s1"), Value::str("hello"), Value::str("")]);
        w.settle();
        let id = spawn_code(w, "codeThread", &[Value::str("s1")]);
        w.settle();
        w.deliver(id, cut());
        w.settle();
    }

    #[test]
    fn a_saved_session_empties_the_field_only_for_a_message_the_server_stored_after_the_send() {
        for (before, after, sent) in [
            (json!([]), json!([said("m1", "hello")]), 1.0),
            (json!([]), json!([]), 0.0),
            (json!([said("m0", "hello")]), json!([said("m0", "hello")]), 0.0),
            (json!([]), json!([said("m1", "something else")]), 0.0),
        ] {
            let s = server();
            s.borrow_mut().0 = before;
            let mut w = world(&s, BTreeMap::new());
            saved_session_cut(&mut w);
            s.borrow_mut().0 = after.clone();
            let (_, view) = open(&mut w, "s1");
            assert_eq!(view.sent, sent, "{after}");
        }
    }

    #[test]
    fn a_reopened_app_learns_that_the_server_has_the_sent_text() {
        let s = server();
        let mut w = world(&s, BTreeMap::new());
        saved_session_cut(&mut w);
        s.borrow_mut().0 = json!([said("m1", "hello")]);
        let mut reopened = world(&s, w.stored.clone());
        let (_, view) = open(&mut reopened, "s1");
        assert_eq!((view.sent, view.taken.as_str()), (1.0, "hello"));
    }
}

#[test]
fn a_refused_approval_or_discard_goes_out_once_and_shows_as_a_failure() {
    for (source, path) in [
        ("codeApprove", "/code/sessions/s1/publish/approve"),
        ("codeDiscard", "/code/sessions/s1/publish/discard"),
        ("codeActionApprove", "/code/sessions/s1/actions/a1/approve"),
        ("codeActionDiscard", "/code/sessions/s1/actions/a1/discard"),
    ] {
        let mut world = World::new(&signed_in(), move |request: &exact_runner::Request| {
            let asked = request.url.replace(BASE, "");
            if asked == path {
                return Some(reply(409, json!({ "error": { "code": "CONFLICT", "message": "no" } })));
            }
            match asked.as_str() {
                "/code/sessions/s1" => Some(reply(200, session_body("running"))),
                "/code/sessions/s1/publish" => Some(reply(404, json!({ "error": { "code": "NO_PUBLISH", "message": "none" } }))),
                "/code/sessions/s1/actions" => Some(reply(200, json!({ "data": [{ "id": "a1", "type": "merge", "status": "PENDING" }] }))),
                _ => None,
            }
        });
        let thread = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
        world.settle();
        let pending = json!({ "type": "action_pending", "actionId": "a1", "actionType": "merge", "seq": 1 });
        world.deliver(
            thread,
            Outcome::Message(Message {
                data: pending.to_string(),
                ..Message::default()
            }),
        );
        world.deliver(thread, stream_failure());
        world.settle();

        let args: &[Value] = if source.contains("Action") {
            &[Value::str("s1"), Value::str("a1")]
        } else {
            &[Value::str("s1")]
        };
        let asked = spawn_code(&mut world, source, args);
        world.settle();
        let view = code_view(&mut world, asked);

        let sent: Vec<_> = world
            .calls
            .iter()
            .filter(|c| c.method == "POST" && c.path == path)
            .map(|c| c.body.clone())
            .collect();
        assert_eq!(sent, [json!({})], "{source}");
        if source.contains("Action") {
            assert_eq!(view.actions[0].status, "PENDING", "{source}");
            assert!(!view.actions[0].client_error.is_empty(), "{source}");
        } else {
            assert!(!view.publish_error.is_empty(), "{source}");
        }
    }
}

#[test]
fn a_code_bubble_and_its_stream_body_show_the_number_hidden_from_the_start() {
    let mut world = World::new(&signed_in(), |request: &exact_runner::Request| {
        Some(if request.method == "POST" {
            stream_status(204)
        } else {
            match request.url.replace(BASE, "").as_str() {
                "/code/sessions/s1" => reply(200, session_body("idle")),
                _ => session_route(request).unwrap_or_else(|| reply(200, json!({ "data": [] }))),
            }
        })
    });
    let thread = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    code_view(&mut world, thread);
    let send = spawn_code(&mut world, "codeSend", &[Value::str("s1"), Value::str("번호 500101-1234567"), Value::str("")]);
    world.settle();
    assert!(code_view(&mut world, send).lines.iter().any(|line| line.body == "번호 500101-1******"));
    spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    assert!(world.calls.iter().any(|call| call.body["text"] == "번호 500101-1******"));
    assert!(!world.calls.iter().any(|call| call.body.to_string().contains("1234567")));
}
