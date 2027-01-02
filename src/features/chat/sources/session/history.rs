use super::{claim_turn, local_item, local_order, Outgoing, Session};
use crate::features::chat::constants::{ANSWER_LOST_MS, CONSENT_REQUIRED, NO_ANSWER};
use crate::features::chat::{
    message_ids_of, restore_turns, restore_turns_with, rows_of, CardContext, ChatAction, ChatItem, ChatRow, CloseReason, Frame, HandoverStatus, Run,
    StreamEvent,
};
use crate::shared::api::contract::Turn;
use serde_json::Value as Json;
use std::collections::{HashMap, HashSet};

impl Session {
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
