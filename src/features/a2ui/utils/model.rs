use serde_json::{Map, Value as Json};

use crate::features::a2ui::types::{Dyn, Selection, TodoItem};

fn tokens_of(pointer: &str) -> Vec<String> {
    let all: Vec<&str> = pointer.split('/').skip(1).collect();
    let last = all.len().saturating_sub(1);
    all.iter()
        .enumerate()
        .filter(|(i, token)| !token.is_empty() || *i < last)
        .map(|(_, token)| token.replace("~1", "/").replace("~0", "~"))
        .collect()
}

fn index_of(token: &str) -> Option<usize> {
    if token.is_empty() || !token.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(token.parse().unwrap_or(usize::MAX))
}

fn step<'a>(value: Option<&'a Json>, token: &str) -> Option<&'a Json> {
    match value? {
        Json::Array(items) => items.get(index_of(token)?),
        Json::Object(map) => map.get(token),
        _ => None,
    }
}

pub fn read_pointer<'a>(model: &'a Json, pointer: &str) -> Option<&'a Json> {
    tokens_of(pointer).iter().fold(Some(model), |value, token| step(value, token))
}

fn write_at(target: Option<&Json>, tokens: &[String], value: Option<&Json>) -> Option<Json> {
    let Some((token, rest)) = tokens.split_first() else { return value.cloned() };
    if let (Some(Json::Array(items)), Some(at)) = (target, index_of(token)) {
        let items = items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                if i == at {
                    write_at(Some(item), rest, value).unwrap_or(Json::Null)
                } else {
                    item.clone()
                }
            })
            .collect();
        return Some(Json::Array(items));
    }
    let mut record = match target {
        Some(Json::Object(map)) => map.clone(),
        _ => Map::new(),
    };
    match write_at(record.get(token), rest, value) {
        Some(next) => record.insert(token.clone(), next),
        None => record.shift_remove(token),
    };
    Some(Json::Object(record))
}

pub fn write_pointer(model: &Json, pointer: &str, value: Option<&Json>) -> Json {
    match write_at(Some(model), &tokens_of(pointer), value) {
        Some(next @ Json::Object(_)) => next,
        _ => Json::Object(Map::new()),
    }
}

pub fn path_of<T>(value: Option<&Dyn<T>>, fallback: &str) -> String {
    value.and_then(Dyn::path).unwrap_or(fallback).to_string()
}

pub fn resolve_json(value: &Dyn<Json>, model: &Json) -> Option<Json> {
    match value {
        Dyn::Bind(path) => read_pointer(model, path).cloned(),
        Dyn::Lit(json) => Some(json.clone()),
    }
}

pub fn resolve_string(value: Option<&Dyn<String>>, model: &Json) -> Option<String> {
    match value? {
        Dyn::Bind(path) => read_pointer(model, path)?.as_str().map(str::to_string),
        Dyn::Lit(s) => Some(s.clone()),
    }
}

pub fn resolve_boolean(value: Option<&Dyn<bool>>, model: &Json) -> Option<bool> {
    match value? {
        Dyn::Bind(path) => read_pointer(model, path)?.as_bool(),
        Dyn::Lit(b) => Some(*b),
    }
}

pub fn strings_of(value: &Json) -> Option<Vec<String>> {
    value.as_array()?.iter().map(|item| item.as_str().map(str::to_string)).collect()
}

pub fn resolve_strings(value: Option<&Dyn<Vec<String>>>, model: &Json) -> Option<Vec<String>> {
    match value? {
        Dyn::Bind(path) => strings_of(read_pointer(model, path)?),
        Dyn::Lit(items) => Some(items.clone()),
    }
}

pub fn selection_of(value: &Json) -> Option<Selection> {
    value.as_object()?.iter().map(|(k, v)| strings_of(v).map(|ids| (k.clone(), ids))).collect()
}

const TODO_STATES: [&str; 3] = ["done", "running", "waiting"];

fn todo_item(value: &Json) -> Option<TodoItem> {
    let text = value.as_object()?.get("text")?.as_str()?;
    let state = value.get("state")?.as_str().filter(|s| TODO_STATES.contains(s))?;
    Some(TodoItem {
        text: text.into(),
        state: state.into(),
    })
}

pub fn resolve_todo_items(value: &Dyn<Vec<TodoItem>>, model: &Json) -> Vec<TodoItem> {
    match value {
        Dyn::Bind(path) => read_pointer(model, path)
            .and_then(Json::as_array)
            .map(|items| items.iter().filter_map(todo_item).collect())
            .unwrap_or_default(),
        Dyn::Lit(items) => items.clone(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_pointer_reads_nested_keys_array_indexes_and_escaped_tokens() {
        let model = json!({ "a": { "b/c": [10, { "~d": true }] } });
        assert_eq!(read_pointer(&model, "/"), Some(&model));
        assert_eq!(read_pointer(&model, "/a/b~1c/0"), Some(&json!(10)));
        assert_eq!(read_pointer(&model, "/a/b~1c/1/~0d"), Some(&json!(true)));
        assert_eq!(read_pointer(&model, "/a/missing/x"), None);
        assert_eq!(read_pointer(&model, "/toString"), None);
    }

    #[test]
    fn a_write_returns_a_new_model_and_leaves_the_old_one_as_it_was() {
        let model = json!({ "open": true, "selected": { "q": ["a"] }, "list": [1, 2] });
        let next = write_pointer(&model, "/open", Some(&json!(false)));
        let next = write_pointer(&next, "/selected/q", Some(&json!(["b"])));
        let next = write_pointer(&next, "/list/1", Some(&json!(3)));
        assert_eq!(next, json!({ "open": false, "selected": { "q": ["b"] }, "list": [1, 3] }));
        assert_eq!(model, json!({ "open": true, "selected": { "q": ["a"] }, "list": [1, 2] }));
        assert_eq!(write_pointer(&model, "/", Some(&json!({ "x": 1 }))), json!({ "x": 1 }));
        assert_eq!(write_pointer(&model, "/new/deep", Some(&json!(1)))["new"], json!({ "deep": 1 }));
    }

    #[test]
    fn typed_reads_reject_a_bound_value_of_the_wrong_shape() {
        let model = json!({ "flag": "yes", "ids": ["a", 2] });
        assert_eq!(resolve_boolean(Some(&Dyn::Bind("/flag".into())), &model), None);
        assert_eq!(resolve_strings(Some(&Dyn::Bind("/ids".into())), &model), None);
        assert_eq!(resolve_boolean(Some(&Dyn::Lit(true)), &model), Some(true));
    }
}
