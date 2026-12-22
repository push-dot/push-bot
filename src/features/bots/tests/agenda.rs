use exact_runner::Value;
use serde_json::{json, Value as Json};

use crate::app::diagnostics::{startup_diagnostics, FILE};
use crate::app::flow::Reply;
use crate::app::runtime::Start;
use crate::app::world::{signed_in, World};
use crate::features::bots::start;
use crate::shapes::{self, ContractValue};
use crate::shared::testing::reply;

fn run(world: &mut World, source: &str, args: &[Value]) -> Reply {
    match start(&mut world.app, &mut world.store, source, args).unwrap().unwrap() {
        Start::Flow(flow) => {
            let id = world.spawn_boxed(flow);
            world.settle();
            world.done.remove(&id).expect("the flow finished")
        }
        Start::Now(value) => Reply::Answer(Ok(value)),
    }
}

fn task(id: &str, status: &str) -> Json {
    json!({
        "id": id,
        "title": "서류 내기",
        "status": status,
        "revision": 2,
        "botId": "b1",
        "conversationId": "c1",
        "applicationId": null,
        "dueAt": null,
        "waitingSince": null,
        "createdAt": "2026-12-22T00:00:00Z",
        "updatedAt": "2026-12-22T00:00:00Z"
    })
}

fn task_item(id: &str, status: &str) -> Json {
    json!({
        "source": "task",
        "id": id,
        "title": "서류 내기",
        "section": "needs_me",
        "at": "2026-12-22T00:00:00Z",
        "task": task(id, status)
    })
}

fn page(items: Vec<Json>) -> Json {
    json!({
        "counts": { "needsMe": 1, "inProgress": 0, "doneToday": 0 },
        "sections": [
            { "section": "needs_me", "items": items, "nextCursor": null },
            { "section": "in_progress", "items": [], "nextCursor": null },
            { "section": "done_today", "items": [], "nextCursor": null }
        ]
    })
}

fn agenda_world(body: Json) -> World {
    World::new(&signed_in(), move |_| Some(reply(200, json!({ "data": body.clone() }))))
}

fn agenda(world: &mut World) -> shapes::AgendaData {
    let reply = run(world, "agenda", &[Value::str("all"), Value::str("")]);
    let Reply::Answer(Ok(value)) = reply else {
        panic!("agenda failed: {reply:?}");
    };
    shapes::AgendaData::from_value(&value).unwrap()
}

fn suggestion_item() -> Json {
    json!({
        "source": "suggestion",
        "id": "s1",
        "title": "이력서를 다듬어 볼까요?",
        "section": "needs_me",
        "at": "2026-12-22T00:00:00Z",
        "suggestion": {
            "id": "s1",
            "itemKey": "resume-polish",
            "title": "이력서를 다듬어 볼까요?",
            "body": "토스 공고에 맞춰 볼까요?",
            "botId": "b1",
            "sourceKind": "posting",
            "sourceId": "p1",
            "createdAt": "2026-12-22T00:00:00Z",
            "updatedAt": "2026-12-22T00:00:00Z",
            "actions": [
                { "id": "done", "label": "했어요", "method": "POST", "path": "/api/v1/me/suggestions/s1/done" },
                { "id": "dismiss", "label": "관심 없어요", "method": "POST", "path": "/api/v1/me/suggestions/s1/dismiss" }
            ]
        }
    })
}

#[test]
fn an_unknown_source_is_dropped_and_logged_with_only_screen_build_and_count() {
    let mut world = agenda_world(page(vec![
        task_item("t1", "open"),
        json!({ "source": "mystery", "id": "x", "title": "비밀 제목", "section": "needs_me", "at": "2026-12-22T00:00:00Z" }),
    ]));
    world.app.build = "7".into();
    let data = agenda(&mut world);
    assert_eq!(data.sections[0].items.len(), 1);
    assert_eq!(data.sections[0].items[0].id, "t1");
    let bytes = world.stored.get(FILE).expect("the drop is written");
    let value: Json = serde_json::from_slice(bytes).unwrap();
    let text = startup_diagnostics(&value);
    assert!(text.contains("drop chat 7 1"), "{text}");
    assert!(!text.contains("비밀 제목"), "{text}");
}

#[test]
fn a_suggestion_is_decoded_with_its_actions_ready_for_the_next_change() {
    let mut world = agenda_world(page(vec![suggestion_item()]));
    let data = agenda(&mut world);
    let item = &data.sections[0].items[0];
    assert_eq!(item.source, "suggestion");
    assert_eq!(item.suggestion_id, "s1");
    assert_eq!(item.item_key, "resume-polish");
    assert_eq!(item.actions.len(), 2);
    assert_eq!(item.actions[0].label, "했어요");
}

