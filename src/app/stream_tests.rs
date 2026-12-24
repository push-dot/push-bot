use exact_runner::{Answer, DataError, FailureKind, InFlight, Message, Outcome, Request, Store, Target, Value};
use serde_json::json;

use super::flow::{Flow, Got, Need, Next, Reply};
use super::runtime::{Runtime, Start};
use super::world::{signed_in, World, BASE, NOW};
use crate::app::App;
use crate::shared::infra::http::{Method, Options};
use crate::shared::testing::reply;

struct Echo {
    renew: bool,
    asked: bool,
}

fn echo(renew: bool) -> Echo {
    Echo { renew, asked: false }
}

fn text(v: &str) -> Reply {
    Reply::Answer(Ok(Value::str(v)))
}

impl Flow for Echo {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match got {
            Got::Start => Next::Need(Need::Token(self.renew)),
            Got::Access(token) if !self.asked => {
                self.asked = true;
                let mut request = Request::get(&format!("{BASE}/bots/b1/stream"));
                request.headers.push(("Authorization".into(), format!("Bearer {}", token.unwrap_or_default())));
                Next::Need(Need::Stream(request))
            }
            Got::Message(m) => Next::Emit(text(&m.data)),
            Got::Ended(Outcome::Response(r)) => Next::Done(text(&format!("ended {}", r.status))),
            Got::Ended(_) => Next::Done(text("ended")),
            other => Next::Done(text(&format!("{other:?}"))),
        }
    }
}

fn message(data: &str) -> Outcome {
    Outcome::Message(Message {
        event: "message".into(),
        data: data.into(),
        ..Message::default()
    })
}

fn value(reply: &Reply) -> String {
    match reply {
        Reply::Answer(Ok(v)) => v.as_str().unwrap_or_default().to_string(),
        other => format!("{other:?}"),
    }
}

fn refreshed() -> exact_runner::Outcome {
    reply(200, json!({ "data": { "accessToken": "a2", "refreshToken": "r2", "expiresIn": 900 } }))
}

#[test]
fn each_message_answers_the_resource_and_the_streams_end_finishes_the_call() {
    let mut w = World::new(&signed_in(), |_| None);
    let id = w.spawn(echo(false));
    w.settle();
    assert!(w.streaming(id));
    assert_eq!(header_of_last(&w, "Authorization"), Some("Bearer a".into()));
    w.deliver(id, message("one"));
    w.deliver(id, message("two"));
    w.settle();
    assert_eq!(w.emitted[&id].iter().map(value).collect::<Vec<_>>(), ["one", "two"]);
    assert!(w.streaming(id) && !w.done.contains_key(&id));
    w.deliver(id, reply(401, json!({ "error": { "code": "UNAUTHORIZED", "message": "x" } })));
    w.settle();
    assert_eq!(value(&w.done[&id]), "ended 401");
    assert!(!w.streaming(id));
}

fn header_of_last(w: &World, name: &str) -> Option<String> {
    w.calls.last().and_then(|c| c.headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone()))
}

#[test]
fn a_fresh_token_renews_only_an_expiring_session_and_a_renewal_always_asks() {
    let mut w = World::new(&signed_in(), |r| r.url.ends_with("/auth/refresh").then(refreshed));
    let id = w.spawn(echo(false));
    w.settle();
    assert!(w.streaming(id));
    assert_eq!(w.paths(), ["GET /bots/b1/stream"]);
    let mut w = World::new(&signed_in(), |r| r.url.ends_with("/auth/refresh").then(refreshed));
    let id = w.spawn(echo(true));
    w.settle();
    assert_eq!(w.paths(), ["POST /auth/refresh", "GET /bots/b1/stream"]);
    assert!(w.streaming(id));
    assert_eq!(header_of_last(&w, "Authorization"), Some("Bearer a2".into()));
    let mut w = World::new(&signed_in(), |r| r.url.ends_with("/auth/refresh").then(refreshed));
    w.now = NOW + 600_000.0;
    w.spawn(echo(false));
    w.settle();
    assert_eq!(w.paths(), ["POST /auth/refresh", "GET /bots/b1/stream"]);
    assert_eq!(header_of_last(&w, "Authorization"), Some("Bearer a2".into()));
}

#[test]
fn a_signed_out_renewal_answers_no_token_and_the_stream_goes_without_one() {
    let mut w = World::new(&[], |_| None);
    w.spawn(echo(true));
    w.settle();
    assert_eq!(header_of_last(&w, "Authorization"), Some("Bearer ".into()));
}

