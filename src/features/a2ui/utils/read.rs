use serde_json::{Map, Value as Json};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidProp(pub String);

pub type Read<T> = Result<T, InvalidProp>;

pub fn fail<T>(at: &str, expected: &str) -> Read<T> {
    Err(InvalidProp(format!("{at}: expected {expected}")))
}

pub fn string(value: Option<&Json>, at: &str) -> Read<String> {
    match value {
        Some(Json::String(s)) => Ok(s.clone()),
        _ => fail(at, "a string"),
    }
}

pub fn number(value: Option<&Json>, at: &str) -> Read<f64> {
    match value.and_then(Json::as_f64) {
        Some(n) if n.is_finite() => Ok(n),
        _ => fail(at, "a number"),
    }
}

pub fn boolean(value: Option<&Json>, at: &str) -> Read<bool> {
    match value {
        Some(Json::Bool(b)) => Ok(*b),
        _ => fail(at, "a boolean"),
    }
}

pub fn raw<'a>(value: Option<&'a Json>, at: &str) -> Read<&'a Map<String, Json>> {
    match value {
        Some(Json::Object(map)) => Ok(map),
        _ => fail(at, "an object"),
    }
}

pub fn one_of(values: &[&str], value: Option<&Json>, at: &str) -> Read<String> {
    match value.and_then(Json::as_str) {
        Some(s) if values.contains(&s) => Ok(s.to_string()),
        _ => fail(at, &values.join(" | ")),
    }
}

pub fn list<T>(value: Option<&Json>, at: &str, mut item: impl FnMut(&Json, &str) -> Read<T>) -> Read<Vec<T>> {
    match value {
        Some(Json::Array(items)) => items.iter().enumerate().map(|(i, v)| item(v, &format!("{at}[{i}]"))).collect(),
        _ => fail(at, "an array"),
    }
}

pub fn strings(value: Option<&Json>, at: &str) -> Read<Vec<String>> {
    list(value, at, |v, at| string(Some(v), at))
}

pub fn optional<T>(value: Option<&Json>, at: &str, read: impl FnOnce(Option<&Json>, &str) -> Read<T>) -> Read<Option<T>> {
    match value {
        None => Ok(None),
        some => read(some, at).map(Some),
    }
}

pub fn with_default<T>(value: Option<&Json>, at: &str, fallback: T, read: impl FnOnce(Option<&Json>, &str) -> Read<T>) -> Read<T> {
    match value {
        None => Ok(fallback),
        some => read(some, at),
    }
}

pub fn flag(value: Option<&Json>, at: &str) -> Read<bool> {
    with_default(value, at, false, boolean)
}

pub fn opt_string(value: Option<&Json>, at: &str) -> Read<Option<String>> {
    optional(value, at, string)
}

pub fn js_string(value: Option<&Json>) -> String {
    match value {
        None => "undefined".into(),
        Some(Json::Null) => "null".into(),
        Some(Json::String(s)) => s.clone(),
        Some(Json::Bool(b)) => b.to_string(),
        Some(Json::Number(n)) => n.as_f64().map_or_else(|| n.to_string(), |f| f.to_string()),
        Some(Json::Array(items)) => items
            .iter()
            .map(|item| match item {
                Json::Null => String::new(),
                other => js_string(Some(other)),
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Json::Object(_)) => "[object Object]".into(),
    }
}