#[test]
fn a_malformed_top_level_shape_fails_the_screen() {
    let mut world = agenda_world(json!({ "counts": { "needsMe": 1, "inProgress": 0, "doneToday": 0 }, "sections": "nope" }));
    let reply = run(&mut world, "agenda", &[Value::str("all"), Value::str("")]);
    assert!(
        matches!(reply, Reply::Answer(Err(ref failure)) if failure.code == "INVALID_RESPONSE"),
        "{reply:?}"
    );
}

#[test]
fn more_asks_for_the_section_with_its_cursor() {
    let mut world = agenda_world(page(vec![]));
    let reply = run(&mut world, "moreAgenda", &[Value::str("needs_me"), Value::str("cur-1")]);
    assert!(matches!(reply, Reply::Answer(Ok(_))), "{reply:?}");
    assert_eq!(world.calls[0].method, "GET");
    assert_eq!(world.calls[0].path, "/me/agenda?tab=needs_me&limit=20&cursor=cur-1");
}

#[test]
fn task_status_sends_status_and_expected_revision() {
    let mut world = World::new(&signed_in(), |_| {
        Some(reply(200, json!({ "data": { "task": task("t1", "done"), "unchanged": false } })))
    });
    let reply = run(&mut world, "setTaskStatus", &[Value::str("t1"), Value::str("done"), Value::Number(2.0)]);
    assert_eq!(world.calls[0].method, "POST");
    assert_eq!(world.calls[0].path, "/me/tasks/t1/status");
    assert_eq!(world.calls[0].body, json!({ "status": "done", "expectedRevision": 2.0 }));
    let Reply::Answer(Ok(value)) = reply else {
        panic!("status failed: {reply:?}");
    };
    let status = shapes::TaskStatusReply::from_value(&value).unwrap();
    assert!(status.ok);
    assert_eq!(status.item.status, "done");
    assert_eq!(status.item.revision, 2.0);
}

#[test]
fn a_conflict_shows_the_server_user_message() {
    let mut world = World::new(&signed_in(), |_| {
        Some(reply(
            409,
            json!({ "error": { "code": "REVISION_CONFLICT", "message": "conflict", "userMessage": "다른 곳에서 먼저 바뀌었어요. 새로 고친 뒤 다시 해 주세요." } }),
        ))
    });
    let reply = run(&mut world, "setTaskStatus", &[Value::str("t1"), Value::str("done"), Value::Number(2.0)]);
    let Reply::Answer(Ok(value)) = reply else {
        panic!("status failed: {reply:?}");
    };
    let status = shapes::TaskStatusReply::from_value(&value).unwrap();
    assert!(!status.ok);
    assert!(status.conflict);
    assert_eq!(status.error, "다른 곳에서 먼저 바뀌었어요. 새로 고친 뒤 다시 해 주세요.");
}

fn header<'a>(call: &'a crate::app::world::Call, name: &str) -> Option<&'a str> {
    call.headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

fn suggestion_with_actions(actions: Json) -> Json {
    let mut item = suggestion_item();
    item["suggestion"]["actions"] = actions;
    item
}

#[test]
fn a_suggestion_action_posts_to_its_fixed_route() {
    let mut world = World::new(&signed_in(), |_| Some(reply(200, json!({ "data": {} }))));
    let reply = run(&mut world, "suggestionAction", &[Value::str("s1"), Value::str("done")]);
    assert_eq!(world.calls[0].method, "POST");
    assert_eq!(world.calls[0].path, "/me/suggestions/s1/done");
    let Reply::Answer(Ok(value)) = reply else {
        panic!("suggestion action failed: {reply:?}");
    };
    assert!(shapes::SuggestionReply::from_value(&value).unwrap().ok);
}

#[test]
fn an_unknown_suggestion_action_is_refused_without_a_request() {
    let mut world = World::new(&signed_in(), |_| Some(reply(200, json!({ "data": {} }))));
    let reply = run(&mut world, "suggestionAction", &[Value::str("s1"), Value::str("later")]);
    assert!(world.calls.is_empty());
    let Reply::Answer(Ok(value)) = reply else {
        panic!("suggestion action failed: {reply:?}");
    };
    assert!(!shapes::SuggestionReply::from_value(&value).unwrap().ok);
}

