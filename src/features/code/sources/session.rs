use std::collections::HashMap;

use exact_runner::{Store, Value};
use serde_json::{json, Value as Json};

use super::keys;
use crate::app::drafts::{Claim, SaveDraft};
use crate::app::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::app::sent::{self, Kept};
use crate::app::App;
use crate::features::chat::{block_shape, keep_block_words, split_bot_text, split_user_text, Block, BlockKind, NEEDS_PERSON};
use crate::features::code::api::{
    action as read_action, action_approve_need, action_discard_need, actions as read_actions, active_stream, approve_need, delete_need, discard_need,
    events as read_events, get_actions_need, get_one, get_publish_need, message_stream, messages as read_messages, outcome_failure, pending_action,
    post_cancel, post_create, publish as read_publish, publish_files, publish_totals, seq_text, session as read_session,
    sessions_counted as read_sessions_counted, ActionErrorWire, ActionWire, AttachmentWire, EventWire, MessageWire, PublishErrorWire, PublishFileWire,
    PublishTotalsWire, PublishWire, SessionWire,
};
use crate::features::code::constants::{
    ACTION_BRANCH_PROTECTED, ACTION_CHECKS_FAILING, ACTION_DISCARD_FAILED, ACTION_FAILED, ACTION_GITHUB_CALL_FAILED, ACTION_GITHUB_NOT_CONNECTED,
    ACTION_GITHUB_PERMISSION_REQUIRED, ACTION_GITHUB_REPO_NOT_ALLOWED, ACTION_NETWORK, ACTION_NOT_PENDING, ACTION_PR_NOT_FROM_SESSION, ACTION_PR_NOT_MERGEABLE,
    ATTACHMENTS_REJECTED, ATTACHMENTS_TOO_BIG, ATTACHMENT_IN_USE_MESSAGE, BRANCH_PROTECTED, CHECKS_FAILING, DELETE_FAILED, GITHUB_CALL_FAILED,
    GITHUB_NOT_CONNECTED, GITHUB_PERMISSION_REQUIRED, GITHUB_PUSH_FAILED, GITHUB_REPO_NOT_ALLOWED, MODEL_NOT_ALLOWED_MESSAGE, NETWORK_BLOCKED_LINE, NO_PUBLISH,
    PR_NOT_FROM_SESSION, PR_NOT_MERGEABLE, PUBLISH_DISCARD_FAILED, PUBLISH_GITHUB_NOT_CONNECTED, PUBLISH_NETWORK, PUBLISH_NOT_PENDING, PUBLISH_PUSH_FAILED,
    SEND_FAILED, SESSIONS_FAILED, STREAM_LOST, STREAM_LOST_CODE,
};
use crate::features::code::utils::refusal_text;
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::{failure_text, malformed_failure, ApiFailure};
use crate::shared::infra::language::app_text;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::resume::next_resume_ms;
use crate::shared::utils::text::split_paragraphs;
use crate::shared::utils::time::Zone;

#[derive(Debug, Clone, PartialEq)]
struct Line {
    id: String,
    role: String,
    body: String,
    blocks: Vec<Block>,
    paragraphs: Vec<Vec<Block>>,
    attachments: Vec<AttachmentWire>,
    plan: bool,
    plan_title: String,
}

fn md_blocks(text: &str) -> Vec<Block> {
    split_bot_text(text).iter().map(keep_block_words).collect()
}

fn md_user_blocks(text: &str) -> Vec<Block> {
    split_user_text(text).iter().map(keep_block_words).collect()
}

fn md_paragraphs(text: &str) -> Vec<Vec<Block>> {
    let parts = split_paragraphs(text);
    if parts.len() < 2 {
        return vec![];
    }
    parts.iter().map(|part| md_blocks(part)).collect()
}

fn plan_heading(body: &str) -> Option<String> {
    body.lines().find_map(|line| {
        let rest = line.trim().strip_prefix('#')?;
        if !rest.chars().next().is_some_and(char::is_whitespace) {
            return None;
        }
        let title = rest.trim().trim_end_matches('#').trim();
        (!title.is_empty()).then(|| title.chars().take(200).collect())
    })
}

#[derive(Debug, Clone, PartialEq)]
struct View {
    language: String,
    loaded: bool,
    id: String,
    title: String,
    status: String,
    deleted: bool,
    error: String,
    error_code: String,
    error_attachment: String,
    error_limit: String,
    error_reason: String,
    error_opens_at: String,
    error_key_source: String,
    running: bool,
    note: String,
    purchased_credits: bool,
    stopping: bool,
    lines: Vec<Line>,
    live: String,
    seq: f64,
    sent: f64,
    taken: String,
    version: f64,
    link: String,
    delay_ms: f64,
    plan_gate: bool,
    model_rejected: bool,
    model: String,
    key_source: String,
    used_own_key: bool,
    publish: PublishWire,
    has_publish: bool,
    publish_error: String,
    actions: Vec<ActionWire>,
    from_bot_plan: bool,
}

impl View {
    fn fresh(route: &str) -> View {
        View::fresh_in("ko", route)
    }

