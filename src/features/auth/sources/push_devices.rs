use std::collections::VecDeque;

use exact_runner::Store;
use serde_json::{json, Value};

use super::constants::PUSH_APP;
use super::Auth;
use crate::app::App;
use crate::domain::errors::network_failure;
use crate::infra::constants::{NETWORK_ERROR_MESSAGE, PUSH_TOKEN_SECRET};
use crate::infra::flow::{api, data_of, Flow, Got, Need, Next, Reply};
use crate::infra::http::Method;
use crate::infra::secret::kept;

#[derive(Debug, Default)]
pub struct PushDevices {
    sign_in: u64,
    posting: Option<String>,
    queue: VecDeque<u64>,
    next: u64,
}

impl PushDevices {
    fn end_sign_in(&mut self) {
        self.sign_in += 1;
        self.queue.clear();
    }

    pub fn forget(&mut self, store: &mut Store) {
        self.end_sign_in();
        self.posting = None;
        let _ = store.forget(PUSH_TOKEN_SECRET);
    }

    pub fn turn(&self, id: u64) -> bool {
        !self.queue.iter().any(|queued| *queued < id)
    }

    pub fn queued(&self) -> usize {
        self.queue.len()
    }

    pub fn drained(&self, before: u64) -> bool {
        self.queue.iter().all(|id| *id >= before)
    }
}

pub fn encode_component(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn device_of(token: &str) -> String {
    format!("me/devices/{}", encode_component(token))
}

fn platform_of(subscription: &Value) -> Option<&'static str> {
    let present = |name: &str| subscription.get(name).is_some_and(|v| !v.is_null() && v != &Value::Bool(false));
    if present("apple") {
        Some("ios")
    } else if present("android") {
        Some("android")
    } else {
        None
    }
}

#[derive(Debug, Clone, PartialEq)]
enum RegisterStep {
    Start,
    Waiting,
    Exchanging,
    DeletingOld,
    Posting,
}

#[derive(Debug)]
pub struct Register {
    id: u64,
    own: u64,
    subscription: Value,
    token: String,
    step: RegisterStep,
}

impl Register {
    pub fn new(auth: &mut Auth, subscription: Value) -> Register {
        let push = &mut auth.push;
        let id = push.next;
        push.next += 1;
        push.queue.push_back(id);
        Register {
            id,
            own: push.sign_in,
            subscription,
            token: String::new(),
            step: RegisterStep::Start,
        }
    }

    fn finish(&self, auth: &mut Auth, result: Result<String, crate::domain::errors::ApiFailure>) -> Next {
        auth.push.queue.retain(|id| *id != self.id);
        Next::Done(Reply::Registered(result))
    }

    fn post(&mut self, auth: &mut Auth) -> Next {
        auth.push.posting = Some(self.token.clone());
        self.step = RegisterStep::Posting;
        let platform = platform_of(&self.subscription).unwrap_or_default();
        api(
            Method::Post,
            "me/devices",
            Some(json!({ "token": self.token, "platform": platform, "app": PUSH_APP })),
        )
    }
}

impl Flow for Register {
    fn cancel(&mut self, app: &mut App) {
        let auth = &mut app.auth;
        auth.push.queue.retain(|id| *id != self.id);
    }

    fn step(&mut self, app: &mut App, store: &mut Store, _now: f64, got: Got) -> Next {
        let auth = &mut app.auth;
        let current = |auth: &Auth, own: u64| auth.push.sign_in == own;
        match (&self.step, got) {
            (RegisterStep::Start, _) => {
                self.step = RegisterStep::Waiting;
                Next::Need(Need::Turn(self.id))
            }
            (RegisterStep::Waiting, _) => match platform_of(&self.subscription) {
                None => self.finish(auth, Ok(String::new())),
                Some(_) => {
                    self.step = RegisterStep::Exchanging;
                    Next::Need(Need::ExpoToken(self.subscription.clone()))
                }
            },
            (RegisterStep::Exchanging, Got::Token(Err(message))) => self.finish(auth, Err(network_failure(&message))),
            (RegisterStep::Exchanging, Got::Token(Ok(token))) => {
                if !current(auth, self.own) {
                    return self.finish(auth, Ok(String::new()));
                }
                self.token = token;
                match kept(store, PUSH_TOKEN_SECRET).filter(|old| *old != self.token) {
                    Some(old) => {
                        self.step = RegisterStep::DeletingOld;
                        api(Method::Delete, device_of(&old), None)
                    }
                    None => self.post(auth),
                }
            }
            (RegisterStep::DeletingOld, _) if !current(auth, self.own) => self.finish(auth, Ok(String::new())),
            (RegisterStep::DeletingOld, _) => self.post(auth),
            (RegisterStep::Posting, got) => {
                if current(auth, self.own) {
                    auth.push.posting = None;
                }
                if let Err(failure) = data_of(got) {
                    return self.finish(auth, Err(failure));
                }
                if !current(auth, self.own) {
                    return self.finish(auth, Ok(String::new()));
                }
                let _ = store.set(PUSH_TOKEN_SECRET, &self.token);
                let token = self.token.clone();
                self.finish(auth, Ok(token))
            }
            (RegisterStep::Exchanging, _) => self.finish(auth, Err(network_failure(NETWORK_ERROR_MESSAGE))),
        }
    }
}

#[derive(Debug, Default)]
pub struct Release {
    token: Option<String>,
    started: bool,
}

impl Flow for Release {
    fn step(&mut self, app: &mut App, store: &mut Store, _now: f64, got: Got) -> Next {
        let auth = &mut app.auth;
        match (self.started, &self.token, got) {
            (false, _, _) => {
                self.started = true;
                Next::Need(Need::Drained(auth.push.next))
            }
            (true, None, Got::Settled) => {
                auth.push.end_sign_in();
                self.token = auth.push.posting.take().or_else(|| kept(store, PUSH_TOKEN_SECRET));
                match &self.token {
                    None => Next::Done(Reply::Released(None)),
                    Some(token) => api(Method::Delete, device_of(token), None),
                }
            }
            (true, token, _) => {
                let _ = store.forget(PUSH_TOKEN_SECRET);
                Next::Done(Reply::Released(token.clone()))
            }
        }
    }
}

#[cfg(test)]
mod tests;
