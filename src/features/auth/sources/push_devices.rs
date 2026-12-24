use std::collections::VecDeque;

use exact_runner::Store;
use serde_json::Value;

use super::Auth;
use crate::app::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::app::App;
use crate::features::auth::api::*;
use crate::shared::api::errors::{network_failure, ApiFailure, ErrorKind};
use crate::shared::infra::constants::{NETWORK_ERROR_MESSAGE, PUSH_TOKEN_SECRET};
use crate::shared::infra::secret::kept;

const RETRY_DELAYS_MS: [f64; 3] = [2_000.0, 10_000.0, 30_000.0];
const TURN_TIMEOUT_CODE: &str = "TURN_TIMEOUT";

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

fn has_device_token(subscription: &Value) -> bool {
    let present = |name: &str, field: &str| {
        subscription
            .get(name)
            .and_then(|device| device.get(field))
            .and_then(Value::as_str)
            .is_some_and(|token| !token.is_empty())
    };
    present("apple", "deviceToken") || present("android", "token")
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum RegisterStep {
    Start,
    Waiting,
    Exchanging,
    DeletingOld,
    Posting,
    Retrying,
}

#[derive(Debug)]
pub struct Register {
    id: u64,
    own: u64,
    subscription: Value,
    token: String,
    step: RegisterStep,
    retry: usize,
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
            retry: 0,
        }
    }

    fn finish(&self, auth: &mut Auth, result: Result<String, ApiFailure>) -> Next {
        auth.push.queue.retain(|id| *id != self.id);
        Next::Done(Reply::Registered(result))
    }

    fn retry(&mut self, auth: &mut Auth, logs: &mut Vec<String>, stage: &'static str, mut failure: ApiFailure) -> Next {
        logs.push(format!("push register {stage} failed: {}", failure.log_reason()));
        if self.retry == RETRY_DELAYS_MS.len() {
            let mut details = failure.details.take().unwrap_or_default();
            details.insert("stage".into(), stage.into());
            failure.details = Some(details);
            return self.finish(auth, Err(failure));
        }
        let delay = RETRY_DELAYS_MS[self.retry];
        self.retry += 1;
        self.step = RegisterStep::Retrying;
        Next::Need(Need::After(delay))
    }

    fn turn_timeout(&mut self, auth: &mut Auth, logs: &mut Vec<String>) -> Next {
        self.retry(
            auth,
            logs,
            "turn",
            ApiFailure {
                kind: ErrorKind::Network,
                status: 0,
                code: TURN_TIMEOUT_CODE.into(),
                message: "no registration turn in 30s".into(),
                user_message: None,
                details: None,
            },
        )
    }

    fn post(&mut self, auth: &mut Auth) -> Next {
        auth.push.posting = Some(self.token.clone());
        self.step = RegisterStep::Posting;
        let platform = platform_of(&self.subscription).unwrap_or_default();
        post_device(&self.token, platform)
    }
}

impl Flow for Register {
    fn cancel(&mut self, app: &mut App) {
        let auth = &mut app.auth;
        auth.push.queue.retain(|id| *id != self.id);
    }

    fn step(&mut self, app: &mut App, store: &mut Store, _now: f64, got: Got) -> Next {
        let App { auth, logs, .. } = app;
        let current = |auth: &Auth, own: u64| auth.push.sign_in == own;
        match (&self.step, got) {
            (RegisterStep::Start, _) => {
                self.step = RegisterStep::Waiting;
                Next::Need(Need::Turn(self.id))
            }
            (RegisterStep::Waiting, _) => {
                if !auth.push.turn(self.id) {
                    return self.turn_timeout(auth, logs);
                }
                match platform_of(&self.subscription) {
                    Some(_) if has_device_token(&self.subscription) => {
                        self.step = RegisterStep::Exchanging;
                        Next::Need(Need::ExpoToken(self.subscription.clone()))
                    }
                    _ => self.finish(auth, Ok(String::new())),
                }
            }
            (RegisterStep::Exchanging, Got::Token(Err(failure))) => self.retry(auth, logs, "exchange", failure),
            (RegisterStep::Exchanging, Got::Token(Ok(token))) => {
                if !current(auth, self.own) {
                    return self.finish(auth, Ok(String::new()));
                }
                self.token = token;
                match kept(store, PUSH_TOKEN_SECRET).filter(|old| *old != self.token) {
                    Some(old) => {
                        self.step = RegisterStep::DeletingOld;
                        delete_device(&old)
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
                    return self.retry(auth, logs, "post", failure);
                }
                if !current(auth, self.own) {
                    return self.finish(auth, Ok(String::new()));
                }
                let _ = store.set(PUSH_TOKEN_SECRET, &self.token);
                let token = self.token.clone();
                self.finish(auth, Ok(token))
            }
            (RegisterStep::Retrying, _) => {
                self.step = RegisterStep::Waiting;
                Next::Need(Need::Turn(self.id))
            }
            (RegisterStep::Exchanging, _) => self.retry(auth, logs, "exchange", network_failure(NETWORK_ERROR_MESSAGE)),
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
                    Some(token) => delete_device(token),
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
