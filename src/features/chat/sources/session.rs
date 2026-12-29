use crate::app::sent::Kept;
use crate::shared::utils::text::same_message_text;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use serde_json::{json, Value as Json};

use super::view::{chat_view, Extra};
use crate::features::chat::constants::{ANSWER_LOST_MS, CONSENT_REQUIRED, MATERIAL_KINDS, NO_ANSWER};
use crate::features::chat::{
    fail, message_ids_of, reduce, restore_turns, restore_turns_with, rows_of, text_row, thread_of, CardContext, ChatAction, ChatItem, ChatRow, ChatState,
    CloseReason, Edits, Frame, HandoverStatus, Link, RowKind, Run, ServerError, StreamEvent, ThreadView, IDLE,
};
use crate::features::files::{is_picked, Picked};
use crate::features::materials::Staged;
use crate::shapes;
use crate::shared::api::contract::Turn;
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use crate::shared::utils::catalog::catalog_text;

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

    fn launch(&mut self, mut body: Outgoing, now: f64) {
        self.retry_key = None;
        self.uploading = None;
        self.mark_errors();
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
        if body.tapped_at <= 0.0 {
            body.tapped_at = now;
        }
        self.sending = Some(body.clone());
        self.sending_id = local.clone();
        self.sending_key = body.key.clone();
        self.sending_started = false;
        self.sending_retry = false;
        self.sending_tap_at = body.tapped_at;
        self.sending_accept_at = body.accept_by(now);
        self.send_diag = Some(SendDiag {
            started: false,
            status: None,
            error: None,
            ms: 0.0,
        });
        self.send_interrupted = false;
        self.dispatch(&ChatAction::Send {
            id: local.clone(),
            text: body.text.clone(),
            at: now,
            chips: body.chips.clone(),
        });
        self.pending_local = local;
        self.pending = Some(body);
    }

    pub fn send(&mut self, mut body: Outgoing, now: f64) {
        body.tapped_at = now;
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

    fn known_turn_ids(&self) -> HashSet<String> {
        self.newest
            .iter()
            .chain(self.older.iter())
            .map(|turn| turn.id.clone())
            .chain(self.claimed_turns.iter().cloned())
            .chain(self.stream_turns.iter().cloned())
            .collect()
    }

    pub(super) fn mark_posted_turns(&mut self) {
        let known = self.known_turn_ids();
        if let Some(body) = self.sending.as_mut() {
            if body.known_turns.is_none() {
                body.known_turns = Some(known);
            }
        }
    }

    fn orphan(&mut self, body: Option<&Outgoing>) {
        let Some(body) = body else {
            return;
        };
        if let Some(scan) = &body.scan {
            self.orphans.insert(scan.body_path.clone());
        }
        self.orphan_file(body.file.as_ref());
    }

    pub fn orphan_file(&mut self, file: Option<&Picked>) {
        if let Some(file) = file.filter(|file| is_picked(&file.path)) {
            self.orphans.insert(file.path.clone());
        }
    }

    pub fn remove_failed(&mut self, removed: impl Fn(&str) -> bool) {
        let (gone, kept): (Vec<FailedSend>, Vec<FailedSend>) = std::mem::take(&mut self.failed_sends).into_iter().partition(|failed| removed(&failed.id));
        self.failed_sends = kept;
        for failed in gone {
            self.orphan(Some(&failed.body));
        }
    }

    fn into_orphans(mut self) -> BTreeSet<String> {
        let bodies: Vec<Outgoing> = std::mem::take(&mut self.failed_sends)
            .into_iter()
            .map(|failed| failed.body)
            .chain(self.sending.take())
            .chain(self.pending.take())
            .chain(self.consent.take())
            .chain(self.inflight.take())
            .chain(std::mem::take(&mut self.held))
            .chain(std::mem::take(&mut self.unseen).into_iter().map(|(_, sent)| sent.body))
            .collect();
        for body in &bodies {
            self.orphan(Some(body));
        }
        self.orphans
    }

    fn give_back(&mut self, seq: f64, id: &str) {
        let Some(failed) = self.take_failed(id) else {
            return;
        };
        self.state.items.retain(|item| item.id() != id);
        self.orphan(Some(&failed.body));
        if !failed.body.text.trim().is_empty() {
            self.returned.push((seq, failed.body.text));
        }
        self.version += 1.0;
    }

    pub fn take_failed(&mut self, id: &str) -> Option<FailedSend> {
        let at = if id.is_empty() {
            self.failed_sends.len().checked_sub(1)?
        } else {
            self.failed_sends.iter().position(|failed| failed.id == id)?
        };
        Some(self.failed_sends.remove(at))
    }

    pub fn note_bytes(&mut self, now: f64) {
        self.state.liveness.last_byte_at = now;
        self.state.liveness.bytes = self.state.liveness.bytes.wrapping_add(1);
    }

    fn finish_diag(&mut self, now: f64, started: bool, status: Option<u16>, error: Option<String>) {
        let Some(mut diag) = self.send_diag.take() else {
            return;
        };
        diag.started = started;
        diag.status = status;
        diag.error = error;
        diag.ms = (now - self.sending_tap_at).max(0.0).round();
        self.completed_diags.push(diag);
    }

    pub fn take_send_diags(&mut self) -> Vec<SendDiag> {
        std::mem::take(&mut self.completed_diags)
    }

    pub fn accept_sending(&mut self, local: &str, now: f64, status: Option<u16>) {
        self.accepted.insert(local.into());
        self.remove_failed(|id| id == local);
        if self.sending_id == local {
            if let Some(body) = self.sending.take() {
                self.unread_file_turn = body.file.is_some() || body.attachments.iter().any(|(kind, _)| kind == "file");
                if !self.unseen.iter().any(|(_, sent)| sent.id == local) {
                    self.orphan(Some(&body));
                }
            }
            self.sending_accept_at = 0.0;
            self.sending_retry = false;
            self.send_interrupted = false;
            self.finish_diag(now, self.sending_started, status, None);
            if let Link::Open { turn, seq, retries, .. } = &self.state.link {
                self.state.link = Link::Open {
                    turn: turn.clone(),
                    seq: *seq,
                    retries: *retries,
                    resend: false,
                };
            }
        }
        self.inflight = None;
    }

    fn accept_streamed(&mut self, local: &str, turn: Option<String>, now: f64) {
        if let Some(body) = self.sending.clone().filter(|_| self.sending_id == local) {
            self.unseen.push((
                turn,
                FailedSend {
                    id: local.into(),
                    body,
                    key: self.sending_key.clone(),
                    retryable: true,
                    needs_consent: false,
                    fresh_key: false,
                    error_rows: vec![],
                },
            ));
        }
        self.accept_sending(local, now, Some(200));
    }

    fn settle_unseen(&mut self, held: impl Fn(Option<&str>) -> bool) {
        let (gone, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.unseen).into_iter().partition(|(turn, _)| held(turn.as_deref()));
        self.unseen = kept;
        for (_, sent) in gone {
            self.orphan(Some(&sent.body));
        }
    }

    fn fail_unseen(&mut self, turns: &[Turn], live: Option<&str>) {
        self.settle_unseen(|turn| turn.is_some_and(|turn| live == Some(turn) || turns.iter().any(|read| read.id == turn)));
        for (turn, sent) in std::mem::take(&mut self.unseen) {
            if let Some(turn) = turn {
                self.claimed_turns.remove(&turn);
                self.stream_turns.remove(&turn);
            }
            self.accepted.remove(&sent.id);
            self.failed_sends.push(sent);
        }
        self.failed_sends.sort_by_key(|failed| local_order(&failed.id));
    }

    pub fn unconfirmed(&self) -> Vec<(String, Kept)> {
        let known: Vec<String> = self.known_turn_ids().into_iter().collect();
        let waiting = self.held.iter().chain(&self.consent).chain(&self.pending).chain(&self.inflight);
        let sending = self.sending.iter().map(|body| (&self.sending_key, body));
        let failed = self
            .failed_sends
            .iter()
            .chain(self.unseen.iter().map(|(_, sent)| sent))
            .map(|sent| (&sent.key, &sent.body));
        waiting
            .map(|body| (&body.key, body))
            .chain(sending)
            .chain(failed)
            .filter_map(|(key, body)| {
                let key = if key.is_empty() { &body.key } else { key };
                (!key.is_empty()).then(|| (key.clone(), kept_of(key, body, &known)))
            })
            .collect()
    }

    pub fn restore(&mut self, entries: Vec<Kept>, held: HashSet<String>) {
        self.restored = true;
        self.claimed_turns.extend(held);
        for kept in entries {
            if self.unconfirmed().iter().any(|(key, _)| *key == kept.key) {
                continue;
            }
            self.sent += 1;
            let id = format!("local-{}", self.sent);
            self.failed_sends.push(FailedSend {
                id,
                key: kept.key.clone(),
                body: Outgoing {
                    text: kept.text,
                    attachments: vec![],
                    intent: kept.body.as_ref().and_then(|body| body.get("intent")?.as_str().map(str::to_string)),
                    file: None,
                    scan: None,
                    chips: None,
                    key: kept.key,
                    upload_key: String::new(),
                    restored: true,
                    tapped_at: kept.at,
                    known_turns: Some(kept.known.into_iter().collect()),
                },
                retryable: true,
                needs_consent: false,
                fresh_key: false,
                error_rows: vec![],
            });
        }
    }

    fn error_ids(&self) -> impl Iterator<Item = &str> {
        self.state.items.iter().filter(|item| matches!(item, ChatItem::Error { .. })).map(ChatItem::id)
    }

    pub fn mark_errors(&mut self) {
        self.errors_before = self.error_ids().map(str::to_string).collect();
    }

    pub fn fail_sending(&mut self, now: f64, status: Option<u16>, error: Option<String>, needs_consent: bool) {
        let Some(body) = self.sending.take() else {
            return;
        };
        self.unread_file_turn = false;
        let id = self.sending_id.clone();
        let before = &self.errors_before;
        self.state
            .items
            .retain(|item| !matches!(item, ChatItem::Error { id, error, .. } if error.code == crate::features::chat::STREAM_LOST && !before.contains(id)));
        let error_rows: Vec<String> = self
            .error_ids()
            .filter(|row| !self.errors_before.iter().any(|old| old == row))
            .map(str::to_string)
            .collect();
        if !self.failed_sends.iter().any(|failed| failed.id == id) {
            self.failed_sends.push(FailedSend {
                id,
                body,
                key: self.sending_key.clone(),
                retryable: true,
                needs_consent,
                fresh_key: false,
                error_rows,
            });
        }
        self.sending_accept_at = 0.0;
        self.sending_retry = false;
        self.retry_key = None;
        self.uploading = None;
        self.inflight = None;
        self.pending = None;
        self.send_interrupted = false;
        self.state.run = IDLE;
        self.state.link = Link::Closed;
        self.state.liveness.reread_ms = 0.0;
        self.state.liveness.slow = false;
        self.finish_diag(now, self.sending_started, status, error);
        self.version += 1.0;
    }

    pub fn fail_body(&mut self, id: String, body: Outgoing, now: f64, status: Option<u16>, error: Option<String>, needs_consent: bool) {
        if !self.failed_sends.iter().any(|failed| failed.id == id) {
            self.failed_sends.push(FailedSend {
                id: id.clone(),
                body: body.clone(),
                key: body.key.clone(),
                retryable: true,
                needs_consent,
                fresh_key: false,
                error_rows: vec![],
            });
        }
        if !self.state.items.iter().any(|item| item.id() == id) {
            self.state.items.push(local_item(&id, &body));
        }
        let ms = (now - body.tapped_at.max(0.0)).max(0.0).round();
        self.completed_diags.push(SendDiag {
            started: false,
            status,
            error,
            ms,
        });
    }

    pub fn fail_unaccepted(&mut self, id: String, body: Outgoing, key: String, now: f64, status: Option<u16>, error: Option<String>, fresh_key: bool) {
        if self.sending_id == id && self.sending.is_some() {
            self.fail_sending(now, status, error, false);
            if let Some(failed) = self.failed_sends.iter_mut().find(|failed| failed.id == id) {
                failed.fresh_key = fresh_key && !failed.body.restored;
            }
            return;
        }
        if self.accepted.contains(&id) || self.failed_sends.iter().any(|failed| failed.id == id) {
            return;
        }
        if !self.state.items.iter().any(|item| item.id() == id) {
            self.state.items.push(local_item(&id, &body));
        }
        let ms = (now - body.tapped_at.max(0.0)).max(0.0).round();
        self.completed_diags.push(SendDiag {
            started: true,
            status,
            error,
            ms,
        });
        self.failed_sends.push(FailedSend {
            id,
            body,
            key,
            retryable: true,
            needs_consent: false,
            fresh_key,
            error_rows: vec![],
        });
        self.version += 1.0;
    }

    pub fn tick_at(&mut self, now: f64, relative: f64, runtime_now: f64) {
        const FAR_MS: f64 = 10.0 * 365.0 * 24.0 * 60.0 * 60.0 * 1000.0;
        let zero_clock = self.state.liveness.last_event_at == 0.0 && self.state.liveness.last_byte_at == 0.0;
        let relative_clock = (zero_clock && now > FAR_MS)
            || (self.state.liveness.last_event_at > 0.0 && now - self.state.liveness.last_event_at > FAR_MS)
            || (self.state.liveness.last_byte_at > 0.0 && now - self.state.liveness.last_byte_at > FAR_MS)
            || (self.sending_accept_at > 0.0 && now - self.sending_accept_at > FAR_MS);
        self.tick_with(if relative_clock { relative } else { now }, runtime_now);
    }

    fn tick_with(&mut self, at: f64, now: f64) {
        let before = self.state.clone();
        self.state = reduce(&self.state, &ChatAction::Tick { at, now });
        if self.state != before {
            self.version += 1.0;
        }
        if self.sending.is_some() && self.consent.is_none() && self.sending_accept_at > 0.0 && at >= self.sending_accept_at {
            let started = self.sending_started;
            self.fail_sending(at, None, Some(if started { "timeout".into() } else { "not_started".into() }), false);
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

    pub fn apply_unread(&mut self, turns: &[Turn]) {
        let mut applied = false;
        let mut used = vec![false; self.state.items.len()];
        for turn in turns {
            let Some(user) = turn.user.as_ref() else {
                continue;
            };
            let by_id = self
                .state
                .items
                .iter()
                .enumerate()
                .rposition(|(at, item)| !used[at] && matches!(item, ChatItem::User { id, .. } if id == &user.message_id));
            let at = by_id.or_else(|| {
                self.state
                    .items
                    .iter()
                    .enumerate()
                    .rposition(|(at, item)| !used[at] && matches!(item, ChatItem::User { id, text, .. } if id.starts_with("local-") && text == &user.text))
            });
            let Some(at) = at else {
                continue;
            };
            used[at] = true;
            if !user.attachments.iter().any(|a| a.unread_reason.is_some()) {
                continue;
            }
            if let ChatItem::User { attachments, .. } = &mut self.state.items[at] {
                *attachments = user.attachments.clone();
                applied = true;
            }
        }
        if applied {
            self.version += 1.0;
        }
    }

    pub fn opened(&mut self, turns: Vec<Turn>, next_cursor: Option<String>, live: Option<&crate::shared::api::contract::Live>, now: f64) {
        self.seen = live.map_or(self.seen, |l| l.last_seq);
        let previous = self.state.liveness.clone();
        let previous_reread = self.state.liveness.reread_ms;
        let old_items = std::mem::take(&mut self.state.items);
        self.fail_unseen(&turns, live.map(|live| live.turn_id.as_str()));
        let mut used = self.claimed_turns.clone();
        let mut candidates: Vec<(String, Outgoing)> = self.failed_sends.iter().map(|failed| (failed.id.clone(), failed.body.clone())).collect();
        if let Some(body) = &self.sending {
            candidates.push((self.sending_id.clone(), body.clone()));
        }
        candidates.sort_by_key(|(id, _)| local_order(id));
        let mut accepted_now: HashSet<String> = HashSet::new();
        for (id, body) in candidates {
            if self.accepted.contains(&id) || claim_turn(&turns, &body, &mut used).is_none() {
                continue;
            }
            accepted_now.insert(id.clone());
            if self.sending_id == id && self.sending.is_some() {
                self.accept_sending(&id, now, Some(200));
            } else {
                self.accepted.insert(id);
            }
        }
        self.claimed_turns = used;
        self.remove_failed(|id| accepted_now.contains(id));
        let mut local_items: Vec<ChatItem> = old_items
            .into_iter()
            .filter(|item| matches!(item, ChatItem::User { id, .. } if id.starts_with("local-") && !self.accepted.contains(id)))
            .collect();
        for failed in &self.failed_sends {
            if !local_items.iter().any(|item| item.id() == failed.id) {
                local_items.push(local_item(&failed.id, &failed.body));
            }
        }
        if let Some(body) = &self.sending {
            if !local_items.iter().any(|item| item.id() == self.sending_id) {
                local_items.push(local_item(&self.sending_id, body));
            }
        }
        local_items.sort_by_key(|item| local_order(item.id()));
        let has_local = !self.failed_sends.is_empty() || self.sending.is_some();
        let mut restored = restore_turns_with(&turns, live, previous_reread, previous.clone());
        if has_local {
            restored
                .items
                .retain(|item| !matches!(item, ChatItem::Error { error, .. } if error.code == NO_ANSWER));
        }
        for item in local_items {
            if !restored.items.iter().any(|existing| existing.id() == item.id()) {
                restored.items.push(item);
            }
        }
        if self.sending.is_some() {
            if !matches!(restored.run, Run::Running { .. }) {
                restored.run = Run::Running {
                    started_at: now,
                    status: None,
                    waiting_on: None,
                    after: Some(self.sending_id.clone()),
                };
            }
            restored.liveness.reread_ms = 0.0;
        } else if previous.slow && matches!(restored.run, Run::Running { .. }) {
            restored.liveness.slow = true;
            restored.liveness.last_event_at = previous.last_event_at;
            restored.liveness.last_lost_read_at = previous.last_lost_read_at;
            restored.liveness.reread_ms = ANSWER_LOST_MS;
            restored.liveness.reread_key = previous.reread_key + 1.0;
        }
        self.state = restored;
        self.newest = turns;
        self.older = vec![];
        self.older_pages = 0;
        self.cursor = next_cursor;
        self.known = rows_of(&self.state.language, &self.state.items, &CardContext::default())
            .into_iter()
            .map(|r| r.id)
            .collect();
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

    pub fn on_action(&mut self, action: ChatAction, now: f64) {
        let refusal = matches!(&action, ChatAction::Closed { reason: CloseReason::Rejected(e), .. } if e.code == CONSENT_REQUIRED);
        if refusal && self.inflight.is_some() {
            self.consent = self.inflight.take();
            self.consent_id = self.sending_id.clone();
            self.sending_accept_at = 0.0;
            self.state.liveness.reread_ms = 0.0;
            self.dispatch(&ChatAction::Paused);
            self.state.run = Run::Running {
                started_at: now,
                status: None,
                waiting_on: None,
                after: Some(self.sending_id.clone()),
            };
            return;
        }
        if let ChatAction::Frame(event) = &action {
            if matches!(event.frame, Frame::Done { .. }) {
                self.settle_unseen(|turn| turn == event.turn.as_deref());
            }
            if let Some(seq) = event.seq {
                self.seen = self.seen.max(seq);
            }
            if let Some(turn) = &event.turn {
                self.stream_turns.insert(turn.clone());
            }
            let keepalive = matches!(&event.frame, Frame::Notice { text } if text.is_empty());
            self.dispatch(&action);
            self.state.liveness.last_byte_at = now;
            if !keepalive {
                self.state.liveness.last_event_at = now;
                self.state.liveness.events = self.state.liveness.events.wrapping_add(1);
                self.state.liveness.slow = false;
                self.state.liveness.last_lost_read_at = 0.0;
                if let Some(turn) = &event.turn {
                    self.state.liveness.turn = Some(turn.clone());
                }
            }
            return;
        }
        self.dispatch(&action);
    }

    pub fn on_stream_action(&mut self, action: ChatAction, local: Option<&str>, now: f64) {
        let user_message = match &action {
            ChatAction::Frame(StreamEvent {
                frame: Frame::UserMessage { id, text, masked },
                turn,
                ..
            }) => Some((id.clone(), text.clone(), *masked, turn.clone())),
            _ => None,
        };
        if let (Some(local), Some((id, text, masked, turn))) = (local, user_message) {
            let mine = self.sending_id == local && (self.sending.is_some() || self.accepted.contains(local));
            if !mine {
                self.on_action(action, now);
                return;
            }
            self.dispatch(&ChatAction::UserMessage {
                local: local.into(),
                id,
                text,
                masked,
            });
            self.accept_streamed(local, turn.clone(), now);
            if let Some(turn) = turn {
                self.stream_turns.insert(turn.clone());
                self.claimed_turns.insert(turn);
            }
            self.state.liveness.last_byte_at = now;
            self.state.liveness.last_event_at = now;
            self.state.liveness.events = self.state.liveness.events.wrapping_add(1);
            self.state.liveness.slow = false;
            self.state.liveness.last_lost_read_at = 0.0;
            return;
        }
        if let (Some(local), ChatAction::Frame(event)) = (local, &action) {
            let mine = self.sending_id == local && self.sending.is_some();
            let keepalive = matches!(&event.frame, Frame::Notice { text } if text.is_empty());
            if mine && !keepalive && event.turn.is_some() {
                self.accept_streamed(local, event.turn.clone(), now);
                if let Some(turn) = &event.turn {
                    self.claimed_turns.insert(turn.clone());
                }
            }
        }
        self.on_action(action, now);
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
        rows_of(&self.state.language, &restore_turns(&self.turns_shown(), None).items, &CardContext::default())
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
