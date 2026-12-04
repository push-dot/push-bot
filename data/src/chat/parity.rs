use exact_runner::Value;
use serde_json::{json, Value as Json};

use super::{shape, start};
use crate::infra::runtime::Start;
use crate::infra::world::{World, BASE};
use crate::shapes::{self, ContractValue};
use crate::testing::{fixture_arg, fixture_route, normal, shape_json, source_result};

const FIXTURE: &str = include_str!("fixtures/parity.json");
const NOW: f64 = 1_796_266_800_000.0;

fn arg(value: &Json) -> Value {
    match value {
        Json::Array(items) if items.iter().all(Json::is_string) => Value::list(items.iter().map(fixture_arg).collect()),
        Json::Array(items) => Value::list(
            items
                .iter()
                .map(|i| match (i.get("sign"), i.get("path")) {
                    (Some(_), _) => shapes::ReviewLine {
                        sign: i["sign"].as_str().unwrap_or_default().into(),
                        text: i["text"].as_str().unwrap_or_default().into(),
                    }
                    .to_value(),
                    _ => shapes::A2uiEdit {
                        path: i["path"].as_str().unwrap_or_default().into(),
                        kind: i["kind"].as_str().unwrap_or_default().into(),
                        value: i["value"].as_str().unwrap_or_default().into(),
                    }
                    .to_value(),
                })
                .collect(),
        ),
        other => fixture_arg(other),
    }
}

#[test]
fn every_simple_chat_source_answers_and_asks_as_the_typescript_one_did() {
    let scenarios: Vec<Json> = serde_json::from_str(FIXTURE).unwrap();
    for scenario in scenarios {
        let name = scenario["name"].as_str().unwrap();
        let secrets: Vec<(&str, String)> = scenario["secrets"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str().unwrap().to_string()))
            .collect();
        let mut world = World::new(&secrets, fixture_route(scenario["routes"].as_array().unwrap().clone(), BASE));
        world.now = NOW;
        let mut answers = vec![];
        for call in scenario["calls"].as_array().unwrap() {
            let source = call["source"].as_str().unwrap();
            if source == "@clearSession" {
                world.app.auth.sessions.clear(&mut world.store).unwrap();
                continue;
            }
            let args: Vec<Value> = call["args"].as_array().unwrap().iter().map(arg).collect();
            let answer = match start(&mut world.app, &mut world.store, source, &args).expect("a chat source") {
                Ok(Start::Now(value)) => Ok(value),
                Ok(Start::Flow(flow)) => {
                    let id = world.spawn_boxed(flow);
                    world.settle();
                    shape(world.done.remove(&id).expect("the flow finished"))
                }
                Err(error) => Err(error),
            };
            answers.push(match answer {
                Ok(value) => shape_json(&source_result(source), &value),
                Err(exact_runner::DataError::Failed(_, _, message)) => json!({ "error": message }),
                Err(other) => panic!("{name}: {other:?}"),
            });
        }
        assert_eq!(answers.len(), scenario["answers"].as_array().unwrap().len(), "{name}: answer count");
        for (i, (got, want)) in answers.iter().zip(scenario["answers"].as_array().unwrap()).enumerate() {
            assert_eq!(normal(got.clone()), normal(want.clone()), "{name}: answer {i}");
        }
        let requests: Vec<Json> = world
            .calls
            .iter()
            .map(|c| {
                let auth = c.headers.iter().find(|(n, _)| n == "Authorization").map(|(_, v)| v.clone());
                json!({ "method": c.method, "path": c.path, "authorization": auth, "body": c.body })
            })
            .collect();
        assert_eq!(normal(Json::Array(requests)), normal(scenario["requests"].clone()), "{name}: requests");
    }
}
