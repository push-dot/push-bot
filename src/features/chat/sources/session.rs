use crate::app::sent::Kept;
use crate::shared::utils::text::same_message_text;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use serde_json::{json, Value as Json};

use super::view::{chat_view, Extra};
use crate::features::chat::constants::MATERIAL_KINDS;
use crate::features::chat::{fail, reduce, text_row, thread_of, ChatAction, ChatItem, ChatRow, ChatState, Edits, RowKind, Run, ServerError, ThreadView};
use crate::features::files::Picked;
use crate::features::materials::Staged;
use crate::shapes;
use crate::shared::api::contract::Turn;
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use crate::shared::utils::catalog::catalog_text;

mod history;
mod sending;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outgoing {
    pub text: String,
    pub attachments: Vec<(String, String)>,
    pub intent: Option<String>,
    pub file: Option<Picked>,
    pub scan: Option<crate::features::files::ScannedUpload>,
    pub chips: Option<Vec<String>>,
    pub key: String,
    pub upload_key: String,
    pub restored: bool,
    pub tapped_at: f64,
    pub known_turns: Option<HashSet<String>>,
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
    pub needs_consent: bool,
    pub fresh_key: bool,
    pub error_rows: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SendDiag {
    pub started: bool,
    pub status: Option<u16>,
    pub error: Option<String>,
    pub ms: f64,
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
    pub failed_sends: Vec<FailedSend>,
    pub rereading: Option<String>,
    pub uploading: Option<String>,
    errors_before: Vec<String>,
    pub notice: String,
    pub notice_seq: f64,
    pub returned: Vec<(f64, String)>,
    pub orphans: BTreeSet<String>,
    pub sending: Option<Outgoing>,
    pub unread_file_turn: bool,
    pub sending_id: String,
    pub sending_key: String,
    pub sending_started: bool,
    pub sending_retry: bool,
    pub sending_accept_at: f64,
    pub sending_tap_at: f64,
    pub accepted: HashSet<String>,
    unseen: Vec<(Option<String>, FailedSend)>,
    pub restored: bool,
    pub own: Option<String>,
    pub send_diag: Option<SendDiag>,
    pub completed_diags: Vec<SendDiag>,
    pub retrying: bool,
    pub consent: Option<Outgoing>,
    pub consent_id: String,
    pub send_interrupted: bool,
    pub known: HashSet<String>,
    pub claimed_turns: HashSet<String>,
    pub stream_turns: HashSet<String>,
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
            failed_sends: vec![],
            rereading: None,
            uploading: None,
            errors_before: vec![],
            notice: String::new(),
            notice_seq: 0.0,
            returned: vec![],
            orphans: BTreeSet::new(),
            sending: None,
            unread_file_turn: false,
            sending_id: String::new(),
            sending_key: String::new(),
            sending_started: false,
            sending_retry: false,
            sending_accept_at: 0.0,
            sending_tap_at: 0.0,
            accepted: HashSet::new(),
            unseen: vec![],
            restored: false,
            own: None,
            send_diag: None,
            completed_diags: vec![],
            retrying: false,
            consent: None,
            consent_id: String::new(),
            send_interrupted: false,
            known: HashSet::new(),
            claimed_turns: HashSet::new(),
            stream_turns: HashSet::new(),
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
        for row in &mut rows {
            if let Some(failed) = self.failed_sends.iter().find(|failed| failed.id == row.id) {
                if row.kind == RowKind::User {
                    row.kind = RowKind::Failed;
                    row.retryable = failed.retryable;
                }
            } else if self.sending.is_some() && row.id == self.sending_id && row.kind == RowKind::User {
                row.kind = RowKind::Sending;
            }
        }
        rows.extend(self.queued_rows());
        let interrupted = matches!(self.state.run, Run::Idle { interrupted: true });
        let unaccepted = self.sending.is_some();
        let accept_in_ms = if unaccepted && self.consent.is_none() && self.sending_accept_at > 0.0 {
            (self.sending_accept_at - now).max(0.0)
        } else {
            -1.0
        };
        let mut view = chat_view(
            &thread,
            Extra {
                language: language.into(),
                rows,
                version: self.version,
                sending: self.pending.is_some() || self.answer.is_some(),
                flushable: !self.held.is_empty() && self.pending.is_none() && self.consent.is_none() && self.idle() && !interrupted,
                stop_error: stop_error.into(),
                consent: self.consent.is_some(),
                unaccepted,
                accept_in_ms,
                retrying: self.retrying,
                reread_ms: self.state.liveness.reread_ms,
                reread_key: self.state.liveness.reread_key,
                history: self.loaded,
            },
        );
        view.reading = self.rereading.is_some();
        view.last_event_at = self.state.liveness.last_event_at;
        view.last_byte_at = self.state.liveness.last_byte_at;
        view.byte_seq = self.state.liveness.bytes as f64;
        view.event_seq = self.state.liveness.events as f64;
        view.notice = self.notice.clone();
        view.notice_seq = self.notice_seq;
        view.returned = self.returned.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>().join("\n");
        view.returned_seq = self.returned.last().map_or(0.0, |(seq, _)| *seq);
        view
    }

    pub fn edit(&mut self, surface_id: &str, edits: Vec<crate::features::a2ui::ModelEdit>) {
        let paths: HashSet<String> = edits.iter().map(|e| e.path.clone()).collect();
        let kept = self.cards.entry(surface_id.into()).or_default();
        kept.retain(|e| !paths.contains(&e.path));
        kept.extend(edits);
        self.version += 1.0;
    }
}

