use exact_runner::{Store, Value};

use crate::app::flow::{Flow, Got, Next, Reply};
use crate::app::App;
use crate::shapes::{self, ContractValue};

use crate::shared::infra::http::{Exchange, Method, Options, Step};

const IN_PROGRESS: &str = "IDEMPOTENCY_CONFLICT";

#[derive(Debug, Default)]
pub struct Intents {
    held: Vec<(String, String)>,
}

impl Intents {
    pub fn exchange(&mut self, method: Method, path: &str, options: Options, fresh: impl FnOnce() -> String) -> Exchange {
        let Some(of) = intent_of(method, path, &options) else {
            return Exchange::new(method, path, options, fresh);
        };
        let held = self.held.iter().find(|(intent, _)| *intent == of).map(|(_, key)| key.clone());
        let key = held.unwrap_or_else(|| {
            let key = fresh();
            self.held.push((of.clone(), key.clone()));
            key
        });
        let mut exchange = Exchange::new(method, path, options, || key);
        exchange.intent = Some(of);
        exchange
    }

    pub fn answered(&mut self, exchange: &mut Exchange, step: Step) -> Step {
        if let Step::Done(result) = &step {
            let unanswered = matches!(result, Err(f) if f.status == 0 || f.status >= 500 || f.code == IN_PROGRESS);
            if let Some(of) = exchange.intent.take().filter(|_| !unanswered) {
                self.held.retain(|(intent, _)| *intent != of);
            }
        }
        step
    }

    pub fn forget(&mut self, path: &str) {
        self.held.retain(|(intent, _)| !intent.starts_with(path));
    }

    pub fn clear(&mut self) {
        self.held.clear();
    }
}

pub const SOURCES: [&str; 1] = ["forgetKeys"];

pub fn flow(source: &str, args: &[Value]) -> Option<Box<dyn Flow>> {
    let path = args.first().and_then(Value::as_str).unwrap_or_default().to_string();
    (source == "forgetKeys").then(|| Box::new(Forget(path)) as Box<dyn Flow>)
}

struct Forget(String);

impl Flow for Forget {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, _got: Got) -> Next {
        app.library.intents.forget(&self.0);
        Next::Done(Reply::Answer(Ok(ContractValue::to_value(&shapes::Done { ok: true }))))
    }
}

fn intent_of(method: Method, path: &str, options: &Options) -> Option<String> {
    let path = path.trim_start_matches('/');
    let once = matches!(
        path.split('/').collect::<Vec<_>>().as_slice(),
        ["documents"] | ["documents", _, "profile" | "versions"] | ["me", "links"] | ["me", "bot-access", "invites"]
    );
    (method == Method::Post && once).then(|| {
        let body = options.body.as_ref().map(ToString::to_string).unwrap_or_default();
        format!("{path} {body}")
    })
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use exact_runner::{FailureKind, Outcome, Request};
    use serde_json::json;

    use crate::app::kit::Boxed;
    use crate::app::steps::{Fetch, Steps};
    use crate::app::world::{signed_in, World};
    use crate::shared::infra::constants::IDEMPOTENCY_KEY_HEADER;
    use crate::shared::infra::http::Method;
    use crate::shared::testing::{header, reply};

    fn keys_of(answers: Vec<(&'static str, Outcome)>) -> Vec<String> {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let kept = seen.clone();
        let (urls, mut outcomes): (Vec<_>, std::collections::VecDeque<_>) = answers.into_iter().unzip();
        let mut world = World::new(&signed_in(), move |r: &Request| {
            kept.borrow_mut().push(header(r, IDEMPOTENCY_KEY_HEADER).unwrap_or_default().to_string());
            outcomes.pop_front()
        });
        for url in urls {
            let fetch = Fetch::new(Method::Post, "me/links").body(json!({ "url": url }));
            world.run(Steps::new(vec![fetch], |_, _, _, _| Ok(exact_runner::Value::str(""))));
        }
        let keys = seen.borrow().clone();
        keys
    }

    fn lost() -> Outcome {
        Outcome::Failed {
            kind: FailureKind::Network,
            message: "lost".into(),
        }
    }

    fn refused(status: u16, code: &str) -> Outcome {
        reply(status, json!({ "error": { "code": code, "message": "x" } }))
    }

    fn stored() -> Outcome {
        reply(201, json!({ "data": {} }))
    }

    #[test]
    fn a_write_with_no_answer_is_sent_again_under_the_same_key() {
        for unanswered in [lost(), refused(502, "BAD_GATEWAY"), refused(409, "IDEMPOTENCY_CONFLICT")] {
            let keys = keys_of(vec![("a", unanswered), ("a", stored()), ("a", stored())]);
            assert_eq!(keys[0], keys[1]);
            assert_ne!(keys[1], keys[2]);
        }
    }

    #[test]
    fn leaving_the_page_or_another_sign_in_drops_the_key() {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let kept = seen.clone();
        let mut world = World::new(&signed_in(), move |r: &Request| {
            kept.borrow_mut().push(header(r, IDEMPOTENCY_KEY_HEADER).unwrap_or_default().to_string());
            Some(lost())
        });
        let send = || Steps::new(vec![Fetch::new(Method::Post, "me/links")], |_, _, _, _| Ok(exact_runner::Value::str("")));
        world.run(send());
        world.run(super::Forget("me/links".into()));
        world.run(send());
        world.app.library.sync(99);
        world.run(send());
        let keys = seen.borrow();
        assert_ne!(keys[0], keys[1]);
        assert_ne!(keys[1], keys[2]);
    }

    #[test]
    fn reading_the_document_again_keeps_the_key_of_an_unanswered_copy() {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let kept = seen.clone();
        let mut world = World::new(&signed_in(), move |r: &Request| {
            if r.method == "POST" {
                kept.borrow_mut().push(header(r, IDEMPOTENCY_KEY_HEADER).unwrap_or_default().to_string());
                return Some(lost());
            }
            Some(refused(404, "NOT_FOUND"))
        });
        let send = || Steps::new(vec![Fetch::new(Method::Post, "documents")], |_, _, _, _| Ok(exact_runner::Value::str("")));
        world.run(send());
        let args = ["document", "d1", ""].map(exact_runner::Value::str);
        world.run(Boxed(crate::features::materials::flow("docView", &args).unwrap()));
        world.run(send());
        let keys = seen.borrow();
        assert_eq!(keys[0], keys[1]);
    }

    #[test]
    fn a_refusal_ends_the_key_and_other_content_has_its_own() {
        let keys = keys_of(vec![("a", refused(400, "VALIDATION_ERROR")), ("a", lost()), ("b", stored())]);
        assert_ne!(keys[0], keys[1]);
        assert_ne!(keys[1], keys[2]);
    }
}
