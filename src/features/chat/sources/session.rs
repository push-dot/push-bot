use std::collections::{HashMap, HashSet, VecDeque};

use serde_json::{json, Value as Json};

use super::view::{chat_view, Extra};
use crate::features::chat::constants::{CONSENT_REQUIRED, MATERIAL_KINDS};
use crate::features::chat::{
    empty_chat, fail, message_ids_of, reduce, restore_turns, rows_of, text_row, thread_of, CardContext, ChatAction, ChatItem, ChatRow, ChatState, CloseReason,
    Edits, Frame, HandoverStatus, RowKind, Run, ServerError, StreamEvent, ThreadView,
};
use crate::features::files::Picked;
use crate::features::materials::Staged;
use crate::shapes;
use crate::shared::api::contract::Turn;
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use crate::shared::utils::catalog::catalog_text;

#[derive(Debug, Clone, PartialEq)]
pub struct Outgoing {
    pub text: String,
    pub attachments: Vec<(String, String)>,
    pub intent: Option<String>,
    pub file: Option<Picked>,
    pub chips: Option<Vec<String>>,
}

impl Outgoing {
    pub fn body(&self) -> Json {
        let mut body = json!({ "text": self.text });
        if let Some(intent) = &self.intent {
            body["intent"] = json!(intent);
        }
        if !self.attachments.is_empty() {
            body["attachments"] = Json::Array(self.attachments.iter().map(|(kind, id)| json!({ "kind": kind, "id": id })).collect());
        }
        body
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pick {
    pub surface_id: String,
    pub option_id: String,
    pub option_ids: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct FailedSend {
    pub id: String,
    pub body: Outgoing,
    pub key: String,
    pub retryable: bool,
}

#[derive(Debug, Clone)]
pub struct Session {
    pub epoch: u64,
    pub state: ChatState,
    pub version: f64,
    pub pending: Option<Outgoing>,
    pub pending_local: String,
    pub newest: Vec<Turn>,
    pub older: Vec<Turn>,
    pub older_pages: usize,
    pub cursor: Option<String>,
    pub sent: u64,
    pub send_seq: u64,
    pub loaded: bool,
    pub held: VecDeque<Outgoing>,
    pub stream: u64,
    pub inflight: Option<Outgoing>,
    pub inflight_key: String,
    pub inflight_local: String,
    pub retry_key: Option<String>,
    pub failed_send: Option<FailedSend>,
    pub consent: Option<Outgoing>,
    pub known: HashSet<String>,
    pub answer: Option<Pick>,
    pub seen: f64,
    pub cards: Edits,
}

impl Session {
    fn fresh(epoch: u64, language: &str) -> Session {
        Session {
            epoch,
            state: crate::features::chat::empty_chat_in(language),
            version: 0.0,
            pending: None,
            pending_local: String::new(),
            newest: vec![],
            older: vec![],
            older_pages: 0,
            cursor: None,
            sent: 0,
            send_seq: 0,
            loaded: false,
            held: VecDeque::new(),
            stream: 0,
            inflight: None,
            inflight_key: String::new(),
            inflight_local: String::new(),
            retry_key: None,
            failed_send: None,
            consent: None,
            known: HashSet::new(),
            answer: None,
            seen: 0.0,
            cards: Edits::new(),
        }
    }

    pub fn dispatch(&mut self, action: &ChatAction) {
        self.state = reduce(&self.state, action);
        self.version += 1.0;
    }

    pub fn fail_with(&mut self, error: ServerError) {
        self.state = fail(&self.state, error);
        self.version += 1.0;
    }

    fn idle(&self) -> bool {
        matches!(self.state.run, Run::Idle { .. })
    }

    pub fn queued_rows(&self) -> Vec<ChatRow> {
        self.held
            .iter()
            .enumerate()
            .map(|(i, b)| ChatRow {
                live: true,
                ..text_row(&format!("queued-{}", self.sent + i as u64), RowKind::Queued, &b.text)
            })
            .collect()
    }

    pub fn thread(&self, language: &str, now: f64) -> ThreadView {
        thread_of(language, &self.state, now, &self.cards, !self.held.is_empty())
    }

    pub fn live_rows(&self, rows: Vec<ChatRow>) -> Vec<ChatRow> {
        rows.into_iter()
            .map(|r| if self.known.contains(&r.id) { r } else { ChatRow { live: true, ..r } })
            .collect()
    }

    pub fn view(&self, language: &str, now: f64, stop_error: &str) -> shapes::ChatView {
        let mut thread = self.thread(language, now);
        let mut rows = self.live_rows(std::mem::take(&mut thread.rows));
        if let Some(failed) = &self.failed_send {
            for row in &mut rows {
                if row.id == failed.id && row.kind == RowKind::User {
                    row.kind = RowKind::Failed;
                    row.retryable = failed.retryable;
                }
            }
        }
        rows.extend(self.queued_rows());
        let interrupted = matches!(self.state.run, Run::Idle { interrupted: true });
        chat_view(
            &thread,
            Extra {
                rows,
                version: self.version,
                sending: self.pending.is_some() || self.answer.is_some(),
                flushable: !self.held.is_empty() && self.pending.is_none() && self.consent.is_none() && self.idle() && !interrupted,
                stop_error: stop_error.into(),
                consent: self.consent.is_some(),
            },
        )
    }

    fn launch(&mut self, body: Outgoing, now: f64) {
        self.failed_send = None;
        self.retry_key = None;
        if let Run::Awaiting {
            surface_id: Some(surface_id), ..
        } = &self.state.run
        {
            let surface_id = surface_id.clone();
            self.dispatch(&ChatAction::Answer {
                surface_id,
                picked: vec![],
                at: now,
            });
        }
        self.sent += 1;
        let local = format!("local-{}", self.sent);
        self.dispatch(&ChatAction::Send {
            id: local.clone(),
            text: body.text.clone(),
            at: now,
            chips: body.chips.clone(),
        });
        self.pending_local = local;
        self.pending = Some(body);
    }

    pub fn send(&mut self, body: Outgoing, now: f64) {
        if self.pending.is_none() && !matches!(self.state.run, Run::Running { .. }) && self.held.is_empty() && self.consent.is_none() {
            self.launch(body, now);
        } else {
            self.held.push_back(body);
            self.version += 1.0;
            self.flush(now);
        }
    }

    pub fn flush(&mut self, now: f64) {
        if self.pending.is_none() && self.consent.is_none() && self.idle() {
            if let Some(next) = self.held.pop_front() {
                self.launch(next, now);
            }
        }
    }

    pub fn answer(&mut self, pick: Pick, now: f64) {
        let waiting = matches!(&self.state.run, Run::Awaiting { surface_id: Some(s), .. } if *s == pick.surface_id);
        if !waiting || self.answer.is_some() {
            return;
        }
        let picked = if pick.option_ids.is_empty() {
            vec![pick.option_id.clone()]
        } else {
            pick.option_ids.clone()
        };
        self.dispatch(&ChatAction::Answer {
            surface_id: pick.surface_id.clone(),
            picked,
            at: now,
        });
        self.answer = Some(pick);
    }

    pub fn answer_evidence(&mut self, pick: Pick, now: f64) {
        if self.answer.is_some() {
            return;
        }
        let open = self
            .state
            .items
            .iter()
            .any(|item| matches!(item, ChatItem::EvidenceDraft { card, answer: None } if card.id == pick.surface_id));
        if !open {
            return;
        }
        let picked = if pick.option_ids.is_empty() {
            vec![pick.option_id.clone()]
        } else {
            pick.option_ids.clone()
        };
        self.dispatch(&ChatAction::Answer {
            surface_id: pick.surface_id.clone(),
            picked,
            at: now,
        });
        self.answer = Some(pick);
    }

    pub fn edit(&mut self, surface_id: &str, edits: Vec<crate::features::a2ui::ModelEdit>) {
        let paths: HashSet<String> = edits.iter().map(|e| e.path.clone()).collect();
        let kept = self.cards.entry(surface_id.into()).or_default();
        kept.retain(|e| !paths.contains(&e.path));
        kept.extend(edits);
        self.version += 1.0;
    }

    pub fn opened(&mut self, turns: Vec<Turn>, next_cursor: Option<String>, live: Option<&crate::shared::api::contract::Live>) {
        self.seen = live.map_or(self.seen, |l| l.last_seq);
        self.state = restore_turns(&turns, live);
        self.newest = turns;
        self.older = vec![];
        self.older_pages = 0;
        self.cursor = next_cursor;
        self.known = rows_of("ko", &self.state.items, &CardContext::default()).into_iter().map(|r| r.id).collect();
        self.failed_send = None;
        self.loaded = true;
        self.version += 1.0;
    }

    pub fn has_code_cards(&self) -> bool {
        self.state.items.iter().any(|i| matches!(i, ChatItem::CodeSession { .. }))
    }

    pub fn handover_waiting(&self, operation_id: &str) -> bool {
        self.state
            .items
            .iter()
            .any(|item| matches!(item, ChatItem::Handover { operation_id: id, status: HandoverStatus::Waiting, .. } if id == operation_id))
    }

    pub fn apply_code_statuses(&mut self, list: &Json) {
        let current: HashMap<&str, &str> = list
            .get("data")
            .and_then(Json::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|v| {
                        let id = v.get("id")?.as_str()?;
                        let status = v
                            .get("outcome")
                            .and_then(Json::as_str)
                            .filter(|outcome| !outcome.is_empty())
                            .or_else(|| v.get("status").and_then(Json::as_str))?;
                        Some((id, status))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut changed = false;
        for item in self.state.items.iter_mut() {
            if let ChatItem::CodeSession { session_id, status, .. } = item {
                if let Some(now) = current.get(session_id.as_str()).filter(|n| **n != status.as_str()) {
                    *status = (*now).to_string();
                    changed = true;
                }
            }
        }
        if changed {
            self.version += 1.0;
        }
    }

    pub fn on_action(&mut self, action: ChatAction) {
        if let ChatAction::Frame(event) = &action {
            if let Some(seq) = event.seq {
                self.seen = self.seen.max(seq);
            }
        }
        let refusal = matches!(&action, ChatAction::Closed(CloseReason::Rejected(e)) if e.code == CONSENT_REQUIRED);
        if self.inflight.is_some() && refusal {
            self.consent = self.inflight.take();
            self.dispatch(&ChatAction::Paused);
        } else {
            self.dispatch(&action);
        }
    }

    pub fn on_stream_action(&mut self, action: ChatAction, local: Option<&str>) {
        if let (
            Some(local),
            ChatAction::Frame(StreamEvent {
                frame: Frame::UserMessage { id, text, masked },
                ..
            }),
        ) = (local, &action)
        {
            self.dispatch(&ChatAction::UserMessage {
                local: local.into(),
                id: id.clone(),
                text: text.clone(),
                masked: *masked,
            });
            self.inflight = None;
            return;
        }
        self.on_action(action);
    }

    pub fn turns_shown(&self) -> Vec<Turn> {
        let newest: HashSet<&str> = self.newest.iter().map(|t| t.id.as_str()).collect();
        self.older.iter().filter(|t| !newest.contains(t.id.as_str())).cloned().collect()
    }

    pub fn focus_of(&self, rows: &[ChatRow], want: &str) -> String {
        if want.is_empty() {
            return String::new();
        }
        if rows.iter().any(|r| r.id == want) {
            return want.into();
        }
        self.newest
            .iter()
            .chain(&self.older)
            .find(|t| message_ids_of(t).iter().any(|m| m == want))
            .and_then(|t| rows.iter().find(|r| r.id.starts_with(&format!("{}:", t.id))))
            .map(|r| r.id.clone())
            .unwrap_or_default()
    }

    pub fn older_rows(&self) -> Vec<ChatRow> {
        rows_of("ko", &restore_turns(&self.turns_shown(), None).items, &CardContext::default())
    }
}

#[derive(Debug, Default)]
pub struct Sessions {
    by_bot: HashMap<String, Session>,
    epochs: u64,
    language: String,
}

impl Sessions {
    pub fn forgotten(self) -> Sessions {
        Sessions {
            by_bot: HashMap::new(),
            epochs: self.epochs,
            language: self.language,
        }
    }

    pub fn set_language(&mut self, language: &str) {
        self.language = language.into();
    }

    pub fn of(&mut self, bot: &str) -> &mut Session {
        let epochs = &mut self.epochs;
        let language = self.language.clone();
        self.by_bot.entry(bot.into()).or_insert_with(|| {
            *epochs += 1;
            Session::fresh(*epochs, &language)
        })
    }

    pub fn is(&self, bot: &str, epoch: u64) -> bool {
        self.by_bot.get(bot).is_some_and(|s| s.epoch == epoch)
    }

    pub fn cleared(&mut self, bot: &str) -> &mut Session {
        let version = self.of(bot).version;
        self.epochs += 1;
        let mut s = Session::fresh(self.epochs, &self.language);
        s.version = version + 1.0;
        s.loaded = true;
        self.by_bot.insert(bot.into(), s);
        self.of(bot)
    }
}

pub fn error_of(f: &ApiFailure) -> ServerError {
    if f.kind == ErrorKind::Network {
        ServerError {
            code: crate::features::chat::STREAM_LOST.into(),
            message: f.message.clone(),
            user_message: String::new(),
            details: None,
        }
    } else {
        ServerError {
            code: f.code.clone(),
            message: f.message.clone(),
            user_message: f.user_message.clone().unwrap_or_default(),
            details: None,
        }
    }
}

pub fn stop_copy(language: &str, kind: ErrorKind) -> String {
    if kind == ErrorKind::Forbidden {
        catalog_text(language, "chat.stop.forbidden", &[])
    } else {
        catalog_text(language, "chat.stop.failed", &[])
    }
}

pub fn refs_of(staged: &[Staged]) -> Vec<(String, String)> {
    staged
        .iter()
        .filter(|a| MATERIAL_KINDS.contains(&a.kind.as_str()))
        .map(|a| (a.kind.clone(), a.id.clone()))
        .collect()
}
