use super::{flush_sends, view_of};
use crate::app::flow::{Got, Next};
use crate::app::App;
use crate::features::chat::api::transcript;
use crate::features::chat::api::{envelope, transcript_need};
use crate::features::chat::sources::owned::ChatFlow;
use crate::features::chat::sources::session::FailedSend;
use crate::features::chat::{ChatAction, ChatItem, Link, Run};
use exact_runner::Store;

fn move_failed_to_end(s: &mut super::super::session::Session, id: &str) {
    if let Some(at) = s.state.items.iter().position(|item| item.id() == id) {
        let item = s.state.items.remove(at);
        s.state.items.push(item);
    }
}

fn start_resend(s: &mut super::super::session::Session, failed: FailedSend, now: f64) {
    s.state
        .items
        .retain(|item| !(matches!(item, ChatItem::Error { .. }) && failed.error_rows.iter().any(|row| row == item.id())));
    move_failed_to_end(s, &failed.id);
    s.mark_errors();
    if failed.needs_consent {
        s.consent = Some(failed.body.clone());
        s.consent_id = failed.id.clone();
        s.sending = Some(failed.body.clone());
        s.sending_id = failed.id.clone();
        s.sending_key = failed.key.clone();
        s.sending_started = false;
        s.sending_retry = false;
        s.sending_tap_at = now;
        s.sending_accept_at = 0.0;
        s.send_diag = Some(super::super::session::SendDiag {
            started: false,
            status: None,
            error: None,
            ms: 0.0,
        });
        s.dispatch(&ChatAction::Paused);
        s.state.run = Run::Running {
            started_at: now,
            status: None,
            waiting_on: None,
            after: Some(s.sending_id.clone()),
        };
        s.version += 1.0;
        return;
    }
    let fresh = failed.fresh_key;
    s.retry_key = if fresh { None } else { Some(failed.key.clone()) };
    s.pending_local = failed.id.clone();
    s.sending = Some(failed.body.clone());
    s.sending_id = failed.id.clone();
    s.sending_key = if fresh { String::new() } else { failed.key.clone() };
    s.sending_started = false;
    s.sending_retry = true;
    s.sending_tap_at = now;
    s.sending_accept_at = if failed.body.file.is_some() {
        0.0
    } else {
        now + crate::features::chat::constants::SEND_ACCEPT_MS
    };
    s.send_diag = Some(super::super::session::SendDiag {
        started: false,
        status: None,
        error: None,
        ms: 0.0,
    });
    s.dispatch(&ChatAction::Follow {
        turn: None,
        after: None,
        at: now,
        send: true,
    });
    s.pending = Some(failed.body);
}

pub struct Resend {
    bot: String,
    local: String,
    started: bool,
    failed: Option<FailedSend>,
}

impl Resend {
    pub fn new(bot: &str, local: &str) -> Resend {
        Resend {
            bot: bot.into(),
            local: local.into(),
            started: false,
            failed: None,
        }
    }

    fn done(&self, app: &mut App, now: f64) -> Next {
        Next::Done(view_of(app, &self.bot, now, ""))
    }
}

impl ChatFlow for Resend {
    fn again(&mut self, app: &mut App, now: f64) -> Option<Next> {
        Some(Next::Done(view_of(app, &self.bot, now, "")))
    }

    fn bot(&self) -> Option<&str> {
        Some(&self.bot)
    }

    fn stale(&mut self, app: &mut App, now: f64) -> Next {
        self.done(app, now)
    }