    fn fresh_in(language: &str, route: &str) -> View {
        View {
            language: language.into(),
            loaded: route == "new",
            id: String::new(),
            title: if route == "new" {
                catalog_text(language, "code.session.new", &[])
            } else {
                String::new()
            },
            status: "idle".into(),
            deleted: false,
            error: String::new(),
            error_code: String::new(),
            error_attachment: String::new(),
            error_limit: String::new(),
            error_reason: String::new(),
            error_opens_at: String::new(),
            error_key_source: String::new(),
            running: false,
            note: String::new(),
            purchased_credits: false,
            stopping: false,
            lines: Vec::new(),
            live: String::new(),
            seq: 0.0,
            sent: 0.0,
            taken: String::new(),
            version: if route == "new" { 1.0 } else { 0.0 },
            link: String::new(),
            delay_ms: 0.0,
            plan_gate: false,
            model_rejected: false,
            model: String::new(),
            key_source: String::new(),
            used_own_key: false,
            publish: PublishWire::default(),
            has_publish: false,
            publish_error: String::new(),
            actions: Vec::new(),
            from_bot_plan: false,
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
            deleted: self.deleted,
            error: self.error.clone(),
            error_code: self.error_code.clone(),
            error_attachment: self.error_attachment.clone(),
            error_limit: self.error_limit.clone(),
            error_reason: self.error_reason.clone(),
            error_opens_at: self.error_opens_at.clone(),
            error_key_source: self.error_key_source.clone(),
            running: self.running,
            note: self.note.clone(),
            purchased_credits: self.purchased_credits,
            stopping: self.stopping,
            lines: self
                .lines
                .iter()
                .map(|line| shapes::CodeLine {
                    id: line.id.clone(),
                    role: line.role.clone(),
                    body: line.body.clone(),
                    blocks: line.blocks.iter().cloned().map(block_shape).collect(),
                    paragraphs: line.paragraphs.iter().map(|p| p.iter().cloned().map(block_shape).collect()).collect(),
                    attachments: line.attachments.iter().map(|a| attachment_shape_in(&self.language, a)).collect(),
                    plan: line.plan,
                    plan_title: line.plan_title.clone(),
                })
                .collect(),
            live: self.live.clone(),
            live_blocks: md_blocks(&self.live).into_iter().map(block_shape).collect(),
            live_paragraphs: md_paragraphs(&self.live)
                .into_iter()
                .map(|p| p.into_iter().map(block_shape).collect())
                .collect(),
            seq: self.seq,
            sent: self.sent,
            taken: self.taken.clone(),
            version: self.version,
            link: self.link.clone(),
            delay_ms: self.delay_ms,
            plan_gate: self.plan_gate,
            model_rejected: self.model_rejected,
            model: self.model.clone(),
            publish: super::publish_shape(&self.publish),
            has_publish: self.has_publish,
            publish_error: self.publish_error.clone(),
            actions: self.actions.iter().map(super::action_shape).collect(),
            user_ink: crate::shared::utils::ink::theme_ink("push.bubbleFill"),
            bot_ink: crate::shared::utils::ink::theme_ink("push.fill"),
            chip_ink: crate::shared::utils::ink::theme_ink("push.bg"),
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
    pending_key_source: String,
    pending_attachments: Vec<String>,
    accepted: bool,
    kept: Option<Kept>,
    recalled: bool,
    forget: bool,
    unsure: bool,
    unstarted_line: Option<String>,
    resume: bool,
    cancel: bool,
    terminal: bool,
    retries: usize,
    reconnect_since: Option<f64>,
    gone_once: bool,
    reload: bool,
    publish_dirty: bool,
    actions_dirty: bool,
}

impl Slot {
    fn fresh(route: &str) -> Slot {
        Slot::fresh_in("ko", route)
    }

    fn fresh_in(language: &str, route: &str) -> Slot {
        Slot {
            view: View::fresh_in(language, route),
            pending: None,
            pending_model: String::new(),
            pending_key_source: String::new(),
            pending_attachments: Vec::new(),
            accepted: false,
            kept: None,
            recalled: false,
            forget: false,
            unsure: false,
            unstarted_line: None,
            resume: false,
            cancel: false,
            terminal: false,
            retries: 0,
            reconnect_since: None,
            gone_once: false,
            reload: false,
            publish_dirty: false,
            actions_dirty: false,
        }
    }
}

fn consent_refusal(code: &str) -> bool {
    matches!(code, "CONSENT_REQUIRED" | "AI_TRANSFER_UPDATE_REQUIRED")
}

fn mark_unstarted(slot: &mut Slot) {
    slot.unstarted_line = slot.view.lines.last().filter(|line| line.id.starts_with("local-")).map(|line| line.id.clone());
}

fn surely_refused(status: u16) -> bool {
    (400..500).contains(&status) && status != 408
}

fn clear_consent_send(slot: &mut Slot) {
    if !slot.accepted && slot.view.lines.last().is_some_and(|line| line.id.starts_with("local-")) {
        slot.view.lines.pop();
    }
    slot.pending = None;
    slot.pending_model.clear();
    slot.pending_key_source.clear();
    slot.pending_attachments.clear();
    slot.view.error.clear();
    slot.view.error_code.clear();
    slot.view.error_attachment.clear();
    slot.view.running = false;
    slot.view.loaded = true;
    slot.view.link.clear();
    slot.resume = false;
    slot.reload = false;
    slot.gone_once = false;
    slot.retries = 0;
    slot.reconnect_since = None;
    slot.view.bump();
}

#[derive(Debug, Default)]
pub struct Desk {
    sign_in: u64,
    language: String,
    slots: HashMap<String, Slot>,
    readings: HashMap<String, bool>,
}

impl Desk {
    pub fn begin_reading(&mut self, id: &str) {
        self.readings.insert(id.to_string(), false);
    }

    pub fn cancel_reading(&mut self, id: &str) -> bool {
        self.readings.get_mut(id).map(|cancelled| *cancelled = true).is_some()
    }

    pub fn reading_cancelled(&self, id: &str) -> bool {
        self.readings.get(id).copied().unwrap_or_default()
    }

    pub fn end_reading(&mut self, id: &str) {
        self.readings.remove(id);
    }

    pub fn model(&mut self, route: &str) -> String {
        self.slot(route).view.model.clone()
    }

    pub fn used_own_key(&mut self, route: &str) -> bool {
        self.slot(route).view.used_own_key
    }

    pub fn key_source(&mut self, route: &str) -> String {
        self.slot(route).view.key_source.clone()
    }

    pub fn set_language(&mut self, language: &str) {
        self.language = language.into();
    }

    pub fn sync(&mut self, sign_in: u64) {
        if self.sign_in != sign_in {
            self.slots.clear();
            self.sign_in = sign_in;
        }
    }

    fn slot(&mut self, route: &str) -> &mut Slot {
        self.slots.entry(route.to_string()).or_insert_with(|| Slot::fresh_in(&self.language, route))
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

    pub fn forget_session(&mut self, id: &str) {
        if id.is_empty() {
            return;
        }
        self.slots.remove(id);
        self.slots.retain(|_, slot| slot.view.id != id);
    }
}

fn answer(view: &View) -> Next {
    Next::Done(Reply::Answer(Ok(view.value())))
}

fn emit(view: &View) -> Next {
    Next::Emit(Reply::Answer(Ok(view.value())))
}

const TITLE_CHARS: usize = 40;

fn title_of(text: &str) -> String {
    let line = text.lines().next().unwrap_or("").trim();
    let mut title: String = line.chars().take(TITLE_CHARS).collect();
    if line.chars().count() > TITLE_CHARS {
        if let Some(space) = title.rfind(' ').filter(|&at| title[..at].chars().count() >= TITLE_CHARS / 2) {
            title.truncate(space);
        }
        title.truncate(title.trim_end().len());
        title.push('…');
    }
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

fn with_key_source(mut body: Json, key_source: &str) -> Json {
    if !key_source.is_empty() {
        body["keySource"] = json!(key_source);
    }
    body
}

fn with_attachments(mut body: Json, ids: &[String]) -> Json {
    if !ids.is_empty() {
        body["attachments"] = json!(ids);
    }
    body
}

fn model_rejection(code: &str) -> bool {
    code == "MODEL_NOT_ALLOWED" || code == "VALIDATION_ERROR"
}

fn detail<'a>(failure: &'a ApiFailure, key: &str) -> Option<&'a str> {
    failure.details.as_ref()?.get(key)?.as_str()
}

fn is_attachment_failure(failure: &ApiFailure) -> bool {
    detail(failure, "field") == Some("attachments") || failure.code == "ATTACHMENT_IN_USE"
}

fn send_failure(language: &str, failure: &ApiFailure) -> (String, String) {
    let id = detail(failure, "id").unwrap_or_default().to_string();
    if detail(failure, "field") == Some("attachments") {
        return (catalog_text(language, ATTACHMENTS_REJECTED, &[]), id);
    }
    if failure.code == "ATTACHMENT_IN_USE" {
        return (catalog_text(language, ATTACHMENT_IN_USE_MESSAGE, &[]), id);
    }
    if failure.code == "CODE_UNAVAILABLE" {
        return (catalog_text(language, "code.off", &[]), String::new());
    }
    if failure.status == 413 {
        return (catalog_text(language, ATTACHMENTS_TOO_BIG, &[]), String::new());
    }
    (failure_text(language, failure, SEND_FAILED), String::new())
}

fn model_rejected_outcome(outcome: &exact_runner::Outcome) -> bool {
    if let Some(failure) = outcome_failure(outcome) {
        return (failure.status == 403 || failure.status == 400) && !is_attachment_failure(&failure) && model_rejection(&failure.code);
    }
    match outcome {
        exact_runner::Outcome::Failed { message, .. } => message.contains("MODEL_NOT_ALLOWED") || message.contains("VALIDATION_ERROR"),
        _ => false,
    }
}

fn accept(slot: &mut Slot) {
    if !slot.accepted && !slot.unsure {
        slot.forget = slot.kept.is_some();
        if !slot.pending_key_source.is_empty() {
            slot.view.key_source = slot.pending_key_source.clone();
        }
        slot.view.used_own_key |= slot.view.key_source == "OWN_KEY";
        slot.accepted = true;
        slot.view.sent += 1.0;
        slot.view.bump();
    }
}

fn kind_label(language: &str, kind: &str) -> String {
    match kind {
        "image" => catalog_text(language, "code.session.kind.image", &[]),
        "pdf" => "PDF".into(),
        "text" => catalog_text(language, "code.session.kind.text", &[]),
        other => other.into(),
    }
}

fn size_label(bytes: f64) -> String {
    if bytes >= 1024.0 * 1024.0 {
        format!("{:.1}MB", bytes / (1024.0 * 1024.0))
    } else if bytes >= 1024.0 {
        format!("{}KB", (bytes / 1024.0).round() as i64)
    } else {
        format!("{}B", bytes.max(0.0).round() as i64)
    }
}

fn attachment_shape_in(language: &str, attachment: &AttachmentWire) -> shapes::CodeAttachment {
    shapes::CodeAttachment {
        id: attachment.id.clone(),
        name: attachment.name.clone(),
        kind: kind_label(language, &attachment.kind),
        format: attachment.kind.to_ascii_lowercase(),
        size: size_label(attachment.size_bytes),
        notice: match attachment.original_removed_reason.as_deref() {
            Some("RESIDENT_NUMBER") => catalog_text(language, "upload.originalRemoved", &[]),
            _ => String::new(),
        },
    }
}

fn note_of(language: &str, kind: &str, text: &str, name: &str) -> String {
    if !text.is_empty() {
        return text.to_string();
    }
    match kind {
        "status" if name == "planning" => catalog_text(language, "code.session.note.planning", &[]),
        "status" if name == "plugins" => catalog_text(language, "code.session.note.plugins", &[]),
        "status" if name == "waiting_input" => catalog_text(language, "code.session.note.waiting", &[]),
        "tool" if !name.is_empty() => catalog_text(language, "code.session.tool", &[("name", name)]),
        _ => String::new(),
    }
}

enum Frame {
    Token {
        seq: f64,
        text: String,
    },
    Status {
        seq: f64,
        note: String,
        purchased: bool,
    },
    NetworkBlocked {
        seq: f64,
    },
    Tool {
        seq: f64,
        note: String,
    },
    Diff {
        seq: f64,
        note: String,
    },
    PublishPending {
        seq: f64,
        id: String,
        files: Vec<PublishFileWire>,
        totals: PublishTotalsWire,
    },
    ActionPending {
        seq: f64,
        action: ActionWire,
    },
    Done {
        seq: f64,
        purchased: bool,
    },
    Error {
        seq: f64,
        code: String,
        message: String,
        user_message: String,
        limit: String,
        reason: String,
        opens_at: Option<String>,
        key_source: String,
        company: String,
    },
    Cancelled {
        seq: f64,
    },
}

fn frame_of(language: &str, data: &str) -> Option<Frame> {
    let v: Json = serde_json::from_str(data).ok()?;
    let kind = v.get("type").and_then(Json::as_str)?;
    let seq = v.get("seq").and_then(Json::as_f64).unwrap_or(0.0);
    let text = v.get("text").and_then(Json::as_str).unwrap_or_default();
    let name = v.get("name").and_then(Json::as_str).unwrap_or_default();
    let phase = v.get("phase").and_then(Json::as_str).unwrap_or_default();
    let purchased = v.get("purchasedCredits").and_then(Json::as_bool).unwrap_or_default();
    Some(match kind {
        "token" => Frame::Token { seq, text: text.to_string() },
        "status" if phase == "network_blocked" => Frame::NetworkBlocked { seq },
        "status" => Frame::Status {
            seq,
            note: note_of(language, "status", text, phase),
            purchased,
        },
        "tool" => Frame::Tool {
            seq,
            note: note_of(language, "tool", text, name),
        },
        "diff" => Frame::Diff {
            seq,
            note: v.get("path").and_then(Json::as_str).unwrap_or_default().to_string(),
        },
        "publish_pending" => {
            let id = v.get("publishId").and_then(Json::as_str).unwrap_or_default();
            if id.is_empty() {
                return None;
            }
            Frame::PublishPending {
                seq,
                id: id.to_string(),
                files: publish_files(v.get("files")),
                totals: publish_totals(v.get("totals")),
            }
        }
        "action_pending" => Frame::ActionPending {
            seq,
            action: pending_action(&v)?,
        },
        "done" => Frame::Done { seq, purchased },
        "error" => {
            let error = v.get("error").filter(|e| e.is_object());
            let details = v.get("details").or_else(|| error.and_then(|e| e.get("details"))).filter(|d| d.is_object());
            Frame::Error {
                seq,
                code: v
                    .get("code")
                    .and_then(Json::as_str)
                    .or_else(|| error.and_then(|e| e.get("code")).and_then(Json::as_str))
                    .unwrap_or_default()
                    .to_string(),
                message: v
                    .get("message")
                    .and_then(Json::as_str)
                    .or_else(|| error.and_then(|e| e.get("message")).and_then(Json::as_str))
                    .map_or_else(|| catalog_text(language, SEND_FAILED, &[]), str::to_string),
                user_message: v
                    .get("userMessage")
                    .and_then(Json::as_str)
                    .or_else(|| error.and_then(|e| e.get("userMessage")).and_then(Json::as_str))
                    .unwrap_or_default()
                    .to_string(),
                limit: details.and_then(|d| d.get("limit")).and_then(Json::as_str).unwrap_or_default().to_string(),
                reason: details.and_then(|d| d.get("reason")).and_then(Json::as_str).unwrap_or_default().to_string(),
                opens_at: details
                    .and_then(|d| d.get("opensAt"))
                    .and_then(Json::as_str)
                    .map(str::to_string)
                    .filter(|at| !at.is_empty()),
                key_source: details.and_then(|d| d.get("keySource")).and_then(Json::as_str).unwrap_or_default().to_string(),
                company: details.and_then(|d| d.get("company")).and_then(Json::as_str).unwrap_or_default().to_string(),
            }
        }
        "cancelled" => Frame::Cancelled { seq },
        _ => return None,
    })
}

fn push_network_blocked(language: &str, lines: &mut Vec<Line>, seq: f64) {
    let id = format!("network-blocked-{}", seq_text(seq));
    if lines.iter().any(|line| line.id == id) {
        return;
    }
    let body = catalog_text(language, NETWORK_BLOCKED_LINE, &[]);
    lines.push(Line {
        id,
        role: "assistant".into(),
        body: body.clone(),
        blocks: md_blocks(&body),
        paragraphs: Vec::new(),
        attachments: Vec::new(),
        plan: false,
        plan_title: String::new(),
    });
}

fn apply_saved(language: &str, now: f64, zone: Zone, view: &mut View, messages: Vec<MessageWire>, events: Vec<EventWire>) {
    let from_bot_plan = view.from_bot_plan;
    let mut first_user = true;
    view.lines = messages
        .into_iter()
        .map(|message| {
            let blocks = if message.role == "user" {
                md_user_blocks(&message.body)
            } else {
                md_blocks(&message.body)
            };
            let is_first_user = message.role == "user" && first_user;
            if message.role == "user" {
                first_user = false;
            }
            let plan_title = if from_bot_plan && is_first_user {
                plan_heading(&message.body).unwrap_or_default()
            } else {
                String::new()
            };
            let plan = from_bot_plan && is_first_user && !plan_title.is_empty();
            Line {
                id: message.id,
                role: message.role,
                body: message.body.clone(),
                blocks,
                paragraphs: md_paragraphs(&message.body),
                attachments: message.attachments,
                plan,
                plan_title,
            }
        })
        .collect();
    view.live.clear();
    view.seq = 0.0;
    let mut next_run = false;
    let mut done = false;
    for event in events {
        done = event.kind == "done";
        if next_run {
            view.live.clear();
            view.error.clear();
            view.error_code.clear();
            view.error_limit.clear();
            view.error_reason.clear();
            view.error_opens_at.clear();
            view.error_key_source.clear();
            view.purchased_credits = false;
            next_run = false;
        }
        view.seq = view.seq.max(event.seq);
        if event.kind == "status" && event.phase == "network_blocked" {
            push_network_blocked(language, &mut view.lines, event.seq);
        } else if event.kind == "token" {
            view.live.push_str(&event.text);
        } else if (event.kind == "status" || event.kind == "tool") && !event.text.is_empty() {
            view.note = event.text;
        }
        if event.purchased_credits && (event.kind == "status" || event.kind == "done") {
            view.purchased_credits = true;
        }
        if event.kind == "error" && event.error_code == "CODE_LIMIT_REACHED" {
            view.error_code = event.error_code.clone();
            view.error_limit = event.error_limit.clone();
            view.error_reason = event.error_reason.clone();
            view.error_opens_at = event.error_opens_at.clone().unwrap_or_default();
            view.error_key_source = event.error_key_source.clone();
            view.error = refusal_text(language, &event.error_reason, &event.error_limit, event.error_opens_at.as_deref(), now, zone);
        }
        if event.kind == "error" && event.error_code == "RUN_LOST" {
            view.error_code = event.error_code.clone();
            view.error = event.error_message.clone();
        }
        let own = view.key_source == "OWN_KEY";
        if let Some(text) = (event.kind == "error")
            .then(|| keys::refusal_text(language, &event.error_code, &event.error_company, &view.model, own))
            .flatten()
        {
            view.error_code = event.error_code.clone();
            view.error = text;
        }
        if event.kind == "done" || event.kind == "error" || event.kind == "cancelled" {
            next_run = true;
        }
    }
    let bare = |text: &str| text.split_whitespace().collect::<String>();
    if next_run
        && view
            .lines
            .last()
            .is_some_and(|line| line.role == "assistant" && (done || bare(&line.body) == bare(&view.live)))
    {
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
    let paragraphs = md_paragraphs(&body);
    view.lines.push(Line {
        id,
        role: "assistant".into(),
        body,
        blocks,
        paragraphs,
        attachments: Vec::new(),
        plan: false,
        plan_title: String::new(),
    });
}

fn apply_frame(language: &str, now: f64, zone: Zone, view: &mut View, frame: Frame) -> bool {
    match frame {
        Frame::Token { seq, text } => {
            view.seq = view.seq.max(seq);
            view.live.push_str(&text);
            view.running = true;
            false
        }
        Frame::Status { seq, note, purchased } => {
            view.seq = view.seq.max(seq);
            if !note.is_empty() {
                view.note = note;
            }
            if purchased {
                view.purchased_credits = true;
            }
            view.running = true;
            false
        }
        Frame::Tool { seq, note } | Frame::Diff { seq, note } => {
            view.seq = view.seq.max(seq);
            if !note.is_empty() {
                view.note = note;
            }
            view.running = true;
            false
        }
        Frame::NetworkBlocked { seq } => {
            view.seq = view.seq.max(seq);
            push_network_blocked(language, &mut view.lines, seq);
            view.running = true;
            false
        }
        Frame::PublishPending { seq, id, files, totals } => {
            view.seq = view.seq.max(seq);
            if view.has_publish && view.publish.id == id {
                view.publish.status = "PENDING".into();
                view.publish.files = files;
                view.publish.totals = totals;
                view.publish.pull_request = Default::default();
                view.publish.published_as.clear();
                view.publish.error = Default::default();
                view.publish.published_at.clear();
            } else {
                view.publish = PublishWire::pending(id, files, totals);
            }
            view.has_publish = true;
            view.publish_error.clear();
            view.running = true;
            false
        }
        Frame::ActionPending { seq, action } => {
            view.seq = view.seq.max(seq);
            if !view.actions.iter().any(|existing| existing.id == action.id) {
                view.actions.insert(0, action);
            }
            view.running = true;
            false
        }
        Frame::Done { seq, purchased } => {
            view.seq = view.seq.max(seq);
            fold_live(view);
            view.running = false;
            view.status = "succeeded".into();
            view.note.clear();
            view.link.clear();
            if purchased {
                view.purchased_credits = true;
            }
            true
        }
        Frame::Error {
            seq,
            code,
            message,
            user_message,
            limit,
            reason,
            opens_at,
            key_source,
            company,
        } => {
            view.seq = view.seq.max(seq);
            view.running = false;
            view.status = "failed".into();
            view.error_code = code;
            view.error_limit = limit;
            view.error_reason = reason;
            view.error_opens_at = opens_at.clone().unwrap_or_default();
            view.error_key_source = key_source;
            let own = view.key_source == "OWN_KEY";
            view.error = if let Some(text) = keys::refusal_text(language, &view.error_code, &company, &view.model, own) {
                text
            } else if view.error_code == "CODE_LIMIT_REACHED" {
                refusal_text(language, &view.error_reason, &view.error_limit, opens_at.as_deref(), now, zone)
            } else if view.error_code == NEEDS_PERSON {
                user_message
            } else {
                message
            };
            view.note.clear();
            view.link.clear();
            true
        }
        Frame::Cancelled { seq } => {
            view.seq = view.seq.max(seq);
            fold_live(view);
            view.running = false;
            view.status = "cancelled".into();
            view.note.clear();
            view.link.clear();
            true
        }
    }
}

fn apply_publish(view: &mut View, result: Result<Option<Json>, ApiFailure>) {
    match result {
        Ok(Some(body)) => {
            view.publish = read_publish(&body).unwrap_or_default();
            view.has_publish = !view.publish.id.is_empty();
            view.publish_error.clear();
        }
        Ok(None) => {
            view.publish = PublishWire::default();
            view.has_publish = false;
            view.publish_error.clear();
        }
        Err(failure) if failure.status == 404 || failure.code == NO_PUBLISH => {
            view.publish = PublishWire::default();
            view.has_publish = false;
            view.publish_error.clear();
        }
        Err(_) => {}
    }
}

fn apply_actions(view: &mut View, result: Result<Option<Json>, ApiFailure>) {
    match result {
        Ok(Some(body)) => view.actions = read_actions(&body),
        Ok(None) => view.actions.clear(),
        Err(_) => {}
    }
}

enum Then {
    Send(String),
    Follow,
}

enum AfterPublish {
    Open,
    Stream,
}

enum AfterActions {
    Open,
    Stream,
}

enum Step {
    Start,
    Token(Then),
    Creating,
    Loading,
    Publish(AfterPublish),
    Actions(AfterActions),
    Cancelling,
    Streaming,
    Keep(Keep, After),
    Recall(Box<Got>),
}

enum Keep {
    Claim(Claim),
    Read,
    Dir(Box<Got>),
    Write,
}

enum After {
    Create(String, Json),
    Message(String, Json, Option<String>),
    Created(bool, String),
    Done,
}

pub struct Thread {
    route: String,
    at: Step,
    following: bool,
}

impl Thread {
    pub fn new(route: &str) -> Thread {
        Thread {
            route: route.into(),
            at: Step::Start,
            following: false,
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

    fn key_create(&self, app: &mut App, store: &Store, now: f64, text: &str, body: &Json, filed: Option<Kept>) {
        let held = app.code().slot(&self.route).kept.clone().filter(|kept| kept.body.is_some()).or(filed);
        let next = Kept::create(app, store, now, held.as_ref(), text, body);
        let slot = app.code().slot(&self.route);
        slot.unsure = held.is_some_and(|held| held.key == next.key && held.raw.is_none() && next.text != text);
        slot.kept = Some(next);
    }

    fn keep(&mut self, app: &mut App, after: After) -> Next {
        if app.user_id.is_empty() {
            return self.kept_then(app, after);
        }
        let (claim, need) = Claim::new(&app.user_id);
        self.at = Step::Keep(Keep::Claim(claim), after);
        Next::Need(need)
    }

    fn kept_then(&mut self, app: &mut App, after: After) -> Next {
        match after {
            After::Create(_, body) => {
                let key = app.code().slot(&self.route).kept.as_ref().map(|kept| kept.key.clone()).unwrap_or_default();
                self.at = Step::Creating;
                post_create(body, &key)
            }
            After::Message(id, body, token) => self.open_stream(message_stream(app, &id, &body, token.as_deref())),
            After::Created(cancel, session_id) => {
                self.adopt_session_route(app);
                if cancel {
                    self.at = Step::Cancelling;
                    return post_cancel(&session_id);
                }
                self.token(Then::Follow)
            }
            After::Done => self.done(app),
        }
    }

    fn open_stream(&mut self, request: exact_runner::Request) -> Next {
        self.at = Step::Streaming;
        Next::Need(Need::Stream(request))
    }

    fn follow(&mut self, app: &mut App, token: Option<&str>) -> Next {
        self.following = true;
        let slot = app.code().slot(&self.route);
        let id = slot.view.id.clone();
        slot.resume = false;
        slot.reload = false;
        slot.terminal = false;
        slot.view.link.clear();
        slot.view.running = true;
        if id.is_empty() {
            slot.view.error = catalog_text(&slot.view.language, SEND_FAILED, &[]);
            slot.view.running = false;
            return self.done(app);
        }
        let seq_n = slot.view.seq;
        self.open_stream(active_stream(app, &id, seq_n, token))
    }

    fn begin_send(&mut self, app: &mut App, store: &Store, now: f64, token: Option<&str>, text: String) -> Next {
        self.following = false;
        let default_title = app_text(app, "code.session.new", &[]);
        let slot = app.code().slot(&self.route);
        slot.terminal = false;
        slot.cancel = false;
        slot.retries = 0;
        slot.reconnect_since = None;
        slot.gone_once = false;
        slot.reload = false;
        slot.view.error.clear();
        slot.view.error_code.clear();
        slot.view.error_limit.clear();
        slot.view.error_reason.clear();
        slot.view.error_opens_at.clear();
        slot.view.error_key_source.clear();
        slot.view.model_rejected = false;
        slot.view.publish_error.clear();
        slot.view.purchased_credits = false;
        slot.view.stopping = false;
        slot.view.status.clear();
        slot.publish_dirty = false;
        slot.actions_dirty = false;
        slot.view.running = true;
        slot.view.link.clear();
        let model = slot.pending_model.clone();
        let attachments = slot.pending_attachments.clone();
        let key_source = slot.pending_key_source.clone();
        if slot.view.id.is_empty() {
            let body = with_attachments(with_model(json!({ "title": title_of(&text), "text": text }), &model), &attachments);
            let body = with_key_source(body, &key_source);
            if app.user_id.is_empty() {
                self.key_create(app, store, now, &text, &body, None);
            }
            return self.keep(app, After::Create(text, body));
        }
        let id = slot.view.id.clone();
        let body = with_key_source(with_attachments(with_model(json!({ "text": text }), &model), &attachments), &key_source);
        let known = slot
            .view
            .lines
            .iter()
            .filter(|line| !line.id.starts_with("local-"))
            .map(|line| line.id.clone())
            .collect();
        slot.kept = Some(Kept::message(now, &text, known));
        let _ = store;
        self.keep(app, After::Message(id, body, token.map(str::to_string)))
    }

    fn retry(&mut self, app: &mut App, now: f64, reload: bool) -> Next {
        let route = self.route.clone();
        let stop = {
            let slot = app.code().slot(&route);
            slot.terminal || slot.cancel
        };
        if stop {
            let slot = app.code().slot(&route);
            slot.resume = false;
            slot.reload = false;
            slot.view.running = false;
            slot.view.link.clear();
            return self.done(app);
        }
        let slot = app.code().slot(&route);
        let since = slot.reconnect_since.unwrap_or(now);
        let Some(delay) = next_resume_ms(slot.retries, (now - since).max(0.0)) else {
            slot.resume = false;
            slot.reload = false;
            slot.retries = 0;
            slot.reconnect_since = None;
            slot.gone_once = false;
            slot.view.running = false;
            slot.view.link.clear();
            slot.view.note.clear();
            slot.view.error_code = STREAM_LOST_CODE.into();
            slot.view.error = catalog_text(&slot.view.language, STREAM_LOST, &[]);
            slot.view.bump();
            return answer(&slot.view.clone());
        };
        slot.retries += 1;
        slot.reconnect_since = Some(since);
        slot.resume = true;
        slot.reload = reload;
        slot.view.running = true;
        slot.view.link = "resume".into();
        slot.view.delay_ms = delay;
        slot.view.bump();
        answer(&slot.view.clone())
    }

    fn lost(&mut self, app: &mut App, now: f64) -> Next {
        self.retry(app, now, false)
    }

    fn retry_load(&mut self, app: &mut App, now: f64) -> Next {
        self.retry(app, now, true)
    }

    fn fail_send(&mut self, app: &mut App, code: &str, message: String, user_message: Option<String>) -> Next {
        let slot = app.code().slot(&self.route);
        if consent_refusal(code) {
            clear_consent_send(slot);
            return self.done(app);
        }
        slot.view.error_code = code.into();
        slot.view.error_limit.clear();
        slot.view.error_reason.clear();
        slot.view.error_opens_at.clear();
        slot.view.error_key_source.clear();
        let own = slot.pending_key_source == "OWN_KEY" || (slot.pending_key_source.is_empty() && slot.view.key_source == "OWN_KEY");
        let model = if slot.pending_model.is_empty() {
            &slot.view.model
        } else {
            &slot.pending_model
        };
        let keyed = keys::refusal_text(&slot.view.language, code, "", model, own);
        slot.view.error = match keyed {
            Some(text) => text,
            None if code == NEEDS_PERSON => user_message.unwrap_or_default(),
            None => message,
        };
        slot.view.running = false;
        slot.view.stopping = false;
        slot.view.loaded = true;
        slot.view.link.clear();
        slot.view.bump();
        self.done(app)
    }

    fn finish_open(&mut self, app: &mut App, now: f64) -> Next {
        let (running, gone_once) = {
            let slot = app.code().slot(&self.route);
            (slot.view.running, slot.gone_once)
        };
        if running {
            if gone_once {
                return self.lost(app, now);
            }
            return self.token(Then::Follow);
        }
        let slot = app.code().slot(&self.route);
        slot.gone_once = false;
        slot.reload = false;
        slot.reconnect_since = None;
        slot.retries = 0;
        fold_live(&mut slot.view);
        slot.view.live.clear();
        slot.view.running = false;
        slot.view.note.clear();
        slot.view.link.clear();
        self.done(app)
    }

    fn load(&mut self, id: &str) -> Next {
        self.at = Step::Loading;
        get_one(id)
    }
}

impl crate::app::flow::Flow for Thread {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let next = self.advance(app, store, now, got);
        if matches!(next, Next::Done(_)) && app.code().slot(&self.route).forget {
            return self.keep(app, After::Done);
        }
        next
    }
}

impl Thread {
    fn advance(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let route = self.route.clone();
        match (std::mem::replace(&mut self.at, Step::Start), got) {
            (Step::Start, _) => {
                let slot = app.code().slot(&route);
                if let Some(text) = slot.pending.take() {
                    return self.token(Then::Send(text));
                }
                if slot.resume && !slot.view.id.is_empty() {
                    if slot.reload {
                        slot.resume = false;
                        slot.reload = false;
                        let id = slot.view.id.clone();
                        return self.load(&id);
                    }
                    return self.token(Then::Follow);
                }
                if route == "new" && slot.view.id.is_empty() {
                    slot.view.loaded = true;
                    return self.done(app);
                }
                let id = if slot.view.id.is_empty() { route } else { slot.view.id.clone() };
                self.load(&id)
            }
            (Step::Keep(Keep::Claim(mut claim), after), got) => match claim.step(&got) {
                Some(need) => {
                    self.at = Step::Keep(Keep::Claim(claim), after);
                    Next::Need(need)
                }
                None => {
                    self.at = Step::Keep(Keep::Read, after);
                    Next::Need(sent::read(&app.user_id, sent::CODE))
                }
            },
            (Step::Keep(Keep::Read, after), got) => {
                if matches!(after, After::Create(..)) {
                    let kept = sent::found(&got, &app.user_id, &route);
                    if let After::Create(text, body) = &after {
                        self.key_create(app, store, now, text, body, kept);
                    }
                }
                self.at = Step::Keep(Keep::Dir(Box::new(got)), after);
                Next::Need(sent::make_dir())
            }
            (Step::Keep(Keep::Dir(file), after), _) => {
                let slot = app.code().slot(&route);
                let kept = slot.kept.clone().filter(|_| !slot.forget);
                if slot.forget {
                    slot.forget = false;
                    if !slot.unsure {
                        slot.kept = None;
                    }
                }
                self.at = Step::Keep(Keep::Write, after);
                Next::Need(sent::write(&file, &app.user_id, &route, kept.as_ref()))
            }
            (Step::Keep(Keep::Write, after), _) => self.kept_then(app, after),
            (Step::Recall(loaded), got) => {
                let kept = sent::found(&got, &app.user_id, &route);
                let slot = app.code().slot(&route);
                slot.recalled = true;
                slot.kept = slot.kept.take().or(kept);
                self.at = Step::Loading;
                self.advance(app, store, now, *loaded)
            }
            (Step::Token(then), Got::Access(token)) => match then {
                Then::Send(text) => self.begin_send(app, store, now, token.as_deref(), text),
                Then::Follow => self.follow(app, token.as_deref()),
            },
            (Step::Creating, Got::Api(result)) => match data_of(Got::Api(result)) {
                Ok(Some(body)) => match read_session(&body) {
                    Some(session) => {
                        let default_title = app_text(app, "code.session.new", &[]);
                        let (cancel, session_id) = {
                            let slot = app.code().slot(&route);
                            slot.view.id = session.id.clone();
                            if slot.view.title.is_empty() || slot.view.title == default_title {
                                slot.view.title = session.title.clone();
                            }
                            slot.view.status = session.outcome.clone().unwrap_or_else(|| session.status.clone());
                            slot.view.model = session.model.clone().unwrap_or_default();
                            slot.view.key_source = session.key_source.clone();
                            slot.view.used_own_key = used_own_key(&session);
                            slot.view.loaded = true;
                            accept(slot);
                            slot.forget = slot.kept.is_some();
                            (slot.cancel, session.id.clone())
                        };
                        self.keep(app, After::Created(cancel, session_id))
                    }
                    None => self.fail_send(app, "", app_text(app, SEND_FAILED, &[]), None),
                },
                Ok(None) => self.fail_send(app, "", app_text(app, SEND_FAILED, &[]), None),
                Err(failure) => {
                    if surely_refused(failure.status) {
                        let slot = app.code().slot(&route);
                        mark_unstarted(slot);
                        slot.forget = slot.kept.is_some();
                    }
                    if is_attachment_failure(&failure) || failure.status == 413 {
                        let (message, id) = send_failure(&app.language, &failure);
                        let slot = app.code().slot(&route);
                        slot.view.error_attachment = id;
                        self.fail_send(app, "", message, None)
                    } else if model_rejection(&failure.code) {
                        let message = app_text(app, MODEL_NOT_ALLOWED_MESSAGE, &[]);
                        let slot = app.code().slot(&route);
                        slot.view.model_rejected = true;
                        self.fail_send(app, "", message, None)
                    } else {
                        self.fail_send(app, &failure.code, send_failure(&app.language, &failure).0, failure.user_message.clone())
                    }
                }
            },
            (Step::Loading, got @ Got::Api(Ok(_))) if !app.user_id.is_empty() && !app.code().slot(&route).recalled => {
                self.at = Step::Recall(Box::new(got));
                Next::Need(sent::read(&app.user_id, sent::CODE))
            }
            (Step::Loading, Got::Api(result)) => match data_of(Got::Api(result.clone())) {
                Ok(Some(body)) => {
                    let session = read_session(&body);
                    let messages = read_messages(&body);
                    let events = read_events(&body);
                    let zone = app.unwatched_time_zone();
                    let running = {
                        let slot = app.code().slot(&route);
                        if let Some(session) = session.as_ref() {
                            fill_session(&mut slot.view, session);
                        }
                        let language = slot.view.language.clone();
                        slot.view.error.clear();
                        slot.view.error_code.clear();
                        slot.view.error_limit.clear();
                        slot.view.error_reason.clear();
                        slot.view.error_opens_at.clear();
                        slot.view.error_key_source.clear();
                        if let Some(kept) = slot.kept.clone().filter(|kept| {
                            kept.stored_in(
                                messages
                                    .iter()
                                    .filter(|message| message.role == "user")
                                    .map(|message| (message.id.as_str(), message.body.as_str())),
                            )
                        }) {
                            slot.view.taken = kept.text;
                            slot.unsure = false;
                            accept(slot);
                            slot.forget = true;
                        }
                        apply_saved(&language, now, zone, &mut slot.view, messages, events);
                        slot.view.loaded = true;
                        slot.view.deleted = false;
                        slot.view.status == "running"
                    };
                    self.adopt_session_route(app);
                    let id = app.code().slot(&self.route).view.id.clone();
                    if !id.is_empty() {
                        app.code().slot(&self.route).view.running = running;
                        self.at = Step::Publish(AfterPublish::Open);
                        return get_publish_need(&id);
                    }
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
                    slot.view.error = catalog_text(&slot.view.language, SESSIONS_FAILED, &[]);
                    self.done(app)
                }
                Err(failure) => {
                    let retry = {
                        let slot = app.code().slot(&route);
                        slot.view.loaded = true;
                        if failure.status == 404 {
                            slot.resume = false;
                            slot.reload = false;
                            slot.gone_once = false;
                            slot.reconnect_since = None;
                            slot.retries = 0;
                            slot.view.deleted = true;
                            slot.view.error.clear();
                            slot.view.error_code.clear();
                            slot.view.plan_gate = false;
                            slot.view.running = false;
                            slot.view.link.clear();
                            slot.view.note.clear();
                            false
                        } else if slot.gone_once {
                            true
                        } else {
                            slot.view.plan_gate = failure.code == "CODE_PLAN_REQUIRED";
                            slot.view.error = if slot.view.plan_gate {
                                String::new()
                            } else {
                                failure_text(&slot.view.language, &failure, SESSIONS_FAILED)
                            };
                            false
                        }
                    };
                    if retry {
                        return self.retry_load(app, now);
                    }
                    self.done(app)
                }
            },
            (Step::Publish(after), Got::Api(result)) => {
                {
                    let slot = app.code().slot(&route);
                    apply_publish(&mut slot.view, data_of(Got::Api(result)));
                    slot.view.bump();
                }
                match after {
                    AfterPublish::Open => {
                        let id = app.code().slot(&route).view.id.clone();
                        if !id.is_empty() {
                            self.at = Step::Actions(AfterActions::Open);
                            return get_actions_need(&id);
                        }
                        self.finish_open(app, now)
                    }
                    AfterPublish::Stream => {
                        let (id, dirty) = {
                            let slot = app.code().slot(&route);
                            (slot.view.id.clone(), slot.actions_dirty)
                        };
                        if dirty && !id.is_empty() {
                            let slot = app.code().slot(&route);
                            slot.actions_dirty = false;
                            self.at = Step::Actions(AfterActions::Stream);
                            return get_actions_need(&id);
                        }
                        let slot = app.code().slot(&route);
                        slot.view.running = false;
                        slot.view.link.clear();
                        self.done(app)
                    }
                }
            }
            (Step::Actions(after), Got::Api(result)) => {
                {
                    let slot = app.code().slot(&route);
                    apply_actions(&mut slot.view, data_of(Got::Api(result)));
                    slot.view.bump();
                }
                match after {
                    AfterActions::Open => self.finish_open(app, now),
                    AfterActions::Stream => {
                        let slot = app.code().slot(&route);
                        slot.view.running = false;
                        slot.view.link.clear();
                        self.done(app)
                    }
                }
            }
            (Step::Streaming, Got::Message(message)) => {
                let cancel = app.code().slot(&route).cancel;
                if cancel {
                    app.code().slot(&route).view.running = false;
                    return self.show(app);
                }
                if let Some(frame) = frame_of(&app.language, &message.data) {
                    let pending = matches!(&frame, Frame::PublishPending { .. });
                    let action_pending = matches!(&frame, Frame::ActionPending { .. });
                    let zone = app.unwatched_time_zone();
                    let slot = app.code().slot(&route);
                    if pending {
                        slot.publish_dirty = true;
                    }
                    if action_pending {
                        slot.actions_dirty = true;
                    }
                    accept(slot);
                    slot.retries = 0;
                    slot.reconnect_since = None;
                    slot.gone_once = false;
                    slot.reload = false;
                    let language = slot.view.language.clone();
                    slot.terminal = apply_frame(&language, now, zone, &mut slot.view, frame);
                }
                self.at = Step::Streaming;
                self.show(app)
            }
            (Step::Cancelling, _) => {
                let slot = app.code().slot(&route);
                slot.view.running = false;
                slot.view.stopping = false;
                slot.view.status = "cancelled".into();
                slot.view.link.clear();
                self.done(app)
            }
            (Step::Streaming, Got::Ended(outcome)) => {
                let slot = app.code().slot(&route);
                if slot.terminal || slot.cancel {
                    slot.view.running = false;
                    slot.view.link.clear();
                    let id = slot.view.id.clone();
                    if slot.publish_dirty && !id.is_empty() {
                        slot.publish_dirty = false;
                        self.at = Step::Publish(AfterPublish::Stream);
                        return get_publish_need(&id);
                    }
                    if slot.actions_dirty && !id.is_empty() {
                        slot.actions_dirty = false;
                        self.at = Step::Actions(AfterActions::Stream);
                        return get_actions_need(&id);
                    }
                    return self.done(app);
                }
                if let Some(failure) = outcome_failure(&outcome) {
                    if !slot.accepted && surely_refused(failure.status) {
                        slot.forget = slot.kept.is_some();
                    }
                    if consent_refusal(&failure.code) && !slot.accepted {
                        let message = failure_text(&slot.view.language, &failure, SEND_FAILED);
                        return self.fail_send(app, &failure.code, message, failure.user_message.clone());
                    }
                    if is_attachment_failure(&failure) || failure.status == 413 {
                        let (message, id) = send_failure(&slot.view.language, &failure);
                        if !slot.accepted {
                            mark_unstarted(slot);
                        }
                        slot.view.error_attachment = id;
                        return self.fail_send(app, "", message, None);
                    }
                }
                if matches!(&outcome, exact_runner::Outcome::Response(response) if (200..300).contains(&response.status)) {
                    accept(slot);
                }
                if model_rejected_outcome(&outcome) {
                    if !slot.accepted {
                        mark_unstarted(slot);
                    }
                    slot.view.model_rejected = true;
                    slot.view.error = catalog_text(&slot.view.language, MODEL_NOT_ALLOWED_MESSAGE, &[]);
                    slot.view.running = false;
                    slot.view.link.clear();
                    slot.view.bump();
                    return self.done(app);
                }
                if self.following && stream_gone(&outcome) {
                    if !slot.gone_once {
                        slot.gone_once = true;
                        slot.reconnect_since = Some(now);
                        slot.retries = 0;
                        slot.resume = false;
                        let id = slot.view.id.clone();
                        if !id.is_empty() {
                            return self.load(&id);
                        }
                    }
                    return self.lost(app, now);
                }
                self.lost(app, now)
            }
            _ => self.done(app),
        }
    }
}

fn ended_no_active_stream(outcome: &exact_runner::Outcome) -> bool {
    match outcome {
        exact_runner::Outcome::Response(response) if response.status == 409 => {
            outcome_failure(outcome).is_some_and(|failure| failure.code == "NO_ACTIVE_STREAM")
        }
        exact_runner::Outcome::Failed { message, .. } => message.contains("NO_ACTIVE_STREAM") || message.contains("no active stream"),
        _ => false,
    }
}

fn stream_gone(outcome: &exact_runner::Outcome) -> bool {
    ended_no_active_stream(outcome)
        || matches!(outcome, exact_runner::Outcome::Response(response) if response.status == 204 || response.status == 404)
        || matches!(
            outcome,
            exact_runner::Outcome::Failed {
                kind: exact_runner::FailureKind::NotFound,
                ..
            }
        )
}

fn used_own_key(session: &SessionWire) -> bool {
    session.used_own_key.unwrap_or(session.key_source == "OWN_KEY")
}

fn fill_session(view: &mut View, session: &SessionWire) {
    view.id = session.id.clone();
    view.title = session.title.clone();
    view.status = session.outcome.clone().unwrap_or_else(|| session.status.clone());
    view.model = session.model.clone().unwrap_or_default();
    view.key_source = session.key_source.clone();
    view.used_own_key = used_own_key(session);
    view.from_bot_plan = session.is_bot_plan();
}

pub struct Retry {
    route: String,
}

impl Retry {
    pub fn new(route: &str) -> Retry {
        Retry { route: route.into() }
    }
}

impl crate::app::flow::Flow for Retry {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, _got: Got) -> Next {
        let slot = app.code().slot(&self.route);
        slot.resume = true;
        slot.reload = true;
        slot.gone_once = true;
        slot.retries = 0;
        slot.reconnect_since = None;
        slot.view.error.clear();
        slot.view.error_code.clear();
        slot.view.link = "resume".into();
        slot.view.delay_ms = 0.0;
        slot.view.running = true;
        slot.view.bump();
        answer(&slot.view.clone())
    }
}

pub struct Send {
    route: String,
    text: String,
    model: String,
    key_source: String,
    attachments: Vec<String>,
    files: Vec<AttachmentWire>,
}

impl Send {
    pub fn new(route: &str, text: &str, model: &str, attachments: Vec<String>, files: Vec<AttachmentWire>) -> Send {
        Send {
            route: route.into(),
            text: text.into(),
            model: model.into(),
            key_source: String::new(),
            attachments,
            files,
        }
    }

    pub fn on_key_source(mut self, key_source: &str) -> Send {
        self.key_source = key_source.into();
        self
    }
}

impl crate::app::flow::Flow for Send {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, _got: Got) -> Next {
        let default_title = app_text(app, "code.session.new", &[]);
        let slot = app.code().slot(&self.route);
        if let Some(dead) = slot.unstarted_line.take() {
            slot.view.lines.retain(|line| line.id != dead);
        }
        slot.view.lines.push(Line {
            id: format!("local-{}", slot.view.lines.len() + 1),
            role: "user".into(),
            body: self.text.clone(),
            blocks: md_user_blocks(&self.text),
            paragraphs: vec![],
            attachments: self.files.clone(),
            plan: false,
            plan_title: String::new(),
        });
        if slot.view.title.is_empty() || slot.view.title == default_title {
            slot.view.title = title_of(&self.text);
        }
        slot.pending = Some(self.text.clone());
        slot.pending_model = self.model.clone();
        slot.pending_key_source = self.key_source.clone();
        slot.pending_attachments = self.attachments.clone();
        slot.accepted = false;
        slot.unsure = false;
        slot.view.taken.clear();
        slot.view.error.clear();
        slot.view.error_code.clear();
        slot.view.error_attachment.clear();
        slot.view.error_limit.clear();
        slot.view.error_reason.clear();
        slot.view.error_opens_at.clear();
        slot.view.error_key_source.clear();
        slot.view.purchased_credits = false;
        slot.view.running = true;
        slot.view.loaded = true;
        slot.view.link = "send".into();
        slot.view.delay_ms = 0.0;
        slot.resume = false;
        slot.cancel = false;
        slot.terminal = false;
        slot.retries = 0;
        slot.reconnect_since = None;
        slot.gone_once = false;
        slot.reload = false;
        slot.publish_dirty = false;
        slot.actions_dirty = false;
        slot.view.publish_error.clear();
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
                slot.view.stopping = true;
                slot.view.note.clear();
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
                let mut refused = false;
                match data_of(Got::Api(result)) {
                    Ok(_) => slot.view.status = "cancelled".into(),
                    Err(failure) => {
                        if failure.status != 409 {
                            refused = true;
                            slot.view.error_code = failure.code.clone();
                            slot.view.error = if failure.code == NEEDS_PERSON {
                                failure.user_message.clone().unwrap_or_default()
                            } else {
                                failure_text(&slot.view.language, &failure, SEND_FAILED)
                            };
                        }
                    }
                }
                slot.view.running = refused;
                slot.view.stopping = false;
                if refused {
                    slot.cancel = false;
                    slot.resume = true;
                }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeleteStep {
    Start,
    Cancel,
    Delete,
    Wait,
    Clear,
    Done,
}

pub struct DeleteSession {
    id: String,
    stop_first: bool,
    cancel_on_busy: bool,
    cancel_ok: bool,
    tries: u32,
    at: DeleteStep,
    clear: Option<SaveDraft>,
}

impl DeleteSession {
    pub fn new(id: &str, stop_first: bool, cancel_on_busy: bool) -> DeleteSession {
        DeleteSession {
            id: id.into(),
            stop_first,
            cancel_on_busy,
            cancel_ok: true,
            tries: 0,
            at: DeleteStep::Start,
            clear: None,
        }
    }

    fn answer(&self, ok: bool, error: String, busy: bool) -> Next {
        Next::Done(Reply::Answer(Ok(shapes::CodeDeleteResult { ok, error, busy }.to_value())))
    }

    fn fail(&mut self, app: &mut App, failure: &ApiFailure) -> Next {
        self.at = DeleteStep::Done;
        let error = failure_text(&app.language, failure, DELETE_FAILED);
        self.answer(false, error, false)
    }

    fn after_clear(&mut self, next: Next) -> Next {
        match next {
            Next::Done(_) | Next::Halt(_) => {
                self.at = DeleteStep::Done;
                self.answer(true, String::new(), false)
            }
            other => other,
        }
    }

    fn succeed(&mut self, app: &mut App, store: &mut Store, now: f64) -> Next {
        app.code().forget_session(&self.id);
        let mut clear = SaveDraft::new(&self.id, "");
        let next = clear.step(app, store, now, Got::Start);
        self.clear = Some(clear);
        self.at = DeleteStep::Clear;
        self.after_clear(next)
    }
}

impl crate::app::flow::Flow for DeleteSession {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        match self.at {
            DeleteStep::Start => {
                if self.id.is_empty() {
                    self.at = DeleteStep::Done;
                    return self.answer(false, catalog_text(&app.language, DELETE_FAILED, &[]), false);
                }
                if self.stop_first {
                    self.at = DeleteStep::Cancel;
                    return post_cancel(&self.id);
                }
                self.at = DeleteStep::Delete;
                delete_need(&self.id)
            }
            DeleteStep::Cancel => {
                self.cancel_ok = data_of(got).is_ok();
                self.at = DeleteStep::Delete;
                delete_need(&self.id)
            }
            DeleteStep::Delete => {
                let failure = match data_of(got) {
                    Ok(_) => None,
                    Err(failure) => Some(failure),
                };
                match failure {
                    None => self.succeed(app, store, now),
                    Some(failure) if failure.status == 404 => self.succeed(app, store, now),
                    Some(failure) if failure.status == 409 && failure.code == "SESSION_BUSY" => {
                        if self.cancel_on_busy {
                            self.cancel_on_busy = false;
                            self.tries += 1;
                            self.at = DeleteStep::Cancel;
                            post_cancel(&self.id)
                        } else if !self.cancel_ok && self.tries < 30 {
                            self.tries += 1;
                            self.at = DeleteStep::Cancel;
                            post_cancel(&self.id)
                        } else if self.tries < 30 {
                            self.tries += 1;
                            #[cfg(not(target_arch = "wasm32"))]
                            {
                                self.at = DeleteStep::Wait;
                                Next::Need(Need::After(1000.0))
                            }
                            #[cfg(target_arch = "wasm32")]
                            {
                                self.at = DeleteStep::Done;
                                self.answer(false, String::new(), true)
                            }
                        } else {
                            self.at = DeleteStep::Done;
                            self.answer(false, String::new(), true)
                        }
                    }
                    Some(failure) => self.fail(app, &failure),
                }
            }
            DeleteStep::Wait => {
                self.at = DeleteStep::Delete;
                delete_need(&self.id)
            }
            DeleteStep::Clear => {
                let next = self.clear.as_mut().expect("clear flow").step(app, store, now, got);
                self.after_clear(next)
            }
            DeleteStep::Done => self.answer(false, String::new(), false),
        }
    }
}

pub struct PublishAction {
    route: String,
    approve: bool,
    at: ActionStep,
}

#[derive(Clone, Copy, PartialEq)]
enum ActionStep {
    Start,
    Send,
    Reread,
}

impl PublishAction {
    pub fn approve(route: &str) -> PublishAction {
        PublishAction {
            route: route.into(),
            approve: true,
            at: ActionStep::Start,
        }
    }

    pub fn discard(route: &str) -> PublishAction {
        PublishAction {
            route: route.into(),
            approve: false,
            at: ActionStep::Start,
        }
    }

    fn done(&self, app: &mut App) -> Next {
        let view = app.code().slot(&self.route).view.clone();
        answer(&view)
    }

    fn fail(&self, app: &mut App, failure: &ApiFailure) -> Next {
        let not_connected = app_text(app, PUBLISH_GITHUB_NOT_CONNECTED, &[]);
        let push_failed = app_text(app, PUBLISH_PUSH_FAILED, &[]);
        let network = app_text(app, PUBLISH_NETWORK, &[]);
        let language = app.language.clone();
        let slot = app.code().slot(&self.route);
        if failure.code == GITHUB_NOT_CONNECTED {
            slot.view.publish_error = not_connected;
        } else if failure.code == GITHUB_PUSH_FAILED || (self.approve && failure.status == 502) {
            if slot.view.has_publish {
                slot.view.publish.status = "FAILED".into();
                slot.view.publish.error = PublishErrorWire {
                    code: GITHUB_PUSH_FAILED.into(),
                    message: push_failed,
                };
                slot.view.publish_error.clear();
            } else {
                slot.view.publish_error = push_failed;
            }
        } else if failure.status == 0 {
            slot.view.publish_error = network;
        } else {
            slot.view.publish_error = failure_text(&language, &failure, if self.approve { PUBLISH_PUSH_FAILED } else { PUBLISH_DISCARD_FAILED });
        }
        slot.view.bump();
        self.done(app)
    }
}

impl crate::app::flow::Flow for PublishAction {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        let route = self.route.clone();
        match (std::mem::replace(&mut self.at, ActionStep::Start), got) {
            (ActionStep::Start, _) => {
                let id = app.code().slot(&route).view.id.clone();
                if id.is_empty() {
                    return self.done(app);
                }
                self.at = ActionStep::Send;
                if self.approve {
                    approve_need(&id)
                } else {
                    discard_need(&id)
                }
            }
            (ActionStep::Send, Got::Api(result)) => match data_of(Got::Api(result)) {
                Ok(Some(body)) => {
                    let parsed = read_publish(&body);
                    let slot = app.code().slot(&route);
                    match parsed {
                        Some(publish) => {
                            slot.view.publish = publish;
                            slot.view.has_publish = true;
                            slot.view.publish_error.clear();
                        }
                        None => {
                            slot.view.publish_error = if self.approve {
                                catalog_text(&slot.view.language, PUBLISH_PUSH_FAILED, &[])
                            } else {
                                catalog_text(&slot.view.language, PUBLISH_DISCARD_FAILED, &[])
                            };
                        }
                    }
                    slot.view.bump();
                    self.done(app)
                }
                Ok(None) => {
                    let text = if self.approve {
                        app_text(app, PUBLISH_PUSH_FAILED, &[])
                    } else {
                        app_text(app, PUBLISH_DISCARD_FAILED, &[])
                    };
                    let slot = app.code().slot(&route);
                    slot.view.publish_error = text;
                    slot.view.bump();
                    self.done(app)
                }
                Err(failure) if failure.code == PUBLISH_NOT_PENDING => {
                    let id = app.code().slot(&route).view.id.clone();
                    if id.is_empty() {
                        return self.done(app);
                    }
                    self.at = ActionStep::Reread;
                    get_publish_need(&id)
                }
                Err(failure) => self.fail(app, &failure),
            },
            (ActionStep::Reread, Got::Api(result)) => {
                let slot = app.code().slot(&route);
                apply_publish(&mut slot.view, data_of(Got::Api(result)));
                slot.view.bump();
                self.done(app)
            }
            _ => self.done(app),
        }
    }
}

fn action_mut<'a>(view: &'a mut View, id: &str) -> Option<&'a mut ActionWire> {
    view.actions.iter_mut().find(|action| action.id == id)
}