fn shape(_: &str, reply: Reply) -> Result<Value, DataError> {
    match reply {
        Reply::Answer(Ok(v)) => Ok(v),
        other => Err(DataError::Unavailable(format!("{other:?}"))),
    }
}

fn answered(answer: Result<Option<Answer>, DataError>) -> String {
    match answer {
        Ok(Some(Answer::Now(v))) => v.as_str().unwrap_or_default().to_string(),
        Ok(Some(Answer::Later(r))) => format!("later {}", r.url),
        Ok(None) => "none".into(),
        Err(e) => format!("err {e:?}"),
    }
}

fn stream_fetch(answer: Result<Answer, DataError>) -> u64 {
    match answer {
        Ok(Answer::Later(r)) if r.stream => r.fetch.expect("a stream carries its task"),
        other => panic!("not a stream: {other:?}"),
    }
}

#[test]
fn a_stream_asked_again_lets_the_old_one_go_and_its_late_messages_never_reach_the_new_one() {
    let w = World::new(&signed_in(), |_| None);
    let mut store = w.store;
    let mut runtime = Runtime::new(w.app);
    let target = Target::Resource(3);
    let old = stream_fetch(runtime.start(target.clone(), &mut store, "chatThread", Start::Flow(Box::new(echo(false))), shape));
    assert_eq!(
        answered(runtime.parse(target.clone(), Some(old), &mut store, message("old one"), shape)),
        "old one"
    );
    let new = stream_fetch(runtime.start(target.clone(), &mut store, "chatThread", Start::Flow(Box::new(echo(false))), shape));
    assert_ne!(old, new);
    assert_eq!(answered(runtime.parse(target.clone(), Some(old), &mut store, message("late"), shape)), "none");
    let args = [Value::str("b1"), Value::Number(1.0)];
    let listed = [InFlight {
        target: target.clone(),
        source: "chatThread",
        args: &args,
        fetch: Some(new),
        continuation: None,
        call: None,
    }];
    runtime.forgotten(&listed, |_| false);
    assert_eq!(answered(runtime.parse(target.clone(), Some(old), &mut store, message("late"), shape)), "none");
    assert_eq!(
        answered(runtime.parse(target.clone(), Some(new), &mut store, message("new one"), shape)),
        "new one"
    );
    assert_eq!(
        answered(runtime.parse(target.clone(), Some(new), &mut store, reply(204, json!(null)), shape)),
        "ended 204"
    );
    assert!(answered(runtime.parse(target, Some(new), &mut store, message("after the end"), shape)).starts_with("err"));
}

#[test]
fn a_message_for_a_stream_whose_call_was_dropped_is_refused() {
    let w = World::new(&signed_in(), |_| None);
    let mut store = w.store;
    let mut runtime = Runtime::new(w.app);
    let target = Target::Resource(1);
    let fetch = stream_fetch(runtime.start(target.clone(), &mut store, "chatThread", Start::Flow(Box::new(echo(false))), shape));
    runtime.forgotten(&[], |_| false);
    assert!(answered(runtime.parse(target, Some(fetch), &mut store, message("late"), shape)).starts_with("err"));
}

struct Asks;

impl Flow for Asks {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match got {
            Got::Start => Next::Need(Need::Token(true)),
            Got::Access(token) => Next::Done(text(&format!("{token:?}"))),
            other => Next::Done(text(&format!("{other:?}"))),
        }
    }
}

fn renewals(refresh: impl Fn() -> Outcome + 'static) -> (String, String, Vec<String>) {
    let mut w = World::new(&signed_in(), move |r| r.url.ends_with("/auth/refresh").then(&refresh));
    let (a, b) = (w.spawn(Asks), w.spawn(Asks));
    w.settle();
    (value(&w.done[&a]), value(&w.done[&b]), w.paths())
}

#[test]
fn two_renewals_at_once_share_one_exchange_and_a_failed_one_keeps_the_stored_token_as_typescript_does() {
    let some = |t: &str| format!("Some({t:?})");
    assert_eq!(renewals(refreshed), (some("a2"), some("a2"), vec!["POST /auth/refresh".to_string()]));
    let (a, b, _) = renewals(|| crate::shared::testing::offline("offline"));
    assert_eq!((a, b), (some("a"), some("a")));
    let (a, b, _) = renewals(|| reply(500, json!({ "error": { "code": "X", "message": "down" } })));
    assert_eq!((a, b), (some("a"), some("a")));
    let (a, b, _) = renewals(|| reply(401, json!({ "error": { "code": "UNAUTHORIZED", "message": "no" } })));
    assert_eq!((a, b), ("None".to_string(), "None".to_string()));
}

