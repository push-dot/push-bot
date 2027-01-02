use std::cell::RefCell;
use std::rc::Rc;

use exact_runner::{FailureKind, Outcome, Request, Store, Value};
use serde_json::json;

use super::flow::{Flow, Got, Need, Next, Reply};
use super::world::{signed_in, World, BASE};
use crate::app::App;
use crate::features::chat::stream_request;
use crate::shared::infra::http::{Exchange, Method, Options};
use crate::shared::infra::route::{Route, Way, DOWN_MS, PROVED_MS};
use crate::shared::testing::{header, offline, reply};

const SHORT: &str = "https://short.example/api/v1";

struct Calls(Vec<(Method, &'static str)>);

impl Flow for Calls {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        let text = |result: Result<exact_runner::Response, crate::shared::api::errors::ApiFailure>| {
            result.map_or_else(|f| f.status.to_string(), |r| r.status.to_string())
        };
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

struct Follow;

impl Flow for Follow {
    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        match got {
            Got::Start => Next::Need(Need::Stream(stream_request(app, "bots/b1/stream", vec![], None, Some("a"), now))),
            _ => Next::Done(Reply::Answer(Ok(Value::str("ended")))),
        }
    }
}

type Sent = Rc<RefCell<Vec<Request>>>;

fn world(short: impl Fn(&Request) -> Outcome + 'static) -> (World, Sent) {
    let sent = Sent::default();
    let seen = sent.clone();
    let mut world = World::new(&signed_in(), move |request| {
        seen.borrow_mut().push(request.clone());
        Some(if request.url.starts_with(SHORT) {
            short(request)
        } else if request.url.ends_with("/auth/refresh") {
            reply(200, json!({ "data": { "accessToken": "a2", "refreshToken": "r2", "expiresIn": 900 } }))
        } else {
            reply(200, json!({ "data": {} }))
        })
    });
    world.app.route = Route::new("https://short.example");
    (world, sent)
}

fn fine(_: &Request) -> Outcome {
    reply(200, json!({ "data": {} }))
}

fn ask(w: &mut World, sent: &Sent, method: Method, path: &'static str) -> (String, Vec<String>) {
    sent.borrow_mut().clear();
    let heard = match w.run(Calls(vec![(method, path)])) {
        Reply::Answer(Ok(value)) => value.as_str().unwrap_or_default().to_string(),
        other => panic!("{other:?}"),
    };
    let went = sent.borrow().iter().map(|r| r.url.replace(SHORT, "short").replace(BASE, "present")).collect();
    (heard, went)
}

fn profile(w: &mut World, sent: &Sent) -> (String, Vec<String>) {
    ask(w, sent, Method::Get, "me/profile")
}

#[test]
fn without_a_second_address_everything_goes_the_present_way() {
    let (mut w, sent) = world(fine);
    w.app.route = Route::new("");
    for (method, path) in [(Method::Get, "me/profile"), (Method::Patch, "me/settings"), (Method::Get, "me/profile")] {
        assert_eq!(ask(&mut w, &sent, method, path).1, [format!("present/{path}")]);
    }
}

#[test]
fn a_quick_read_goes_short_at_once_and_a_write_only_after_a_good_answer() {
    let (mut w, sent) = world(fine);
    assert_eq!(ask(&mut w, &sent, Method::Patch, "me/settings").1, ["present/me/settings"]);
    assert_eq!(profile(&mut w, &sent).1, ["short/me/profile"]);
    assert_eq!(sent.borrow()[0].timeout_ms, Some(2_000));
    assert_eq!(ask(&mut w, &sent, Method::Patch, "me/settings").1, ["short/me/settings"]);
    assert_eq!(sent.borrow()[0].timeout_ms, None);
    w.now += PROVED_MS;
    assert_eq!(ask(&mut w, &sent, Method::Patch, "me/settings").1, ["present/me/settings"]);
}

#[test]
fn a_slow_read_waits_for_a_good_answer_and_keeps_its_limit() {
    let mut route = Route::new("https://short.example");
    assert_eq!(route.way(Method::Get, "documents/d1", true, 0.0), Way::Present);
    route.good(0.0);
    assert_eq!(route.way(Method::Get, "documents/d1", true, 1.0), Way::Short);
}

#[test]
fn a_download_to_a_file_gets_no_two_second_limit() {
    let options = Options {
        body_to: Some("app:/cache/share/usage.csv".into()),
        ..Options::default()
    };
    let exchange = Exchange::new(Method::Get, "ai/usage/summary", options, || "k".into());
    assert!(exchange.slow());
}

#[test]
fn the_four_uploads_always_go_the_present_way() {
    let mut route = Route::new("https://short.example");
    route.good(0.0);
    for path in ["sources", "uploads/images", "code/attachments", "conversations/c1/attachments"] {
        assert_eq!(route.way(Method::Post, path, false, 1.0), Way::Present, "{path}");
        assert_eq!(route.way(Method::Get, path, false, 1.0), Way::Short, "{path}");
        assert_eq!(route.way(Method::Delete, path, false, 1.0), Way::Short, "{path}");
    }
}

#[test]
fn a_failing_short_way_is_left_for_five_minutes_and_nobody_notices() {
    let failures: [fn() -> Outcome; 6] = [
        || offline("down"),
        || Outcome::Failed {
            kind: FailureKind::Timeout,
            message: "slow".into(),
        },
        || reply(502, json!(null)),
        || reply(503, json!({ "error": { "code": "X", "message": "x" } })),
        || reply(504, json!(null)),
        || {
            Outcome::Response(exact_runner::Response {
                status: 429,
                headers: vec![],
                body: b"rate limited".to_vec(),
            })
        },
    ];
    for failure in failures {
        let (mut w, sent) = world(move |_| failure());
        assert_eq!(
            profile(&mut w, &sent),
            ("200".into(), vec!["short/me/profile".into(), "present/me/profile".into()])
        );
        assert_eq!(sent.borrow()[1].timeout_ms, Some(20_000));
        w.now += DOWN_MS - 1.0;
        assert_eq!(profile(&mut w, &sent).1, ["present/me/profile"]);
        w.now += 1.0;
        assert_eq!(profile(&mut w, &sent).1[0], "short/me/profile");
    }
}

#[test]
fn a_429_of_the_server_stays_a_429() {
    let (mut w, sent) = world(|_| reply(429, json!({ "error": { "code": "RATE_LIMITED", "message": "x" } })));
    assert_eq!(profile(&mut w, &sent), ("429".into(), vec!["short/me/profile".into()]));
}

#[test]
fn a_post_is_repeated_with_its_key_and_a_patch_only_when_nothing_came_back() {
    let broken = |outcome: fn() -> Outcome| move |r: &Request| if r.method == "GET" { fine(r) } else { outcome() };

    let (mut w, sent) = world(broken(|| reply(502, json!(null))));
    profile(&mut w, &sent);
    let (heard, went) = ask(&mut w, &sent, Method::Post, "bots");
    assert_eq!((heard.as_str(), went.len()), ("200", 2));
    let keys: Vec<_> = sent.borrow().iter().map(|r| header(r, "Idempotency-Key").map(str::to_string)).collect();
    assert!(keys[0].is_some() && keys[0] == keys[1], "{keys:?}");
    assert_eq!(sent.borrow()[0].headers, sent.borrow()[1].headers);

    let (mut w, sent) = world(broken(|| reply(502, json!(null))));
    profile(&mut w, &sent);
    assert_eq!(
        ask(&mut w, &sent, Method::Patch, "me/settings"),
        ("502".into(), vec!["short/me/settings".into()])
    );
    assert_eq!(ask(&mut w, &sent, Method::Patch, "me/settings").1, ["present/me/settings"]);

    let (mut w, sent) = world(broken(|| offline("down")));
    profile(&mut w, &sent);
    assert_eq!(
        ask(&mut w, &sent, Method::Patch, "me/settings"),
        ("200".into(), vec!["short/me/settings".into(), "present/me/settings".into()])
    );
}

#[test]
fn a_batch_with_one_failing_call_answers_all_four() {
    let (mut w, sent) = world(|r| if r.url.ends_with("/billing") { offline("down") } else { fine(r) });
    let calls = ["me/profile", "billing", "me/settings", "bots"].map(|path| (Method::Get, path));
    let heard = w.run(Calls(calls.to_vec()));
    assert!(matches!(heard, Reply::Answer(Ok(v)) if v.as_str() == Some("200 200 200 200")));
    let urls: Vec<_> = sent.borrow().iter().map(|r| r.url.clone()).collect();
    assert_eq!(urls.len(), 5, "{urls:?}");
    assert!(urls.contains(&format!("{BASE}/billing")), "{urls:?}");
}

#[test]
fn a_joined_read_hears_only_the_final_answer() {
    let (mut w, sent) = world(|_| offline("down"));
    let (a, b) = (
        w.spawn(Calls(vec![(Method::Get, "me/profile")])),
        w.spawn(Calls(vec![(Method::Get, "me/profile")])),
    );
    w.settle();
    for id in [a, b] {
        assert!(matches!(&w.done[&id], Reply::Answer(Ok(v)) if v.as_str() == Some("200")));
    }
    assert_eq!(sent.borrow().len(), 2);
}

#[test]
fn a_stream_that_fails_is_taken_up_at_the_present_address() {
    let (mut w, sent) = world(fine);
    profile(&mut w, &sent);
    let first = w.spawn(Follow);
    w.deliver(first, offline("down"));
    w.settle();
    assert_eq!(w.calls.last().map(|c| c.path.clone()), Some(format!("{SHORT}/bots/b1/stream")));
    let before = w.calls.len();
    w.spawn(Follow);
    assert_eq!(w.calls.len(), before + 1);
    assert_eq!(w.calls[before].path, "/bots/b1/stream");
}

#[test]
fn the_token_is_renewed_at_the_present_address() {
    let (mut w, sent) = world(|r| {
        if header(r, "Authorization") == Some("Bearer a") {
            reply(401, json!({ "error": { "code": "UNAUTHORIZED", "message": "x" } }))
        } else {
            fine(r)
        }
    });
    assert_eq!(
        profile(&mut w, &sent),
        (
            "200".into(),
            vec!["short/me/profile".into(), "present/auth/refresh".into(), "short/me/profile".into()]
        )
    );
}
