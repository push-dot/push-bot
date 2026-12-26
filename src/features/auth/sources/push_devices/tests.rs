use std::cell::Cell;
use std::rc::Rc;

use exact_runner::{Outcome, Request};
use serde_json::{json, Value};

use super::*;
use crate::app::world::{signed_in, Lane, World};
use crate::shared::testing::reply;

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
    let flow = Register::new(&mut world.app.auth, subscription);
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
fn an_empty_device_token_registers_nothing_without_a_request_or_failure() {
    let mut w = world(None, answering(201));
    let android = json!({ "apple": null, "android": { "token": "", "appId": "app.push.bot", "installationId": "i1" } });
    for subscription in [apple(""), android] {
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
    assert_eq!(w.paths(), ["POST /me/devices/unregister", "POST /me/devices"]);
    assert_eq!(w.calls[0].body, json!({ "token": OLD }));
    assert!(w.paths().iter().all(|path| !path.contains("ExponentPushToken")), "{:?}", w.paths());
    assert_eq!(w.store.get("push-token"), Some("ExponentPushToken[new]"));
    let mut same = world(Some(AA), answering(201));
    register(&mut same, apple("aa"));
    same.settle();
    assert_eq!(same.paths(), ["POST /me/devices"]);
}

#[test]
fn a_failed_registration_names_the_server_reason_in_the_failure_message() {
    let mut w = world(None, |_| {
        Some(reply(422, json!({ "error": { "code": "BAD_DEVICE", "message": "device token rejected" } })))
    });
    let id = register(&mut w, apple("aa"));
    w.settle();
    w.advance(2_000.0);
    w.advance(10_000.0);
    w.advance(30_000.0);
    let done = w.done.remove(&id).expect("the registration finished");
    let error = crate::features::auth::sources::shape(done).unwrap_err();
    match error {
        exact_runner::DataError::Failed(exact_runner::failure::FailureCode::Error, message, reason) => {
            assert_eq!(message, "HTTP 422: BAD_DEVICE: device token rejected");
            assert_eq!(reason, "post BAD_DEVICE");
        }
        other => panic!("expected a failed registration, got {other:?}"),
    }
    assert!(
        w.app
            .logs
            .iter()
            .any(|line| line.contains("post") && line.contains("HTTP 422") && line.contains("BAD_DEVICE")),
        "{:?}",
        w.app.logs
    );
}

#[test]
fn a_failed_registration_retries_three_times_then_waits_for_a_new_registration() {
    let mut w = world(None, answering(422));
    let id = register(&mut w, apple("aa"));
    w.settle();
    assert_eq!(w.paths(), ["POST /me/devices"]);
    w.advance(2_000.0);
    assert_eq!(w.paths(), ["POST /me/devices", "POST /me/devices"]);
    w.advance(10_000.0);
    assert_eq!(w.paths(), ["POST /me/devices", "POST /me/devices", "POST /me/devices"]);
    w.advance(30_000.0);
    assert_eq!(w.paths(), ["POST /me/devices", "POST /me/devices", "POST /me/devices", "POST /me/devices"]);
    assert!(registered(&mut w, id).is_err());
    w.advance(60_000.0);
    assert_eq!(w.paths().len(), 4);
    let next = register(&mut w, apple("aa"));
    w.settle();
    assert_eq!(w.paths().len(), 5);
    w.advance(2_000.0);
    w.advance(10_000.0);
    w.advance(30_000.0);
    assert!(registered(&mut w, next).is_err());
    assert_eq!(w.paths().len(), 8);
}

#[test]
fn a_registration_failure_body_with_tokens_does_not_leak_them_into_the_failure_message() {
    let apns = "ab".repeat(32);
    let body = json!({ "error": { "code": "ECHO", "message": format!("ExponentPushToken[secret] {apns}") } });
    let mut w = world(None, move |_| Some(reply(422, body.clone())));
    let id = register(&mut w, apple("aa"));
    w.settle();
    w.advance(2_000.0);
    w.advance(10_000.0);
    w.advance(30_000.0);
    let done = w.done.remove(&id).expect("the registration finished");
    let error = crate::features::auth::sources::shape(done).unwrap_err();
    let message = match error {
        exact_runner::DataError::Failed(_, message, _) => message,
        other => panic!("expected a failed registration, got {other:?}"),
    };
    assert!(message.starts_with("HTTP 422: ECHO: "), "{message}");
    assert!(!message.contains("ExponentPushToken"), "{message}");
    assert!(!message.contains(&apns), "{message}");
    assert!(message.contains("[redacted]"), "{message}");
    assert!(message.chars().count() <= 200, "{message}");
}

#[test]
fn a_refused_registration_keeps_no_token_so_logout_sends_none() {
    let mut w = world(None, answering(422));
    let id = register(&mut w, apple("aa"));
    w.settle();
    w.advance(2_000.0);
    w.advance(10_000.0);
    w.advance(30_000.0);
    assert!(registered(&mut w, id).is_err());
    assert_eq!(w.store.get("push-token"), None);
    assert_eq!(release(&mut w), None);
}

#[test]
fn release_removes_the_device_and_answers_its_token_once() {
    let mut w = world(Some("tok"), answering(201));
    assert_eq!(release(&mut w), Some("tok".into()));
    assert_eq!(release(&mut w), None);
    assert_eq!(w.paths(), ["POST /me/devices/unregister"]);
    assert_eq!(w.calls[0].body, json!({ "token": "tok" }));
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
    assert_eq!(w.paths(), ["POST /me/devices", "POST /me/devices/unregister"]);
    assert_eq!(w.calls[1].body, json!({ "token": AA }));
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
            "POST /me/devices/unregister",
            "POST /me/devices",
            "POST /me/devices/unregister",
            "POST /me/devices"
        ]
    );
    assert_eq!(w.calls[0].body, json!({ "token": OLD }));
    assert_eq!(w.calls[2].body, json!({ "token": AA }));
    assert_eq!(w.store.get("push-token"), Some("ExponentPushToken[bb]"));
}

