use std::collections::HashMap;

use exact_runner::{Store, Value};
use serde_json::{json, Value as Json};

use crate::app::flow::{data_of, Got, Need, Next, Reply};
use crate::app::App;
use crate::features::chat::{block_shape, keep_block_words, split_bot_text, Block};
use crate::features::code::api::{
    active_stream, events as read_events, get_one, message_stream, messages as read_messages, post_cancel, post_create, seq_text, session as read_session,
    sessions as read_sessions, EventWire, MessageWire, SessionWire,
};
use crate::features::code::constants::{MODEL_NOT_ALLOWED_MESSAGE, RESUME_DELAYS_MS, SEND_FAILED, SESSIONS_FAILED, STREAM_LOST};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::ApiFailure;

#[derive(Debug, Clone, PartialEq)]
struct Line {
    id: String,
    role: String,
    body: String,
    blocks: Vec<Block>,
}

fn md_blocks(text: &str) -> Vec<Block> {
    split_bot_text(text).iter().map(keep_block_words).collect()
}

#[derive(Debug, Clone, PartialEq)]
struct View {
    loaded: bool,
    id: String,
    title: String,
    status: String,
    error: String,
    running: bool,
    note: String,
    lines: Vec<Line>,
    live: String,
    seq: f64,
    version: f64,
    link: String,
    delay_ms: f64,
    plan_gate: bool,
    model_rejected: bool,
    model: String,
}

impl View {
    fn fresh(route: &str) -> View {
        View {
            loaded: route == "new",
            id: String::new(),
            title: if route == "new" { "새 세션".into() } else { String::new() },
            status: "idle".into(),
            error: String::new(),
            running: false,
            note: String::new(),
            lines: Vec::new(),
            live: String::new(),
            seq: 0.0,
            version: if route == "new" { 1.0 } else { 0.0 },
            link: String::new(),
            delay_ms: 0.0,
            plan_gate: false,
            model_rejected: false,
            model: String::new(),
        }
    }

    fn bump(&mut self) {
        self.version += 1.0;
    }

    fn shape(&self) -> shapes::CodeSessionView {
        shapes::CodeSessionView {
            loaded: self.loaded,
            id: self.id.clone(),
            title: self.title.clone(),
            status: self.status.clone(),
            error: self.error.clone(),
            running: self.running,
            note: self.note.clone(),
            lines: self
                .lines
                .iter()
                .map(|line| shapes::CodeLine {
                    id: line.id.clone(),
                    role: line.role.clone(),
                    body: line.body.clone(),
                    blocks: line.blocks.iter().cloned().map(block_shape).collect(),
                })
                .collect(),
            live: self.live.clone(),
            live_blocks: md_blocks(&self.live).into_iter().map(block_shape).collect(),
            seq: self.seq,
            version: self.version,
            link: self.link.clone(),
            delay_ms: self.delay_ms,
            plan_gate: self.plan_gate,
            model_rejected: self.model_rejected,
            model: self.model.clone(),
        }
    }

    fn value(&self) -> Value {
        self.shape().to_value()
    }
}

#[derive(Debug, Clone)]
struct Slot {
    view: View,
    pending: Option<String>,
    pending_model: String,
    resume: bool,
    cancel: bool,
    terminal: bool,
    retries: usize,
}

impl Slot {
    fn fresh(route: &str) -> Slot {
        Slot {
            view: View::fresh(route),
            pending: None,
            pending_model: String::new(),
            resume: false,
            cancel: false,
            terminal: false,
            retries: 0,
        }
    }
}

#[derive(Debug, Default)]
pub struct Desk {
    sign_in: u64,
    slots: HashMap<String, Slot>,
}

impl Desk {
    pub fn sync(&mut self, sign_in: u64) {
        if self.sign_in != sign_in {
            self.slots.clear();
            self.sign_in = sign_in;
        }
    }

    fn slot(&mut self, route: &str) -> &mut Slot {
        self.slots.entry(route.to_string()).or_insert_with(|| Slot::fresh(route))
    }

