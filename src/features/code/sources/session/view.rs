use crate::app::flow::{Next, Reply};
use crate::app::sent::Kept;
use crate::features::chat::{block_shape, keep_block_words, split_bot_text, split_user_text, Block};
use crate::features::code::api::{sessions_counted as read_sessions_counted, ActionWire, AttachmentWire, PublishWire};
use crate::features::code::constants::SESSIONS_FAILED;
use crate::features::code::sources::session::request::attachment_shape_in;
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::{failure_text, malformed_failure, ApiFailure};
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::text::split_paragraphs;
use exact_runner::Value;
use serde_json::Value as Json;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Line {
    pub(super) id: String,
    pub(super) role: String,
    pub(super) body: String,
    pub(super) blocks: Vec<Block>,
    pub(super) paragraphs: Vec<Vec<Block>>,
    pub(super) attachments: Vec<AttachmentWire>,
    pub(super) plan: bool,
    pub(super) plan_title: String,
}

pub(super) fn md_blocks(text: &str) -> Vec<Block> {
    split_bot_text(text).iter().map(keep_block_words).collect()
}

pub(super) fn md_user_blocks(text: &str) -> Vec<Block> {
    split_user_text(text).iter().map(keep_block_words).collect()
}

pub(super) fn md_paragraphs(text: &str) -> Vec<Vec<Block>> {
    let parts = split_paragraphs(text);
    if parts.len() < 2 {
        return vec![];
    }
    parts.iter().map(|part| md_blocks(part)).collect()
}

pub(super) fn plan_heading(body: &str) -> Option<String> {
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
pub(super) struct View {
    pub(super) language: String,
    pub(super) loaded: bool,
    pub(super) id: String,
    pub(super) title: String,
    pub(super) status: String,
    pub(super) deleted: bool,
    pub(super) error: String,
    pub(super) error_code: String,
    pub(super) error_attachment: String,
    pub(super) error_limit: String,
    pub(super) error_reason: String,
    pub(super) error_opens_at: String,
    pub(super) error_key_source: String,
    pub(super) running: bool,
    pub(super) note: String,
    pub(super) purchased_credits: bool,
    pub(super) stopping: bool,
    pub(super) lines: Vec<Line>,
    pub(super) live: String,
    pub(super) seq: f64,
    pub(super) sent: f64,
    pub(super) taken: String,
    version: f64,
    pub(super) link: String,
    pub(super) delay_ms: f64,
    pub(super) plan_gate: bool,
    pub(super) model_rejected: bool,
    pub(super) model: String,
    pub(super) key_source: String,
    pub(super) used_own_key: bool,
    pub(super) publish: PublishWire,
    pub(super) has_publish: bool,
    pub(super) publish_error: String,
    pub(super) actions: Vec<ActionWire>,
    pub(super) from_bot_plan: bool,
}

impl View {
    #[cfg(test)]
    pub(super) fn fresh(route: &str) -> View {
        View::fresh_in("ko", route)
    }

    pub(super) fn fresh_in(language: &str, route: &str) -> View {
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

    pub(super) fn bump(&mut self) {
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
pub(super) struct Slot {
    pub(super) view: View,
    pub(super) pending: Option<String>,
    pub(super) pending_model: String,
    pub(super) pending_key_source: String,
    pub(super) pending_attachments: Vec<String>,
    pub(super) accepted: bool,
    pub(super) kept: Option<Kept>,
    pub(super) recalled: bool,
    pub(super) forget: bool,
    pub(super) unsure: bool,
    pub(super) unstarted_line: Option<String>,
    pub(super) resume: bool,
    pub(super) cancel: bool,
    pub(super) terminal: bool,
    pub(super) retries: usize,
    pub(super) reconnect_since: Option<f64>,
    pub(super) gone_once: bool,
    pub(super) reload: bool,
    pub(super) publish_dirty: bool,
    pub(super) actions_dirty: bool,
}

impl Slot {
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

pub(super) fn consent_refusal(code: &str) -> bool {
    matches!(code, "CONSENT_REQUIRED" | "AI_TRANSFER_UPDATE_REQUIRED")
}

pub(super) fn mark_unstarted(slot: &mut Slot) {
    slot.unstarted_line = slot.view.lines.last().filter(|line| line.id.starts_with("local-")).map(|line| line.id.clone());
}

pub(super) fn surely_refused(status: u16) -> bool {
    (400..500).contains(&status) && status != 408
}

pub(super) fn clear_consent_send(slot: &mut Slot) {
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
    pub(super) slots: HashMap<String, Slot>,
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

    pub(super) fn slot(&mut self, route: &str) -> &mut Slot {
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

pub(super) fn answer(view: &View) -> Next {
    Next::Done(Reply::Answer(Ok(view.value())))
}

pub(super) fn emit(view: &View) -> Next {
    Next::Emit(Reply::Answer(Ok(view.value())))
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