#[test]
fn a_failed_registration_does_not_hold_up_the_logout_after_it() {
    let mut w = world(Some("tok"), answering(422));
    let reg = register(&mut w, apple("aa"));
    let rel = w.spawn(Release::default());
    w.settle();
    w.advance(5_000.0);
    assert_eq!(released(&mut w, rel), Some("tok".into()));
    w.advance(10_000.0);
    assert_eq!(registered(&mut w, reg), Ok(String::new()));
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
    w.app.auth.push.forget(&mut w.store);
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
    w.app.auth.push.forget(&mut w.store);
    open.set(true);
    w.settle();
    assert_eq!(registered(&mut w, reg), Ok(String::new()));
    assert_eq!(w.store.get("push-token"), None);
}

#[test]
fn a_logout_that_stops_waiting_on_a_device_post_deletes_that_token_and_names_it_to_auth_logout() {
    let (open, gate) = gate();
    let answer = answer(201);
    let mut w = world(None, move |r| {
        (r.method != "POST" || !r.url.ends_with("/me/devices") || gate.get()).then(|| answer(r))
    });
    let reg = register(&mut w, apple("aa"));
    w.settle();
    let rel = w.spawn(Release::default());
    w.advance(5_000.0);
    assert_eq!(released(&mut w, rel), Some(AA.into()));
    assert_eq!(w.paths(), ["POST /me/devices", "POST /me/devices/unregister"]);
    assert_eq!(w.calls[1].body, json!({ "token": AA }));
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
    assert_eq!(w.paths(), ["POST /me/devices/unregister", "POST /me/devices/unregister"]);
    assert_eq!(w.calls[0].body, json!({ "token": OLD }));
    assert_eq!(w.calls[1].body, json!({ "token": OLD }));
    assert_eq!(w.store.get("push-token"), None);
}

#[test]
fn an_oauth_query_component_is_encoded_as_encode_uri_component_does() {
    assert_eq!(encode_component("ExponentPushToken[a b/c]"), "ExponentPushToken%5Ba%20b%2Fc%5D");
    assert_eq!(encode_component("a-_.!~*'()"), "a-_.!~*'()");
}

fn three_registrations_then_a_release(lane: Lane, release: bool) -> (World, Vec<u64>, u64) {
    let mut w = world(None, answering(201));
    w.lane = lane;
    let regs = ["aa", "bb", "cc"].map(|t| register(&mut w, apple(t))).to_vec();
    let rel = if release { w.spawn(Release::default()) } else { u64::MAX };
    w.settle();
    w.advance(60_000.0);
    (w, regs, rel)
}

#[test]
fn on_the_ordered_lane_waits_are_parked_beside_it_so_queued_registrations_and_a_release_all_finish() {
    let (mut w, regs, rel) = three_registrations_then_a_release(Lane::Ordered, true);
    for (reg, token) in regs.into_iter().zip(["aa", "bb", "cc"]) {
        assert_eq!(registered(&mut w, reg), Ok(format!("ExponentPushToken[{token}]")));
    }
    assert_eq!(released(&mut w, rel), Some("ExponentPushToken[cc]".into()));
    assert_eq!(w.app.auth.push.queued(), 0);
}