    pub fn rename_slot(&mut self, from: &str, to: &str) {
        if from == to || to.is_empty() {
            return;
        }
        let Some(slot) = self.slots.remove(from) else {
            return;
        };
        self.slots.insert(to.to_string(), slot);
    }
}

fn answer(view: &View) -> Next {
    Next::Done(Reply::Answer(Ok(view.value())))
}

fn emit(view: &View) -> Next {
    Next::Emit(Reply::Answer(Ok(view.value())))
}

fn failure_text(failure: &ApiFailure, fallback: &str) -> String {
    if failure.message.is_empty() {
        fallback.to_string()
    } else {
        failure.message.clone()
    }
}

fn title_of(text: &str) -> String {
    let line = text.lines().next().unwrap_or("").trim();
    let title: String = line.chars().take(40).collect();
    if title.is_empty() {
        "Code".into()
    } else {
        title
    }
}

fn with_model(mut body: Json, model: &str) -> Json {
    if !model.is_empty() {
        body["model"] = json!(model);
    }
    body
}

fn model_rejection(code: &str) -> bool {
    code == "MODEL_NOT_ALLOWED" || code == "VALIDATION_ERROR"
}

fn model_rejected_outcome(outcome: &exact_runner::Outcome) -> bool {
    match outcome {
        exact_runner::Outcome::Response(response) if response.status == 403 || response.status == 400 => serde_json::from_slice::<Json>(&response.body)
            .ok()
            .and_then(|body| body.get("error")?.get("code")?.as_str().map(model_rejection))
            .unwrap_or(false),
        exact_runner::Outcome::Failed { message, .. } => message.contains("MODEL_NOT_ALLOWED") || message.contains("VALIDATION_ERROR"),
        _ => false,
    }
}

fn note_of(kind: &str, text: &str, name: &str) -> String {
    if !text.is_empty() {
        return text.to_string();
    }
    match kind {
        "status" if name == "planning" => "계획을 세우는 중".into(),
        "status" if name == "plugins" => "플러그인을 준비하는 중".into(),
        "status" if name == "waiting_input" => "입력을 기다리고 있어요".into(),
        "tool" if !name.is_empty() => format!("도구 {name}"),
        _ => String::new(),
    }
}

enum Frame {
    Token { seq: f64, text: String },
    Status { seq: f64, note: String },
    Tool { seq: f64, note: String },
    Diff { seq: f64, note: String },
    Done { seq: f64 },
    Error { seq: f64, message: String },
    Cancelled { seq: f64 },
}

fn frame_of(data: &str) -> Option<Frame> {
    let v: Json = serde_json::from_str(data).ok()?;
    let kind = v.get("type").and_then(Json::as_str)?;
    let seq = v.get("seq").and_then(Json::as_f64).unwrap_or(0.0);
    let text = v.get("text").and_then(Json::as_str).unwrap_or_default();
    let name = v.get("name").and_then(Json::as_str).unwrap_or_default();
    let phase = v.get("phase").and_then(Json::as_str).unwrap_or_default();
    Some(match kind {
        "token" => Frame::Token { seq, text: text.to_string() },
        "status" => Frame::Status {
            seq,
            note: note_of("status", text, phase),
        },
        "tool" => Frame::Tool {
            seq,
            note: note_of("tool", text, name),
        },
        "diff" => Frame::Diff {
            seq,
            note: v.get("path").and_then(Json::as_str).unwrap_or_default().to_string(),
        },
        "done" => Frame::Done { seq },
        "error" => Frame::Error {
            seq,
            message: v
                .get("message")
                .and_then(Json::as_str)
                .or_else(|| v.get("error").and_then(|e| e.get("message")).and_then(Json::as_str))
                .unwrap_or(SEND_FAILED)
                .to_string(),
        },
        "cancelled" => Frame::Cancelled { seq },
        _ => return None,
    })
}