fn refresh_of(answer: Result<Option<Answer>, DataError>) -> u64 {
    match answer {
        Ok(Some(Answer::Later(r))) if r.url.ends_with("/auth/refresh") => r.fetch.unwrap_or_default(),
        other => panic!("not a refresh: {other:?}"),
    }
}

#[test]
fn a_let_go_streams_late_message_and_end_never_reach_a_new_call_still_renewing_its_token() {
    let w = World::new(&signed_in(), |_| None);
    let mut store = w.store;
    let mut runtime = Runtime::new(w.app);
    let target = Target::Resource(2);
    let old = stream_fetch(runtime.start(target.clone(), &mut store, "chatThread", Start::Flow(Box::new(echo(false))), shape));
    let renewing = runtime
        .start(target.clone(), &mut store, "chatThread", Start::Flow(Box::new(echo(true))), shape)
        .map(Some);
    let refresh = refresh_of(renewing);
    let args = [Value::str("b1"), Value::Number(1.0)];
    let listed = [InFlight {
        target: target.clone(),
        source: "chatThread",
        args: &args,
        fetch: Some(refresh),
        continuation: None,
        call: None,
    }];
    runtime.forgotten(&listed, |_| false);
    assert_eq!(answered(runtime.parse(target.clone(), Some(old), &mut store, message("late"), shape)), "none");
    assert_eq!(answered(runtime.parse(target.clone(), Some(old), &mut store, cut(), shape)), "none");
    let opened = runtime.parse(target.clone(), Some(refresh), &mut store, refreshed(), shape);
    match opened {
        Ok(Some(Answer::Later(r))) => {
            assert!(r.stream);
            assert!(r.headers.iter().any(|(n, v)| n == "Authorization" && v == "Bearer a2"));
        }
        other => panic!("the renewed call opens its stream: {other:?}"),
    }
}

fn cut() -> Outcome {
    Outcome::Failed {
        kind: exact_runner::FailureKind::Network,
        message: "the event stream ended".into(),
    }
}

#[test]
fn a_reply_without_a_fetch_never_ends_a_stream() {
    let w = World::new(&signed_in(), |_| None);
    let mut store = w.store;
    let mut runtime = Runtime::new(w.app);
    let target = Target::Resource(4);
    let fetch = stream_fetch(runtime.start(target.clone(), &mut store, "chatThread", Start::Flow(Box::new(echo(false))), shape));
    assert!(answered(runtime.parse(target.clone(), None, &mut store, exact_runner::Dispatch::again_outcome(), shape)).starts_with("err"));
    assert_eq!(
        answered(runtime.parse(target, Some(fetch), &mut store, message("still open"), shape)),
        "still open"
    );
}

struct List;

impl Flow for List {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match got {
            Got::Start => Next::Need(Need::Token(false)),
            Got::Access(_) => Next::Need(Need::Api(Method::Get, "bots".into(), Options::default())),
            Got::Api(Ok(response)) => Next::Done(text(&format!("listed {}", response.status))),
            Got::Api(Err(failure)) => Next::Done(text(&format!("failed {}", failure.code))),
            other => Next::Done(text(&format!("{other:?}"))),
        }
    }
}

fn later_fetch(answer: Result<Answer, DataError>) -> u64 {
    match answer {
        Ok(Answer::Later(r)) => r.fetch.expect("a fetch"),
        other => panic!("not a fetch: {other:?}"),
    }
}

#[test]
fn on_the_web_host_a_late_aborted_reply_for_a_let_go_call_does_not_refuse_its_parse() {
    let w = World::new(&signed_in(), |_| None);
    let mut store = w.store;
    let mut runtime = Runtime::new(w.app).on_the_web_host();
    let target = Target::Resource(0);
    let first = later_fetch(runtime.start(target.clone(), &mut store, "bots", Start::Flow(Box::new(List)), shape));
    runtime.forgotten(&[], |_| false);
    assert_eq!(
        runtime.parse(
            target.clone(),
            Some(first),
            &mut store,
            Outcome::Failed {
                kind: FailureKind::Aborted,
                message: "the fetch was aborted".into(),
            },
            shape,
        ),
        Ok(None)
    );
    let second = later_fetch(runtime.start(target, &mut store, "bots", Start::Flow(Box::new(List)), shape));
    assert_ne!(first, second);
}

