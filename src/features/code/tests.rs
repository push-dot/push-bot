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