fn apply_saved(view: &mut View, messages: Vec<MessageWire>, events: Vec<EventWire>) {
    view.lines = messages
        .into_iter()
        .map(|message| {
            let blocks = md_blocks(&message.body);
            Line {
                id: message.id,
                role: message.role,
                body: message.body,
                blocks,
            }
        })
        .collect();
    view.live.clear();
    view.seq = 0.0;
    for event in events {
        view.seq = view.seq.max(event.seq);
        if event.kind == "token" {
            view.live.push_str(&event.text);
        } else if (event.kind == "status" || event.kind == "tool") && !event.text.is_empty() {
            view.note = event.text;
        }
    }
    if view.lines.last().is_some_and(|line| line.role == "assistant" && line.body == view.live) {
        view.live.clear();
    }
}

fn fold_live(view: &mut View) {
    if view.live.is_empty() {
        return;
    }
    let id = format!("live-{}", seq_text(view.seq));
    let body = std::mem::take(&mut view.live);
    let blocks = md_blocks(&body);
    view.lines.push(Line {
        id,
        role: "assistant".into(),
        body,
        blocks,
    });
}

fn apply_frame(view: &mut View, frame: Frame) -> bool {
    match frame {
        Frame::Token { seq, text } => {
            view.seq = view.seq.max(seq);
            view.live.push_str(&text);
            view.running = true;
            false
        }
        Frame::Status { seq, note } | Frame::Tool { seq, note } | Frame::Diff { seq, note } => {
            view.seq = view.seq.max(seq);
            if !note.is_empty() {
                view.note = note;
            }
            view.running = true;
            false
        }
        Frame::Done { seq } => {
            view.seq = view.seq.max(seq);
            fold_live(view);
            view.running = false;
            view.status = "completed".into();
            view.note.clear();
            view.link.clear();
            true
        }
        Frame::Error { seq, message } => {
            view.seq = view.seq.max(seq);
            view.running = false;
            view.status = "failed".into();
            view.error = message;
            view.link.clear();
            true
        }
        Frame::Cancelled { seq } => {
            view.seq = view.seq.max(seq);
            fold_live(view);
            view.running = false;
            view.status = "idle".into();
            view.note.clear();
            view.link.clear();
            true
        }
    }
}

enum Then {
    Send(String),
    Follow,
}

enum Step {
    Start,
    Token(Then),
    Creating,
    Loading,
    Cancelling,
    Streaming,
}

pub struct Thread {
    route: String,
    at: Step,
}

impl Thread {
    pub fn new(route: &str) -> Thread {
        Thread {
            route: route.into(),
            at: Step::Start,
        }
    }

    fn done(&self, app: &mut App) -> Next {
        let view = app.code().slot(&self.route).view.clone();
        answer(&view)
    }

    fn adopt_session_route(&mut self, app: &mut App) {
        let id = app.code().slot(&self.route).view.id.clone();
        if id.is_empty() || self.route == id {
            return;
        }
        app.code().rename_slot(&self.route, &id);
        self.route = id;
    }

    fn show(&self, app: &mut App) -> Next {
        let slot = app.code().slot(&self.route);
        slot.view.bump();
        emit(&slot.view.clone())
    }

    fn token(&mut self, then: Then) -> Next {
        self.at = Step::Token(then);
        Next::Need(Need::Token(false))
    }

    fn open_stream(&mut self, request: exact_runner::Request) -> Next {
        self.at = Step::Streaming;
        Next::Need(Need::Stream(request))
    }

    fn follow(&mut self, app: &mut App, token: Option<&str>) -> Next {
        let slot = app.code().slot(&self.route);
        let id = slot.view.id.clone();
        slot.resume = false;
        slot.view.link.clear();
        slot.view.running = true;
        if id.is_empty() {
            slot.view.error = SEND_FAILED.into();
            slot.view.running = false;
            return self.done(app);
        }
        let seq_n = slot.view.seq;
        self.open_stream(active_stream(app, &id, seq_n, token))
    }

