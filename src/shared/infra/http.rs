use exact_data::crypto::{digest, format_uuid, Sha};
use exact_runner::{FailureKind, Outcome, Request, Response, Store, MAX_BODY_TO_BYTES};
use serde_json::Value;

use super::constants::{
    ACCEPT_HEADER, ACCEPT_LANGUAGE_HEADER, API_PATH, AUTHORIZATION_HEADER, CLIENT_APP, CLIENT_APP_HEADER, CLIENT_VERSION_HEADER, CONTENT_TYPE_HEADER,
    IDEMPOTENCY_KEY_HEADER, JSON_TYPE, NETWORK_ERROR_MESSAGE, READ_TIMEOUT_MS, SESSION_SECRET, SLOW_READ_TIMEOUT_MS, STREAM_SUFFIX, TIME_ZONE_HEADER,
    TRANSFER_REPLY_MAX_BYTES,
};
use super::envelope::unwrap;
use super::route::{Way, CONNECT_MS};
use crate::shared::api::errors::{aborted_failure, failure_from, malformed_failure, network_failure, user_message_of, ApiFailure};
use crate::shared::utils::constants::{BODY_FROM_OPTION, BODY_REFUSED, HTTP_NO_CONTENT, HTTP_UNAUTHORIZED, REQUEST_FAILED};
use crate::shared::utils::version::DEFAULT_APP_VERSION;

pub mod body;

pub const API_ORIGIN: &str = env!("PUSH_BOT_API_ORIGIN");
pub const SHORT_ORIGIN: &str = env!("PUSH_BOT_API_SHORT_ORIGIN");

const MAX_READ_RETRIES: u8 = 2;
const RETRY_AFTER_MAX_SEC: u64 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Patch,
    Put,
    Delete,
}

impl Method {
    pub const fn as_str(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Patch => "PATCH",
            Method::Put => "PUT",
            Method::Delete => "DELETE",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Options {
    pub query: Vec<(String, String)>,
    pub body: Option<Value>,
    pub bytes: Option<Vec<u8>>,
    pub headers: Vec<(String, String)>,
    pub body_from: Option<String>,
    pub body_to: Option<String>,
    pub timeout_ms: Option<u32>,
    pub independent: Option<u32>,
}

#[allow(clippy::large_enum_variant, reason = "made and read once per request, so a box would only add an allocation")]
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Send(Request),
    Refresh(String),
    Wait(u64),
    Done(Result<Response, ApiFailure>),
}

#[derive(Debug, Clone)]
pub struct Exchange {
    pub intent: Option<String>,
    pub lead: Option<u64>,
    pub way: Way,
    method: Method,
    path: String,
    options: Options,
    retried: bool,
    retries: u8,
    sent: Option<String>,
    refused: Option<Response>,
    version: String,
    language: String,
    time_zone: String,
    sign_in: u64,
}

#[cfg(not(target_arch = "wasm32"))]
pub fn request_keys() -> impl FnMut(&Store) -> String {
    |store: &Store| exact_data::crypto::random_uuid(store).unwrap_or_else(|_| request_key(store, 0))
}

#[cfg(target_arch = "wasm32")]
pub fn request_keys() -> impl FnMut(&Store) -> String {
    let mut drawn = 0u64;
    move |store: &Store| {
        drawn += 1;
        request_key(store, drawn)
    }
}

pub fn request_key(store: &Store, drawn: u64) -> String {
    let session = store.read(SESSION_SECRET).ok().flatten().unwrap_or_default();
    let seed = format!("{}:{}:{drawn}:{session}", store.epoch_at_zero(), store.clock_ms());
    let digest = digest(Sha::Sha256, seed.as_bytes());
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    format_uuid(bytes)
}

pub fn base_url(origin: &str) -> String {
    format!("{origin}{API_PATH}")
}

const SECRETS_PATH: &str = "vault/secrets";

pub fn needs_idempotency_key(method: Method, path: &str) -> bool {
    method == Method::Post && !path.ends_with(STREAM_SUFFIX) && path.trim_start_matches('/') != SECRETS_PATH
}

fn form_encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => (b as char).to_string(),
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn search_of(query: &[(String, String)]) -> String {
    let pairs: Vec<String> = query
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(key, value)| format!("{}={}", form_encode(key), form_encode(value)))
        .collect();
    if pairs.is_empty() {
        String::new()
    } else {
        format!("?{}", pairs.join("&"))
    }
}

pub fn url_of(base: &str, path: &str, query: &[(String, String)]) -> String {
    format!("{}/{}{}", base.trim_end_matches('/'), path.trim_start_matches('/'), search_of(query))
}

fn merged(defaults: Vec<(&str, String)>, own: &[(String, String)]) -> Vec<(String, String)> {
    let mut headers: Vec<(String, String)> = defaults.into_iter().map(|(n, v)| (n.to_string(), v)).collect();
    for (name, value) in own {
        match headers.iter_mut().find(|(n, _)| n == name) {
            Some(header) => header.1 = value.clone(),
            None => headers.push((name.clone(), value.clone())),
        }
    }
    headers
}