#[derive(Debug, Default)]
pub struct Sessions {
    by_bot: HashMap<String, Session>,
    epochs: u64,
    language: String,
    orphans: BTreeSet<String>,
    notices: u64,
}

impl Sessions {
    pub fn forgotten(self) -> Sessions {
        let mut orphans = self.orphans;
        orphans.extend(self.by_bot.into_values().flat_map(Session::into_orphans));
        Sessions {
            orphans,
            notices: self.notices,
            by_bot: HashMap::new(),
            epochs: self.epochs,
            language: self.language,
        }
    }

    pub fn set_language(&mut self, language: &str) {
        self.language = language.into();
        for session in self.by_bot.values_mut() {
            session.state.language.clone_from(&self.language);
        }
    }

    pub fn of(&mut self, bot: &str) -> &mut Session {
        let epochs = &mut self.epochs;
        let language = self.language.clone();
        self.by_bot.entry(bot.into()).or_insert_with(|| {
            *epochs += 1;
            Session::fresh(*epochs, &language)
        })
    }

    pub fn note(&mut self, bot: &str, text: String) {
        self.notices += 1;
        let seq = self.notices as f64;
        let s = self.of(bot);
        s.notice = text;
        s.notice_seq = seq;
    }

    pub fn give_back(&mut self, bot: &str, id: &str) {
        self.notices += 1;
        let seq = self.notices as f64;
        self.of(bot).give_back(seq, id);
    }

    pub fn take_orphan(&mut self) -> Option<String> {
        self.orphans
            .pop_first()
            .or_else(|| self.by_bot.values_mut().find_map(|s| s.orphans.pop_first()))
    }

    pub fn give_text(&mut self, bot: &str, text: String) {
        self.notices += 1;
        let seq = self.notices as f64;
        let s = self.of(bot);
        s.returned.push((seq, text));
        s.version += 1.0;
    }

    pub fn forget(&mut self, bot: &str) {
        self.cleared(bot).own = Some(String::new());
    }

    pub fn each(&mut self) -> impl Iterator<Item = (&String, &mut Session)> {
        self.by_bot.iter_mut()
    }

    pub fn restored(&self, bot: &str) -> bool {
        self.by_bot.get(bot).is_some_and(|s| s.restored)
    }

    pub fn unconfirmed(&self) -> Vec<(String, String, Kept)> {
        self.by_bot
            .iter()
            .flat_map(|(bot, session)| session.unconfirmed().into_iter().map(|(key, kept)| (bot.clone(), key, kept)))
            .collect()
    }

    pub fn is(&self, bot: &str, epoch: u64) -> bool {
        self.by_bot.get(bot).is_some_and(|s| s.epoch == epoch)
    }

    pub fn cleared(&mut self, bot: &str) -> &mut Session {
        let version = self.of(bot).version;
        let own = self.of(bot).own.take();
        if let Some(old) = self.by_bot.remove(bot) {
            self.orphans.extend(old.into_orphans());
        }
        self.epochs += 1;
        let mut s = Session::fresh(self.epochs, &self.language);
        s.version = version + 1.0;
        s.loaded = true;
        s.restored = true;
        s.own = own;
        self.by_bot.insert(bot.into(), s);
        self.of(bot)
    }
}

fn kept_of(key: &str, body: &Outgoing, known: &[String]) -> Kept {
    let mut kept = Kept::message(
        body.tapped_at,
        &body.text,
        body.known_turns
            .as_ref()
            .map_or_else(|| known.to_vec(), |turns| turns.iter().cloned().collect()),
    );
    kept.known.sort();
    kept.raw = None;
    kept.key = key.into();
    kept.body = body.intent.as_ref().map(|intent| json!({ "intent": intent }));
    kept.at = body.tapped_at;
    kept.files = body.file.is_some() || !body.attachments.is_empty();
    kept
}

fn local_order(id: &str) -> u64 {
    id.strip_prefix("local-").and_then(|n| n.parse().ok()).unwrap_or(u64::MAX)
}

fn local_item(id: &str, body: &Outgoing) -> ChatItem {
    ChatItem::User {
        id: id.into(),
        text: body.text.clone(),
        chips: body.chips.clone().filter(|chips| !chips.is_empty()),
        attachments: vec![],
    }
}

pub(crate) fn claim_turn<'a>(turns: &'a [Turn], body: &Outgoing, used: &mut HashSet<String>) -> Option<&'a Turn> {
    let turn = turns.iter().find(|turn| !used.contains(&turn.id) && turn_has_message(turn, body))?;
    used.insert(turn.id.clone());
    Some(turn)
}

pub(crate) fn turn_has_message(turn: &Turn, body: &Outgoing) -> bool {
    let Some(user) = turn.user.as_ref() else {
        return false;
    };
    let Some(known) = body.known_turns.as_ref() else {
        return false;
    };
    if known.contains(&turn.id) {
        return false;
    }
    if !same_message_text(&user.text, &body.text) {
        return false;
    }
    if body.attachments.is_empty() {
        return true;
    }
    let actual: Vec<(String, String)> = user.attachments.iter().map(|a| (a.kind.clone(), a.id.clone())).collect();
    actual == body.attachments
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

#[cfg(test)]
mod language_tests {
    use super::Sessions;

    #[test]
    fn set_language_rewrites_a_session_opened_earlier() {
        let mut sessions = Sessions::default();
        sessions.set_language("en");
        assert_eq!(sessions.of("b1").state.language, "en");
        sessions.set_language("ko");
        assert_eq!(sessions.of("b1").state.language, "ko");
    }
}