#[test]
fn an_aborted_ordinary_request_with_a_live_owner_ends_with_a_failure() {
    let w = World::new(&signed_in(), |_| None);
    let mut store = w.store;
    let mut runtime = Runtime::new(w.app);
    let target = Target::Resource(0);
    let fetch = later_fetch(runtime.start(target.clone(), &mut store, "bots", Start::Flow(Box::new(List)), shape));
    let answer = runtime.parse(
        target,
        Some(fetch),
        &mut store,
        Outcome::Failed {
            kind: FailureKind::Aborted,
            message: "the fetch was aborted".into(),
        },
        shape,
    );
    let text = answered(answer);
    assert!(text.starts_with("failed"), "{text}");
}

#[test]
fn on_the_web_host_an_untagged_message_reaches_the_stream_of_its_target() {
    let w = World::new(&signed_in(), |_| None);
    let mut store = w.store;
    let mut runtime = Runtime::new(w.app).on_the_web_host();
    let target = Target::Resource(4);
    stream_fetch(runtime.start(target.clone(), &mut store, "chatThread", Start::Flow(Box::new(echo(false))), shape));
    assert_eq!(
        answered(runtime.parse(target, None, &mut store, message("from the web seam"), shape)),
        "from the web seam"
    );
}

struct Rule(&'static str);

impl Flow for Rule {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match (self.0, got) {
            (_, Got::Start) => Next::Need(Need::Stream(Request::get(&format!("{BASE}/bots/b1/stream")))),
            ("done", Got::Message(m)) => Next::Done(text(&m.data)),
            ("need", Got::Message(_)) => Next::Need(Need::Token(true)),
            (_, Got::Ended(_)) => Next::Done(text("ended")),
            (_, other) => Next::Done(text(&format!("{other:?}"))),
        }
    }
}

#[test]
fn a_message_always_answers_now_and_keeps_its_stream_until_the_stream_ends() {
    let mut w = World::new(&signed_in(), |_| None);
    let done = w.spawn(Rule("done"));
    let need = w.spawn(Rule("need"));
    w.settle();
    for id in [done, need] {
        w.deliver(id, message("one"));
    }
    w.settle();
    assert_eq!(value(w.emitted[&done].last().unwrap()), "one");
    assert!(matches!(w.emitted[&need].last(), Some(Reply::Answer(Err(_)))));
    assert!(w.streaming(done) && w.streaming(need));
    assert!(!w.paths().iter().any(|p| p.contains("/auth/refresh")));
    for id in [done, need] {
        w.deliver(id, status(204));
    }
    w.settle();
    assert_eq!((value(&w.done[&done]), value(&w.done[&need])), ("ended".to_string(), "ended".to_string()));
}

fn status(code: u16) -> Outcome {
    reply(code, json!(null))
}

struct Early;

impl Flow for Early {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match got {
            Got::Start => Next::Emit(text("cached")),
            other => Next::Done(text(&format!("{other:?}"))),
        }
    }
}

#[test]
fn an_emit_outside_a_message_finishes_the_call_like_done() {
    let mut w = World::new(&signed_in(), |_| None);
    let id = w.spawn(Early);
    w.settle();
    assert_eq!(value(&w.done[&id]), "cached");
    assert!(!w.emitted.contains_key(&id) && !w.streaming(id));
}

struct Again {
    opened: u8,
}

impl Flow for Again {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match got {
            Got::Start => Next::Need(Need::Stream(Request::get(&format!("{BASE}/bots/b1/stream")))),
            Got::Message(m) => Next::Emit(text(&m.data)),
            Got::Ended(_) if self.opened == 0 => {
                self.opened = 1;
                Next::Need(Need::Token(true))
            }
            Got::Access(token) => {
                let mut request = Request::get(&format!("{BASE}/bots/b1/stream?again=1"));
                request.headers.push(("Authorization".into(), format!("Bearer {}", token.unwrap_or_default())));
                Next::Need(Need::Stream(request))
            }
            other => Next::Done(text(&format!("{other:?}"))),
        }
    }
}

