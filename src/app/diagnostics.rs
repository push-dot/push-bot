use exact_runner::Store;
use serde_json::{json, Value as Json};
use std::collections::BTreeMap;

use super::flow::{Flow, Got, Need, Next, Reply};
use super::App;
use crate::features::auth::AccessKind;
use crate::shared::api::errors::{ApiFailure, ErrorKind};
mod records;
pub use records::{parse_drops, parse_runs, parse_sends, Dropped, Run, SendRecord, Step};
mod report;
use report::valid_code;
pub use report::{failure_code, startup_diagnostics};
mod park;
pub use park::{AccessPark, Park, ValuePark};
mod tracked;
pub use tracked::Tracked;
mod logs;
pub use logs::{DropLog, SendLog};

pub const DIR: &str = "app:/data/diagnostics";
pub const FILE: &str = "app:/data/diagnostics/startup.json";
pub const SIGN_IN_FILE: &str = "app:/data/diagnostics/sign-in.json";
pub const MAX_SIGN_INS: usize = 5;
pub const MAX_RUNS: usize = 5;
pub const MAX_SENDS: usize = 20;

const STEP_NAMES: [&str; 3] = ["access", "me", "push"];
const SCREEN_NAMES: [&str; 4] = ["chat", "code", "materials", "my"];
const SIGN_IN_STEPS: [&str; 4] = ["request", "reply", "token", "server"];
const MODULE_ERRORS: [&str; 9] = [
    "NotSupportedError",
    "NotAllowedError",
    "IdentityCredentialError",
    "NetworkError",
    "AbortError",
    "TypeError",
    "InvalidStateError",
    "SecurityError",
    "ConstraintError",
];
const APPLE_ERRORS: [&str; 5] = ["unknown", "invalidResponse", "notHandled", "failed", "notInteractive"];
const OTHER: &str = "other";
const MAX_STEPS: usize = 8;
const MAX_CODE: usize = 48;
const MAX_DROPS: usize = MAX_RUNS;

#[derive(Debug, Default)]
pub struct Startup {
    pub loaded: bool,
    pub cold_started: bool,
    pub runs: Vec<Run>,
    pub drops: Vec<Dropped>,
    pub sends: Vec<SendRecord>,
    pub current: Option<Run>,
    pub access_kind: Option<AccessKind>,
    pub push_error: Option<String>,
    dirty: bool,
    pub send_dirty: bool,
    sign_in: Option<Json>,
    wiped: u64,
    starts: BTreeMap<String, f64>,
}

impl Startup {
    fn push_drop(&mut self, dropped: Dropped) {
        self.drops.push(dropped);
        while self.drops.len() > MAX_DROPS {
            self.drops.remove(0);
        }
        self.dirty = true;
    }

    fn push_send(&mut self, send: SendRecord) {
        self.sends.push(send);
        while self.sends.len() > MAX_SENDS {
            self.sends.remove(0);
        }
        self.send_dirty = true;
    }
}

impl Startup {
    fn begin(&mut self, app_version: &str, build: &str, now: f64) {
        if self.cold_started {
            return;
        }
        self.cold_started = true;
        self.current = Some(Run {
            started_at: now,
            app_version: app_version.into(),
            build: build.into(),
            steps: vec![],
        });
    }

    fn start_step(&mut self, name: &str, now: f64) -> bool {
        if self.current.is_none() {
            return false;
        }
        self.starts.insert(name.into(), now);
        true
    }

    fn end_step(&mut self, name: &str, now: f64, code: Option<String>) {
        let Some(started) = self.starts.remove(name) else {
            return;
        };
        let ms = (now - started).max(0.0).round();
        let Some(run) = self.current.as_mut() else {
            return;
        };
        match run.steps.iter_mut().find(|step| step.step == name) {
            Some(step) => {
                step.ms = ms;
                step.code = code;
            }
            None => run.steps.push(Step { step: name.into(), ms, code }),
        }
    }

