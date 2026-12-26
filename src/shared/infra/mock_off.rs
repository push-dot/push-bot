use exact_runner::{Outcome, Request, Response, Store};
use serde_json::Value;

use crate::shared::infra::secret::Sessions;

pub fn enabled() -> bool {
    false
}

pub fn seed(_: &mut Sessions, _: &mut Store) {}

pub fn response(_: &str, _: &str, _: &[(String, String)], _: Option<&Value>, _: f64) -> Response {
    nothing()
}

pub fn frames(_: &Request, _: f64) -> Vec<exact_runner::Message> {
    Vec::new()
}

pub fn stream_end() -> Outcome {
    Outcome::Response(nothing())
}

fn nothing() -> Response {
    Response {
        status: 204,
        headers: vec![],
        body: vec![],
    }
}
