use exact_runner::{Outcome, Request, Value};
use serde_json::{json, Value as Json};

use crate::app::runtime::Start;
use crate::app::world::{signed_in, World, BASE};
use crate::shapes::{self, ContractValue};
use crate::shared::testing::reply;

pub fn only_session(session: Json) -> impl FnMut(&Request) -> Option<Outcome> {
    move |request| match request.url.replace(BASE, "").as_str() {
        "/code/sessions/s1" => Some(reply(200, json!({ "data": session.clone() }))),
        "/code/sessions/s1/publish" => Some(reply(404, json!({ "error": { "code": "NO_PUBLISH", "message": "none" } }))),
        "/code/sessions/s1/actions" => Some(reply(200, json!({ "data": [] }))),
        _ => None,
    }
}

const READS: [&str; 3] = ["GET /code/sessions/s1", "GET /code/sessions/s1/publish", "GET /code/sessions/s1/actions"];

fn stored() -> Json {
    json!({ "data": { "id": "s1", "title": "작업", "status": "idle", "events": [], "messages": [{ "id": "m1", "role": "user", "body": "안녕" }] } })
}

fn open(world: &mut World) -> u64 {
    let started = crate::features::code::sources::start(&mut world.app, &mut world.store, "codeThread", &[Value::str("s1")]);
    let Some(Ok(Start::Flow(flow))) = started else { panic!("not a flow") };
    world.spawn_boxed(flow)
}

fn view(world: &mut World, id: u64) -> shapes::CodeSessionView {
    let value = crate::features::code::shape(world.done.remove(&id).expect("a code answer")).unwrap();
    shapes::CodeSessionView::from_value(&value).unwrap()
}

#[test]
fn a_session_opens_with_one_batch_and_shows_its_messages_at_once() {
    let mut world = World::new(&signed_in(), |request: &Request| {
        Some(match request.url.replace(BASE, "").as_str() {
            "/code/sessions/s1" => reply(200, stored()),
            "/code/sessions/s1/publish" => reply(404, json!({ "error": { "code": "NO_PUBLISH", "message": "none" } })),
            _ => reply(200, json!({ "data": [] })),
        })
    });
    world.hold = Box::new(|_| true);
    let id = open(&mut world);
    world.settle();
    assert_eq!(world.paths(), READS);
    assert!(!world.done.contains_key(&id));
    world.hold = Box::new(|_| false);
    world.settle();
    assert_eq!(world.paths(), READS);
    assert_eq!(view(&mut world, id).lines.len(), 1);
}

#[test]
fn a_deleted_session_ignores_the_other_two_answers() {
    let mut world = World::new(&signed_in(), |request: &Request| {
        Some(match request.url.replace(BASE, "").as_str() {
            "/code/sessions/s1" => reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "gone" } })),
            "/code/sessions/s1/publish" => reply(
                200,
                json!({ "data": { "id": "p1", "status": "PENDING", "title": "변경", "files": [], "totals": { "files": 0, "added": 0, "removed": 0 } } }),
            ),
            _ => reply(200, json!({ "data": [] })),
        })
    });
    let id = open(&mut world);
    world.settle();
    let view = view(&mut world, id);
    assert!(view.deleted);
    assert!(!view.has_publish);
    assert_eq!(view.error, "");
}

#[test]
fn a_failed_publish_read_leaves_the_messages() {
    let mut world = World::new(&signed_in(), |request: &Request| {
        Some(match request.url.replace(BASE, "").as_str() {
            "/code/sessions/s1" => reply(200, stored()),
            "/code/sessions/s1/publish" => reply(500, json!({ "error": { "code": "X", "message": "down" } })),
            _ => reply(200, json!({ "data": [] })),
        })
    });
    let id = open(&mut world);
    world.settle();
    let view = view(&mut world, id);
    assert_eq!(view.lines.len(), 1);
    assert_eq!(view.error, "");
}
