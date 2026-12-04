use exact_runner::{Outcome, Request, Store, Value};
use serde_json::Value as Json;

use crate::app::flow::{Flow, Got, Next, Reply};
use crate::app::world::{signed_in, World, BASE};
use crate::app::App;
use crate::shapes::ContractValue;
use crate::shared::api::errors::ApiFailure;
use crate::shared::testing::body_of;

pub use crate::shared::testing::{offline, reply as json};

pub struct Boxed(pub Box<dyn Flow>);

impl Flow for Boxed {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        self.0.step(app, store, now, got)
    }

    fn cancel(&mut self, app: &mut App) {
        self.0.cancel(app);
    }
}

pub fn s(v: &str) -> Value {
    Value::str(v)
}

pub fn n(v: f64) -> Value {
    Value::Number(v)
}

pub fn start(source: &str, args: &[Value]) -> Boxed {
    Boxed(
        crate::features::materials::flow(source, args)
            .or_else(|| crate::features::applications::flow(source, args))
            .or_else(|| crate::features::files::flow(source, args))
            .unwrap_or_else(|| panic!("{source} is a source")),
    )
}

pub fn router(route: impl Fn(&str, &str, &Json) -> Outcome + 'static) -> impl FnMut(&Request) -> Option<Outcome> {
    move |r| Some(route(&r.method, &r.url.replace(BASE, ""), &body_of(r)))
}

pub fn world(route: impl Fn(&str, &str, &Json) -> Outcome + 'static) -> World {
    World::new(&signed_in(), router(route))
}

pub fn error(status: u16, code: &str) -> Outcome {
    json(status, serde_json::json!({ "error": { "code": code, "message": "x" } }))
}

pub fn answer<T: ContractValue>(reply: Reply) -> T {
    match reply {
        Reply::Answer(Ok(v)) => T::from_value(&v).expect("the answer has the source's shape"),
        other => panic!("not an answer: {other:?}"),
    }
}

pub fn failure(reply: Reply) -> ApiFailure {
    match reply {
        Reply::Answer(Err(f)) => f,
        other => panic!("not a failure: {other:?}"),
    }
}

pub fn ask<T: ContractValue>(w: &mut World, source: &str, args: &[Value]) -> T {
    answer(w.run(start(source, args)))
}

pub fn fails(w: &mut World, source: &str, args: &[Value]) -> ApiFailure {
    failure(w.run(start(source, args)))
}

pub fn calls(w: &World) -> Vec<(String, String, Json)> {
    w.calls.iter().map(|c| (c.method.clone(), c.path.clone(), c.body.clone())).collect()
}
