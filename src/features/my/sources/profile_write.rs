use exact_runner::{Store, Value};
use serde_json::{json, Value as Json};

use super::{invalid, ok, reply_value_in};
use crate::app::flow::{data_of, Flow, Got, Next, Reply};
use crate::app::App;
use crate::features::my::api::{get_profile_next, patch_profile_next};
use crate::shared::api::errors::ApiFailure;

type Change = Box<dyn Fn(&Json) -> Result<Json, &'static str> + Send>;

pub(super) struct ProfileWrite {
    writing: bool,
    repeated: bool,
    asked: bool,
    change: Change,
}

impl ProfileWrite {
    pub(super) fn new(change: impl Fn(&Json) -> Result<Json, &'static str> + Send + 'static) -> ProfileWrite {
        ProfileWrite {
            writing: false,
            repeated: false,
            asked: false,
            change: Box::new(change),
        }
    }

    fn read(&mut self) -> Next {
        self.asked = true;
        self.writing = false;
        get_profile_next()
    }
}

impl Flow for ProfileWrite {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        if !self.asked {
            return self.read();
        }
        let done = |value: Value| Next::Done(Reply::Answer(Ok(value)));
        let refuse = |app: &App, failure: Option<&ApiFailure>| done(reply_value_in(app, failure, "my.reply.later", "my.reply.later"));
        match data_of(got) {
            Err(f) if self.writing && !self.repeated && f.status == 409 && f.code == "PROFILE_CHANGED" => {
                self.repeated = true;
                self.read()
            }
            Err(f) => refuse(app, Some(&f)),
            Ok(_) if self.writing => done(ok()),
            Ok(None) => refuse(app, None),
            Ok(Some(read)) => match (self.change)(&read) {
                Ok(mut body) => {
                    if let Some(version) = read.get("updatedAt").and_then(Json::as_str) {
                        body["expectedUpdatedAt"] = json!(version);
                    }
                    self.writing = true;
                    patch_profile_next(body)
                }
                Err(code) => refuse(app, Some(&invalid(code))),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::app::world::{signed_in, World};
    use crate::features::my::skills_write;
    use crate::shared::testing::reply;

    type Sent = Rc<RefCell<Vec<String>>>;

    fn run(read: u16, refusals: usize, version: Option<&'static str>) -> (World, Value, Sent) {
        let bodies: Sent = Rc::default();
        let seen = bodies.clone();
        let mut reads = 0;
        let mut world = World::new(&signed_in(), move |r: &exact_runner::Request| {
            if !r.body.is_empty() {
                seen.borrow_mut().push(String::from_utf8_lossy(&r.body).into_owned());
                return Some(if seen.borrow().len() <= refusals {
                    reply(409, json!({ "error": { "code": "PROFILE_CHANGED", "message": "changed" } }))
                } else {
                    reply(200, json!({ "data": {} }))
                });
            }
            reads += 1;
            let skills = if reads == 1 {
                json!(["Go", "Kotlin"])
            } else {
                json!(["Go", "Kotlin", "Swift"])
            };
            let mut profile = json!({ "skills": skills });
            if let Some(version) = version {
                profile["updatedAt"] = json!(format!("{version}{reads}"));
            }
            Some(reply(read, json!({ "data": profile })))
        });
        let answer = match world.run(ProfileWrite::new(|read| skills_write(read, "Go", "Go, Zig"))) {
            Reply::Answer(Ok(value)) => value,
            other => panic!("{other:?}"),
        };
        (world, answer, bodies)
    }

    #[test]
    fn the_profile_is_read_again_directly_before_the_write_and_its_version_goes_back_unchanged() {
        let (world, answer, bodies) = run(200, 0, Some("2026-12-26T01:25:00.120Z#"));
        assert_eq!(world.paths(), ["GET /me/profile", "PATCH /me/profile"]);
        assert_eq!(
            *bodies.borrow(),
            [r#"{"skills":["Go","Kotlin","Zig"],"expectedUpdatedAt":"2026-12-26T01:25:00.120Z#1"}"#]
        );
        assert_eq!(answer, ok());
    }

    #[test]
    fn a_read_without_a_version_is_written_without_the_field() {
        let (_, _, bodies) = run(200, 0, None);
        assert_eq!(*bodies.borrow(), [r#"{"skills":["Go","Kotlin","Zig"]}"#]);
    }

    #[test]
    fn a_profile_changed_in_between_is_read_again_and_written_once_more_with_both_changes() {
        let (world, answer, bodies) = run(200, 1, Some("v"));
        assert_eq!(world.paths(), ["GET /me/profile", "PATCH /me/profile", "GET /me/profile", "PATCH /me/profile"]);
        assert_eq!(bodies.borrow()[1], r#"{"skills":["Go","Kotlin","Swift","Zig"],"expectedUpdatedAt":"v2"}"#);
        assert_eq!(answer, ok());
    }

    #[test]
    fn a_second_refusal_stops_after_two_writes_and_says_why() {
        let (world, answer, bodies) = run(200, 2, Some("v"));
        assert_eq!(world.paths().len(), 4);
        assert_eq!(bodies.borrow().len(), 2);
        assert_ne!(answer, ok());
    }

    #[test]
    fn a_read_that_fails_writes_nothing_and_says_why() {
        let (world, answer, _) = run(500, 0, None);
        assert_eq!(world.paths(), ["GET /me/profile"]);
        assert_ne!(answer, ok());
    }
}