    fn begin_send(&mut self, app: &mut App, store: &Store, token: Option<&str>, text: String) -> Next {
        let slot = app.code().slot(&self.route);
        slot.terminal = false;
        slot.cancel = false;
        slot.retries = 0;
        slot.view.error.clear();
        slot.view.model_rejected = false;
        slot.view.running = true;
        slot.view.link.clear();
        let model = slot.pending_model.clone();
        if slot.view.id.is_empty() {
            let body = with_model(json!({ "title": title_of(&text), "text": text }), &model);
            self.at = Step::Creating;
            return post_create(body);
        }
        let id = slot.view.id.clone();
        let body = with_model(json!({ "text": text }), &model);
        let _ = store;
        self.open_stream(message_stream(app, &id, &body, token))
    }

    fn lost(&mut self, app: &mut App) -> Next {
        let route = self.route.clone();
        let stop = {
            let slot = app.code().slot(&route);
            slot.terminal || slot.cancel
        };
        if stop {
            let slot = app.code().slot(&route);
            slot.view.running = false;
            slot.view.link.clear();
            return self.done(app);
        }
        let slot = app.code().slot(&route);
        slot.retries += 1;
        let delay = RESUME_DELAYS_MS.get(slot.retries - 1).copied();
        if let Some(delay) = delay {
            slot.resume = true;
            slot.view.running = true;
            slot.view.link = "resume".into();
            slot.view.delay_ms = delay;
            slot.view.bump();
            return answer(&slot.view.clone());
        }
        slot.view.running = false;
        slot.view.link.clear();
        slot.view.error = STREAM_LOST.into();
        slot.view.bump();
        answer(&slot.view.clone())
    }

    fn fail_send(&mut self, app: &mut App, message: String) -> Next {
        let slot = app.code().slot(&self.route);
        slot.view.error = message;
        slot.view.running = false;
        slot.view.loaded = true;
        slot.view.link.clear();
        self.done(app)
    }

    fn load(&mut self, id: &str) -> Next {
        self.at = Step::Loading;
        get_one(id)
    }
}