#[test]
fn a_suggestion_action_shows_the_server_user_message() {
    let mut world = World::new(&signed_in(), |_| {
        Some(reply(
            409,
            json!({ "error": { "code": "SUGGESTION_CLOSED", "message": "closed", "userMessage": "이미 처리한 제안이에요." } }),
        ))
    });
    let reply = run(&mut world, "suggestionAction", &[Value::str("s1"), Value::str("dismiss")]);
    let Reply::Answer(Ok(value)) = reply else {
        panic!("suggestion action failed: {reply:?}");
    };
    let result = shapes::SuggestionReply::from_value(&value).unwrap();
    assert!(!result.ok);
    assert_eq!(result.error, "이미 처리한 제안이에요.");
}

#[test]
fn a_suggestion_outcome_uses_the_same_idempotency_key_for_the_same_outcome() {
    let mut world = World::new(&signed_in(), |_| Some(reply(200, json!({ "data": {} }))));
    for _ in 0..2 {
        let reply = run(
            &mut world,
            "suggestionOutcome",
            &[Value::str("s1"), Value::str("resume-polish"), Value::str("accepted")],
        );
        assert!(matches!(reply, Reply::Answer(Ok(_))), "{reply:?}");
    }
    assert_eq!(world.calls.len(), 2);
    for call in &world.calls {
        assert_eq!(call.method, "POST");
        assert_eq!(call.path, "/me/suggestion-outcomes");
        assert_eq!(call.body, json!({ "itemKey": "resume-polish", "outcome": "accepted" }));
        assert_eq!(header(call, "Idempotency-Key"), Some("s1:accepted"));
    }
}

#[test]
fn a_failed_outcome_is_logged_and_not_shown() {
    let mut world = World::new(&signed_in(), |_| {
        Some(reply(500, json!({ "error": { "code": "INTERNAL", "message": "boom" } })))
    });
    let reply = run(
        &mut world,
        "suggestionOutcome",
        &[Value::str("s1"), Value::str("resume-polish"), Value::str("started")],
    );
    let Reply::Answer(Ok(value)) = reply else {
        panic!("outcome failed: {reply:?}");
    };
    assert!(!shapes::SuggestionReply::from_value(&value).unwrap().ok);
    assert!(
        world.app.logs.iter().any(|line| line.contains("suggestion outcome started failed")),
        "{:?}",
        world.app.logs
    );
}

#[test]
fn only_known_suggestion_actions_with_a_matching_path_are_offered() {
    let item = suggestion_with_actions(json!([
        { "id": "done", "label": "했어요", "method": "POST", "path": "/api/v1/me/suggestions/s1/done" },
        { "id": "later", "label": "나중에", "method": "POST", "path": "/api/v1/me/suggestions/s1/later" },
        { "id": "dismiss", "label": "관심 없어요", "method": "POST", "path": "/api/v1/me/suggestions/other/dismiss" }
    ]));
    let mut world = agenda_world(page(vec![item]));
    let data = agenda(&mut world);
    let actions = &data.sections[0].items[0].actions;
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].id, "done");
    assert_eq!(actions[0].label, "했어요");
}

#[test]
fn a_suggestion_without_item_key_is_dropped_and_logged() {
    let mut item = suggestion_item();
    item["suggestion"].as_object_mut().unwrap().remove("itemKey");
    let mut world = agenda_world(page(vec![item, task_item("t1", "open")]));
    world.app.build = "7".into();
    let data = agenda(&mut world);
    assert_eq!(data.sections[0].items.len(), 1);
    assert_eq!(data.sections[0].items[0].source, "task");
    let bytes = world.stored.get(FILE).expect("the drop is written");
    let value: Json = serde_json::from_slice(bytes).unwrap();
    assert!(startup_diagnostics(&value).contains("drop chat 7 1"));
}

#[test]
fn a_task_item_offers_only_the_actions_for_its_status() {
    let mut world = agenda_world(page(vec![task_item("t1", "waiting")]));
    let data = agenda(&mut world);
    let item = &data.sections[0].items[0];
    assert!(item.can_finish);
    assert!(item.can_stop);
    assert!(!item.can_reopen);
    assert!(item.can_open);
    assert_eq!(item.target_id, "t1");
}

#[test]
fn a_code_title_is_replaced_by_the_kind_label_key() {
    let mut item = task_item("t1", "open");
    item["title"] = json!("NEEDS_PERSON");
    item["task"]["title"] = json!("NEEDS_PERSON");
    let mut world = agenda_world(page(vec![item]));
    let data = agenda(&mut world);
    assert_eq!(data.sections[0].items.len(), 1);
    assert_eq!(data.sections[0].items[0].title, "agenda.kind.task.fallbackTitle");
}
