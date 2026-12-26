use std::collections::VecDeque;

use exact_runner::{Response, Store, Value};
use serde_json::Value as Json;

use super::flow::{Flow, Got, Next, Reply};
use crate::app::App;
use crate::shared::api::errors::ApiFailure;
use crate::shared::infra::http::{data, envelope, Method, Options};

pub type Fetched = Result<Option<Json>, ApiFailure>;

pub type Finish = Box<dyn FnOnce(&mut App, &Store, f64, Vec<Fetched>) -> Result<Value, ApiFailure> + Send>;

pub struct Fetch {
    method: Method,
    path: String,
    options: Options,
    whole: bool,
    lenient: bool,
    stop: bool,
}

impl Fetch {
    pub fn new(method: Method, path: impl Into<String>) -> Fetch {
        Fetch {
            method,
            path: path.into(),
            options: Options::default(),
            whole: false,
            lenient: false,
            stop: false,
        }
    }

    #[cfg(test)]
    pub fn call(self) -> (Method, String) {
        (self.method, self.path)
    }

    pub fn query(mut self, name: &str, value: impl ToString) -> Fetch {
        self.options.query.push((name.into(), value.to_string()));
        self
    }

    pub fn body(mut self, body: Json) -> Fetch {
        self.options.body = Some(body);
        self
    }

    pub fn header(mut self, name: &str, value: impl ToString) -> Fetch {
        self.options.headers.push((name.into(), value.to_string()));
        self
    }

    pub fn whole(mut self) -> Fetch {
        self.whole = true;
        self
    }

    pub fn lenient(mut self) -> Fetch {
        self.lenient = true;
        self
    }

    pub fn or_stop(mut self) -> Fetch {
        self.stop = true;
        self
    }

    pub fn timeout(mut self, ms: u32) -> Fetch {
        self.options.timeout_ms = Some(ms);
        self
    }
}

fn fetched(fetch: &Fetch, result: Result<Response, ApiFailure>) -> Fetched {
    let parsed = result.and_then(|response| if fetch.whole { envelope(&response).map(Some) } else { data(&response) });
    match parsed {
        Err(failure) if fetch.lenient && (200..300).contains(&failure.status) => Ok(None),
        other => other,
    }
}

pub struct Steps {
    parallel: bool,
    fetches: VecDeque<Fetch>,
    asked: Option<Fetch>,
    got: Vec<Fetched>,
    finish: Option<Finish>,
}

impl Steps {
    pub fn new(fetches: Vec<Fetch>, finish: impl FnOnce(&mut App, &Store, f64, Vec<Fetched>) -> Result<Value, ApiFailure> + Send + 'static) -> Steps {
        Steps {
            parallel: false,
            fetches: fetches.into(),
            asked: None,
            got: vec![],
            finish: Some(Box::new(finish)),
        }
    }

    pub fn parallel(mut self) -> Steps {
        self.parallel = true;
        self
    }

    fn done(&mut self, app: &mut App, store: &Store, now: f64) -> Next {
        let finish = self.finish.take().expect("finished once");
        Next::Done(Reply::Answer(finish(app, store, now, std::mem::take(&mut self.got))))
    }
}

