use std::cell::Cell;
use std::rc::Rc;

use exact_runner::Value;
use serde_json::json;

use super::{shape, start};
use crate::infra::runtime::Start;
use crate::infra::world::{signed_in, World};
use crate::shapes::{self, ContractValue};
use crate::testing::reply;

fn run(world: &mut World, source: &str, args: &[Value]) -> Option<u64> {
    match start(&mut world.app, &mut world.store, source, args).unwrap().unwrap() {
        Start::Flow(flow) => Some(world.spawn_boxed(flow)),
        Start::Now(_) => None,
    }
}

#[test]
fn a_form_opened_again_while_a_consented_create_is_out_starts_clean() {
    let open = Rc::new(Cell::new(false));
    let gate = open.clone();
    let mut world = World::new(&signed_in(), move |r: &exact_runner::Request| {
        match (r.method.as_str(), r.url.ends_with("/bots")) {
            ("POST", true) => gate
                .get()
                .then(|| reply(403, json!({ "error": { "code": "BOT_LIMIT_REACHED", "message": "x" } }))),
            _ => Some(reply(200, json!({ "data": {} }))),
        }
    });
    run(&mut world, "newBotOpened", &[]);
    let created = run(&mut world, "createBotConsented", &[Value::str("p1"), Value::str("teal")]).unwrap();
    world.settle();
    run(&mut world, "newBotOpened", &[]);
    open.set(true);
    world.settle();
    let reply = shapes::CreateReply::from_value(&shape(world.done.remove(&created).unwrap()).unwrap()).unwrap();
    assert_eq!((reply.ok, reply.code.as_str()), (false, "BOT_LIMIT_REACHED"));
    let Start::Now(taken) = start(&mut world.app, &mut world.store, "takeCreateOutcome", &[]).unwrap().unwrap() else {
        panic!("taken now")
    };
    assert_eq!(
        shapes::CreateReply::from_value(&taken).unwrap(),
        shapes::CreateReply {
            ok: true,
            ..Default::default()
        }
    );
}

#[test]
fn a_list_that_is_not_a_list_fails_the_home_as_the_typescript_throw_did() {
    let mut world = World::new(&signed_in(), |_: &exact_runner::Request| Some(reply(200, json!({ "data": { "bots": [] } }))));
    let id = run(&mut world, "bots", &[]).unwrap();
    world.settle();
    let home = shapes::BotsData::from_value(&shape(world.done.remove(&id).unwrap()).unwrap()).unwrap();
    assert_eq!((home.loaded, home.failed), (false, true));
}

#[test]
fn a_bot_in_a_phase_this_app_does_not_know_is_left_out() {
    let bot = |phase: &str| json!({ "id": "b1", "kind": "company", "displayName": "토스", "lastActivityAt": "2026-12-03T00:00:00Z", "activity": { "phase": phase, "since": "2026-12-03T00:00:00Z" } });
    assert!(crate::contract::read::bot(&bot("dreaming")).is_none());
    assert!(crate::contract::read::bot(&bot("queued")).is_some());
}
