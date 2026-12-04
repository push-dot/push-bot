use std::cell::RefCell;
use std::rc::Rc;

use exact_runner::Value;
use serde_json::{json, Value as Json};

use super::kit::start;
use crate::app::flow::Reply;
use crate::app::world::{World, BASE};
use crate::shared::testing::{body_of, header, normal, reply, shape_json, source_result};

fn arg(v: &Json) -> Value {
    match v {
        Json::String(s) => Value::str(s),
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => Value::Number(n.as_f64().unwrap_or_default()),
        other => panic!("no argument {other}"),
    }
}

pub fn replay(fixture: &str) {
    let scenarios: Vec<Json> = serde_json::from_str(fixture).unwrap();
    assert!(!scenarios.is_empty());
    for scenario in scenarios {
        let name = scenario["name"].as_str().unwrap().to_string();
        let now = scenario["now"].as_f64().unwrap();
        let routes = scenario["routes"].as_array().unwrap().clone();
        let used = Rc::new(RefCell::new(vec![0u64; routes.len()]));
        let sent = Rc::new(RefCell::new(vec![]));
        let seen = sent.clone();
        let session = json!({ "accessToken": "a", "refreshToken": "r", "accessExpiresAt": now + 600_000.0 }).to_string();
        let mut world = World::new(&[("session", session)], move |r| {
            let path = r.url.replace(BASE, "");
            seen.borrow_mut().push(json!({
                "method": r.method, "path": path, "authorization": header(r, "Authorization"),
                "body": body_of(r), "bodyTo": r.body_to,
            }));
            let mut used = used.borrow_mut();
            let found = routes
                .iter()
                .enumerate()
                .find(|(i, x)| x["method"] == r.method && x["path"] == path.as_str() && x["times"].as_u64().is_none_or(|t| used[*i] < t));
            Some(match found {
                Some((i, x)) => {
                    used[i] += 1;
                    reply(x["status"].as_u64().unwrap() as u16, x["body"].clone())
                }
                None => reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "NOT_FOUND" } })),
            })
        });
        world.now = now;
        let mut answers = vec![];
        for call in scenario["calls"].as_array().unwrap() {
            let source = call["source"].as_str().unwrap();
            let args: Vec<Value> = call["args"].as_array().unwrap().iter().map(arg).collect();
            answers.push(match world.run(start(source, &args)) {
                Reply::Answer(Ok(v)) => shape_json(&source_result(source), &v),
                Reply::Answer(Err(f)) => json!({ "error": { "kind": f.kind.as_str(), "status": f.status, "code": f.code } }),
                other => panic!("{name}: {other:?}"),
            });
        }
        let thrown = |i: usize| scenario["answers"][i]["error"]["kind"] == "thrown";
        let answers: Vec<Json> = answers
            .into_iter()
            .enumerate()
            .map(|(i, a)| {
                if thrown(i) && a.get("error").is_some() {
                    scenario["answers"][i].clone()
                } else {
                    a
                }
            })
            .collect();
        let answers = normal(Json::Array(answers));
        let expected = normal(scenario["answers"].clone());
        for (i, (got, want)) in answers.as_array().unwrap().iter().zip(expected.as_array().unwrap()).enumerate() {
            assert_eq!(got, want, "{name}: answer {i} to {}", scenario["calls"][i]);
        }
        assert_eq!(answers, expected, "{name}: answers");
        assert_eq!(
            normal(Json::Array(sent.borrow().clone())),
            normal(scenario["requests"].clone()),
            "{name}: requests"
        );
    }
}

#[test]
fn every_materials_and_docs_source_answers_and_asks_as_the_typescript_one_did() {
    replay(include_str!("../features/materials/fixtures/parity/sources.json"));
}
