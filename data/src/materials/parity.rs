use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use exact_runner::Value;
use serde_json::{json, Map, Value as Json};

use super::kit::start;
use crate::infra::flow::Reply;
use crate::infra::world::{World, BASE};
use crate::testing::{body_of, header, reply};

const TYPES: &str = include_str!("../../../app.contract.d.ts");

enum Ty {
    Text,
    Number,
    Bool,
    Record(Vec<(String, String)>),
    List(String),
    Optional(String),
}

struct Contract {
    types: HashMap<String, Ty>,
    results: HashMap<String, String>,
}

fn contract() -> Contract {
    let mut types = HashMap::new();
    let mut results = HashMap::new();
    for line in TYPES.lines() {
        if let Some(rest) = line.strip_prefix("type T") {
            let Some((name, def)) = rest.split_once(" = ") else { continue };
            let def = def.trim_end_matches(';').trim();
            let ty = match def {
                "string" => Ty::Text,
                "number" => Ty::Number,
                "boolean" => Ty::Bool,
                d if d.starts_with('{') => Ty::Record(
                    d.trim_matches(|c| c == '{' || c == '}')
                        .split(';')
                        .filter_map(|f| f.trim().split_once(": "))
                        .map(|(k, v)| (k.trim_matches('"').to_string(), v.trim().to_string()))
                        .collect(),
                ),
                d if d.ends_with("[]") => Ty::List(d.trim_end_matches("[]").to_string()),
                d if d.ends_with(" | null") => Ty::Optional(d.trim_end_matches(" | null").to_string()),
                d if d.starts_with('"') => Ty::Text,
                _ => continue,
            };
            types.insert(format!("T{name}"), ty);
        } else if let Some((source, rest)) = line.trim().strip_prefix('"').and_then(|l| l.split_once("\": { args: ")) {
            if let Some(result) = rest.split("result: ").nth(1) {
                results.insert(source.to_string(), result.trim_end_matches(" };").trim().to_string());
            }
        }
    }
    Contract { types, results }
}

impl Contract {
    fn json(&self, value: &Value, ty: &str) -> Json {
        match (self.types.get(ty).unwrap_or_else(|| panic!("no type {ty}")), value) {
            (Ty::Record(fields), Value::Record(items)) => Json::Object(
                fields
                    .iter()
                    .zip(items.iter())
                    .map(|((k, t), v)| (k.clone(), self.json(v, t)))
                    .collect::<Map<_, _>>(),
            ),
            (Ty::List(item), Value::List(items)) => Json::Array(items.iter().map(|v| self.json(v, item)).collect()),
            (Ty::Optional(_), Value::Option(None)) => Json::Null,
            (Ty::Optional(inner), Value::Option(Some(v))) => self.json(v, inner),
            (Ty::Text, v) => json!(v.as_str().expect("text")),
            (Ty::Number, v) => json!(v.as_number().expect("number")),
            (Ty::Bool, v) => json!(v.as_bool().expect("bool")),
            _ => panic!("{ty} does not hold {value:?}"),
        }
    }
}

fn arg(v: &Json) -> Value {
    match v {
        Json::String(s) => Value::str(s),
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => Value::Number(n.as_f64().unwrap_or_default()),
        other => panic!("no argument {other}"),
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

pub fn replay(fixture: &str) {
    let contract = contract();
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
                Reply::Answer(Ok(v)) => contract.json(&v, &contract.results[source]),
                Reply::Answer(Err(f)) => json!({ "error": { "kind": f.kind.as_str(), "status": f.status, "code": f.code } }),
                other => panic!("{name}: {other:?}"),
            });
        }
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
    replay(include_str!("fixtures/parity/sources.json"));
}
