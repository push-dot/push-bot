use exact_runner::Request;
use serde_json::Value as Json;

use crate::app::flow::Need;
use crate::shared::infra::http::{Method, Options};
use crate::shared::utils::sensitive::mask;
use crate::shared::utils::text::encode_uri_component;

pub const LEFT_OUT_PATHS: [&str; 7] = [
    "billing/",
    "vault/secret",
    "me/code-keys/",
    "me/devices",
    "me/contact/phone",
    "me/bot-access/redeem",
    AUTH_PATHS,
];
const AUTH_PATHS: &str = "auth/";
const ACCOUNT_PATH: &str = "me";
const NAME_KEYS: [&str; 5] = ["name", "displayName", "fullName", "givenName", "familyName"];
const LEFT_OUT_KEYS: [&str; 8] = ["id", "ids", "key", "token", "cursor", "signature", "hash", "base64"];
const LEFT_OUT_SUFFIXES: [&str; 8] = ["Id", "Ids", "Key", "Token", "Cursor", "Signature", "Hash", "Base64"];
const QUERY_WORDS: [&str; 4] = ["q", "query", "search", "url"];
const FILE_NAME_HEADER: &str = "X-File-Name";

pub fn masked(need: Need, now: f64) -> Need {
    match need {
        Need::Api(method, path, options) => {
            let options = masked_options(method, &path, options, now);
            Need::Api(method, path, options)
        }
        Need::All(calls) => Need::All(
            calls
                .into_iter()
                .map(|(method, path, options)| {
                    let options = masked_options(method, &path, options, now);
                    (method, path, options)
                })
                .collect(),
        ),
        Need::Stream(request) => Need::Stream(masked_stream(request, now)),
        Need::StreamTimed(request, ms) => Need::StreamTimed(masked_stream(request, now), ms),
        other => other,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Reach {
    Everything,
    NamesOnly,
    Nothing,
}

fn reach(method: Method, path: &str) -> Reach {
    let path = path.trim_start_matches('/');
    if method == Method::Delete && path == ACCOUNT_PATH {
        return Reach::Nothing;
    }
    match LEFT_OUT_PATHS.iter().find(|left| path.starts_with(*left)) {
        Some(&AUTH_PATHS) => Reach::NamesOnly,
        Some(_) => Reach::Nothing,
        None => Reach::Everything,
    }
}

fn left_out_key(key: &str) -> bool {
    LEFT_OUT_KEYS.contains(&key) || LEFT_OUT_SUFFIXES.iter().any(|suffix| key.ends_with(suffix))
}

fn walk(value: &mut Json, reach: Reach, named: bool, now: f64) {
    match value {
        Json::String(text) if reach == Reach::Everything || named => *text = mask(text, now).text,
        Json::Array(items) => items.iter_mut().for_each(|item| walk(item, reach, named, now)),
        Json::Object(map) => {
            for (key, item) in map.iter_mut() {
                if !left_out_key(key) {
                    walk(item, reach, named || NAME_KEYS.contains(&key.as_str()), now);
                }
            }
        }
        _ => {}
    }
}

fn masked_options(method: Method, path: &str, mut options: Options, now: f64) -> Options {
    let reach = reach(method, path);
    if reach == Reach::Nothing {
        return options;
    }
    if let Some(body) = options.body.as_mut() {
        walk(body, reach, false, now);
    }
    for (name, value) in options.query.iter_mut() {
        if QUERY_WORDS.contains(&name.as_str()) {
            *value = mask(value, now).text;
        }
    }
    for (name, value) in options.headers.iter_mut() {
        if name == FILE_NAME_HEADER {
            let plain: String = url::form_urlencoded::parse(format!("n={value}").as_bytes())
                .map(|(_, plain)| plain.into_owned())
                .collect();
            *value = encode_uri_component(&mask(&plain, now).text);
        }
    }
    options
}

fn masked_stream(mut request: Request, now: f64) -> Request {
    if let Ok(mut body) = serde_json::from_slice::<Json>(&request.body) {
        walk(&mut body, Reach::Everything, false, now);
        request.body = body.to_string().into_bytes();
    }
    request
}
