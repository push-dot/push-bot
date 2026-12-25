use exact_runner::{Items, Store, Value};
use serde_json::{json, Value as Json};
use std::collections::BTreeMap;

use super::flow::{Flow, Got, Need, Next, Reply};
use super::App;
use crate::features::auth::AccessKind;
use crate::features::chat::SendDiag;
use crate::shared::api::errors::{is_aborted, ApiFailure, ErrorKind};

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

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub step: String,
    pub ms: f64,
    pub code: Option<String>,
}

impl Step {
    fn to_json(&self) -> Json {
        json!({ "step": self.step, "ms": self.ms.round() as u64, "code": self.code })
    }

    fn from_json(value: &Json) -> Option<Step> {
        let object = value.as_object()?;
        if object.keys().any(|key| !["step", "ms", "code"].contains(&key.as_str())) {
            return None;
        }
        let step = object.get("step")?.as_str()?;
        if !STEP_NAMES.contains(&step) {
            return None;
        }
        let ms = object.get("ms")?.as_f64()?;
        if !ms.is_finite() || !(0.0..=3_600_000.0).contains(&ms) {
            return None;
        }
        let code = match object.get("code")? {
            Json::Null => None,
            Json::String(code) if valid_code(code) => Some(code.clone()),
            _ => return None,
        };
        Some(Step { step: step.into(), ms, code })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub started_at: f64,
    pub app_version: String,
    pub build: String,
    pub steps: Vec<Step>,
}

impl Run {
    fn to_json(&self) -> Json {
        json!({
            "startedAt": self.started_at.round() as u64,
            "appVersion": self.app_version,
            "build": self.build,
            "steps": self.steps.iter().map(Step::to_json).collect::<Vec<_>>(),
        })
    }