    fn cancel(&mut self, _app: &mut App) {}

    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        let s = app.chat().sessions.of(&self.bot);
        if !self.started {
            self.started = true;
            if s.pending.is_some()
                || s.sending.is_some()
                || s.retry_key.is_some()
                || !s.held.is_empty()
                || s.consent.is_some()
                || matches!(s.state.run, Run::Running { .. })
            {
                return self.done(app, now);
            }
            let at = if self.local.is_empty() {
                s.failed_sends.len().checked_sub(1)
            } else {
                s.failed_sends.iter().position(|failed| failed.id == self.local)
            };
            let Some(at) = at else {
                return self.done(app, now);
            };
            let failed = s.failed_sends[at].clone();
            move_failed_to_end(s, &failed.id);
            s.version += 1.0;
            if failed.needs_consent {
                s.failed_sends.remove(at);
                start_resend(s, failed, now);
                return self.done(app, now);
            }
            self.failed = Some(failed);
            return Next::Need(transcript_need(&self.bot, None));
        }
        let read = match got {
            Got::Api(result) => result
                .and_then(|r| envelope(&r))
                .and_then(|v| transcript(&v).ok_or_else(|| crate::shared::api::errors::malformed_failure(200))),
            _ => return self.done(app, now),
        };
        let failed = self.failed.take().expect("a resend waits for its transcript read");
        let Some(failed) = s.failed_sends.iter().find(|held| held.id == failed.id).cloned() else {
            return self.done(app, now);
        };
        if s.sending.is_some() {
            return self.done(app, now);
        }
        match read {
            Ok(page) => {
                let mut used = s.claimed_turns.clone();
                if super::super::session::claim_turn(&page.turns, &failed.body, &mut used).is_some() {
                    s.remove_failed(|held| held == failed.id);
                    s.claimed_turns = used;
                    s.accept_sending(&failed.id, now, Some(200));
                    s.opened(page.turns, page.next_cursor, page.live.as_ref(), now);
                    if let Some(live) = page.live {
                        s.state.link = Link::Resume {
                            turn: Some(live.turn_id),
                            seq: live.last_seq,
                            retries: 0,
                            delay_ms: 0.0,
                            refresh: false,
                            reload: false,
                        };
                    }
                    s.version += 1.0;
                    flush_sends(app, &self.bot);
                    self.done(app, now)
                } else {
                    s.failed_sends.retain(|held| held.id != failed.id);
                    start_resend(s, failed, now);
                    self.done(app, now)
                }
            }
            Err(_) => {
                s.version += 1.0;
                self.done(app, now)
            }
        }
    }
}

pub struct RetryAnswer {
    bot: String,
    turn: String,
    started: bool,
    stream: u64,
    send_seq: u64,
}

impl RetryAnswer {
    pub fn new(bot: &str, turn: &str) -> RetryAnswer {
        RetryAnswer {
            bot: bot.into(),
            turn: turn.into(),
            started: false,
            stream: 0,
            send_seq: 0,
        }
    }

    fn done(&self, app: &mut App, now: f64) -> Next {
        Next::Done(view_of(app, &self.bot, now, ""))
    }
}

impl ChatFlow for RetryAnswer {
    fn bot(&self) -> Option<&str> {
        Some(&self.bot)
    }

    fn stale(&mut self, app: &mut App, now: f64) -> Next {
        self.done(app, now)
    }

    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        let s = app.chat().sessions.of(&self.bot);
        if !self.started {
            self.started = true;
            if s.retrying {
                return self.done(app, now);
            }
            s.retrying = true;
            self.stream = s.stream;
            self.send_seq = s.send_seq;
            s.version += 1.0;
            return Next::Need(transcript_need(&self.bot, None));
        }
        let read = match got {
            Got::Api(result) => result
                .and_then(|r| envelope(&r))
                .and_then(|v| transcript(&v).ok_or_else(|| crate::shared::api::errors::malformed_failure(200))),
            _ => return self.done(app, now),
        };
        s.retrying = false;
        let newer = s.pending.is_some() || s.sending.is_some() || s.stream != self.stream || s.send_seq != self.send_seq;
        if newer {
            s.version += 1.0;
            return self.done(app, now);
        }
        match read {
            Ok(page) => {
                let found = page.turns.iter().any(|turn| turn.id == self.turn);
                s.opened(page.turns, page.next_cursor, page.live.as_ref(), now);
                if let Some(live) = page.live.filter(|live| found || self.turn.is_empty() || live.turn_id == self.turn) {
                    s.state.link = Link::Resume {
                        turn: Some(live.turn_id),
                        seq: live.last_seq,
                        retries: 0,
                        delay_ms: 0.0,
                        refresh: false,
                        reload: false,
                    };
                }
                s.version += 1.0;
                flush_sends(app, &self.bot);
                self.done(app, now)
            }
            Err(_) => {
                s.version += 1.0;
                self.done(app, now)
            }
        }
    }
}