pub fn json_of(body: &[u8]) -> Option<Value> {
    serde_json::from_slice::<Value>(body).ok().filter(|v| !v.is_null())
}

pub(crate) fn checked(response: Response) -> Result<Response, ApiFailure> {
    if (200..300).contains(&response.status) {
        Ok(response)
    } else {
        let retry_after = retry_after_secs(&response);
        let mut failure = failure_from(response.status, json_of(&response.body).as_ref(), REQUEST_FAILED);
        if let Some(secs) = retry_after {
            failure
                .details
                .get_or_insert_with(serde_json::Map::new)
                .insert("retryAfterSec".into(), Value::from(secs));
        }
        Err(failure)
    }
}

fn has_retry_after(response: &Response) -> bool {
    matches!(response.status, 429 | 503) && response.headers.iter().any(|(name, _)| name.eq_ignore_ascii_case("retry-after"))
}

fn retry_after_secs(response: &Response) -> Option<u64> {
    if response.status != 429 && response.status != 503 {
        return None;
    }
    let raw = response.headers.iter().find(|(name, _)| name.eq_ignore_ascii_case("retry-after"))?.1.trim();
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok()
}

fn retry_after_ms(response: &Response) -> Option<u64> {
    let secs = retry_after_secs(response)?;
    (secs <= RETRY_AFTER_MAX_SEC).then_some(secs * 1000)
}

fn retry_failure(response: Response) -> ApiFailure {
    let body = json_of(&response.body);
    let mut failure = failure_from(response.status, body.as_ref(), REQUEST_FAILED);
    failure.message = user_message_of(body.as_ref()).unwrap_or_else(|| REQUEST_FAILED.into());
    failure
}

impl Exchange {
    pub fn new(method: Method, path: &str, mut options: Options, key: impl FnOnce() -> String) -> Exchange {
        if needs_idempotency_key(method, path) {
            let key = key();
            if !options.headers.iter().any(|(n, _)| n == IDEMPOTENCY_KEY_HEADER) {
                options.headers.insert(0, (IDEMPOTENCY_KEY_HEADER.into(), key));
            }
        }
        Exchange {
            intent: None,
            lead: None,
            way: Way::Present,
            method,
            path: path.into(),
            options,
            retried: false,
            retries: 0,
            sent: None,
            refused: None,
            version: DEFAULT_APP_VERSION.into(),
            language: "en".into(),
            time_zone: String::new(),
            sign_in: 0,
        }
    }

    pub fn at(mut self, sign_in: u64) -> Exchange {
        self.sign_in = sign_in;
        self
    }

    pub fn sign_in(&self) -> u64 {
        self.sign_in
    }

