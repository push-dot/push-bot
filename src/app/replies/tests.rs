use exact_runner::{Outcome, Request, Store, Value};
use serde_json::json;

use super::{key, Ask};
use crate::app::flow::{Flow, Got, Need, Next, Reply};
use crate::app::world::{signed_in, World, BASE};
use crate::app::App;
use crate::shared::infra::http::{Method, Options};
use crate::shared::testing::{header, reply};

struct Reads(&'static [(Method, &'static str)]);

fn text(result: Result<exact_runner::Response, crate::shared::api::errors::ApiFailure>) -> String {
    result.map_or_else(|f| f.status.to_string(), |r| String::from_utf8(r.body).unwrap_or_default())
}

impl Flow for Reads {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        let heard = match got {
            Got::Start => {
                let mut calls: Vec<_> = self.0.iter().map(|(m, p)| (*m, p.to_string(), Options::default())).collect();
                return Next::Need(if calls.len() == 1 {
                    let (method, path, options) = calls.remove(0);
                    Need::Api(method, path, options)
                } else {
                    Need::All(calls)
                });
            }
            Got::Api(result) => vec![text(result)],
            Got::All(results) => results.into_iter().map(text).collect(),
            other => panic!("{other:?}"),
        };
        Next::Done(Reply::Answer(Ok(Value::str(&heard.join(" ")))))
    }
}

const PROFILE: Reads = Reads(&[(Method::Get, "me/profile")]);
const LEGAL: Reads = Reads(&[(Method::Get, "legal")]);
const BOTH: &[(Method, &str)] = &[(Method::Get, "me/profile"), (Method::Get, "billing")];

fn path(request: &Request) -> String {
    request.url.replace(BASE, "")
}

/// Answers every path with its own name, and holds the first `held` requests until they are let go.
fn world(held: usize) -> (World, std::rc::Rc<std::cell::Cell<usize>>) {
    let mut world = World::new(&signed_in(), |r| Some(reply(200, json!(path(r)))));
    let gate = std::rc::Rc::new(std::cell::Cell::new(held));
    let seen = gate.clone();
    world.hold = Box::new(move |call| call < seen.get());
    (world, gate)
}

fn heard(world: &World, id: u64) -> &str {
    match world.done.get(&id) {
        Some(Reply::Answer(Ok(value))) => value.as_str().unwrap_or_default(),
        other => panic!("no answer: {other:?}"),
    }
}

#[test]
fn only_a_plain_get_has_a_key() {
    assert_eq!(key("ko", Method::Get, "/me/profile", &Options::default()).as_deref(), Some("ko /me/profile"));
    assert_eq!(key("ko", Method::Post, "me/profile", &Options::default()), None);
    let download = Options {
        body_to: Some("app:/tmp/a".into()),
        ..Options::default()
    };
    assert_eq!(key("ko", Method::Get, "me/profile", &download), None);
}

#[test]
fn two_tasks_that_ask_at_once_send_one_request_and_both_answer() {
    let (mut w, gate) = world(1);
    let (a, b) = (w.spawn(PROFILE), w.spawn(PROFILE));
    w.settle();
    gate.set(0);
    w.settle();
    assert_eq!(w.paths(), ["GET /me/profile"]);
    assert_eq!((heard(&w, a), heard(&w, b)), ("\"/me/profile\"", "\"/me/profile\""));
}

#[test]
fn a_cancelled_leader_leaves_the_waiter_to_ask_itself() {
    let (mut w, gate) = world(1);
    let (a, b) = (w.spawn(PROFILE), w.spawn(PROFILE));
    w.settle();
    w.abandon(a);
    gate.set(0);
    w.settle();
    assert_eq!(w.paths(), ["GET /me/profile", "GET /me/profile"]);
    assert_eq!(heard(&w, b), "\"/me/profile\"");
}

#[test]
fn a_batch_that_lost_its_leader_sends_its_reads_again_in_one_round() {
    let (mut w, gate) = world(4);
    let (a, b) = (w.spawn(Reads(BOTH)), w.spawn(Reads(BOTH)));
    w.settle();
    assert_eq!(w.paths().len(), 2);
    w.abandon(a);
    w.settle();
    assert_eq!(w.paths().len(), 4, "both are out before either is answered");
    gate.set(0);
    w.settle();
    assert_eq!(heard(&w, b), "\"/me/profile\" \"/billing\"");
}

#[test]
fn a_write_between_two_reads_makes_the_second_go_out() {
    let (mut w, gate) = world(2);
    let a = w.spawn(PROFILE);
    let write = w.spawn(Reads(&[(Method::Post, "bots")]));
    let b = w.spawn(PROFILE);
    w.settle();
    assert_eq!(w.paths(), ["GET /me/profile", "POST /bots", "GET /me/profile"]);
    gate.set(0);
    w.settle();
    assert!([a, write, b].iter().all(|id| w.done.contains_key(id)));
}