impl crate::app::flow::Flow for Thread {
    fn step(&mut self, app: &mut App, store: &mut Store, _now: f64, got: Got) -> Next {
        let route = self.route.clone();
        match (std::mem::replace(&mut self.at, Step::Start), got) {
            (Step::Start, _) => {
                let slot = app.code().slot(&route);
                if let Some(text) = slot.pending.take() {
                    return self.token(Then::Send(text));
                }
                if slot.resume && !slot.view.id.is_empty() {
                    return self.token(Then::Follow);
                }
                if route == "new" && slot.view.id.is_empty() {
                    slot.view.loaded = true;
                    return self.done(app);
                }
                let id = if slot.view.id.is_empty() { route } else { slot.view.id.clone() };
                self.load(&id)
            }
            (Step::Token(then), Got::Access(token)) => match then {
                Then::Send(text) => self.begin_send(app, store, token.as_deref(), text),
                Then::Follow => self.follow(app, token.as_deref()),
            },
            (Step::Creating, Got::Api(result)) => match data_of(Got::Api(result)) {
                Ok(Some(body)) => match read_session(&body) {
                    Some(session) => {
                        let (cancel, session_id) = {
                            let slot = app.code().slot(&route);
                            slot.view.id = session.id.clone();
                            if slot.view.title.is_empty() || slot.view.title == "새 세션" {
                                slot.view.title = session.title.clone();
                            }
                            slot.view.status = session.status.clone();
                            slot.view.model = session.model.clone().unwrap_or_default();
                            slot.view.loaded = true;
                            (slot.cancel, session.id.clone())
                        };
                        self.adopt_session_route(app);
                        if cancel {
                            self.at = Step::Cancelling;
                            return post_cancel(&session_id);
                        }
                        self.token(Then::Follow)
                    }
                    None => self.fail_send(app, SEND_FAILED.into()),
                },
                Ok(None) => self.fail_send(app, SEND_FAILED.into()),
                Err(failure) => {
                    if model_rejection(&failure.code) {
                        let slot = app.code().slot(&route);
                        slot.view.model_rejected = true;
                        self.fail_send(app, MODEL_NOT_ALLOWED_MESSAGE.into())
                    } else {
                        self.fail_send(app, failure_text(&failure, SEND_FAILED))
                    }
                }
            },
            (Step::Loading, Got::Api(result)) => match data_of(Got::Api(result.clone())) {
                Ok(Some(body)) => {
                    let session = read_session(&body);
                    let messages = read_messages(&body);
                    let events = read_events(&body);
                    let running = {
                        let slot = app.code().slot(&route);
                        if let Some(session) = session.as_ref() {
                            fill_session(&mut slot.view, session);
                        }
                        apply_saved(&mut slot.view, messages, events);
                        slot.view.loaded = true;
                        slot.view.error.clear();
                        slot.view.status == "running"
                    };
                    self.adopt_session_route(app);
                    let slot = app.code().slot(&self.route);
                    if running {
                        slot.view.running = true;
                        self.token(Then::Follow)
                    } else {
                        fold_live(&mut slot.view);
                        slot.view.live.clear();
                        slot.view.running = false;
                        slot.view.note.clear();
                        slot.view.link.clear();
                        self.done(app)
                    }
                }
                Ok(None) => {
                    let slot = app.code().slot(&route);
                    slot.view.loaded = true;
                    slot.view.error = SESSIONS_FAILED.into();
                    self.done(app)
                }
                Err(failure) => {
                    let slot = app.code().slot(&route);
                    slot.view.loaded = true;
                    slot.view.plan_gate = failure.code == "CODE_PLAN_REQUIRED";
                    slot.view.error = if slot.view.plan_gate {
                        String::new()
                    } else {
                        failure_text(&failure, SESSIONS_FAILED)
                    };
                    self.done(app)
                }
            },
            (Step::Streaming, Got::Message(message)) => {
                let cancel = app.code().slot(&route).cancel;
                if cancel {
                    app.code().slot(&route).view.running = false;
                    return self.show(app);
                }
                if let Some(frame) = frame_of(&message.data) {
                    let slot = app.code().slot(&route);
                    slot.terminal = apply_frame(&mut slot.view, frame);
                }
                self.at = Step::Streaming;
                self.show(app)
            }
            (Step::Cancelling, _) => {
                let slot = app.code().slot(&route);
                slot.view.running = false;
                slot.view.status = "idle".into();
                slot.view.link.clear();
                self.done(app)
            }
            (Step::Streaming, Got::Ended(outcome)) => {
                let slot = app.code().slot(&route);
                if slot.terminal || slot.cancel {
                    slot.view.running = false;
                    slot.view.link.clear();
                    return self.done(app);
                }
                if model_rejected_outcome(&outcome) {
                    slot.view.model_rejected = true;
                    slot.view.error = MODEL_NOT_ALLOWED_MESSAGE.into();
                    slot.view.running = false;
                    slot.view.link.clear();
                    slot.view.bump();
                    return self.done(app);
                }
                if ended_no_active_stream(&outcome) {
                    let id = slot.view.id.clone();
                    if !id.is_empty() {
                        return self.load(&id);
                    }
                }
                self.lost(app)
            }
            _ => self.done(app),
        }
    }
}

fn ended_no_active_stream(outcome: &exact_runner::Outcome) -> bool {
    match outcome {
        exact_runner::Outcome::Response(response) if response.status == 409 => true,
        exact_runner::Outcome::Failed { message, .. } => message.contains("NO_ACTIVE_STREAM") || message.contains("no active stream"),
        _ => false,
    }
}

fn fill_session(view: &mut View, session: &SessionWire) {
    view.id = session.id.clone();
    view.title = session.title.clone();
    view.status = session.status.clone();
    view.model = session.model.clone().unwrap_or_default();
}

pub struct Send {
    route: String,
    text: String,
    model: String,
}

impl Send {
    pub fn new(route: &str, text: &str, model: &str) -> Send {
        Send {
            route: route.into(),
            text: text.into(),
            model: model.into(),
        }
    }
}

