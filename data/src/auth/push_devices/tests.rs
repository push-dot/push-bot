use std::cell::Cell;
use std::rc::Rc;

use exact_runner::{Outcome, Request};
use serde_json::{json, Value};

use super::*;
use crate::auth::world::{signed_in, World};
use crate::testing::reply;

fn apple(token: &str) -> Value {
    json!({ "apple": { "deviceToken": token, "appId": "app.push.bot", "installationId": "i1" }, "android": null })
}

fn answer(status: u16) -> impl Fn(&Request) -> Outcome {
    move |r| {
        if r.method == "DELETE" {
            reply(204, Value::Null)
        } else {
            reply(status, json!({ "data": {} }))
        }
    }
}

fn world(saved: Option<&str>, route: impl FnMut(&Request) -> Option<Outcome> + 'static) -> World {
    let mut secrets = signed_in();
    if let Some(token) = saved {
        secrets.push(("push-token", token.into()));
    }
    World::new(&secrets, route)
}

fn answering(status: u16) -> impl FnMut(&Request) -> Option<Outcome> {
    let answer = answer(status);
    move |r| Some(answer(r))
}

fn gate() -> (Rc<Cell<bool>>, Rc<Cell<bool>>) {
    let open = Rc::new(Cell::new(false));
    (open.clone(), open)
}

fn register(world: &mut World, subscription: Value) -> u64 {
    let flow = Register::new(&mut world.auth, subscription);
    world.spawn(flow)
}

fn registered(world: &mut World, id: u64) -> Result<String, String> {
    match world.done.remove(&id) {
        Some(Reply::Registered(result)) => result.map_err(|f| f.code),
        other => panic!("expected a registration, got {other:?}"),
    }
}

fn released(world: &mut World, id: u64) -> Option<String> {
    match world.done.remove(&id) {
        Some(Reply::Released(token)) => token,
        other => panic!("expected a release, got {other:?}"),
    }
}

fn release(world: &mut World) -> Option<String> {
    let id = world.spawn(Release::default());
    world.settle();
    released(world, id)
}

const AA: &str = "ExponentPushToken[aa]";
const OLD: &str = "ExponentPushToken[old]";

#[test]
fn registers_the_expo_token_of_the_apns_subscription_as_a_push_bot_ios_device_and_keeps_it() {
    let mut w = world(None, answering(201));
    let id = register(&mut w, apple("aa"));
    w.settle();
    assert_eq!(registered(&mut w, id), Ok(AA.into()));
    assert_eq!(w.paths(), ["POST /me/devices"]);
    assert_eq!(w.calls[0].body, json!({ "token": AA, "platform": "ios", "app": "push-bot" }));
    assert_eq!(w.store.get("push-token"), Some(AA));
}

#[test]
fn no_subscription_registers_nothing() {
    let mut w = world(None, answering(201));
    for subscription in [Value::Null, json!({ "apple": null, "android": null })] {
        let id = register(&mut w, subscription);
        w.settle();
        assert_eq!(registered(&mut w, id), Ok(String::new()));
    }
    assert!(w.calls.is_empty());
}

#[test]
fn a_rotated_token_removes_the_old_row_before_registering_the_new_one_and_the_same_token_does_not_remove_itself() {
    let mut w = world(Some(OLD), answering(201));
    register(&mut w, apple("new"));
    w.settle();
    assert_eq!(w.paths(), ["DELETE /me/devices/ExponentPushToken%5Bold%5D", "POST /me/devices"]);
    assert_eq!(w.store.get("push-token"), Some("ExponentPushToken[new]"));
    let mut same = world(Some(AA), answering(201));
    register(&mut same, apple("aa"));
    same.settle();
    assert_eq!(same.paths(), ["POST /me/devices"]);
}

#[test]
fn a_refused_registration_keeps_no_token_so_logout_sends_none() {
    let mut w = world(None, answering(422));
    let id = register(&mut w, apple("aa"));
    w.settle();
    assert!(registered(&mut w, id).is_err());
    assert_eq!(w.store.get("push-token"), None);
    assert_eq!(release(&mut w), None);
}

#[test]
fn release_removes_the_device_and_answers_its_token_once() {
    let mut w = world(Some("tok"), answering(201));
    assert_eq!(release(&mut w), Some("tok".into()));
    assert_eq!(release(&mut w), None);
    assert_eq!(w.paths(), ["DELETE /me/devices/tok"]);
}

#[test]
fn a_logout_during_a_registration_waits_for_it_then_removes_the_row_it_posted_and_names_its_token() {
    let (open, gate) = gate();
    let answer = answer(201);
    let mut w = world(None, move |r| (r.method != "POST" || gate.get()).then(|| answer(r)));
    let reg = register(&mut w, apple("aa"));
    let rel = w.spawn(Release::default());
    w.settle();
    open.set(true);
    w.settle();
    assert_eq!(registered(&mut w, reg), Ok(AA.into()));
    assert_eq!(released(&mut w, rel), Some(AA.into()));
    assert_eq!(w.paths(), ["POST /me/devices", "DELETE /me/devices/ExponentPushToken%5Baa%5D"]);
    assert_eq!(w.store.get("push-token"), None);
}