fn set_action_client_error(view: &mut View, id: &str, text: String) {
    if let Some(action) = action_mut(view, id) {
        action.client_error = text;
    }
}

fn set_action_failure(language: &str, view: &mut View, id: &str, approve: bool, failure: &ApiFailure) {
    let Some(action) = action_mut(view, id) else {
        return;
    };
    if failure.code == GITHUB_NOT_CONNECTED {
        action.client_error = catalog_text(language, ACTION_GITHUB_NOT_CONNECTED, &[]);
    } else if failure.code == PR_NOT_FROM_SESSION {
        action.client_error = catalog_text(language, ACTION_PR_NOT_FROM_SESSION, &[]);
    } else if failure.code == PR_NOT_MERGEABLE {
        action.client_error = catalog_text(language, ACTION_PR_NOT_MERGEABLE, &[]);
    } else if failure.code == CHECKS_FAILING {
        action.client_error = catalog_text(language, ACTION_CHECKS_FAILING, &[]);
    } else if failure.code == BRANCH_PROTECTED {
        action.client_error = catalog_text(language, ACTION_BRANCH_PROTECTED, &[]);
    } else if failure.code == GITHUB_PERMISSION_REQUIRED {
        action.client_error = catalog_text(language, ACTION_GITHUB_PERMISSION_REQUIRED, &[]);
    } else if failure.code == GITHUB_REPO_NOT_ALLOWED {
        action.client_error = catalog_text(language, ACTION_GITHUB_REPO_NOT_ALLOWED, &[]);
    } else if failure.code == GITHUB_CALL_FAILED || failure.status == 502 {
        action.status = "FAILED".into();
        action.error = ActionErrorWire {
            code: GITHUB_CALL_FAILED.into(),
            message: catalog_text(language, ACTION_GITHUB_CALL_FAILED, &[]),
        };
        action.client_error.clear();
    } else if failure.status == 0 {
        action.client_error = catalog_text(language, ACTION_NETWORK, &[]);
    } else {
        action.client_error = if approve {
            catalog_text(language, ACTION_FAILED, &[])
        } else {
            catalog_text(language, ACTION_DISCARD_FAILED, &[])
        };
    }
}

