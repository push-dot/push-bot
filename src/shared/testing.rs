use exact_runner::Store;

pub const GRANTS: &str = "secret.keep session\nsecret.keep admitted\nsecret.keep invite\nsecret.keep push-token\nsecret.keep notice\nsecret.keep transfer-notice\nsecret.keep legal\nsecret.keep terms-seen";

pub fn store(kept: &[(&str, &str)]) -> Store {
    Store::new(GRANTS, kept.iter().map(|(name, value)| (name.to_string(), value.as_bytes().to_vec())))
}

#[test]
fn a_fake_store_keeps_what_it_was_given_and_refuses_ungranted_names() {
    let mut s = store(&[("session", "{}")]);
    assert_eq!(s.get("session"), Some("{}"));
    assert!(s.set("invite", "abc").is_ok());
    assert_eq!(s.get("invite"), Some("abc"));
    assert!(s.set("elsewhere", "x").is_err());
}

pub fn reply(status: u16, body: serde_json::Value) -> exact_runner::Outcome {
    exact_runner::Outcome::Response(exact_runner::Response {
        status,
        headers: vec![],
        body: if body.is_null() { vec![] } else { body.to_string().into_bytes() },
    })
}

pub fn offline(message: &str) -> exact_runner::Outcome {
    exact_runner::Outcome::Failed {
        kind: exact_runner::FailureKind::Network,
        message: message.into(),
    }
}

pub fn header<'a>(request: &'a exact_runner::Request, name: &str) -> Option<&'a str> {
    request.headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
}

pub fn body_of(request: &exact_runner::Request) -> serde_json::Value {
    serde_json::from_slice(&request.body).unwrap_or_default()
}

fn shape_fields() -> &'static std::collections::HashMap<String, Vec<(String, String)>> {
    static FIELDS: std::sync::OnceLock<std::collections::HashMap<String, Vec<(String, String)>>> = std::sync::OnceLock::new();
    FIELDS.get_or_init(|| {
        let types = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../app.contract.d.ts")).expect("bun run types writes app.contract.d.ts");
        types
            .lines()
            .filter_map(|line| {
                let (name, body) = line.strip_prefix("//   ")?.split_once(" = { ")?;
                let fields = body
                    .strip_suffix(" }")?
                    .split("; ")
                    .filter_map(|f| f.split_once(": ").map(|(n, t)| (n.trim_matches('"').to_string(), t.to_string())))
                    .collect();
                Some((name.to_string(), fields))
            })
            .collect()
    })
}

pub fn shape_json(kind: &str, value: &exact_runner::Value) -> serde_json::Value {
    use exact_runner::Value;
    use serde_json::json;
    let kind = kind.trim();
    if let Some(inner) = kind.strip_suffix(" | null") {
        return match value {
            Value::Option(Some(v)) => shape_json(inner, v),
            Value::Option(None) => serde_json::Value::Null,
            v => shape_json(inner, v),
        };
    }
    if let Some(inner) = kind.strip_suffix("[]") {
        return match value {
            Value::List(items) => items.iter().map(|v| shape_json(inner, v)).collect(),
            _ => json!([]),
        };
    }
    match value {
        Value::Number(n) if n.fract() == 0.0 => json!(*n as i64),
        Value::Number(n) => json!(n),
        Value::Bool(b) => json!(b),
        Value::Record(items) => {
            let fields = shape_fields().get(kind).unwrap_or_else(|| panic!("no shape {kind} in app.contract.d.ts"));
            fields
                .iter()
                .zip(items.iter())
                .map(|((name, t), v)| (name.clone(), shape_json(t, v)))
                .collect::<serde_json::Map<_, _>>()
                .into()
        }
        Value::Option(None) | Value::Unit => serde_json::Value::Null,
        Value::Option(Some(v)) => shape_json(kind, v),
        v => json!(v.as_str().unwrap_or_default()),
    }
}

pub fn source_result(source: &str) -> String {
    let types = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../app.contract.d.ts")).expect("bun run types writes app.contract.d.ts");
    types
        .lines()
        .find_map(|l| {
            l.strip_prefix(&format!("//   {source}: (args: "))
                .and_then(|rest| rest.rsplit_once(") => "))
                .map(|(_, t)| t.to_string())
        })
        .unwrap_or_else(|| panic!("no source {source} in app.contract.d.ts"))
}

pub fn normal(value: serde_json::Value) -> serde_json::Value {
    use serde_json::Value as Json;
    match value {
        Json::Number(n) => n.as_f64().filter(|f| f.fract() == 0.0).map_or(Json::Number(n), |f| serde_json::json!(f as i64)),
        Json::Array(items) => Json::Array(items.into_iter().map(normal).collect()),
        Json::Object(fields) => Json::Object(fields.into_iter().map(|(k, v)| (k, normal(v))).collect()),
        other => other,
    }
}

pub fn fixture_route(routes: Vec<serde_json::Value>, base: &'static str) -> impl FnMut(&exact_runner::Request) -> Option<exact_runner::Outcome> {
    move |r| {
        let path = r.url.replace(base, "");
        let auth = header(r, "Authorization");
        let matches = |x: &&serde_json::Value, with_auth: bool| {
            x["method"] == r.method.as_str()
                && x["path"] == path.as_str()
                && if with_auth {
                    auth.is_some() && x["authorization"].as_str() == auth
                } else {
                    x["authorization"].is_null()
                }
        };
        let found = routes.iter().find(|x| matches(x, true)).or_else(|| routes.iter().find(|x| matches(x, false)));
        Some(match found {
            Some(x) if x["offline"] == true => offline("offline"),
            Some(x) => reply(x["status"].as_u64().unwrap_or(200) as u16, x["body"].clone()),
            None => reply(404, serde_json::json!({ "error": { "code": "NOT_FOUND", "message": "NOT_FOUND" } })),
        })
    }
}

pub fn fixture_arg(value: &serde_json::Value) -> exact_runner::Value {
    match value {
        serde_json::Value::String(s) => exact_runner::Value::str(s),
        serde_json::Value::Bool(b) => exact_runner::Value::Bool(*b),
        serde_json::Value::Number(n) => exact_runner::Value::Number(n.as_f64().unwrap_or_default()),
        _ => exact_runner::Value::Option(None),
    }
}