#[test]
fn a_call_that_opens_its_stream_again_never_reads_the_old_streams_late_message_as_its_renewal() {
    let w = World::new(&signed_in(), |_| None);
    let mut store = w.store;
    let mut runtime = Runtime::new(w.app);
    let target = Target::Resource(5);
    let first = stream_fetch(runtime.start(target.clone(), &mut store, "chatThread", Start::Flow(Box::new(Again { opened: 0 })), shape));
    let refresh = refresh_of(runtime.parse(target.clone(), Some(first), &mut store, reply(401, json!(null)), shape));
    assert!(matches!(
        runtime.parse(target.clone(), Some(first), &mut store, message("late"), shape),
        Ok(None)
    ));
    let reopened = match runtime.parse(target.clone(), Some(refresh), &mut store, refreshed(), shape) {
        Ok(Some(Answer::Later(r))) if r.stream => r,
        other => panic!("the call opens its stream again: {other:?}"),
    };
    assert_ne!(reopened.fetch, Some(first));
    assert!(reopened.headers.iter().any(|(n, v)| n == "Authorization" && v == "Bearer a2"));
    assert!(matches!(
        runtime.parse(target.clone(), Some(first), &mut store, message("late again"), shape),
        Ok(None)
    ));
    assert_eq!(answered(runtime.parse(target, reopened.fetch, &mut store, message("new"), shape)), "new");
}

#[test]
fn a_resumed_stream_replaces_the_old_one_and_ignores_its_late_messages_and_abort() {
    let w = World::new(&signed_in(), |_| None);
    let mut store = w.store;
    let mut runtime = Runtime::new(w.app);
    let target = Target::Resource(7);
    let old = stream_fetch(runtime.start(target.clone(), &mut store, "chatThread", Start::Flow(Box::new(echo(false))), shape));
    let new = stream_fetch(runtime.start(target.clone(), &mut store, "chatThread", Start::Flow(Box::new(echo(false))), shape));
    assert_ne!(old, new);
    assert_eq!(answered(runtime.parse(target.clone(), Some(old), &mut store, message("late"), shape)), "none");
    assert_eq!(answered(runtime.parse(target.clone(), Some(old), &mut store, cut(), shape)), "none");
    assert_eq!(answered(runtime.parse(target.clone(), Some(new), &mut store, message("new"), shape)), "new");
    assert_eq!(answered(runtime.parse(target.clone(), Some(new), &mut store, cut(), shape)), "ended");
    assert_eq!(runtime.running_count(), 0);
}

#[test]
fn on_the_web_host_a_resumed_stream_replaces_the_old_one_and_ignores_its_late_messages_and_abort() {
    let w = World::new(&signed_in(), |_| None);
    let mut store = w.store;
    let mut runtime = Runtime::new(w.app).on_the_web_host();
    let target = Target::Resource(8);
    let old = stream_fetch(runtime.start(target.clone(), &mut store, "chatThread", Start::Flow(Box::new(echo(false))), shape));
    let new = stream_fetch(runtime.start(target.clone(), &mut store, "chatThread", Start::Flow(Box::new(echo(false))), shape));
    assert_ne!(old, new);
    assert_eq!(answered(runtime.parse(target.clone(), Some(old), &mut store, message("late"), shape)), "none");
    assert_eq!(answered(runtime.parse(target.clone(), Some(old), &mut store, cut(), shape)), "none");
    assert_eq!(answered(runtime.parse(target.clone(), None, &mut store, message("new"), shape)), "new");
    assert_eq!(answered(runtime.parse(target.clone(), None, &mut store, cut(), shape)), "ended");
    assert_eq!(runtime.running_count(), 0);
}

#[test]
fn two_resource_targets_and_two_mutations_of_one_target_run_side_by_side() {
    let w = World::new(&signed_in(), |_| None);
    let mut store = w.store;
    let mut runtime = Runtime::new(w.app);
    let first_target = Target::Resource(1);
    let second_target = Target::Resource(2);
    let first = stream_fetch(runtime.start(first_target.clone(), &mut store, "chatThread", Start::Flow(Box::new(echo(false))), shape));
    let second = stream_fetch(runtime.start(second_target.clone(), &mut store, "chatThread", Start::Flow(Box::new(echo(false))), shape));
    assert_eq!(answered(runtime.parse(first_target, Some(first), &mut store, message("first"), shape)), "first");
    assert_eq!(
        answered(runtime.parse(second_target, Some(second), &mut store, message("second"), shape)),
        "second"
    );

    let mutation = Target::Mutation(0);
    let one = stream_fetch(runtime.start(mutation.clone(), &mut store, "chatThread", Start::Flow(Box::new(echo(false))), shape));
    let two = stream_fetch(runtime.start(mutation.clone(), &mut store, "chatThread", Start::Flow(Box::new(echo(false))), shape));
    assert_ne!(one, two);
    assert_eq!(answered(runtime.parse(mutation.clone(), Some(one), &mut store, message("one"), shape)), "one");
    assert_eq!(answered(runtime.parse(mutation, Some(two), &mut store, message("two"), shape)), "two");
    assert_eq!(runtime.running_count(), 4);
}

