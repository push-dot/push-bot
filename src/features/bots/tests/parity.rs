use exact_runner::Value;
use serde_json::{json, Value as Json};

use crate::app::runtime::Start;
use crate::app::world::{World, BASE};
use crate::features::bots::{shape, start};
use crate::shared::testing::{fixture_arg, fixture_route, normal, shape_json, source_result};

const FIXTURE: &str = include_str!("../fixtures/parity.json");
const NOW: f64 = 1_796_266_800_000.0;

#[test]
fn every_bots_source_answers_and_asks_as_the_typescript_one_did() {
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
            let args: Vec<Value> = call["args"].as_array().unwrap().iter().map(fixture_arg).collect();
            let answer = match start(&mut world.app, &mut world.store, source, &args).expect("a bots source") {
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