    fn from_json(value: &Json) -> Option<Run> {
        let object = value.as_object()?;
        if object.keys().any(|key| !["startedAt", "appVersion", "build", "steps"].contains(&key.as_str())) {
            return None;
        }
        let started_at = object.get("startedAt")?.as_f64()?;
        if !started_at.is_finite() || started_at < 0.0 {
            return None;
        }
        let app_version = safe_label(object.get("appVersion")?.as_str()?)?;
        let build = safe_label(object.get("build")?.as_str()?)?;
        let steps = object.get("steps")?.as_array()?;
        if steps.len() > MAX_STEPS {
            return None;
        }
        Some(Run {
            started_at,
            app_version,
            build,
            steps: steps.iter().map(Step::from_json).collect::<Option<Vec<_>>>()?,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Dropped {
    pub screen: String,
    pub build: String,
    pub count: u64,
}

impl Dropped {
    fn to_json(&self) -> Json {
        json!({ "screen": self.screen, "build": self.build, "count": self.count })
    }

    fn from_json(value: &Json) -> Option<Dropped> {
        let object = value.as_object()?;
        if object.keys().any(|key| !["screen", "build", "count"].contains(&key.as_str())) {
            return None;
        }
        let screen = object.get("screen")?.as_str()?;
        if !SCREEN_NAMES.contains(&screen) {
            return None;
        }
        let build = safe_label(object.get("build")?.as_str()?)?;
        let count = object.get("count")?.as_u64()?;
        if count == 0 || count > 1_000_000 {
            return None;
        }
        Some(Dropped {
            screen: screen.into(),
            build,
            count,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SendRecord {
    pub started: bool,
    pub status: Option<u16>,
    pub error: Option<String>,
    pub ms: f64,
}

impl From<SendDiag> for SendRecord {
    fn from(diag: SendDiag) -> SendRecord {
        SendRecord {
            started: diag.started,
            status: diag.status,
            error: diag.error,
            ms: diag.ms,
        }
    }
}

impl SendRecord {
    fn to_json(&self) -> Json {
        json!({ "started": self.started, "status": self.status, "error": self.error, "ms": self.ms.round() as u64 })
    }

    fn from_json(value: &Json) -> Option<SendRecord> {
        let object = value.as_object()?;
        if object.keys().any(|key| !["started", "status", "error", "ms"].contains(&key.as_str())) {
            return None;
        }
        let started = object.get("started")?.as_bool()?;
        let status = match object.get("status")? {
            Json::Null => None,
            Json::Number(status) => {
                let status = status.as_u64()?;
                if !(100..=599).contains(&status) {
                    return None;
                }
                Some(status as u16)
            }
            _ => return None,
        };
        let error = match object.get("error")? {
            Json::Null => None,
            Json::String(error) if valid_send_error(error) => Some(error.clone()),
            _ => return None,
        };
        let ms = object.get("ms")?.as_f64()?;
        if !ms.is_finite() || !(0.0..=3_600_000.0).contains(&ms) {
            return None;
        }
        Some(SendRecord { started, status, error, ms })
    }
}

fn valid_send_error(error: &str) -> bool {
    !error.is_empty() && error.len() <= 24 && error.chars().all(|c| c.is_ascii_lowercase() || c == '_')
}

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

pub trait Park: Send + Sized {
    fn park(reply: &Reply) -> Option<Self>;
    fn rebuild(self) -> Reply;
}

pub struct AccessPark(Result<crate::features::auth::Access, ApiFailure>);

impl Park for AccessPark {
    fn park(reply: &Reply) -> Option<Self> {
        match reply {
            Reply::Access(result) => Some(AccessPark(result.clone())),
            _ => None,
        }
    }

    fn rebuild(self) -> Reply {
        Reply::Access(self.0)
    }
}

pub struct ValuePark(Result<Json, ApiFailure>);

impl Park for ValuePark {
    fn park(reply: &Reply) -> Option<Self> {
        match reply {
            Reply::Answer(Ok(value)) => Some(ValuePark(Ok(encode_value(value)))),
            Reply::Answer(Err(failure)) => Some(ValuePark(Err(failure.clone()))),
            _ => None,
        }
    }

    fn rebuild(self) -> Reply {
        Reply::Answer(match self.0 {
            Ok(value) => Ok(decode_value(&value).unwrap_or(Value::Unit)),
            Err(failure) => Err(failure),
        })
    }
}

fn encode_value(value: &Value) -> Json {
    match value {
        Value::Number(number) => json!(["number", number]),
        Value::Bool(boolean) => json!(["bool", boolean]),
        Value::HeapStr(_) | Value::InlineStr(_) => json!(["str", value.as_str().unwrap_or_default()]),
        Value::Unit => json!(["unit"]),
        Value::Option(None) => json!(["none"]),
        Value::Option(Some(inner)) => json!(["some", encode_value(inner)]),
        Value::List(items) => json!(["list", items.as_slice().iter().map(encode_value).collect::<Vec<_>>()]),
        Value::Record(items) => json!(["record", items.as_slice().iter().map(encode_value).collect::<Vec<_>>()]),
    }
}

fn decode_items(value: Option<&Json>) -> Option<Items> {
    Some(Items::from(value?.as_array()?.iter().map(decode_value).collect::<Option<Vec<_>>>()?))
}

fn decode_value(value: &Json) -> Option<Value> {
    let parts = value.as_array()?;
    let tag = parts.first()?.as_str()?;
    let rest = parts.get(1);
    match tag {
        "number" => Some(Value::Number(rest?.as_f64()?)),
        "bool" => Some(Value::Bool(rest?.as_bool()?)),
        "str" => Some(Value::str(rest?.as_str()?)),
        "unit" => Some(Value::Unit),
        "none" => Some(Value::Option(None)),
        "some" => Some(Value::Option(Some(std::rc::Rc::new(decode_value(rest?)?)))),
        "list" => Some(Value::List(decode_items(rest)?)),
        "record" => Some(Value::Record(decode_items(rest)?)),
        _ => None,
    }
}

pub struct Tracked<F, P> {
    inner: F,
    kind: StepKind,
    started: bool,
    tracking: bool,
    phase: Phase,
    parked: Option<P>,
    wiped: Option<u64>,
}

#[derive(Debug)]
enum Phase {
    Run,
    Load,
    MakeDir,
    Write,
    Clear,
}

impl<F, P: Park> Tracked<F, P> {
    pub fn new(inner: F, kind: StepKind) -> Tracked<F, P> {
        Tracked {
            inner,
            kind,
            started: false,
            tracking: false,
            phase: Phase::Run,
            parked: None,
            wiped: None,
        }
    }
}

impl<F: Flow, P: Park> Tracked<F, P> {
    fn write_need(&mut self, app: &mut App) -> Next {
        let text = app.startup.to_json().to_string();
        app.startup.dirty = false;
        write(FILE, text)
    }

    fn after(&mut self, app: &mut App, reply: Reply, action: Action) -> Next {
        if action == Action::None {
            return Next::Done(reply);
        }
        let Some(parked) = P::park(&reply) else {
            return Next::Done(reply);
        };
        self.parked = Some(parked);
        match action {
            Action::None => unreachable!(),
            Action::Write if !app.startup.loaded => {
                self.phase = Phase::Load;
                Next::Need(Need::Storage("fs.readFile", json!({ "path": FILE })))
            }
            Action::Write => {
                self.phase = Phase::MakeDir;
                make_dir()
            }
            Action::Clear => {
                app.startup.clear_memory();
                self.phase = Phase::Clear;
                Next::Need(Need::Storage("fs.rm", json!({ "path": FILE })))
            }
        }
    }
}

impl<F: Flow, P: Park> Flow for Tracked<F, P> {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let wiped = *self.wiped.get_or_insert(app.startup.wiped);
        if matches!(self.phase, Phase::Load | Phase::MakeDir) && wiped != app.startup.wiped {
            let parked = self.parked.take().expect("a reply waits for the diagnostics write");
            return Next::Done(parked.rebuild());
        }
        match &mut self.phase {
            Phase::Run => {
                if !self.started {
                    self.started = true;
                    let version = app.version.clone();
                    let build = app.build.clone();
                    app.startup.begin(&version, &build, now);
                    self.tracking = app.startup.start_step(self.kind.name(), now);
                }
                match self.inner.step(app, store, now, got) {
                    Next::Done(reply) if self.tracking => {
                        let action = match self.kind {
                            StepKind::Access => {
                                let code = match &reply {
                                    Reply::Access(Ok(access)) => {
                                        app.startup.access_kind = Some(access.kind);
                                        None
                                    }
                                    Reply::Access(Err(failure)) => Some(failure_code(failure)),
                                    _ => Some("error".into()),
                                };
                                app.startup.end_step("access", now, code);
                                app.startup.action()
                            }
                            StepKind::Me => {
                                let code = match &reply {
                                    Reply::Answer(Ok(_)) => None,
                                    Reply::Answer(Err(failure)) => Some(failure_code(failure)),
                                    _ => Some("error".into()),
                                };
                                app.startup.end_step("me", now, code);
                                app.startup.action()
                            }
                            StepKind::Push => {
                                let code = app.startup.push_error.take();
                                app.startup.end_step("push", now, code);
                                app.startup.action()
                            }
                        };
                        self.after(app, reply, action)
                    }
                    next => next,
                }
            }
            Phase::Load => {
                if let Got::Storage(stored) = got {
                    app.startup.load_stored(stored);
                }
                self.phase = Phase::MakeDir;
                make_dir()
            }
            Phase::MakeDir => {
                self.phase = Phase::Write;
                self.write_need(app)
            }
            Phase::Write | Phase::Clear => {
                let parked = self.parked.take().expect("a reply waits for the diagnostics write");
                Next::Done(parked.rebuild())
            }
        }
    }

    fn cancel(&mut self, app: &mut App) {
        self.inner.cancel(app);
    }
}

pub struct DropLog<F> {
    inner: F,
    phase: DropPhase,
    parked: Option<ValuePark>,
    wiped: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DropPhase {
    Run,
    Load,
    MakeDir,
    Write,
}

impl<F> DropLog<F> {
    pub fn new(inner: F) -> DropLog<F> {
        DropLog {
            inner,
            phase: DropPhase::Run,
            parked: None,
            wiped: None,
        }
    }

    fn flush(app: &mut App) -> Next {
        let text = app.startup.to_json().to_string();
        app.startup.dirty = false;
        write(FILE, text)
    }
}

impl<F: Flow> Flow for DropLog<F> {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let wiped = *self.wiped.get_or_insert(app.startup.wiped);
        if matches!(self.phase, DropPhase::Load | DropPhase::MakeDir) && wiped != app.startup.wiped {
            return Next::Done(self.parked.take().expect("a reply waits for the drop log write").rebuild());
        }
        match self.phase {
            DropPhase::Run => match self.inner.step(app, store, now, got) {
                Next::Done(reply) => {
                    if !app.startup.dirty || app.startup.drops.is_empty() || wiped != app.startup.wiped {
                        return Next::Done(reply);
                    }
                    let Some(parked) = ValuePark::park(&reply) else {
                        return Next::Done(reply);
                    };
                    self.parked = Some(parked);
                    if app.startup.loaded {
                        self.phase = DropPhase::MakeDir;
                        make_dir()
                    } else {
                        self.phase = DropPhase::Load;
                        Next::Need(Need::Storage("fs.readFile", json!({ "path": FILE })))
                    }
                }
                next => next,
            },
            DropPhase::Load => {
                if let Got::Storage(stored) = got {
                    app.startup.load_stored(stored);
                }
                self.phase = DropPhase::MakeDir;
                make_dir()
            }
            DropPhase::MakeDir => {
                self.phase = DropPhase::Write;
                Self::flush(app)
            }
            DropPhase::Write => {
                if let Got::Storage(Err(_)) = got {
                    app.startup.dirty = true;
                }
                Next::Done(self.parked.take().expect("a reply waits for the drop log write").rebuild())
            }
        }
    }

    fn cancel(&mut self, app: &mut App) {
        self.inner.cancel(app);
    }
}

struct SendPark {
    park: ValuePark,
    emit: bool,
}

pub struct SendLog<F> {
    inner: F,
    phase: SendPhase,
    parked: Option<SendPark>,
    wiped: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SendPhase {
    Run,
    Load,
    MakeDir,
    Write,
}

impl<F> SendLog<F> {
    pub fn new(inner: F) -> SendLog<F> {
        SendLog {
            inner,
            phase: SendPhase::Run,
            parked: None,
            wiped: None,
        }
    }

    fn write_need(app: &mut App) -> Next {
        let text = app.startup.to_json().to_string();
        app.startup.send_dirty = false;
        write(FILE, text)
    }

    fn answer(&mut self) -> Next {
        self.phase = SendPhase::Run;
        let parked = self.parked.take().expect("a reply waits for the send log write");
        let reply = parked.park.rebuild();
        if parked.emit {
            Next::Emit(reply)
        } else {
            Next::Done(reply)
        }
    }
}

impl<F: Flow> Flow for SendLog<F> {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let wiped = *self.wiped.get_or_insert(app.startup.wiped);
        if matches!(self.phase, SendPhase::Load | SendPhase::MakeDir) && wiped != app.startup.wiped {
            return self.answer();
        }
        match self.phase {
            SendPhase::Run => {
                let streaming = matches!(got, Got::Message(_));
                let next = self.inner.step(app, store, now, got);
                if streaming || !app.startup.send_dirty || wiped != app.startup.wiped {
                    return next;
                }
                let (reply, emit) = match next {
                    Next::Need(_) => return next,
                    Next::Emit(reply) => (reply, true),
                    Next::Done(reply) | Next::Halt(reply) => (reply, false),
                };
                let Some(park) = ValuePark::park(&reply) else {
                    return Next::Done(reply);
                };
                self.parked = Some(SendPark { park, emit });
                if app.startup.loaded {
                    self.phase = SendPhase::MakeDir;
                    make_dir()
                } else {
                    self.phase = SendPhase::Load;
                    Next::Need(Need::Storage("fs.readFile", json!({ "path": FILE })))
                }
            }
            SendPhase::Load => {
                if let Got::Storage(stored) = got {
                    app.startup.load_stored(stored);
                }
                self.phase = SendPhase::MakeDir;
                make_dir()
            }
            SendPhase::MakeDir => {
                self.phase = SendPhase::Write;
                Self::write_need(app)
            }
            SendPhase::Write => {
                if let Got::Storage(Err(_)) = got {
                    app.startup.send_dirty = true;
                }
                self.answer()
            }
        }
    }

    fn cancel(&mut self, app: &mut App) {
        self.inner.cancel(app);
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

pub fn parse_runs(value: &Json) -> Option<Vec<Run>> {
    let object = value.as_object()?;
    if object.keys().any(|key| key != "runs" && key != "drops" && key != "sends") {
        return None;
    }
    let runs = object.get("runs")?.as_array()?;
    Some(runs.iter().filter_map(Run::from_json).collect())
}

pub fn parse_drops(value: &Json) -> Option<Vec<Dropped>> {
    let object = value.as_object()?;
    let drops = object.get("drops")?.as_array()?;
    Some(drops.iter().filter_map(Dropped::from_json).collect())
}

pub fn parse_sends(value: &Json) -> Option<Vec<SendRecord>> {
    let sends = value.get("sends")?.as_array()?;
    Some(sends.iter().filter_map(SendRecord::from_json).collect())
}

fn safe_label(value: &str) -> Option<String> {
    if value.len() <= 32 && value.chars().all(|c| c.is_ascii_alphanumeric() || ".-+".contains(c)) {
        Some(value.into())
    } else {
        None
    }
}

fn has_run(code: &str, min: usize, pred: impl Fn(char) -> bool) -> bool {
    let mut run = 0;
    for c in code.chars() {
        run = if pred(c) { run + 1 } else { 0 };
        if run >= min {
            return true;
        }
    }
    false
}

fn safe_code(code: &str) -> Option<String> {
    let valid = !code.is_empty()
        && code.len() <= MAX_CODE
        && code.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        && !code.chars().all(|c| c.is_ascii_digit())
        && !has_run(code, 7, |c| c.is_ascii_digit())
        && !has_run(code, 16, |c| c.is_ascii_hexdigit());
    valid.then(|| code.into())
}

fn valid_code(code: &str) -> bool {
    code == "network" || code == "unavailable" || safe_code(code).is_some()
}

pub fn failure_code(failure: &ApiFailure) -> String {
    if is_aborted(failure) {
        return "ABORTED".into();
    }
    if failure.kind == ErrorKind::Network && failure.status == 0 {
        return "network".into();
    }
    if failure.code.is_empty() || failure.code == "HTTP_ERROR" {
        return format!("HTTP_{}", failure.status);
    }
    if let Some(code) = safe_code(&failure.code) {
        return code;
    }
    format!("HTTP_{}", failure.status)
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

pub fn startup_diagnostics(value: &Json) -> String {
    let runs = parse_runs(value).unwrap_or_default();
    let start = runs.len().saturating_sub(MAX_RUNS);
    let mut lines = Vec::new();
    for run in &runs[start..] {
        lines.push(format!("startedAt {} app {} ({})", run.started_at.round() as u64, run.app_version, run.build));
        for step in &run.steps {
            lines.push(format!("{} {}ms {}", step.step, step.ms.round() as u64, step.code.as_deref().unwrap_or("ok")));
        }
    }
    for dropped in parse_drops(value).unwrap_or_default() {
        lines.push(format!("drop {} {} {}", dropped.screen, dropped.build, dropped.count));
    }
    for send in parse_sends(value).unwrap_or_default() {
        let mut line = format!("send started={}", if send.started { "yes" } else { "no" });
        if let Some(status) = send.status {
            line.push_str(&format!(" status={status}"));
        }
        if let Some(error) = &send.error {
            line.push_str(&format!(" error={error}"));
        }
        line.push_str(&format!(" {}ms", send.ms.round() as u64));
        lines.push(line);
    }
    lines.join("\n")
}
#[cfg(test)]
mod tests {
    use exact_runner::{Outcome, Response};
    use serde_json::{json, Value};

    use super::*;
    use crate::app::runtime::Start;
    use crate::app::world::{signed_in, World, BASE, NOW};
    use crate::shapes::ContractValue;
    use crate::shared::testing::{offline, reply};
    use crate::shared::utils::constants::LEGAL_VERSION;

    fn run_source(world: &mut World, source: &str) -> Reply {
        let start = crate::features::auth::start(&mut world.app, &mut world.store, source, &[])
            .unwrap_or_else(|| panic!("{source} is an auth source"))
            .unwrap();
        match start {
            Start::Flow(flow) => {
                let id = world.spawn_boxed(flow);
                world.settle();
                world.done.remove(&id).expect("the flow finished")
            }
            Start::Now(value) => Reply::Answer(Ok(value)),
        }
    }

    fn run_me(world: &mut World) -> Reply {
        let start = crate::features::my::start(&mut world.app, &mut world.store, "meProfile", &[])
            .expect("meProfile is a my source")
            .unwrap();
        match start {
            Start::Flow(flow) => {
                let id = world.spawn_boxed(flow);
                world.settle();
                world.done.remove(&id).expect("the flow finished")
            }
            Start::Now(value) => Reply::Answer(Ok(value)),
        }
    }

    fn offline_world() -> World {
        World::new(&signed_in(), |_request| Some(offline("offline")))
    }

    fn admitted_world() -> World {
        World::new(&signed_in(), |request| {
            let path = request.url.replace(BASE, "");
            let body = if path.ends_with("/me/consents") {
                json!({ "data": { "terms": { "version": LEGAL_VERSION, "age14At": "x", "serviceTermsAt": "x", "privacyAt": "x" } } })
            } else if path.ends_with("/me/bot-access") {
                json!({ "data": { "status": "ADMITTED" } })
            } else if path.ends_with("/me/profile") {
                json!({ "data": {} })
            } else {
                json!({ "data": {} })
            };
            Some(reply(200, body))
        })
    }

    fn stored_json(world: &World) -> Value {
        let bytes = world.stored.get(FILE).expect("the diagnostics file is written");
        serde_json::from_slice(bytes).expect("the diagnostics file is JSON")
    }

    #[test]
    fn an_offline_access_leaves_the_network_code_and_a_successful_retry_clears_it() {
        let mut world = offline_world();
        let reply = run_source(&mut world, "access");
        assert!(matches!(reply, Reply::Access(Err(_))));
        let runs = parse_runs(&stored_json(&world)).unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].steps.len(), 1);
        assert_eq!(runs[0].steps[0].step, "access");
        assert_eq!(runs[0].steps[0].code.as_deref(), Some("network"));

        let mut world = admitted_world();
        let reply = run_source(&mut world, "access");
        assert!(matches!(reply, Reply::Access(Ok(_))));
        assert!(world.stored.contains_key(FILE));
        let reply = run_me(&mut world);
        assert!(matches!(reply, Reply::Answer(Ok(_))));
        assert!(world.stored.contains_key(FILE), "the push step has not run yet");
        let reply = run_source(&mut world, "startupPush");
        assert!(matches!(reply, Reply::Answer(Ok(_))));
        assert!(!world.stored.contains_key(FILE), "a successful start clears the record");
    }

    #[test]
    fn a_retry_after_a_failure_clears_the_record() {
        let mut world = offline_world();
        assert!(matches!(run_source(&mut world, "access"), Reply::Access(Err(_))));
        assert!(world.stored.contains_key(FILE));
        world.route = Box::new(|request| {
            let path = request.url.replace(BASE, "");
            let body = if path.ends_with("/me/consents") {
                json!({ "data": { "terms": { "version": LEGAL_VERSION, "age14At": "x", "serviceTermsAt": "x", "privacyAt": "x" } } })
            } else if path.ends_with("/me/bot-access") {
                json!({ "data": { "status": "ADMITTED" } })
            } else {
                json!({ "data": {} })
            };
            Some(reply(200, body))
        });
        assert!(matches!(run_source(&mut world, "access"), Reply::Access(Ok(_))));
        assert!(matches!(run_me(&mut world), Reply::Answer(Ok(_))));
        assert!(matches!(run_source(&mut world, "startupPush"), Reply::Answer(Ok(_))));
        assert!(!world.stored.contains_key(FILE));
    }

    #[test]
    fn a_signed_out_start_clears_only_after_the_push_step() {
        let mut world = World::new(&[], |_request| Some(reply(200, json!({ "data": {} }))));
        let reply = run_source(&mut world, "access");
        assert!(matches!(reply, Reply::Access(Ok(access)) if access.kind == AccessKind::SignedOut));
        assert!(world.stored.contains_key(FILE));
        assert!(matches!(run_source(&mut world, "startupPush"), Reply::Answer(Ok(_))));
        assert!(!world.stored.contains_key(FILE));
    }

    #[test]
    fn a_push_failure_keeps_the_record_and_a_successful_retry_clears_it() {
        let mut world = admitted_world();
        assert!(matches!(run_source(&mut world, "access"), Reply::Access(Ok(_))));
        assert!(matches!(run_me(&mut world), Reply::Answer(Ok(_))));
        world.native = Box::new(|_request| {
            Some(Outcome::Response(Response {
                status: 200,
                headers: vec![],
                body: br#"{"error":"NotAllowedError"}"#.to_vec(),
            }))
        });
        assert!(matches!(run_source(&mut world, "startupPush"), Reply::Answer(Ok(_))));
        let runs = parse_runs(&stored_json(&world)).unwrap();
        let push = runs[0].steps.iter().find(|step| step.step == "push").expect("the push step is recorded");
        assert_eq!(push.code.as_deref(), Some("unavailable"));

        world.native = Box::new(|_request| {
            let body = json!({ "available": true, "state": "granted" });
            Some(Outcome::Response(Response {
                status: 200,
                headers: vec![],
                body: body.to_string().into_bytes(),
            }))
        });
        assert!(matches!(run_source(&mut world, "startupPush"), Reply::Answer(Ok(_))));
        assert!(!world.stored.contains_key(FILE));
    }

    #[test]
    fn only_the_five_most_recent_cold_starts_are_kept() {
        let mut stored = std::collections::BTreeMap::new();
        for index in 0..6 {
            let mut world = offline_world();
            world.now = NOW + index as f64 * 1000.0;
            world.stored = stored;
            assert!(matches!(run_source(&mut world, "access"), Reply::Access(Err(_))));
            stored = world.stored;
        }
        let value: Value = serde_json::from_slice(stored.get(FILE).unwrap()).unwrap();
        let runs = parse_runs(&value).unwrap();
        assert_eq!(runs.len(), MAX_RUNS);
        assert_eq!(runs.first().unwrap().started_at, NOW + 1000.0);
        assert_eq!(runs.last().unwrap().started_at, NOW + 5000.0);
    }

    #[test]
    fn the_record_keeps_server_codes_but_never_tokens_phone_numbers_or_email_addresses() {
        let mut world = World::new(&signed_in(), |_request| {
            Some(reply(
                500,
                json!({ "error": {
                    "code": "TEMPORARILY_UNAVAILABLE",
                    "message": "ExponentPushToken[secret] 010-1234-5678 user@example.com"
                } }),
            ))
        });
        assert!(matches!(run_source(&mut world, "access"), Reply::Access(Err(_))));
        let bytes = world.stored.get(FILE).unwrap();
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert!(text.contains("TEMPORARILY_UNAVAILABLE"));
        for secret in ["ExponentPushToken", "010-1234-5678", "user@example.com"] {
            assert!(!text.contains(secret), "{secret} leaked into {text}");
        }
        let value: Value = serde_json::from_slice(bytes).unwrap();
        let attachment = startup_diagnostics(&value);
        assert!(attachment.contains("access"));
        assert!(attachment.contains("TEMPORARILY_UNAVAILABLE"));
        for secret in ["ExponentPushToken", "010-1234-5678", "user@example.com"] {
            assert!(!attachment.contains(secret), "{secret} leaked into {attachment}");
        }
    }

    #[test]
    fn a_code_that_is_not_a_server_code_falls_back_to_the_http_status() {
        let failure = ApiFailure {
            kind: ErrorKind::Server,
            status: 500,
            code: "010-1234-5678".into(),
            message: "user@example.com".into(),
            user_message: None,
            details: None,
        };
        assert_eq!(failure_code(&failure), "HTTP_500");
        let embedded_phone = ApiFailure {
            code: "USER_01012345678".into(),
            ..failure.clone()
        };
        assert_eq!(failure_code(&embedded_phone), "HTTP_500");
        let token = ApiFailure {
            code: "A1B2C3D4E5F60718A1B2C3D4E5F60718".into(),
            ..failure.clone()
        };
        assert_eq!(failure_code(&token), "HTTP_500");
        let network = ApiFailure {
            kind: ErrorKind::Network,
            status: 0,
            code: "NETWORK_ERROR".into(),
            message: String::new(),
            user_message: None,
            details: None,
        };
        assert_eq!(failure_code(&network), "network");
        let aborted = ApiFailure {
            code: "ABORTED".into(),
            ..network.clone()
        };
        assert_eq!(failure_code(&aborted), "ABORTED");
    }

    #[test]
    fn diagnostics_never_add_a_network_request() {
        let mut world = offline_world();
        assert!(matches!(run_source(&mut world, "access"), Reply::Access(Err(_))));
        assert!(world.stored.contains_key(FILE));
        assert!(!world.calls.is_empty());
        for call in &world.calls {
            assert!(!call.path.contains("diagnostics"), "{}", call.path);
            assert!(!call.body.to_string().contains("diagnostics"), "{}", call.body);
        }
    }

    #[test]
    fn signing_out_removes_the_record() {
        let mut world = World::new(&signed_in(), |_request| Some(reply(200, json!({ "data": {} }))));
        world.stored.insert(
            FILE.into(),
            br#"{"runs":[{"startedAt":1,"appVersion":"1.0.0","build":"1","steps":[{"step":"access","ms":1,"code":"network"}]}]}"#.to_vec(),
        );
        let stored: Value = serde_json::from_slice(world.stored.get(FILE).unwrap()).unwrap();
        world.app.startup.runs = parse_runs(&stored).unwrap();
        assert_eq!(world.run(crate::features::auth::SignOut::default()), Reply::SignedOut);
        assert!(!world.stored.contains_key(FILE));
        assert!(world.app.startup.runs.is_empty());
    }

    #[test]
    fn the_push_step_reads_the_permission_state_and_records_it() {
        let mut world = World::new(&signed_in(), |_request| Some(reply(200, json!({ "data": {} }))));
        world.native = Box::new(|request| {
            let call: Value = serde_json::from_slice(&request.body).unwrap_or_default();
            let name = call.get("send").or_else(|| call.get("source")).and_then(Value::as_str).unwrap_or_default();
            let body = if name == "pushPermissionState" {
                json!({ "available": true, "state": "granted" })
            } else {
                json!({ "error": "NotSupportedError" })
            };
            Some(Outcome::Response(Response {
                status: 200,
                headers: vec![],
                body: body.to_string().into_bytes(),
            }))
        });
        let reply = run_source(&mut world, "startupPush");
        let Reply::Answer(Ok(value)) = reply else {
            panic!("expected a push permission answer, got {reply:?}");
        };
        let status = crate::shapes::PushPermissionStatus::from_value(&value).unwrap();
        assert!(status.available);
        assert_eq!(status.state, "granted");
        let runs = parse_runs(&stored_json(&world)).unwrap();
        assert_eq!(runs[0].steps[0].step, "push");
        assert_eq!(runs[0].steps[0].code, None);
    }

    #[test]
    fn a_dropped_row_is_logged_with_only_screen_build_and_count() {
        let mut world = World::new(&signed_in(), |_request| {
            Some(reply(
                200,
                json!({"data": [
                    {"id": "s1", "title": "정상", "status": "idle"},
                    {"title": "깨진 행", "status": "idle"}
                ]}),
            ))
        });
        world.app.build = "7".into();
        let start = crate::features::code::start(&mut world.app, &mut world.store, "codeSessions", &[])
            .expect("codeSessions is a code source")
            .unwrap();
        let Start::Flow(flow) = start else {
            panic!("codeSessions starts a flow");
        };
        let id = world.spawn_boxed(flow);
        world.settle();
        let reply = world.done.remove(&id).expect("the flow finished");
        let Reply::Answer(Ok(value)) = reply else {
            panic!("codeSessions answered, got {reply:?}");
        };
        let sessions = crate::shapes::CodeSessions::from_value(&value).unwrap();
        assert_eq!(sessions.items.len(), 1);
        assert_eq!(sessions.items[0].id, "s1");
        let text = startup_diagnostics(&world.app.startup.to_json());
        assert!(text.contains("drop code 7 1"), "{text}");
        assert!(!text.contains("깨진 행"), "{text}");
        assert!(!text.contains("s1"), "{text}");
        let stored = startup_diagnostics(&stored_json(&world));
        assert!(stored.contains("drop code 7 1"), "{stored}");
    }

    #[test]
    fn only_the_five_most_recent_drops_are_kept() {
        let mut startup = Startup::default();
        for count in 0..(MAX_DROPS as u64 + 3) {
            startup.push_drop(Dropped {
                screen: "code".into(),
                build: "1".into(),
                count,
            });
        }
        let value = startup.to_json();
        let drops = value["drops"].as_array().unwrap();
        assert_eq!(drops.len(), MAX_DROPS);
        assert_eq!(drops.first().unwrap()["count"], 3);
        assert_eq!(drops.last().unwrap()["count"], MAX_DROPS as u64 + 2);
    }

    #[test]
    fn the_attachment_text_is_short_and_only_has_steps_and_codes() {
        let value = json!({ "runs": [
            { "startedAt": 1, "appVersion": "1.0.0", "build": "2", "steps": [
                { "step": "access", "ms": 120, "code": "network" },
                { "step": "me", "ms": 30, "code": null }
            ] },
            { "startedAt": 2, "appVersion": "1.0.0", "build": "2", "steps": [
                { "step": "access", "ms": 10, "code": "REFRESH_EXPIRED" }
            ] }
        ] });
        let text = startup_diagnostics(&value);
        assert!(text.contains("access 120ms network"));
        assert!(text.contains("me 30ms ok"));
        assert!(text.contains("access 10ms REFRESH_EXPIRED"));
        assert!(!text.contains("token"));
    }
}
