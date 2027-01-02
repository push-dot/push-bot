use super::{kept_of, local_item, local_order, FailedSend, Outgoing, Pick, SendDiag, Session};
use crate::app::sent::Kept;
use crate::features::chat::{reduce, ChatAction, ChatItem, Link, Run, IDLE};
use crate::features::files::{is_picked, Picked};
use crate::shared::api::contract::Turn;
use std::collections::{BTreeSet, HashSet};

impl Session {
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

    pub(in crate::features::chat::sources) fn mark_posted_turns(&mut self) {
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

    pub(super) fn into_orphans(mut self) -> BTreeSet<String> {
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

    pub(super) fn give_back(&mut self, seq: f64, id: &str) {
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

    pub(super) fn accept_streamed(&mut self, local: &str, turn: Option<String>, now: f64) {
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

    pub(super) fn settle_unseen(&mut self, held: impl Fn(Option<&str>) -> bool) {
        let (gone, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.unseen).into_iter().partition(|(turn, _)| held(turn.as_deref()));
        self.unseen = kept;
        for (_, sent) in gone {
            self.orphan(Some(&sent.body));
        }
    }

    pub(super) fn fail_unseen(&mut self, turns: &[Turn], live: Option<&str>) {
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
}
