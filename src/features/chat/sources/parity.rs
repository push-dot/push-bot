use exact_runner::Value;
use serde_json::{json, Value as Json};

use super::{shape, start};
use crate::app::runtime::Start;
use crate::app::world::{World, BASE};
use crate::shapes::{self, ContractValue};
use crate::shared::testing::{fixture_arg, fixture_route, normal, shape_json, source_result};

const FIXTURE: &str = include_str!("../fixtures/parity.json");
const NOW: f64 = 1_796_266_800_000.0;

fn event(e: &Json) -> exact_runner::Outcome {
    match (e["type"].as_str(), e["kind"].as_str()) {
        (Some("message"), _) => exact_runner::Outcome::Message(exact_runner::Message {
            event: "message".into(),
            data: e["data"].as_str().unwrap_or_default().into(),
            ..exact_runner::Message::default()
        }),
        (_, Some("Response")) => {
            let body = e["data"].as_str().map(|d| serde_json::from_str(d).unwrap_or_default()).unwrap_or(Json::Null);
            crate::shared::testing::reply(e["status"].as_u64().unwrap_or_default() as u16, body)
        }
        _ => exact_runner::Outcome::Failed {
            kind: exact_runner::FailureKind::Network,
            message: e["message"].as_str().unwrap_or_default().into(),
        },
    }
}

fn arg(value: &Json) -> Value {
    match value {
        Json::Array(items) if items.iter().all(Json::is_string) => Value::list(items.iter().map(fixture_arg).collect()),
        Json::Array(items) => Value::list(
            items
                .iter()
                .map(|i| {
                    shapes::ReviewLine {
                        sign: i["sign"].as_str().unwrap_or_default().into(),
                        text: i["text"].as_str().unwrap_or_default().into(),
                    }
                    .to_value()
                })
                .collect(),
        ),
        other => fixture_arg(other),
    }
}

fn flat(value: Json) -> Json {
    match value {
        Json::Array(items) => Json::Array(items.into_iter().map(flat).collect()),
        Json::Object(mut fields) => {
            fields.remove("history");
            fields.remove("listed");
            fields.remove("reading");
            fields.remove("unread");
            if fields.contains_key("parts") && fields.get("depth") == Some(&json!(0)) {
                fields.remove("depth");
            }
            Json::Object(fields.into_iter().map(|(k, v)| (k, flat(v))).collect())
        }
        other => other,
    }
}

#[test]
fn every_chat_source_answers_and_asks_as_the_typescript_one_did() {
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
        if let Some(text) = scenario["clipboard"].as_str().map(str::to_string) {
            world.native = Box::new(move |_| Some(crate::shared::testing::reply(200, json!(text))));
        }
        if ["chat-staging-and-drafts", "chat-attach-refused"].iter().any(|name| scenario["name"] == *name) {
            let read = json!({"ok": true, "pageCount": 1, "pages": [{"index": 0, "chars": 100, "picture": false, "text": "readable"}]});
            world.native = Box::new(move |_| Some(crate::shared::testing::reply(200, read.clone())));
        }
        let mut answers = vec![];
        let mut streams: Vec<u64> = vec![];
        for call in scenario["calls"].as_array().unwrap() {
            let source = call["source"].as_str().unwrap();
            if source == "@clearSession" {
                world.app.auth.sessions.clear(&mut world.store).unwrap();
                continue;
            }
            if source == "@signIn" {
                let next = json!({ "accessToken": "next", "refreshToken": "r2", "accessExpiresAt": NOW + 600_000.0 });
                world.store.set("session", &next.to_string()).unwrap();
                continue;
            }
            if source == "@deliver" {
                let id = streams[call["args"][0].as_u64().unwrap() as usize];
                world.deliver(id, event(&call["args"][1]));
                world.settle();
                continue;
            }
            if source == "@mentions" {
                let ask = |world: &mut World, source: &str, args: &[Value]| -> Value {
                    match start(&mut world.app, &mut world.store, source, args).unwrap().unwrap() {
                        Start::Now(value) => value,
                        Start::Flow(flow) => {
                            let id = world.spawn_boxed(flow);
                            world.settle();
                            shape(world.done.remove(&id).expect("finished")).expect("an answer")
                        }
                    }
                };
                let at = ask(&mut world, "chatMentionAt", &[arg(&call["args"][0])]);
                let at = shapes::MentionAt::from_value(&at).unwrap();
                let view = if at.open {
                    let lists = ask(&mut world, "chatMentionLists", &[Value::str("b1")]);
                    ask(&mut world, "chatMentions", &[Value::str(&at.query), lists])
                } else {
                    shapes::MentionView::default().to_value()
                };
                answers.push(shape_json("MentionView", &view));
                continue;
            }
            if source == "@together" {
                let ids: Vec<u64> = call["args"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|t| {
                        let args: Vec<Value> = t["args"].as_array().unwrap().iter().map(arg).collect();
                        match start(&mut world.app, &mut world.store, t["source"].as_str().unwrap(), &args).unwrap().unwrap() {
                            Start::Flow(flow) => world.spawn_boxed(flow),
                            Start::Now(_) => panic!("together asks flows"),
                        }
                    })
                    .collect();
                world.settle();
                for (id, t) in ids.into_iter().zip(call["args"].as_array().unwrap()) {
                    let value = shape(world.done.remove(&id).expect("finished")).expect("an answer");
                    answers.push(shape_json(&source_result(t["source"].as_str().unwrap()), &value));
                }
                continue;
            }
            if source == "@advance" {
                world.now += call["args"][0].as_f64().unwrap_or_default();
                continue;
            }
            if source == "@push" {
                let id = *streams.last().expect("a stream is open");
                world.deliver(id, event(&call["args"][0]));
                world.settle();
                let reply = world
                    .done
                    .get(&id)
                    .or_else(|| world.emitted.get(&id).and_then(|e| e.last()))
                    .expect("the stream answered")
                    .clone();
                answers.push(shape_json("ChatView", &shape(reply).expect("a view")));
                continue;
            }
            let args: Vec<Value> = call["args"].as_array().unwrap().iter().map(arg).collect();
            let answer = match start(&mut world.app, &mut world.store, source, &args).expect("a chat source") {
                Ok(Start::Now(value)) => Ok(value),
                Ok(Start::Flow(flow)) => {
                    let id = world.spawn_boxed(flow);
                    world.settle();
                    match world.done.remove(&id) {
                        Some(reply) => shape(reply),
                        None => {
                            streams.push(id);
                            answers.push(json!({ "pending": true }));
                            continue;
                        }
                    }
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
            assert_eq!(flat(normal(got.clone())), normal(want.clone()), "{name}: answer {i}");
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
