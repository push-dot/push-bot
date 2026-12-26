use crate::features::chat::NEEDS_PERSON;
use crate::features::code::api::{
    actions as read_actions, pending_action, publish as read_publish, publish_files, publish_totals, seq_text, ActionWire, EventWire, MessageWire,
    PublishFileWire, PublishTotalsWire, PublishWire,
};
use crate::features::code::constants::{NETWORK_BLOCKED_LINE, NO_PUBLISH, SEND_FAILED};
use crate::features::code::sources::keys;
use crate::features::code::sources::session::request::note_of;
use crate::features::code::sources::session::view::{md_blocks, md_paragraphs, md_user_blocks, plan_heading, Line, View};
use crate::features::code::utils::refusal_text;
use crate::shared::api::errors::ApiFailure;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::time::Zone;
use serde_json::Value as Json;

pub(super) enum Frame {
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

pub(super) fn frame_of(language: &str, data: &str) -> Option<Frame> {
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

pub(super) fn apply_saved(language: &str, now: f64, zone: Zone, view: &mut View, messages: Vec<MessageWire>, events: Vec<EventWire>) {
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

pub(super) fn fold_live(view: &mut View) {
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

pub(super) fn apply_frame(language: &str, now: f64, zone: Zone, view: &mut View, frame: Frame) -> bool {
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

pub(super) fn apply_publish(view: &mut View, result: Result<Option<Json>, ApiFailure>) {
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

pub(super) fn apply_actions(view: &mut View, result: Result<Option<Json>, ApiFailure>) {
    match result {
        Ok(Some(body)) => view.actions = read_actions(&body),
        Ok(None) => view.actions.clear(),
        Err(_) => {}
    }
}