    fn action(&mut self) -> Action {
        let Some(run) = self.current.as_ref() else {
            return Action::None;
        };
        let Some(access) = run.steps.iter().find(|step| step.step == "access") else {
            return Action::Write;
        };
        if access.code.is_some() {
            return Action::Write;
        }
        match self.access_kind {
            Some(AccessKind::Admitted) => {
                let Some(me) = run.steps.iter().find(|step| step.step == "me") else {
                    return Action::Write;
                };
                if me.code.is_some() {
                    return Action::Write;
                }
                self.success_action()
            }
            Some(AccessKind::SignedOut) => self.success_action(),
            Some(AccessKind::Waiting) | None => Action::Write,
        }
    }

    fn success_action(&mut self) -> Action {
        let Some(push) = self.current.as_ref().and_then(|run| run.steps.iter().find(|step| step.step == "push")) else {
            return Action::Write;
        };
        if push.code.is_some() {
            Action::Write
        } else {
            Action::Clear
        }
    }

    pub fn wipe(&mut self) {
        self.clear_memory();
        self.wiped += 1;
    }

    fn clear_memory(&mut self) {
        self.runs.clear();
        self.drops.clear();
        self.sends.clear();
        self.current = None;
        self.access_kind = None;
        self.push_error = None;
        self.dirty = false;
        self.send_dirty = false;
        self.sign_in = None;
        self.starts.clear();
    }

    fn load_stored(&mut self, stored: Result<Json, String>) {
        self.loaded = true;
        let Ok(value) = stored else {
            return;
        };
        let Some(bytes) = value.get("base64").and_then(Json::as_str).and_then(exact_runner::agent::unbase64) else {
            return;
        };
        let Ok(value) = serde_json::from_slice::<Json>(&bytes) else {
            return;
        };
        let Some(runs) = parse_runs(&value) else {
            return;
        };
        self.runs = runs;
        self.drops.extend(parse_drops(&value).unwrap_or_default());
        while self.drops.len() > MAX_DROPS {
            self.drops.remove(0);
        }
    }

    fn to_json(&self) -> Json {
        let mut runs: Vec<Json> = self.runs.iter().map(Run::to_json).collect();
        if let Some(current) = &self.current {
            runs.push(current.to_json());
        }
        let start = runs.len().saturating_sub(MAX_RUNS);
        let drops: Vec<Json> = self.drops.iter().map(Dropped::to_json).collect();
        let sends: Vec<Json> = self.sends.iter().map(SendRecord::to_json).collect();
        json!({ "runs": runs[start..], "drops": drops, "sends": sends })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    None,
    Write,
    Clear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepKind {
    Access,
    Me,
    Push,
}

impl StepKind {
    fn name(self) -> &'static str {
        match self {
            StepKind::Access => "access",
            StepKind::Me => "me",
            StepKind::Push => "push",
        }
    }
}

pub fn clear() -> Need {
    Need::Storage("fs.rm", json!({ "path": DIR }))
}

fn make_dir() -> Next {
    Next::Need(Need::Storage("fs.mkdir", json!({ "path": DIR })))
}

fn write(file: &str, text: String) -> Next {
    Next::Need(Need::Storage("fs.atomicWriteFile", json!({ "path": file, "text": text })))
}

fn word<'a>(known: &[&'a str], value: &str) -> &'a str {
    known.iter().find(|word| **word == value).copied().unwrap_or(OTHER)
}

pub fn note_sign_in(app: &mut App, step: &str, code: &str, apple: Option<&str>) {
    let code = if step == "server" && valid_code(code) {
        code
    } else {
        word(&MODULE_ERRORS, code)
    };
    app.startup.sign_in = Some(json!({ "step": step, "code": code, "apple": apple.map(|apple| word(&APPLE_ERRORS, apple)) }));
}