impl Flow for Steps {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        if self.parallel {
            return match got {
                Got::All(results) => {
                    self.got = self.fetches.drain(..).zip(results).map(|(f, r)| fetched(&f, r)).collect();
                    self.done(app, store, now)
                }
                _ => Next::Need(super::flow::Need::All(
                    self.fetches.iter().map(|f| (f.method, f.path.clone(), f.options.clone())).collect(),
                )),
            };
        }
        if let (Some(asked), Got::Api(result)) = (self.asked.take(), got) {
            let fetched = fetched(&asked, result);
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
    use serde_json::{json, Value as Json};

    use super::*;
    use crate::app::world::{signed_in, World};
    use crate::shared::testing::reply;

    #[test]
    fn fetches_run_in_order_and_a_stopping_one_that_fails_skips_the_rest() {
        let mut world = World::new(&signed_in(), |r: &exact_runner::Request| {
            Some(if r.url.ends_with("/me/profile") {
                reply(500, json!({ "error": { "code": "X", "message": "down" } }))
            } else {
                reply(200, json!({ "data": 1, "more": 2 }))
            })
        });
        let steps = Steps::new(
            vec![
                Fetch::new(Method::Get, "me/notice").whole(),
                Fetch::new(Method::Get, "me/profile").or_stop(),
                Fetch::new(Method::Get, "bots"),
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
        assert_eq!(world.paths(), ["GET /me/notice", "GET /me/profile"]);
        assert_eq!(
            reply,
            Reply::Answer(Ok(Value::str(r#"[Ok(Object {"data": Number(1), "more": Number(2)}), Err("X")]"#)))
        );
    }

    fn joined(got: Vec<Fetched>) -> Result<Value, ApiFailure> {
        Ok(Value::str(
            &got.into_iter().map(|g| g.unwrap().unwrap().as_str().unwrap().to_string()).collect::<String>(),
        ))
    }

    #[test]
    fn parallel_fetches_go_out_together_and_answer_in_their_order() {
        let mut world = World::new(&signed_in(), |r: &exact_runner::Request| {
            Some(reply(200, json!({ "data": r.url.rsplit('/').next() })))
        });
        world.hold = Box::new(|call| call == 0);
        let steps = Steps::new(
            vec![
                Fetch::new(Method::Get, "me/profile"),
                Fetch::new(Method::Get, "me/notice"),
                Fetch::new(Method::Get, "bots"),
            ],
            |_, _, _, got| joined(got),
        )
        .parallel();
        let id = world.spawn(steps);
        world.settle();
        assert_eq!(world.paths(), ["GET /me/profile", "GET /me/notice", "GET /bots"]);
        assert!(!world.done.contains_key(&id));
        world.hold = Box::new(|_| false);
        world.settle();
        assert_eq!(world.done.remove(&id), Some(Reply::Answer(Ok(Value::str("profilenoticebots")))));
    }

    #[test]
    fn on_a_host_that_sends_one_call_at_a_time_a_parallel_read_asks_in_turn_and_answers_the_same() {
        let mut world = World::new(&signed_in(), |r: &exact_runner::Request| {
            Some(match (r.url.rsplit('/').next(), crate::shared::testing::header(r, "Authorization")) {
                (Some("refresh"), _) => reply(200, json!({ "data": { "accessToken": "a2", "refreshToken": "r2", "expiresIn": 900 } })),
                (Some("notice"), Some("Bearer a")) => reply(401, json!({ "error": { "code": "UNAUTHORIZED", "message": "x" } })),
                (Some(name), _) => reply(200, json!({ "data": name })),
                _ => reply(404, Json::Null),
            })
        });
        world.hold = Box::new(|call| call == 0);
        let steps = Steps::new(
            vec![
                Fetch::new(Method::Get, "me/profile"),
                Fetch::new(Method::Get, "me/notice"),
                Fetch::new(Method::Get, "bots"),
            ],
            |_, _, _, got| joined(got),
        )
        .parallel();
        let id = world.spawn_task(|id| crate::app::task::Task::new(id, steps).one_at_a_time());
        world.settle();
        assert_eq!(world.paths(), ["GET /me/profile"]);
        world.hold = Box::new(|_| false);
        world.settle();
        assert_eq!(world.done.remove(&id), Some(Reply::Answer(Ok(Value::str("profilenoticebots")))));
        assert_eq!(
            world.paths(),
            ["GET /me/profile", "GET /me/notice", "POST /auth/refresh", "GET /me/notice", "GET /bots"]
        );
    }

    #[test]
    fn a_parallel_read_that_meets_a_401_refreshes_once_and_retries_after_the_rest_land() {
        let mut world = World::new(&signed_in(), |r: &exact_runner::Request| {
            Some(match (r.url.rsplit('/').next(), crate::shared::testing::header(r, "Authorization")) {
                (Some("refresh"), _) => reply(200, json!({ "data": { "accessToken": "a2", "refreshToken": "r2", "expiresIn": 900 } })),
                (Some("profile"), Some("Bearer a")) => reply(401, json!({ "error": { "code": "UNAUTHORIZED", "message": "x" } })),
                (Some(name), _) => reply(200, json!({ "data": name })),
                _ => reply(404, Json::Null),
            })
        });
        let steps = Steps::new(
            vec![Fetch::new(Method::Get, "me/profile"), Fetch::new(Method::Get, "me/notice")],
            |_, _, _, got| joined(got),
        )
        .parallel();
        assert_eq!(world.run(steps), Reply::Answer(Ok(Value::str("profilenotice"))));
        assert_eq!(world.paths(), ["GET /me/profile", "GET /me/notice", "POST /auth/refresh", "GET /me/profile"]);
    }

    #[test]
    fn the_token_renewal_has_no_time_limit_while_the_read_around_it_has_one() {
        let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let seen = asked.clone();
        let mut world = World::new(&signed_in(), move |r: &exact_runner::Request| {
            let name = r.url.rsplit('/').next().unwrap_or_default().to_string();
            seen.borrow_mut().push((name.clone(), r.timeout_ms));
            Some(match (name.as_str(), crate::shared::testing::header(r, "Authorization")) {
                ("refresh", _) => reply(200, json!({ "data": { "accessToken": "a2", "refreshToken": "r2", "expiresIn": 900 } })),
                (_, Some("Bearer a")) => reply(401, json!({ "error": { "code": "UNAUTHORIZED", "message": "x" } })),
                _ => reply(200, json!({ "data": name })),
            })
        });
        world.run(Steps::new(vec![Fetch::new(Method::Get, "me/notice")], |_, _, _, got| joined(got)));
        let read = ("notice".to_string(), Some(20_000));
        assert_eq!(*asked.borrow(), [read.clone(), ("refresh".to_string(), None), read]);
    }
}