impl crate::app::flow::Flow for Send {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, _got: Got) -> Next {
        let slot = app.code().slot(&self.route);
        slot.view.lines.push(Line {
            id: format!("local-{}", slot.view.lines.len() + 1),
            role: "user".into(),
            body: self.text.clone(),
            blocks: md_blocks(&self.text),
        });
        if slot.view.title.is_empty() || slot.view.title == "새 세션" {
            slot.view.title = title_of(&self.text);
        }
        slot.pending = Some(self.text.clone());
        slot.pending_model = self.model.clone();
        slot.view.running = true;
        slot.view.loaded = true;
        slot.view.error.clear();
        slot.view.link = "send".into();
        slot.view.delay_ms = 0.0;
        slot.resume = false;
        slot.cancel = false;
        slot.terminal = false;
        slot.view.bump();
        answer(&slot.view.clone())
    }
}

pub struct Stop {
    route: String,
    at: Step,
}

impl Stop {
    pub fn new(route: &str) -> Stop {
        Stop {
            route: route.into(),
            at: Step::Start,
        }
    }
}

impl crate::app::flow::Flow for Stop {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        let route = self.route.clone();
        match (std::mem::replace(&mut self.at, Step::Start), got) {
            (Step::Start, _) => {
                let slot = app.code().slot(&route);
                slot.cancel = true;
                slot.view.running = false;
                slot.view.link.clear();
                slot.view.bump();
                let id = slot.view.id.clone();
                if id.is_empty() {
                    return answer(&slot.view.clone());
                }
                self.at = Step::Loading;
                post_cancel(&id)
            }
            (_, Got::Api(result)) => {
                let slot = app.code().slot(&route);
                if let Err(failure) = data_of(Got::Api(result)) {
                    if failure.status != 409 {
                        slot.view.error = failure_text(&failure, SEND_FAILED);
                    }
                }
                slot.view.running = false;
                slot.view.bump();
                answer(&slot.view.clone())
            }
            _ => {
                let view = app.code().slot(&route).view.clone();
                answer(&view)
            }
        }
    }
}

pub fn list_view(body: Result<Option<Json>, ApiFailure>) -> Result<Value, ApiFailure> {
    let (items, error) = match body {
        Ok(Some(body)) => (
            read_sessions(&body)
                .into_iter()
                .map(|session| shapes::CodeSessionRow {
                    id: session.id,
                    title: session.title,
                    status: session.status,
                })
                .collect(),
            String::new(),
        ),
        Ok(None) => (Vec::new(), String::new()),
        Err(failure) => (Vec::new(), failure_text(&failure, SESSIONS_FAILED)),
    };
    Ok(shapes::CodeSessions { loaded: true, items, error }.to_value())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_model_id_is_added_to_create_and_message_bodies() {
        let create = with_model(json!({ "title": "t", "text": "x" }), "anthropic/claude-sonnet-5-5");
        assert_eq!(create["model"], json!("anthropic/claude-sonnet-5-5"));
        let message = with_model(json!({ "text": "x" }), "anthropic/claude-sonnet-5-5");
        assert_eq!(message["model"], json!("anthropic/claude-sonnet-5-5"));
        assert!(with_model(json!({ "text": "x" }), "").get("model").is_none());
    }

    #[test]
    fn a_stream_403_with_model_not_allowed_is_recognized() {
        let body = serde_json::to_vec(&json!({ "error": { "code": "MODEL_NOT_ALLOWED", "details": { "requiredPlan": "ULTRA" } } })).unwrap();
        let outcome = exact_runner::Outcome::Response(exact_runner::Response {
            status: 403,
            headers: vec![],
            body,
        });
        assert!(model_rejected_outcome(&outcome));
        let invalid = exact_runner::Outcome::Response(exact_runner::Response {
            status: 400,
            headers: vec![],
            body: serde_json::to_vec(&json!({ "error": { "code": "VALIDATION_ERROR" } })).unwrap(),
        });
        assert!(model_rejected_outcome(&invalid));
        let other = exact_runner::Outcome::Response(exact_runner::Response {
            status: 403,
            headers: vec![],
            body: serde_json::to_vec(&json!({ "error": { "code": "NOPE" } })).unwrap(),
        });
        assert!(!model_rejected_outcome(&other));
    }
}