pub struct ActionDecision {
    route: String,
    action_id: String,
    approve: bool,
    at: ActionStep,
}

impl ActionDecision {
    pub fn approve(route: &str, action_id: &str) -> ActionDecision {
        ActionDecision {
            route: route.into(),
            action_id: action_id.into(),
            approve: true,
            at: ActionStep::Start,
        }
    }

    pub fn discard(route: &str, action_id: &str) -> ActionDecision {
        ActionDecision {
            route: route.into(),
            action_id: action_id.into(),
            approve: false,
            at: ActionStep::Start,
        }
    }

    fn done(&self, app: &mut App) -> Next {
        let view = app.code().slot(&self.route).view.clone();
        answer(&view)
    }

    fn fail(&self, app: &mut App, failure: &ApiFailure) -> Next {
        let language = app.language.clone();
        let slot = app.code().slot(&self.route);
        set_action_failure(&language, &mut slot.view, &self.action_id, self.approve, failure);
        slot.view.bump();
        self.done(app)
    }
}

impl crate::app::flow::Flow for ActionDecision {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        let route = self.route.clone();
        match (std::mem::replace(&mut self.at, ActionStep::Start), got) {
            (ActionStep::Start, _) => {
                let id = app.code().slot(&route).view.id.clone();
                if id.is_empty() || self.action_id.is_empty() {
                    return self.done(app);
                }
                self.at = ActionStep::Send;
                if self.approve {
                    action_approve_need(&id, &self.action_id)
                } else {
                    action_discard_need(&id, &self.action_id)
                }
            }
            (ActionStep::Send, Got::Api(result)) => match data_of(Got::Api(result)) {
                Ok(Some(body)) => {
                    let parsed = read_action(&body);
                    let slot = app.code().slot(&route);
                    match parsed {
                        Some(action) => {
                            if let Some(existing) = action_mut(&mut slot.view, &self.action_id) {
                                *existing = action;
                            } else {
                                slot.view.actions.insert(0, action);
                            }
                        }
                        None => {
                            let text = if self.approve {
                                catalog_text(&slot.view.language, ACTION_FAILED, &[])
                            } else {
                                catalog_text(&slot.view.language, ACTION_DISCARD_FAILED, &[])
                            };
                            set_action_client_error(&mut slot.view, &self.action_id, text);
                        }
                    }
                    slot.view.bump();
                    self.done(app)
                }
                Ok(None) => {
                    let text = if self.approve {
                        app_text(app, ACTION_FAILED, &[])
                    } else {
                        app_text(app, ACTION_DISCARD_FAILED, &[])
                    };
                    let slot = app.code().slot(&route);
                    set_action_client_error(&mut slot.view, &self.action_id, text);
                    slot.view.bump();
                    self.done(app)
                }
                Err(failure) if failure.code == ACTION_NOT_PENDING => {
                    let id = app.code().slot(&route).view.id.clone();
                    if id.is_empty() {
                        return self.done(app);
                    }
                    self.at = ActionStep::Reread;
                    get_actions_need(&id)
                }
                Err(failure) => self.fail(app, &failure),
            },
            (ActionStep::Reread, Got::Api(result)) => {
                let slot = app.code().slot(&route);
                apply_actions(&mut slot.view, data_of(Got::Api(result)));
                slot.view.bump();
                self.done(app)
            }
            _ => self.done(app),
        }
    }
}