#[test]
fn a_wait_that_took_its_place_in_the_ordered_lane_would_deadlock_the_registrations_behind_it() {
    let (w, regs, _) = three_registrations_then_a_release(Lane::HoldsInLane, false);
    assert_eq!(regs.iter().map(|r| w.done.contains_key(r)).collect::<Vec<_>>(), [false, false, false]);
    assert!(w.calls.is_empty());
    let (w, regs, _) = three_registrations_then_a_release(Lane::Ordered, false);
    assert!(regs.iter().all(|r| w.done.contains_key(r)));
}

#[test]
fn an_abandoned_registration_leaves_the_queue_so_the_next_one_runs() {
    let mut w = world(None, answering(201));
    w.expo = Box::new(|s| (s["apple"]["deviceToken"] == "bb").then(|| Ok("ExponentPushToken[bb]".to_string())));
    let first = register(&mut w, apple("aa"));
    w.settle();
    w.abandon(first);
    let next = register(&mut w, apple("bb"));
    w.settle();
    assert_eq!(registered(&mut w, next), Ok("ExponentPushToken[bb]".into()));
    assert_eq!(w.app.auth.push.queued(), 0);
}

#[test]
fn a_sign_out_drops_the_registrations_queued_under_the_sign_in_it_ends() {
    let mut w = world(None, answering(201));
    w.expo = Box::new(|s| (s["apple"]["deviceToken"] == "bb").then(|| Ok("ExponentPushToken[bb]".to_string())));
    register(&mut w, apple("aa"));
    register(&mut w, apple("aa"));
    let rel = w.spawn(Release::default());
    w.advance(5_000.0);
    assert_eq!(released(&mut w, rel), None);
    assert_eq!(w.app.auth.push.queued(), 0);
    let next = register(&mut w, apple("bb"));
    w.settle();
    assert_eq!(registered(&mut w, next), Ok("ExponentPushToken[bb]".into()));
}

#[test]
fn an_empty_saved_token_is_no_device_to_remove() {
    let mut w = world(Some(""), answering(201));
    assert_eq!(release(&mut w), None);
    register(&mut w, apple("aa"));
    w.settle();
    assert_eq!(w.paths(), ["POST /me/devices"]);
}

#[test]
fn an_exchange_failure_retries_three_times_and_logs_the_stage_and_status() {
    let mut w = world(None, answering(201));
    w.expo = Box::new(|_| Some(Err("down".into())));
    let id = register(&mut w, apple("aa"));
    w.settle();
    assert!(w.paths().is_empty());
    assert!(
        w.app.logs.iter().any(|line| line.contains("exchange") && line.contains("HTTP 500")),
        "{:?}",
        w.app.logs
    );
    w.advance(2_000.0);
    w.advance(10_000.0);
    w.advance(30_000.0);
    assert!(registered(&mut w, id).is_err());
    assert_eq!(w.app.logs.iter().filter(|line| line.contains("exchange")).count(), 4);
    assert!(w.paths().is_empty());
}

#[test]
fn a_turn_wait_times_out_after_thirty_seconds_and_retries() {
    let (open, gate) = gate();
    let answer = answer(201);
    let mut w = world(None, move |r| (r.method != "POST" || gate.get()).then(|| answer(r)));
    let first = register(&mut w, apple("aa"));
    w.settle();
    let second = register(&mut w, apple("bb"));
    w.settle();
    w.advance(30_000.0);
    assert!(
        w.app.logs.iter().any(|line| line.contains("turn") && line.contains("TURN_TIMEOUT")),
        "{:?}",
        w.app.logs
    );
    w.advance(2_000.0);
    w.advance(30_000.0);
    w.advance(10_000.0);
    w.advance(30_000.0);
    w.advance(30_000.0);
    w.advance(30_000.0);
    assert!(registered(&mut w, second).is_err());
    assert!(w.done.get(&first).is_none());
    open.set(true);
    w.settle();
    assert!(registered(&mut w, first).is_ok());
}

#[test]
fn a_new_token_announced_while_the_old_one_is_being_posted_after_a_sign_in_is_the_one_the_server_keeps() {
    let (open, shut) = gate();
    let mut w = world(None, move |r| {
        let held = r.method == "POST" && !shut.get() && r.url.ends_with("/me/devices");
        (!held).then(|| answer(201)(r))
    });
    register(&mut w, apple("old"));
    w.settle();
    register(&mut w, apple("new"));
    w.settle();
    assert_eq!(w.paths(), ["POST /me/devices"]);
    open.set(true);
    w.settle();
    assert_eq!(w.paths(), ["POST /me/devices", "POST /me/devices/unregister", "POST /me/devices"]);
    assert_eq!(w.calls[1].body, json!({ "token": OLD }));
    assert_eq!(w.store.get("push-token"), Some("ExponentPushToken[new]"));
}
