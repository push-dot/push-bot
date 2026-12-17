use std::collections::BTreeMap;

use exact_runner::{Request, Value};
use serde_json::{json, Value as Json};

use super::{shape, start};
use crate::app::runtime::Start;
use crate::app::world::{World, BASE};
use crate::shapes::{self, ContractValue};
use crate::shared::testing::{header, reply};

const FIXTURE: &str = include_str!("../fixtures/parity.json");

fn arg(value: &Json) -> Value {
    match value {
        Json::String(s) => Value::str(s),
        Json::Bool(b) => Value::Bool(*b),
        Json::Null => Value::Option(None),
        subscription => {
            let apple = &subscription["apple"];
            Value::some(
                shapes::PushSubscription {
                    android: None,
                    apple: apple.is_object().then(|| shapes::ApplePushSubscription {
                        app_id: apple["appId"].as_str().unwrap_or_default().into(),
                        device_token: apple["deviceToken"].as_str().unwrap_or_default().into(),
                        environment: apple["environment"].as_str().map(Into::into),
                        installation_id: apple["installationId"].as_str().unwrap_or_default().into(),
                    }),
                }
                .to_value(),
            )
        }
    }
}

fn answer_json(source: &str, value: &Value) -> Json {
    match source {
        "access" => {
            let a = shapes::Access::from_value(value).unwrap();
            json!({ "kind": a.kind.as_str(), "step": a.step, "inviteFailed": a.invite_failed })
        }
        "sendCode" | "verifyCode" => {
            let p = shapes::PhoneReply::from_value(value).unwrap();
            json!({ "ok": p.ok, "kind": p.kind, "message": p.message, "retryAfterSec": p.retry_after_sec })
        }
        "agreeTerms" => {
            let a = shapes::AgreeReply::from_value(value).unwrap();
            json!({ "ok": a.ok, "message": a.message })
        }
        "recheck" | "signOut" => json!({ "ok": shapes::Done::from_value(value).unwrap().ok }),
        "openLink" => json!({ "path": shapes::Opened::from_value(value).unwrap().path }),
        "pushRegister" => json!({ "token": shapes::PushRegistered::from_value(value).unwrap().token }),
        other => panic!("no parity shape for {other}"),
    }
}

fn route(routes: Vec<Json>) -> impl FnMut(&Request) -> Option<exact_runner::Outcome> {
    move |r| {
        let path = r.url.replace(BASE, "");
        let auth = header(r, "Authorization");
        let matches = |x: &&Json, with_auth: bool| {
            x["method"] == r.method
                && x["path"] == path.as_str()
                && if with_auth {
                    x["authorization"].as_str() == auth && auth.is_some()
                } else {
                    x["authorization"].is_null()
                }
        };
        let found = routes.iter().find(|x| matches(x, true)).or_else(|| routes.iter().find(|x| matches(x, false)));
        Some(match found {
            Some(x) => reply(x["status"].as_u64().unwrap() as u16, x["body"].clone()),
            None => reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "NOT_FOUND" } })),
        })
    }
}

fn normal(value: Json) -> Json {
    match value {
        Json::Number(n) => n.as_f64().filter(|f| f.fract() == 0.0).map_or(Json::Number(n), |f| json!(f as i64)),
        Json::Array(items) => Json::Array(items.into_iter().map(normal).collect()),
        Json::Object(fields) => Json::Object(fields.into_iter().map(|(k, v)| (k, normal(v))).collect()),
        other => other,
    }
}

#[test]
fn every_auth_source_answers_and_asks_as_the_typescript_one_did() {
    let scenarios: Vec<Json> = serde_json::from_str(FIXTURE).unwrap();
    for scenario in scenarios {
        let name = scenario["name"].as_str().unwrap();
        let secrets: Vec<(&str, String)> = scenario["secrets"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str().unwrap().to_string()))
            .collect();
        let mut world = World::new(&secrets, route(scenario["routes"].as_array().unwrap().clone()));
        let mut answers = vec![];
        for call in scenario["calls"].as_array().unwrap() {
            let source = call["source"].as_str().unwrap();
            let args: Vec<Value> = call["args"].as_array().unwrap().iter().map(arg).collect();
            let answer = match start(&mut world.app, &mut world.store, source, &args).expect("an auth source") {
                Ok(Start::Now(value)) => Ok(value),
                Ok(Start::Flow(flow)) => {
                    let id = world.spawn_boxed(flow);
                    world.settle();
                    shape(world.done.remove(&id).expect("the flow finished"))
                }
                Err(error) => Err(error),
            };
            answers.push(match answer {
                Ok(value) => answer_json(source, &value),
                Err(exact_runner::DataError::Failed(_, _, message)) => json!({ "error": message }),
                Err(other) => panic!("{name}: {other:?}"),
            });
        }
        assert_eq!(normal(Json::Array(answers)), normal(scenario["answers"].clone()), "{name}: answers");
        let requests: Vec<Json> = world
            .calls
            .iter()
            .map(|c| {
                let auth = c.headers.iter().find(|(n, _)| n == "Authorization").map(|(_, v)| v.clone());
                json!({ "method": c.method, "path": c.path, "authorization": auth, "body": c.body })
            })
            .collect();
        assert_eq!(normal(Json::Array(requests)), normal(scenario["requests"].clone()), "{name}: requests");
        let kept: BTreeMap<String, Json> = ["session", "invite", "push-token"]
            .iter()
            .filter_map(|n| world.store.get(n).map(|v| (n.to_string(), json!(v))))
            .collect();
        assert_eq!(json!(kept), scenario["secretsAfter"], "{name}: secrets");
    }
}
