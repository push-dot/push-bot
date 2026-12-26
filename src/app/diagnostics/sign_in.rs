use super::{make_dir, valid_code, word, write, Park, ValuePark, APPLE_ERRORS, MAX_SIGN_INS, MODULE_ERRORS, OTHER, SIGN_IN_FILE, SIGN_IN_STEPS};
use crate::app::flow::{Flow, Got, Need, Next};
use crate::app::App;
use exact_runner::Store;
use serde_json::{json, Value as Json};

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
