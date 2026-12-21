use exact_data::crypto::{digest, format_uuid, Sha};
use exact_runner::{FailureKind, Outcome, Request, Response, Store};
use serde_json::Value;

use super::constants::{
    ACCEPT_HEADER, API_PATH, AUTHORIZATION_HEADER, CLIENT_APP, CLIENT_APP_HEADER, CLIENT_VERSION_HEADER, CONTENT_TYPE_HEADER, IDEMPOTENCY_KEY_HEADER,
    JSON_TYPE, NETWORK_ERROR_MESSAGE, SESSION_SECRET, STREAM_SUFFIX,
};
use super::envelope::unwrap;
use crate::shared::api::errors::{aborted_failure, failure_from, malformed_failure, network_failure, ApiFailure};
use crate::shared::utils::constants::{HTTP_NO_CONTENT, HTTP_UNAUTHORIZED, REQUEST_FAILED};
use crate::shared::utils::version::DEFAULT_APP_VERSION;

pub mod body;

pub const API_ORIGIN: &str = env!("PUSH_BOT_API_ORIGIN");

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
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Send(Request),
    Refresh(String),
    Done(Result<Response, ApiFailure>),
}

#[derive(Debug, Clone)]
pub struct Exchange {
    method: Method,
    path: String,
    options: Options,
    retried: bool,
    sent: Option<String>,
    refused: Option<Response>,
    version: String,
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
        Err(failure_from(response.status, json_of(&response.body).as_ref(), REQUEST_FAILED))
    }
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
            method,
            path: path.into(),
            options,
            retried: false,
            sent: None,
            refused: None,
            version: DEFAULT_APP_VERSION.into(),
        }
    }

    pub fn send(&mut self, base: &str, token: Option<&str>) -> Request {
        self.send_inner(base, token)
    }

    pub fn send_with_version(&mut self, base: &str, token: Option<&str>, version: &str) -> Request {
        self.version = version.into();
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
        ];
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
        Request {
            method: self.method.as_str().into(),
            headers: merged(defaults, &o.headers),
            body,
            body_from: o.body_from.clone(),
            body_to: o.body_to.clone(),
            ..Request::get(&url_of(base, &self.path, &o.query))
        }
    }

    pub fn landed(&mut self, outcome: Outcome) -> Step {
        match outcome {
            Outcome::Response(response) => match (&self.sent, response.status) {
                (Some(token), HTTP_UNAUTHORIZED) if !self.retried => {
                    let token = token.clone();
                    self.refused = Some(response);
                    Step::Refresh(token)
                }
                _ => Step::Done(checked(response)),
            },
            Outcome::Failed {
                kind: FailureKind::Aborted, ..
            } => Step::Done(Err(aborted_failure())),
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
