use std::collections::VecDeque;

use exact_runner::{Store, Value};
use serde_json::Value as Json;

use super::flow::{Flow, Got, Next, Reply};
use super::http::{data, envelope, Method, Options};
use crate::app::App;
use crate::domain::errors::ApiFailure;

pub type Fetched = Result<Option<Json>, ApiFailure>;

pub type Finish = Box<dyn FnOnce(&mut App, &Store, f64, Vec<Fetched>) -> Result<Value, ApiFailure> + Send>;

pub struct Fetch {
    method: Method,
    path: String,
    options: Options,
    whole: bool,
    stop: bool,
}

impl Fetch {
    pub fn new(method: Method, path: impl Into<String>) -> Fetch {
        Fetch {
            method,
            path: path.into(),
            options: Options::default(),
            whole: false,
            stop: false,
        }
    }

    pub fn query(mut self, name: &str, value: impl ToString) -> Fetch {
        self.options.query.push((name.into(), value.to_string()));
        self
    }

    pub fn body(mut self, body: Json) -> Fetch {
        self.options.body = Some(body);
        self
    }

    pub fn whole(mut self) -> Fetch {
        self.whole = true;
        self
    }

    pub fn or_stop(mut self) -> Fetch {
        self.stop = true;
        self
    }
}

pub struct Steps {
    fetches: VecDeque<Fetch>,
    asked: Option<Fetch>,
    got: Vec<Fetched>,
    finish: Option<Finish>,
}

impl Steps {
    pub fn new(fetches: Vec<Fetch>, finish: impl FnOnce(&mut App, &Store, f64, Vec<Fetched>) -> Result<Value, ApiFailure> + Send + 'static) -> Steps {
        Steps {
            fetches: fetches.into(),
            asked: None,
            got: vec![],
            finish: Some(Box::new(finish)),
        }
    }

    fn done(&mut self, app: &mut App, store: &Store, now: f64) -> Next {
        let finish = self.finish.take().expect("finished once");
        Next::Done(Reply::Answer(finish(app, store, now, std::mem::take(&mut self.got))))
    }
}

impl Flow for Steps {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        if let (Some(asked), Got::Api(result)) = (self.asked.take(), got) {
            let fetched = result.and_then(|r| if asked.whole { envelope(&r).map(Some) } else { data(&r) });
            let stop = asked.stop && fetched.is_err();
            self.got.push(fetched);
            if stop {
                return self.done(app, store, now);
            }
        }
        match self.fetches.pop_front() {
            Some(fetch) => {
                let need = super::flow::Need::Api(fetch.method, fetch.path.clone(), fetch.options.clone());
                self.asked = Some(fetch);
                Next::Need(need)
            }
            None => self.done(app, store, now),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::infra::world::{signed_in, World};
    use crate::testing::reply;

    #[test]
    fn fetches_run_in_order_and_a_stopping_one_that_fails_skips_the_rest() {
        let mut world = World::new(&signed_in(), |r: &exact_runner::Request| {
            Some(if r.url.ends_with("/a") {
                reply(500, json!({ "error": { "code": "X", "message": "down" } }))
            } else {
                reply(200, json!({ "data": 1, "more": 2 }))
            })
        });
        let steps = Steps::new(
            vec![
                Fetch::new(Method::Get, "b").whole(),
                Fetch::new(Method::Get, "a").or_stop(),
                Fetch::new(Method::Get, "c"),
            ],
            |_, _, _, got| {
                Ok(Value::str(&format!(
                    "{:?}",
                    got.iter()
                        .map(|g| g.as_ref().map(|v| v.clone().unwrap_or_default()).map_err(|f| f.code.clone()))
                        .collect::<Vec<_>>()
                )))
            },
        );
        let reply = world.run(steps);
        assert_eq!(world.paths(), ["GET /b", "GET /a"]);
        assert_eq!(
            reply,
            Reply::Answer(Ok(Value::str(r#"[Ok(Object {"data": Number(1), "more": Number(2)}), Err("X")]"#)))
        );
    }
}