    pub fn method(&self) -> Method {
        self.method
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn options(&self) -> &Options {
        &self.options
    }

    pub fn writes(&self) -> bool {
        self.method != Method::Get
    }

    pub fn slow(&self) -> bool {
        is_slow(&self.path) || self.options.body_to.is_some()
    }

    pub fn may_repeat(&self, outcome: &Outcome) -> bool {
        self.method == Method::Get
            || self.options.headers.iter().any(|(name, _)| name == IDEMPOTENCY_KEY_HEADER)
            || matches!(
                outcome,
                Outcome::Failed {
                    kind: FailureKind::Network,
                    ..
                }
            )
    }

    pub fn free(&mut self, max_bytes: u32) {
        self.options.independent.get_or_insert(max_bytes);
    }

    pub fn send(&mut self, base: &str, token: Option<&str>) -> Request {
        self.send_inner(base, token)
    }

    pub fn send_with_context(&mut self, base: &str, token: Option<&str>, version: &str, language: &str, time_zone: &str) -> Request {
        self.version = version.into();
        self.language = language.into();
        self.time_zone = time_zone.into();
        self.send_inner(base, token)
    }

    fn send_inner(&mut self, base: &str, token: Option<&str>) -> Request {
        let token = token.filter(|t| !t.is_empty());
        self.sent = token.map(str::to_string);
        let o = &self.options;
        let mut defaults = vec![
            (ACCEPT_HEADER, JSON_TYPE.to_string()),
            (CLIENT_APP_HEADER, CLIENT_APP.to_string()),
            (CLIENT_VERSION_HEADER, self.version.clone()),
            (ACCEPT_LANGUAGE_HEADER, self.language.clone()),
        ];
        if !self.time_zone.is_empty() {
            defaults.push((TIME_ZONE_HEADER, self.time_zone.clone()));
        }
        if o.body.is_some() {
            defaults.push((CONTENT_TYPE_HEADER, JSON_TYPE.into()));
        }
        if let Some(token) = token {
            defaults.push((AUTHORIZATION_HEADER, format!("Bearer {token}")));
        }
        let body = match (&o.bytes, &o.body) {
            (Some(bytes), _) => bytes.clone(),
            (None, Some(json)) => json.to_string().into_bytes(),
            (None, None) => Vec::new(),
        };
        let connect = (self.way == Way::Short && self.method == Method::Get && !self.slow()).then_some(CONNECT_MS);
        let request = Request {
            method: self.method.as_str().into(),
            headers: merged(defaults, &o.headers),
            body,
            body_from: o.body_from.clone(),
            body_to: o.body_to.clone(),
            timeout_ms: connect
                .or(o.timeout_ms)
                .or((self.method == Method::Get && o.body_to.is_none()).then(|| read_limit(&self.path))),
            ..Request::get(&url_of(base, &self.path, &o.query))
        };
        let transfer = match (&o.body_to, &o.body_from, &o.bytes) {
            (Some(_), _, _) => Some(MAX_BODY_TO_BYTES),
            (None, None, None) => None,
            _ => Some(TRANSFER_REPLY_MAX_BYTES),
        };
        match o.independent.or(transfer) {
            Some(max_response_bytes) => request.independent_http(max_response_bytes),
            None => request,
        }
    }

    pub fn landed(&mut self, outcome: Outcome) -> Step {
        match outcome {
            Outcome::Response(response) => {
                if response.status == HTTP_UNAUTHORIZED && !self.retried {
                    if let Some(token) = self.sent.clone() {
                        self.refused = Some(response);
                        return Step::Refresh(token);
                    }
                }
                if self.method == Method::Get && self.retries < MAX_READ_RETRIES {
                    if let Some(ms) = retry_after_ms(&response) {
                        self.retries += 1;
                        return Step::Wait(ms);
                    }
                }
                if self.method == Method::Get && (self.retries > 0 || has_retry_after(&response)) {
                    return Step::Done(Err(retry_failure(response)));
                }
                Step::Done(checked(response))
            }
            Outcome::Failed {
                kind: FailureKind::Aborted, ..
            } => Step::Done(Err(aborted_failure())),
            Outcome::Failed {
                kind: FailureKind::Refused,
                message,
            } if message.starts_with(BODY_FROM_OPTION) => Step::Done(Err(ApiFailure {
                code: BODY_REFUSED.into(),
                ..network_failure(&message)
            })),
            Outcome::Failed { message, .. } if !message.is_empty() => Step::Done(Err(network_failure(&message))),
            _ => Step::Done(Err(network_failure(NETWORK_ERROR_MESSAGE))),
        }
    }

    pub fn refreshed(&mut self, base: &str, renewed: bool, token: Option<&str>) -> Step {
        self.refreshed_with(base, renewed, token, None)
    }

    pub fn refreshed_with(&mut self, base: &str, renewed: bool, token: Option<&str>, refusal: Option<ApiFailure>) -> Step {
        self.retried = true;
        let bearer = token.filter(|t| !t.is_empty());
        match (renewed, self.refused.take()) {
            (false, Some(refused)) => Step::Done(match refusal {
                Some(failure) => Err(failure),
                None => checked(refused),
            }),
            (false, None) if self.sent.is_some() && bearer.is_none() => Step::Done(Err(failure_from(HTTP_UNAUTHORIZED, None, REQUEST_FAILED))),
            _ => Step::Send(self.send(base, bearer)),
        }
    }
}

pub fn is_slow(path: &str) -> bool {
    read_limit(path) == SLOW_READ_TIMEOUT_MS
}

fn read_limit(path: &str) -> u32 {
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    match parts.as_slice() {
        ["ai", "jobs", _]
        | ["applications", _]
        | ["applications", _, "sent"]
        | ["bots", _, "transcript"]
        | ["career-evidence", _]
        | ["code", "sessions", _]
        | ["code", "sessions", _, "actions" | "files" | "publish"]
        | ["documents", _]
        | ["documents", _, "versions"]
        | ["documents", _, "versions", _, "diff"]
        | ["integrations", "github", "repos"]
        | ["integrations", "notion", "search"]
        | ["materials", _, _]
        | ["me", "profile", "changes", _]
        | ["sources", _] => SLOW_READ_TIMEOUT_MS,
        _ => READ_TIMEOUT_MS,
    }
}

pub fn data(response: &Response) -> Result<Option<Value>, ApiFailure> {
    with_status(response).map(|(_, data)| data)
}

pub fn with_status(response: &Response) -> Result<(u16, Option<Value>), ApiFailure> {
    if response.status == HTTP_NO_CONTENT {
        return Ok((response.status, None));
    }
    let json = json_of(&response.body).ok_or_else(|| malformed_failure(response.status))?;
    unwrap(json, response.status).map(|data| (response.status, Some(data)))
}

pub fn envelope(response: &Response) -> Result<Value, ApiFailure> {
    if response.status == HTTP_NO_CONTENT {
        return Err(malformed_failure(response.status));
    }
    json_of(&response.body).ok_or_else(|| malformed_failure(response.status))
}

#[cfg(test)]
mod tests;
