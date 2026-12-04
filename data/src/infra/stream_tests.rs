use exact_runner::{Answer, DataError, InFlight, Message, Outcome, Request, Store, Target, Value};
use serde_json::json;

use super::flow::{Flow, Got, Need, Next, Reply};
use super::runtime::{Runtime, Start};
use super::world::{signed_in, World, BASE, NOW};
use crate::app::App;
use crate::testing::reply;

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
                let token = token.ok().flatten();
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
    let args = [Value::str("b1"), Value::Number(1.0)];
    let listed = [InFlight {
        target: target.clone(),
        source: "chatThread",
        args: &args,
        fetch: Some(new),
        continuation: None,
    }];
    runtime.forgotten(&listed, |_| false);
    assert!(answered(runtime.parse(target.clone(), Some(old), &mut store, message("late"), shape)).starts_with("err"));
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

struct Asks(Option<Result<Option<String>, String>>);

impl Flow for Asks {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match got {
            Got::Start => Next::Need(Need::Token(true)),
            Got::Access(token) => {
                self.0 = Some(token.clone());
                Next::Done(text(&format!("{token:?}")))
            }
            other => Next::Done(text(&format!("{other:?}"))),
        }
    }
}

#[test]
fn two_renewals_at_once_share_one_exchange_and_a_failed_exchange_is_an_error_for_both() {
    let mut w = World::new(&signed_in(), |r| r.url.ends_with("/auth/refresh").then(refreshed));
    let (a, b) = (w.spawn(Asks(None)), w.spawn(Asks(None)));
    w.settle();
    assert_eq!(w.paths(), ["POST /auth/refresh"]);
    assert_eq!(
        (value(&w.done[&a]), value(&w.done[&b])),
        (r#"Ok(Some("a2"))"#.to_string(), r#"Ok(Some("a2"))"#.to_string())
    );
    let mut w = World::new(&signed_in(), |r| r.url.ends_with("/auth/refresh").then(|| crate::testing::offline("offline")));
    let (a, b) = (w.spawn(Asks(None)), w.spawn(Asks(None)));
    w.settle();
    assert!(value(&w.done[&a]).starts_with("Err") && value(&w.done[&b]).starts_with("Err"));
}