#[test]
fn only_the_legal_answer_is_used_again_and_only_for_a_moment() {
    let (mut w, _) = world(0);
    w.run(PROFILE);
    w.run(PROFILE);
    w.run(LEGAL);
    w.now += 1000.0;
    w.run(LEGAL);
    assert_eq!(w.calls.len(), 3);
    w.now += 600.0;
    w.run(LEGAL);
    assert_eq!(w.calls.len(), 4);
}

#[test]
fn a_failure_reaches_the_waiter_and_not_a_later_reader() {
    let mut w = World::new(&signed_in(), |_| Some(reply(500, json!({}))));
    let gate = std::rc::Rc::new(std::cell::Cell::new(true));
    let held = gate.clone();
    w.hold = Box::new(move |_| held.get());
    let (a, b) = (w.spawn(PROFILE), w.spawn(PROFILE));
    w.settle();
    gate.set(false);
    w.settle();
    assert_eq!((heard(&w, a), heard(&w, b), w.calls.len()), ("500", "500", 1));
    w.run(PROFILE);
    assert_eq!(w.calls.len(), 2);
}

#[test]
fn a_waiter_gets_the_answer_the_leader_renewed_its_token_for() {
    let mut w = World::new(&signed_in(), |r| {
        Some(match path(r).as_str() {
            "/auth/refresh" => reply(200, json!({ "data": { "accessToken": "a2", "refreshToken": "r2", "expiresIn": 900 } })),
            _ if header(r, "Authorization") == Some("Bearer a") => reply(401, json!({ "error": { "code": "UNAUTHORIZED" } })),
            other => reply(200, json!(other)),
        })
    });
    let (a, b) = (w.spawn(PROFILE), w.spawn(PROFILE));
    w.settle();
    assert_eq!(w.paths(), ["GET /me/profile", "POST /auth/refresh", "GET /me/profile"]);
    assert_eq!((heard(&w, a), heard(&w, b)), ("\"/me/profile\"", "\"/me/profile\""));
}

#[test]
fn another_sign_in_never_gets_the_first_ones_answer() {
    let (mut w, gate) = world(2);
    w.spawn(PROFILE);
    w.settle();
    let session = crate::shared::infra::secret::Sessions::load(&w.store).expect("signed in");
    w.app.auth.sessions.clear(&mut w.store).unwrap();
    w.app.auth.sessions.save(&mut w.store, &session).unwrap();
    w.spawn(PROFILE);
    w.settle();
    assert_eq!(w.paths(), ["GET /me/profile", "GET /me/profile"]);
    gate.set(0);
    w.settle();
}

#[test]
fn a_batch_with_a_known_a_joined_and_its_own_call_answers_in_order() {
    let (mut w, gate) = world(0);
    w.run(LEGAL);
    gate.set(2);
    w.spawn(PROFILE);
    let batch = w.spawn(Reads(&[(Method::Get, "legal"), (Method::Get, "me/profile"), (Method::Get, "billing")]));
    gate.set(0);
    w.settle();
    assert_eq!(w.paths(), ["GET /legal", "GET /me/profile", "GET /billing"]);
    assert_eq!(heard(&w, batch), "\"/legal\" \"/me/profile\" \"/billing\"");
}

#[test]
fn two_equal_calls_of_one_batch_send_once_and_both_answer() {
    let (mut w, _) = world(0);
    let batch = w.spawn(Reads(&[(Method::Get, "billing"), (Method::Get, "billing")]));
    w.settle();
    assert_eq!(w.paths(), ["GET /billing"]);
    assert_eq!(heard(&w, batch), "\"/billing\" \"/billing\"");
}

#[test]
fn a_retired_read_is_not_joined_but_still_answers_those_who_had() {
    let mut replies = super::Replies::default();
    let Ask::Lead(first) = replies.ask("ko /billing", 0.0, true) else {
        panic!("leads")
    };
    assert_eq!(replies.ask("ko /billing", 0.0, true), Ask::Join(first));
    replies.retire(first);
    assert!(matches!(replies.ask("ko /billing", 0.0, true), Ask::Lead(_)));
    replies.landed(first, 0.0, Err(crate::shared::api::errors::network_failure("")));
    assert!(matches!(replies.settled(first), Some(Some(Err(_)))));
}

#[test]
fn a_free_read_leaves_the_ordered_line_only_while_no_write_is_out() {
    let (mut w, gate) = world(9);
    let seen = std::rc::Rc::new(std::cell::RefCell::new(vec![]));
    let log = seen.clone();
    w.route = Box::new(move |r| {
        log.borrow_mut().push((path(r), r.http != exact_runner::HttpScheduling::Ordered));
        Some(Outcome::Response(exact_runner::Response {
            status: 200,
            headers: vec![],
            body: vec![],
        }))
    });
    w.spawn(PROFILE);
    w.spawn(Reads(&[(Method::Post, "bots")]));
    w.spawn(Reads(&[(Method::Get, "billing")]));
    gate.set(0);
    w.settle();
    assert_eq!(
        *seen.borrow(),
        [("/me/profile".into(), true), ("/bots".into(), false), ("/billing".into(), false)]
    );
}