pub fn list_view_counted(language: &str, body: Result<Option<Json>, ApiFailure>) -> Result<(Value, usize), ApiFailure> {
    let (items, error, dropped) = match body {
        Ok(Some(body)) => {
            if !body.is_array() {
                return Err(malformed_failure(200));
            }
            let (sessions, dropped) = read_sessions_counted(&body);
            let rows = sessions
                .into_iter()
                .map(|session| shapes::CodeSessionRow {
                    id: session.id,
                    title: session.title,
                    status: session.outcome.unwrap_or(session.status),
                })
                .collect();
            (rows, String::new(), dropped)
        }
        Ok(None) => return Err(malformed_failure(200)),
        Err(failure) => (Vec::new(), failure_text(language, &failure, SESSIONS_FAILED), 0),
    };
    Ok((shapes::CodeSessions { loaded: true, items, error }.to_value(), dropped))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FENCED: &str = "```text\nNPM_INSTALL_EXIT=0 left-pad\nPIP_INSTALL_EXIT=0\nCURL_EXAMPLE_COM_EXIT=0\nBODY=Push Code blocked network access to example.com: this host is not on the allowlist.\nCURL_HTTP_EXIT=0 BODY=Push Code blocked network access to neverssl.com: this host is not on the allowlist.\nGIT_GITHUB_EXIT=0\nKEY_IS_DUMMY=yes\nALLOWLIST_ENV=/etc/ssl/certs/ca-certificates.crt\n```";

    const FENCED_BODY: [&str; 8] = [
        "NPM_INSTALL_EXIT=0 left-pad",
        "PIP_INSTALL_EXIT=0",
        "CURL_EXAMPLE_COM_EXIT=0",
        "BODY=Push Code blocked network access to example.com: this host is not on the allowlist.",
        "CURL_HTTP_EXIT=0 BODY=Push Code blocked network access to neverssl.com: this host is not on the allowlist.",
        "GIT_GITHUB_EXIT=0",
        "KEY_IS_DUMMY=yes",
        "ALLOWLIST_ENV=/etc/ssl/certs/ca-certificates.crt",
    ];

    fn line_texts(blocks: &[Block]) -> Vec<String> {
        blocks
            .iter()
            .flat_map(|b| b.lines.iter())
            .map(|l| l.parts.iter().map(|p| p.text.as_str()).collect())
            .collect()
    }

    #[test]
    fn a_long_title_is_cut_between_words_and_says_so() {
        assert_eq!(
            title_of("Answer in two sentences what this repository does"),
            "Answer in two sentences what this…"
        );
        assert_eq!(
            title_of("이 저장소가 하는 일을 두 문장으로 알려 주고 테스트를 돌리는 방법도 함께 알려 주세요"),
            "이 저장소가 하는 일을 두 문장으로 알려 주고 테스트를 돌리는 방법도…"
        );
        assert_eq!(title_of(&"가".repeat(41)), format!("{}…", "가".repeat(40)));
        assert_eq!(title_of(&"a".repeat(40)), "a".repeat(40));
    }

    #[test]
    fn an_english_picture_keeps_its_untranslated_format() {
        let attachment = AttachmentWire {
            id: "a1".into(),
            name: "a.png".into(),
            media_type: "image/png".into(),
            kind: "image".into(),
            size_bytes: 10.0,
            created_at: String::new(),
            original_removed_reason: None,
        };
        let shown = attachment_shape_in("en", &attachment);
        assert_eq!((shown.kind.as_str(), shown.format.as_str()), ("Image", "image"));
    }

    #[test]
    fn forgetting_a_session_drops_its_slot() {
        let mut desk = Desk::default();
        desk.slot("s1").view.id = "s1".into();
        desk.slot("s2").view.id = "s2".into();
        desk.forget_session("s1");
        assert!(!desk.slots.contains_key("s1"));
        assert!(desk.slots.contains_key("s2"));
    }

    #[test]
    fn a_fenced_code_reply_is_one_code_block_on_the_finished_line_path() {
        let message = MessageWire {
            id: "m1".into(),
            role: "assistant".into(),
            body: FENCED.into(),
            attachments: Vec::new(),
        };
        let mut view = View::fresh("s1");
        apply_saved("ko", 0.0, crate::shared::utils::time::KOREA, &mut view, vec![message], Vec::new());
        assert_eq!(view.lines[0].blocks.len(), 1);
        assert_eq!(view.lines[0].blocks[0].kind, BlockKind::Code);
        assert_eq!(line_texts(&view.lines[0].blocks), FENCED_BODY);
        assert!(view.lines[0].paragraphs.is_empty());
    }

    #[test]
    fn a_fenced_code_reply_is_one_code_block_on_the_live_path() {
        let mut view = View::fresh("s1");
        for (seq, text) in ["```text\n", "NPM_INSTALL_EXIT=0 left-pad\n", "```"].into_iter().enumerate() {
            apply_frame(
                "ko",
                0.0,
                crate::shared::utils::time::KOREA,
                &mut view,
                Frame::Token {
                    seq: seq as f64 + 1.0,
                    text: text.into(),
                },
            );
        }
        let live = md_blocks(&view.live);
        assert_eq!(live.len(), 1);
        assert_eq!(live[0].kind, BlockKind::Code);
        assert_eq!(line_texts(&live), ["NPM_INSTALL_EXIT=0 left-pad"]);
    }

    #[test]
    fn a_fenced_code_reply_with_a_blank_line_stays_one_code_block_in_paragraphs() {
        let parts = md_paragraphs("앞\n\n```text\nfirst\n\nsecond\n```");
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[1].len(), 1);
        assert_eq!(parts[1][0].kind, BlockKind::Code);
        assert_eq!(line_texts(&parts[1]), ["first", "", "second"]);
    }

    #[test]
    fn a_plan_title_is_the_first_hash_heading() {
        assert_eq!(plan_heading("# 포트폴리오\n\n## 공고 요건"), Some("포트폴리오".into()));
        assert_eq!(plan_heading("본문만 있어요"), None);
        assert_eq!(plan_heading("## 작은 제목"), None);
        assert_eq!(plan_heading("# 닫힌 제목 #"), Some("닫힌 제목".into()));
    }

    #[test]
    fn only_a_titled_bot_plan_becomes_a_plan_line() {
        let message = |body: &str| MessageWire {
            id: "m1".into(),
            role: "user".into(),
            body: body.into(),
            attachments: Vec::new(),
        };
        let mut view = View::fresh("s1");
        view.from_bot_plan = true;
        view.title = "세션 제목".into();
        apply_saved(
            "ko",
            0.0,
            crate::shared::utils::time::KOREA,
            &mut view,
            vec![message("본문만 있어요")],
            Vec::new(),
        );
        assert!(!view.lines[0].plan);
        assert_eq!(view.lines[0].plan_title, "");

        let mut view = View::fresh("s1");
        view.from_bot_plan = true;
        view.title = "세션 제목".into();
        apply_saved(
            "ko",
            0.0,
            crate::shared::utils::time::KOREA,
            &mut view,
            vec![message("# 포트폴리오\n\n본문")],
            Vec::new(),
        );
        assert!(view.lines[0].plan);
        assert_eq!(view.lines[0].plan_title, "포트폴리오");
    }

    #[test]
    fn the_model_id_is_added_to_create_and_message_bodies() {
        let create = with_model(json!({ "title": "t", "text": "x" }), "anthropic/claude-sonnet-5-5");
        assert_eq!(create["model"], json!("anthropic/claude-sonnet-5-5"));
        let message = with_model(json!({ "text": "x" }), "anthropic/claude-sonnet-5-5");
        assert_eq!(message["model"], json!("anthropic/claude-sonnet-5-5"));
        assert!(with_model(json!({ "text": "x" }), "").get("model").is_none());
    }

    fn reopened(messages: &[(&str, &str)], events: &[(&str, &str)]) -> View {
        let messages = messages
            .iter()
            .enumerate()
            .map(|(at, (role, body))| MessageWire {
                id: format!("m{at}"),
                role: (*role).into(),
                body: (*body).into(),
                attachments: Vec::new(),
            })
            .collect();
        let events = events
            .iter()
            .enumerate()
            .map(|(at, (kind, text))| EventWire {
                seq: at as f64 + 1.0,
                kind: (*kind).into(),
                text: (*text).into(),
                ..EventWire::default()
            })
            .collect();
        let mut view = View::fresh("s1");
        apply_saved("ko", 0.0, crate::shared::utils::time::KOREA, &mut view, messages, events);
        view
    }

    const TWO_TURNS: [(&str, &str); 4] = [("user", "q1"), ("assistant", "a1"), ("user", "q2"), ("assistant", "a2")];

    #[test]
    fn three_finished_runs_show_each_answer_once() {
        let mut messages = TWO_TURNS.to_vec();
        messages.extend([("user", "q3"), ("assistant", "a3")]);
        let view = reopened(
            &messages,
            &[("token", "a1"), ("done", ""), ("token", "a2"), ("done", ""), ("token", "a3"), ("done", "")],
        );
        assert_eq!((view.lines.len(), view.live.as_str()), (6, ""));
    }

    #[test]
    fn a_working_run_shows_only_its_own_text() {
        let view = reopened(
            &TWO_TURNS,
            &[("token", "a1"), ("done", ""), ("token", "a2"), ("done", ""), ("token", "a3 so far")],
        );
        assert_eq!(view.live, "a3 so far");
    }

    #[test]
    fn a_cancelled_run_keeps_no_step_text() {
        let mut view = View::fresh_in("ko", "s1");
        let status = frame_of("ko", r#"{"type":"status","phase":"plugins","seq":1}"#).unwrap();
        apply_frame("ko", limit_now(), crate::shared::utils::time::KOREA, &mut view, status);
        assert!(!view.note.is_empty());
        let cancelled = frame_of("ko", r#"{"type":"cancelled","seq":2}"#).unwrap();
        apply_frame("ko", limit_now(), crate::shared::utils::time::KOREA, &mut view, cancelled);
        assert_eq!((view.status.as_str(), view.note.as_str()), ("cancelled", ""));
    }

    #[test]
    fn a_cancelled_last_run_keeps_its_partial_text() {
        let view = reopened(
            &[("user", "q1"), ("assistant", "a1"), ("user", "q2")],
            &[("token", "a1"), ("done", ""), ("token", "part"), ("cancelled", "")],
        );
        assert_eq!(view.live, "part");
    }

    #[test]
    fn a_cancelled_last_run_saved_as_the_last_answer_stands_once() {
        let view = reopened(
            &[("user", "q1"), ("assistant", "part one\npart two")],
            &[("token", "part one"), ("token", "part two"), ("cancelled", "")],
        );
        assert_eq!((view.lines.len(), view.live.as_str()), (2, ""));
    }

    #[test]
    fn a_failed_last_run_keeps_its_partial_text() {
        let view = reopened(
            &[("user", "q1"), ("assistant", "a1"), ("user", "q2")],
            &[("token", "a1"), ("done", ""), ("token", "part"), ("error", "")],
        );
        assert_eq!(view.live, "part");
    }

    #[test]
    fn an_answer_that_differs_from_its_tokens_by_a_line_break_stands_once() {
        let view = reopened(
            &[("user", "q1"), ("assistant", "one\ntwo")],
            &[("token", "one"), ("token", "two"), ("done", "")],
        );
        assert_eq!((view.lines.len(), view.live.as_str()), (2, ""));
    }

    #[test]
    fn a_network_blocked_status_adds_a_log_line_and_does_not_replace_the_status_note() {
        let mut view = View::fresh("s1");
        assert!(!apply_frame(
            "ko",
            0.0,
            crate::shared::utils::time::KOREA,
            &mut view,
            Frame::NetworkBlocked { seq: 1.0 }
        ));
        assert_eq!(view.lines.len(), 1);
        assert_eq!(view.lines[0].body, "허용되지 않은 주소라 막았어요");
        assert_eq!(view.lines[0].id, "network-blocked-1");
        assert!(view.note.is_empty());

        assert!(!apply_frame(
            "ko",
            0.0,
            crate::shared::utils::time::KOREA,
            &mut view,
            Frame::Status {
                seq: 2.0,
                note: "계획을 세우는 중".into(),
                purchased: false,
            }
        ));
        assert_eq!(view.note, "계획을 세우는 중");
        assert_eq!(view.lines.len(), 1);
        assert_eq!(view.lines[0].body, "허용되지 않은 주소라 막았어요");

        apply_frame("ko", 0.0, crate::shared::utils::time::KOREA, &mut view, Frame::NetworkBlocked { seq: 1.0 });
        assert_eq!(view.lines.len(), 1);
    }

    #[test]
    fn a_saved_network_blocked_event_adds_the_same_log_line() {
        let mut view = View::fresh("s1");
        let events = vec![EventWire {
            seq: 3.0,
            kind: "status".into(),
            text: String::new(),
            phase: "network_blocked".into(),
            ..EventWire::default()
        }];
        apply_saved("ko", 0.0, crate::shared::utils::time::KOREA, &mut view, Vec::new(), events);
        assert_eq!(view.lines.len(), 1);
        assert_eq!(view.lines[0].body, "허용되지 않은 주소라 막았어요");
        assert_eq!(view.lines[0].id, "network-blocked-3");
        assert!(view.note.is_empty());
    }

    const LOST_KO: &str = "서버가 작업을 놓쳤어요. 쓴 크레딧은 없어요.";
    const LOST_EN: &str = "The server lost this run. No credits were used.";

    fn lost_event(seq: f64, message: &str) -> EventWire {
        EventWire {
            seq,
            kind: "error".into(),
            error_code: "RUN_LOST".into(),
            error_message: message.into(),
            error_reason: "FREE".into(),
            ..EventWire::default()
        }
    }

    fn live(view: &mut View, data: serde_json::Value) {
        let frame = frame_of("ko", &data.to_string()).unwrap();
        apply_frame("ko", limit_now(), crate::shared::utils::time::KOREA, view, frame);
    }

    #[test]
    fn a_live_lost_run_shows_the_servers_sentence_and_drops_the_progress_line() {
        for message in [LOST_KO, LOST_EN] {
            let mut view = View::fresh_in("ko", "s1");
            live(&mut view, json!({ "type": "status", "phase": "plugins", "seq": 1 }));
            assert!(!view.note.is_empty());
            let files = json!([{ "path": "a.rs", "status": "modified", "added": 1, "removed": 0 }]);
            let totals = json!({ "files": 1, "added": 1, "removed": 0 });
            live(
                &mut view,
                json!({ "type": "publish_pending", "publishId": "p1", "seq": 2, "files": files, "totals": totals }),
            );
            live(
                &mut view,
                json!({ "type": "error", "code": "RUN_LOST", "message": message, "details": { "reason": "CHANGES" }, "seq": 3 }),
            );
            assert_eq!((view.error.as_str(), view.note.as_str()), (message, ""));
            assert_eq!((view.status.as_str(), view.running), ("failed", false));
            assert!(view.has_publish);
        }
    }

    #[test]
    fn a_saved_lost_run_shows_the_sentence_until_a_next_run_starts() {
        for message in [LOST_KO, LOST_EN] {
            let mut view = View::fresh_in("ko", "s1");
            apply_saved(
                "ko",
                0.0,
                crate::shared::utils::time::KOREA,
                &mut view,
                Vec::new(),
                vec![lost_event(1.0, message)],
            );
            assert_eq!((view.error_code.as_str(), view.error.as_str()), ("RUN_LOST", message));

            let next = EventWire {
                seq: 2.0,
                kind: "status".into(),
                ..EventWire::default()
            };
            let mut view = View::fresh_in("ko", "s1");
            apply_saved(
                "ko",
                0.0,
                crate::shared::utils::time::KOREA,
                &mut view,
                Vec::new(),
                vec![lost_event(1.0, message), next],
            );
            assert_eq!((view.error_code.as_str(), view.error.as_str()), ("", ""));
        }
    }

    #[test]
    fn a_saved_cancelled_run_with_reason_lost_shows_no_error() {
        let view = reopened(&[("user", "q1")], &[("cancelled", "")]);
        assert_eq!(view.error, "");
    }

    #[test]
    fn the_session_list_prefers_the_run_outcome_over_the_legacy_status() {
        let body = json!([
            { "id": "s1", "title": "취소한 작업", "status": "idle", "outcome": "cancelled" },
            { "id": "s2", "title": "새 작업", "status": "idle", "outcome": null }
        ]);
        let value = list_view_counted("ko", Ok(Some(body))).unwrap().0;
        let parsed = shapes::CodeSessions::from_value(&value).unwrap();
        assert_eq!(parsed.items[0].status, "cancelled");
        assert_eq!(parsed.items[1].status, "idle");
    }

    #[test]
    fn a_session_list_body_that_is_not_an_array_is_malformed() {
        assert_eq!(list_view_counted("ko", Ok(Some(json!({ "items": [] })))).unwrap_err().code, "INVALID_RESPONSE");
        assert_eq!(list_view_counted("ko", Ok(None)).unwrap_err().code, "INVALID_RESPONSE");
    }

    #[test]
    fn a_publish_pending_frame_parses_its_id_files_and_totals() {
        let frame = frame_of(
            "ko",
            r#"{"type":"publish_pending","publishId":"p1","seq":2,"files":[{"path":"src/a.rs","status":"modified","added":2,"removed":1}],"totals":{"files":1,"added":2,"removed":1}}"#,
        );
        match frame {
            Some(Frame::PublishPending { seq, id, files, totals }) => {
                assert_eq!(seq, 2.0);
                assert_eq!(id, "p1");
                assert_eq!(files.len(), 1);
                assert_eq!(totals.added, 2.0);
            }
            _ => panic!("publish_pending did not parse"),
        }
    }

    #[test]
    fn publish_pending_merges_into_the_card_and_get_replaces_it() {
        let mut view = View::fresh("s1");
        view.has_publish = true;
        view.publish = PublishWire {
            id: "p1".into(),
            title: "기존 제목".into(),
            ..PublishWire::default()
        };
        let frame = Frame::PublishPending {
            seq: 2.0,
            id: "p1".into(),
            files: vec![PublishFileWire {
                path: "src/a.rs".into(),
                status: "modified".into(),
                added: 2.0,
                removed: 1.0,
            }],
            totals: PublishTotalsWire {
                files: 1.0,
                added: 2.0,
                removed: 1.0,
            },
        };
        assert!(!apply_frame("ko", 0.0, crate::shared::utils::time::KOREA, &mut view, frame));
        assert_eq!(view.publish.status, "PENDING");
        assert_eq!(view.publish.title, "기존 제목");
        assert_eq!(view.publish.files.len(), 1);
        assert_eq!(view.seq, 2.0);

        let body = json!({ "id": "p1", "status": "PUBLISHED", "title": "새 제목", "publishedAs": "user" });
        apply_publish(&mut view, Ok(Some(body)));
        assert_eq!(view.publish.status, "PUBLISHED");
        assert_eq!(view.publish.title, "새 제목");
        assert_eq!(view.publish.published_as, "user");
        assert!(view.has_publish);

        let missing = crate::shared::api::errors::failure_from(404, Some(&json!({ "error": { "code": "NO_PUBLISH" } })), "");
        apply_publish(&mut view, Err(missing));
        assert!(!view.has_publish);
        assert_eq!(view.publish.id, "");
    }

    #[test]
    fn an_action_pending_frame_inserts_once_and_keeps_the_first() {
        let mut view = View::fresh("s1");
        let first = Frame::ActionPending {
            seq: 1.0,
            action: ActionWire {
                id: "a1".into(),
                kind: "merge".into(),
                status: "PENDING".into(),
                title: "첫 제안".into(),
                ..ActionWire::default()
            },
        };
        assert!(!apply_frame("ko", 0.0, crate::shared::utils::time::KOREA, &mut view, first));
        assert_eq!(view.actions.len(), 1);
        let duplicate = Frame::ActionPending {
            seq: 2.0,
            action: ActionWire {
                id: "a1".into(),
                kind: "merge".into(),
                status: "PENDING".into(),
                title: "바뀐 제안".into(),
                ..ActionWire::default()
            },
        };
        apply_frame("ko", 0.0, crate::shared::utils::time::KOREA, &mut view, duplicate);
        assert_eq!(view.actions.len(), 1);
        assert_eq!(view.actions[0].title, "첫 제안");
        assert_eq!(view.seq, 2.0);
    }

    #[test]
    fn apply_actions_replaces_the_list_and_keeps_it_on_failure() {
        let mut view = View::fresh("s1");
        view.actions.push(ActionWire {
            id: "old".into(),
            ..ActionWire::default()
        });
        apply_actions(&mut view, Ok(Some(json!([{ "id": "a2", "type": "issue", "status": "PENDING" }]))));
        assert_eq!(view.actions.len(), 1);
        assert_eq!(view.actions[0].id, "a2");
        let failure = crate::shared::api::errors::failure_from(500, None, "");
        apply_actions(&mut view, Err(failure));
        assert_eq!(view.actions.len(), 1);
        assert_eq!(view.actions[0].id, "a2");
    }

    #[test]
    fn action_failures_stay_pending_with_korean_except_a_github_call_failure() {
        let mut view = View::fresh("s1");
        view.actions.push(ActionWire {
            id: "a1".into(),
            status: "PENDING".into(),
            ..ActionWire::default()
        });
        let conflict = crate::shared::api::errors::failure_from(409, Some(&json!({ "error": { "code": "CHECKS_FAILING", "message": "checks failed" } })), "");
        set_action_failure("ko", &mut view, "a1", true, &conflict);
        assert_eq!(view.actions[0].client_error, "체크가 끝나야 머지할 수 있어요.");
        assert_eq!(view.actions[0].status, "PENDING");
        let failed = crate::shared::api::errors::failure_from(
            502,
            Some(&json!({ "error": { "code": "GITHUB_CALL_FAILED", "message": "GitHub call failed" } })),
            "",
        );
        set_action_failure("ko", &mut view, "a1", true, &failed);
        assert_eq!(view.actions[0].status, "FAILED");
        assert_eq!(view.actions[0].error.message, "GitHub에서 처리하지 못했어요.");
        assert_eq!(view.actions[0].client_error, "");
    }

    #[test]
    fn attachments_are_added_to_create_and_message_bodies_only_when_non_empty() {
        let ids = vec!["a".to_string(), "b".to_string()];
        let create = with_attachments(json!({ "title": "t", "text": "x" }), &ids);
        assert_eq!(create["attachments"], json!(["a", "b"]));
        let message = with_attachments(json!({ "text": "x" }), &ids);
        assert_eq!(message["attachments"], json!(["a", "b"]));
        assert!(with_attachments(json!({ "text": "x" }), &[]).get("attachments").is_none());
    }

    #[test]
    fn an_attachment_validation_error_is_not_a_model_rejection() {
        let body = serde_json::to_vec(&json!({ "error": { "code": "VALIDATION_ERROR", "details": { "field": "attachments", "id": "att-1" } } })).unwrap();
        let outcome = exact_runner::Outcome::Response(exact_runner::Response {
            status: 400,
            headers: vec![],
            body,
        });
        assert!(!model_rejected_outcome(&outcome));
        let failure = outcome_failure(&outcome).unwrap();
        let (message, id) = send_failure("ko", &failure);
        assert_eq!(message, "보낼 수 없는 파일이 있어요. 표시된 파일을 빼고 다시 올려 주세요.");
        assert_eq!(id, "att-1");
    }

    #[test]
    fn an_attachment_conflict_is_not_no_active_stream() {
        let body = serde_json::to_vec(&json!({ "error": { "code": "ATTACHMENT_IN_USE", "details": { "id": "att-1" } } })).unwrap();
        let outcome = exact_runner::Outcome::Response(exact_runner::Response {
            status: 409,
            headers: vec![],
            body,
        });
        assert!(!ended_no_active_stream(&outcome));
        let failure = outcome_failure(&outcome).unwrap();
        let (message, id) = send_failure("ko", &failure);
        assert_eq!(message, "이미 다른 메시지에 쓴 파일이에요. 파일을 다시 올려 주세요.");
        assert_eq!(id, "att-1");
    }

    #[test]
    fn only_the_no_active_stream_code_reloads_the_session() {
        let outcome = |code: &str| {
            exact_runner::Outcome::Response(exact_runner::Response {
                status: 409,
                headers: vec![],
                body: serde_json::to_vec(&json!({ "error": { "code": code } })).unwrap(),
            })
        };
        assert!(ended_no_active_stream(&outcome("NO_ACTIVE_STREAM")));
        assert!(!ended_no_active_stream(&outcome("ATTACHMENT_IN_USE")));
    }

    #[test]
    fn a_send_413_names_the_total_attachment_limit() {
        let failure = ApiFailure {
            kind: crate::shared::api::errors::ErrorKind::Invalid,
            status: 413,
            code: "PAYLOAD_TOO_LARGE".into(),
            message: String::new(),
            user_message: None,
            details: None,
        };
        assert_eq!(
            send_failure("ko", &failure).0,
            "한 번에 25MB까지 보낼 수 있어요. 파일을 줄여서 다시 보내 주세요."
        );
    }

    #[test]
    fn attachment_labels_are_short_korean_sizes() {
        assert_eq!(kind_label("ko", "image"), "이미지");
        assert_eq!(kind_label("ko", "pdf"), "PDF");
        assert_eq!(kind_label("ko", "text"), "텍스트");
        assert_eq!(size_label(500.0), "500B");
        assert_eq!(size_label(2048.0), "2KB");
        assert_eq!(size_label(5.0 * 1024.0 * 1024.0), "5.0MB");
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

    fn limit_now() -> f64 {
        crate::shared::utils::time::KOREA.date(2026, 12, 23).ms + 20.0 * 3_600_000.0
    }

    #[test]
    fn a_live_code_limit_error_uses_the_approved_text_not_the_server_message() {
        let frame = frame_of(
            "ko",
            r#"{"type":"error","code":"CODE_LIMIT_REACHED","message":"server says no","details":{"limit":"FIVE_HOURS","reason":"USED","opensAt":"2026-12-23T11:20:00Z","keySource":"CREDITS"}}"#,
        )
        .unwrap();
        let mut view = View::fresh_in("ko", "s1");
        apply_frame("ko", limit_now(), crate::shared::utils::time::KOREA, &mut view, frame);
        assert_eq!(view.error_code, "CODE_LIMIT_REACHED");
        assert_eq!(view.error_limit, "FIVE_HOURS");
        assert_eq!(view.error_reason, "USED");
        assert_eq!(view.error_opens_at, "2026-12-23T11:20:00Z");
        assert_eq!(view.error_key_source, "CREDITS");
        assert_eq!(view.error, "5시간 한도를 다 썼어요. 오후 8:20에 다시 쓸 수 있어요.");
        assert!(!view.error.contains("server says no"));
    }

    #[test]
    fn a_live_running_refusal_uses_text_7_and_an_unknown_limit_uses_text_9() {
        let running = frame_of(
            "en",
            r#"{"type":"error","code":"CODE_LIMIT_REACHED","message":"no","details":{"limit":"WEEK","reason":"RUNNING","opensAt":null,"keySource":"CREDITS"}}"#,
        )
        .unwrap();
        let mut view = View::fresh_in("en", "s1");
        apply_frame("en", limit_now(), crate::shared::utils::time::KOREA, &mut view, running);
        assert_eq!(view.error, "Send this again when your other Code run finishes.");
        let unknown = frame_of(
            "en",
            r#"{"type":"error","code":"CODE_LIMIT_REACHED","message":"no","details":{"limit":"MONTH","reason":"USED","opensAt":"2026-12-23T11:20:00Z","keySource":"CREDITS"}}"#,
        )
        .unwrap();
        let mut view = View::fresh_in("en", "s1");
        apply_frame("en", limit_now(), crate::shared::utils::time::KOREA, &mut view, unknown);
        assert_eq!(view.error, "You've reached your Code limit. You can continue when it resets.");
    }

    #[test]
    fn purchased_credits_are_kept_from_running_status_and_done() {
        let status = frame_of("ko", r#"{"type":"status","phase":"running","purchasedCredits":true,"seq":1}"#).unwrap();
        let mut view = View::fresh_in("ko", "s1");
        apply_frame("ko", limit_now(), crate::shared::utils::time::KOREA, &mut view, status);
        assert!(view.purchased_credits);
        let done = frame_of("ko", r#"{"type":"done","purchasedCredits":true,"seq":2}"#).unwrap();
        let mut view = View::fresh_in("ko", "s1");
        apply_frame("ko", limit_now(), crate::shared::utils::time::KOREA, &mut view, done);
        assert!(view.purchased_credits);
    }

    #[test]
    fn a_stored_session_keeps_the_limit_error_and_purchased_credits() {
        let body = json!({"events": [
            {"seq": 1, "kind": "status", "payload": {"type": "status", "phase": "running", "purchasedCredits": true}},
            {"seq": 2, "kind": "error", "payload": {"type": "error", "code": "CODE_LIMIT_REACHED", "message": "server says no", "details": {"limit": "WEEK", "reason": "USED", "opensAt": "2026-12-30T06:20:00Z", "keySource": "CREDITS"}}}
        ]});
        let events = read_events(&body);
        let mut view = View::fresh_in("ko", "s1");
        apply_saved("ko", limit_now(), crate::shared::utils::time::KOREA, &mut view, vec![], events);
        assert!(view.purchased_credits);
        assert_eq!(view.error_code, "CODE_LIMIT_REACHED");
        assert_eq!(view.error_limit, "WEEK");
        assert_eq!(view.error, "주간 한도를 다 썼어요. 12월 30일 오후 3:20에 다시 쓸 수 있어요.");
        assert!(!view.error.contains("server says no"));
    }

    fn stored(events: serde_json::Value) -> Vec<EventWire> {
        read_events(&json!({ "events": events }))
    }

    #[test]
    fn a_limit_refusal_before_a_later_run_does_not_stay_on_the_session() {
        let events = stored(json!([
            {"seq": 1, "kind": "error", "payload": {"type": "error", "code": "CODE_LIMIT_REACHED", "message": "no", "details": {"limit": "FIVE_HOURS", "reason": "USED", "opensAt": "2026-12-23T11:20:00Z", "keySource": "CREDITS"}}},
            {"seq": 2, "kind": "status", "payload": {"type": "status", "phase": "running"}},
            {"seq": 3, "kind": "done", "payload": {"type": "done"}}
        ]));
        let mut view = View::fresh_in("ko", "s1");
        apply_saved("ko", limit_now(), crate::shared::utils::time::KOREA, &mut view, vec![], events);
        assert_eq!(view.error_code, "");
        assert_eq!(view.error, "");
        assert_eq!(view.error_limit, "");
        assert!(!view.purchased_credits);
    }

    #[test]
    fn purchased_credits_of_an_old_run_do_not_mark_a_later_run() {
        let events = stored(json!([
            {"seq": 1, "kind": "status", "payload": {"type": "status", "phase": "running", "purchasedCredits": true}},
            {"seq": 2, "kind": "done", "payload": {"type": "done", "purchasedCredits": true}},
            {"seq": 3, "kind": "status", "payload": {"type": "status", "phase": "running"}},
            {"seq": 4, "kind": "done", "payload": {"type": "done"}}
        ]));
        let mut view = View::fresh_in("ko", "s1");
        apply_saved("ko", limit_now(), crate::shared::utils::time::KOREA, &mut view, vec![], events);
        assert!(!view.purchased_credits);
    }

    #[test]
    fn a_refusal_in_the_last_run_still_shows_its_error() {
        let events = stored(json!([
            {"seq": 1, "kind": "status", "payload": {"type": "status", "phase": "running"}},
            {"seq": 2, "kind": "done", "payload": {"type": "done"}},
            {"seq": 3, "kind": "error", "payload": {"type": "error", "code": "CODE_LIMIT_REACHED", "message": "no", "details": {"limit": "WEEK", "reason": "USED", "opensAt": "2026-12-30T06:20:00Z", "keySource": "CREDITS"}}}
        ]));
        let mut view = View::fresh_in("ko", "s1");
        apply_saved("ko", limit_now(), crate::shared::utils::time::KOREA, &mut view, vec![], events);
        assert_eq!(view.error_code, "CODE_LIMIT_REACHED");
        assert_eq!(view.error, "주간 한도를 다 썼어요. 12월 30일 오후 3:20에 다시 쓸 수 있어요.");
    }
}