fn start_with_call(runtime: &mut Runtime, store: &mut Store, target: Target, call: Option<u64>) -> u64 {
    store.set_call(call);
    let answer = runtime.start(target, store, "chatThread", Start::Flow(Box::new(echo(false))), shape);
    store.set_call(None);
    stream_fetch(answer)
}

fn flight(target: Target, call: Option<u64>) -> InFlight<'static> {
    InFlight {
        target,
        source: "chatThread",
        args: &[],
        fetch: None,
        continuation: None,
        call,
    }
}

fn left_after(calls: &[Option<u64>], flights: &[Option<u64>]) -> Vec<bool> {
    let w = World::new(&signed_in(), |_| None);
    let mut store = w.store;
    let mut runtime = Runtime::new(w.app);
    let target = Target::Mutation(3);
    let fetches: Vec<u64> = calls.iter().map(|call| start_with_call(&mut runtime, &mut store, target, *call)).collect();
    let listed: Vec<_> = flights.iter().map(|call| flight(target, *call)).collect();
    runtime.forgotten(&listed, |_| false);
    fetches
        .into_iter()
        .map(|fetch| matches!(runtime.parse(target, Some(fetch), &mut store, message("m"), shape), Ok(Some(_))))
        .collect()
}

#[test]
fn of_two_calls_with_an_id_only_the_named_one_stays() {
    assert_eq!(left_after(&[Some(7), Some(8)], &[Some(7)]), [true, false]);
    assert_eq!(left_after(&[Some(7), Some(8)], &[Some(8)]), [false, true]);
}

#[test]
fn a_flight_without_an_id_keeps_a_call_without_one_that_waits_on_the_server() {
    assert_eq!(left_after(&[None], &[None]), [true]);
}

#[test]
fn a_flight_with_an_unknown_id_keeps_a_call_without_one() {
    assert_eq!(left_after(&[None], &[Some(99)]), [true]);
}

#[test]
fn a_named_call_and_an_unnamed_flight_each_keep_their_own_call() {
    assert_eq!(left_after(&[Some(7), None], &[Some(7), None]), [true, true]);
    assert_eq!(left_after(&[None, Some(7)], &[None, Some(7)]), [true, true]);
}

#[test]
fn a_call_with_a_known_id_is_never_kept_by_a_guess() {
    assert_eq!(left_after(&[Some(7)], &[None]), [false]);
    assert_eq!(left_after(&[Some(7)], &[Some(99)]), [false]);
}

#[test]
fn an_answer_goes_to_the_call_with_its_id_while_an_older_one_still_waits() {
    let w = World::new(&signed_in(), |_| None);
    let mut store = w.store;
    let mut runtime = Runtime::new(w.app);
    let target = Target::Mutation(3);
    let _ = start_with_call(&mut runtime, &mut store, target, Some(1));
    let _ = start_with_call(&mut runtime, &mut store, target, Some(2));
    store.set_call(Some(2));
    assert_eq!(answered(runtime.parse(target, None, &mut store, status(200), shape)), "ended 200");
    store.set_call(Some(3));
    assert!(runtime.parse(target, None, &mut store, status(200), shape).is_err());
    store.set_call(Some(1));
    assert_eq!(answered(runtime.parse(target, None, &mut store, status(201), shape)), "ended 201");
    store.set_call(None);
    assert_eq!(runtime.running_count(), 0);
}

#[test]
fn a_late_answer_with_a_fetch_nobody_owns_never_reaches_the_call_of_its_id() {
    let w = World::new(&signed_in(), |_| None);
    let mut store = w.store;
    let mut runtime = Runtime::new(w.app);
    let target = Target::Mutation(3);
    let fetch = start_with_call(&mut runtime, &mut store, target, Some(5));
    store.set_call(Some(5));
    assert!(runtime.parse(target, Some(fetch + 1000), &mut store, status(200), shape).is_err());
    assert_eq!(answered(runtime.parse(target, None, &mut store, status(201), shape)), "ended 201");
}