fn stored_sign_ins(value: &Json) -> Vec<Json> {
    value.get("signIns").and_then(Json::as_array).cloned().unwrap_or_default()
}

pub fn sign_in_diagnostics(value: &Json) -> String {
    let mut lines = Vec::new();
    for entry in stored_sign_ins(value) {
        let text = |key: &str| entry.get(key).and_then(Json::as_str);
        let (Some(step), Some(code)) = (text("step"), text("code")) else {
            continue;
        };
        if !SIGN_IN_STEPS.contains(&step) || !(code == OTHER || MODULE_ERRORS.contains(&code) || valid_code(code)) {
            continue;
        }
        let apple = text("apple").map(|apple| format!(" apple={}", word(&APPLE_ERRORS, apple))).unwrap_or_default();
        lines.push(format!("signin apple step={step} code={code}{apple}"));
    }
    let start = lines.len().saturating_sub(MAX_SIGN_INS);
    lines[start..].join("\n")
}

pub struct SignInLog<F> {
    inner: F,
    phase: SignInPhase,
    wiped: Option<u64>,
    parked: Option<ValuePark>,
    entries: Vec<Json>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SignInPhase {
    Run,
    Load,
    MakeDir,
    Write,
}

impl<F> SignInLog<F> {
    pub fn new(inner: F) -> SignInLog<F> {
        SignInLog {
            inner,
            phase: SignInPhase::Run,
            wiped: None,
            parked: None,
            entries: vec![],
        }
    }

    fn answer(&mut self) -> Next {
        let parked = self.parked.take().expect("a reply waits for the sign-in write");
        Next::Done(parked.rebuild())
    }
}

impl<F: Flow> Flow for SignInLog<F> {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let wiped = *self.wiped.get_or_insert(app.startup.wiped);
        if matches!(self.phase, SignInPhase::Load | SignInPhase::MakeDir) && wiped != app.startup.wiped {
            return self.answer();
        }
        match self.phase {
            SignInPhase::Run => match self.inner.step(app, store, now, got) {
                Next::Done(reply) if app.startup.sign_in.is_some() => match ValuePark::park(&reply) {
                    Some(parked) => {
                        self.parked = Some(parked);
                        self.phase = SignInPhase::Load;
                        Next::Need(Need::Storage("fs.readFile", json!({ "path": SIGN_IN_FILE })))
                    }
                    None => Next::Done(reply),
                },
                next => next,
            },
            SignInPhase::Load => {
                self.entries = match got {
                    Got::Storage(stored) => stored
                        .ok()
                        .and_then(|value| value.get("base64").and_then(Json::as_str).and_then(exact_runner::agent::unbase64))
                        .and_then(|bytes| serde_json::from_slice::<Json>(&bytes).ok())
                        .map(|value| stored_sign_ins(&value))
                        .unwrap_or_default(),
                    _ => vec![],
                };
                self.entries.extend(app.startup.sign_in.take());
                self.phase = SignInPhase::MakeDir;
                make_dir()
            }
            SignInPhase::MakeDir => {
                let start = self.entries.len().saturating_sub(MAX_SIGN_INS);
                self.phase = SignInPhase::Write;
                write(SIGN_IN_FILE, json!({ "signIns": self.entries[start..] }).to_string())
            }
            SignInPhase::Write => self.answer(),
        }
    }

    fn cancel(&mut self, app: &mut App) {
        self.inner.cancel(app);
    }
}

pub fn note_send(app: &mut App, send: SendRecord) {
    app.startup.push_send(send);
}

pub fn note_dropped(app: &mut App, screen: &str, count: usize) {
    if count == 0 || !SCREEN_NAMES.contains(&screen) {
        return;
    }
    let dropped = Dropped {
        screen: screen.into(),
        build: app.build.clone(),
        count: count as u64,
    };
    app.startup.push_drop(dropped);
}

#[cfg(test)]
mod tests;