#[test]
fn two_registrations_at_once_run_in_turn_so_a_rotated_token_removes_the_row_the_first_one_posted() {
    let mut w = world(Some(OLD), answering(201));
    register(&mut w, apple("aa"));
    register(&mut w, apple("bb"));
    w.settle();
    assert_eq!(
        w.paths(),
        [
            "DELETE /me/devices/ExponentPushToken%5Bold%5D",
            "POST /me/devices",
            "DELETE /me/devices/ExponentPushToken%5Baa%5D",
            "POST /me/devices"
        ]
    );
    assert_eq!(w.store.get("push-token"), Some("ExponentPushToken[bb]"));
}

#[test]
fn a_failed_registration_does_not_hold_up_the_logout_after_it() {
    let mut w = world(Some("tok"), answering(422));
    let reg = register(&mut w, apple("aa"));
    let rel = w.spawn(Release::default());
    w.settle();
    assert!(registered(&mut w, reg).is_err());
    assert_eq!(released(&mut w, rel), Some("tok".into()));
}

#[test]
fn a_logout_does_not_wait_past_its_timeout_for_an_expo_exchange_that_hangs_and_that_registration_posts_nothing_after_it() {
    let (open, gate) = gate();
    let mut w = world(None, answering(201));
    w.expo = Box::new(move |_| gate.get().then(|| Ok(AA.to_string())));
    let reg = register(&mut w, apple("aa"));
    let rel = w.spawn(Release::default());
    w.advance(5_000.0);
    assert_eq!(released(&mut w, rel), None);
    open.set(true);
    w.settle();
    assert_eq!(registered(&mut w, reg), Ok(String::new()));
    assert!(w.calls.is_empty());
    assert_eq!(w.store.get("push-token"), None);
}

#[test]
fn an_account_delete_during_the_expo_exchange_posts_no_row_and_keeps_no_token() {
    let (open, gate) = gate();
    let mut w = world(None, answering(201));
    w.expo = Box::new(move |_| gate.get().then(|| Ok(AA.to_string())));
    let reg = register(&mut w, apple("aa"));
    w.settle();
    w.auth.push.forget(&mut w.store);
    open.set(true);
    w.settle();
    assert_eq!(registered(&mut w, reg), Ok(String::new()));
    assert!(w.calls.is_empty());
    assert_eq!(w.store.get("push-token"), None);
}

#[test]
fn an_account_delete_while_the_device_post_is_out_keeps_no_token_for_the_next_account() {
    let (open, gate) = gate();
    let answer = answer(201);
    let mut w = world(None, move |r| (r.method != "POST" || gate.get()).then(|| answer(r)));
    let reg = register(&mut w, apple("aa"));
    w.settle();
    w.auth.push.forget(&mut w.store);
    open.set(true);
    w.settle();
    assert_eq!(registered(&mut w, reg), Ok(String::new()));
    assert_eq!(w.store.get("push-token"), None);
}

#[test]
fn a_logout_that_stops_waiting_on_a_device_post_deletes_that_token_and_names_it_to_auth_logout() {
    let (open, gate) = gate();
    let answer = answer(201);
    let mut w = world(None, move |r| (r.method != "POST" || gate.get()).then(|| answer(r)));
    let reg = register(&mut w, apple("aa"));
    w.settle();
    let rel = w.spawn(Release::default());
    w.advance(5_000.0);
    assert_eq!(released(&mut w, rel), Some(AA.into()));
    assert_eq!(w.paths(), ["POST /me/devices", "DELETE /me/devices/ExponentPushToken%5Baa%5D"]);
    open.set(true);
    w.settle();
    assert_eq!(registered(&mut w, reg), Ok(String::new()));
    assert_eq!(w.store.get("push-token"), None);
    assert_eq!(release(&mut w), None);
}

#[test]
fn a_logout_that_stops_waiting_on_the_old_row_delete_of_a_rotation_posts_no_new_row_after_it() {
    let (open, gate) = gate();
    let mut w = world(Some(OLD), answering(201));
    w.hold = Box::new(move |call| call == 0 && !gate.get());
    let reg = register(&mut w, apple("new"));
    w.settle();
    let rel = w.spawn(Release::default());
    w.advance(5_000.0);
    assert_eq!(released(&mut w, rel), Some(OLD.into()));
    open.set(true);
    w.settle();
    assert_eq!(registered(&mut w, reg), Ok(String::new()));
    assert_eq!(
        w.paths(),
        ["DELETE /me/devices/ExponentPushToken%5Bold%5D", "DELETE /me/devices/ExponentPushToken%5Bold%5D"]
    );
    assert_eq!(w.store.get("push-token"), None);
}

#[test]
fn a_device_path_encodes_its_token_as_encode_uri_component_does() {
    assert_eq!(encode_component("ExponentPushToken[a b/c]"), "ExponentPushToken%5Ba%20b%2Fc%5D");
    assert_eq!(encode_component("a-_.!~*'()"), "a-_.!~*'()");
}
