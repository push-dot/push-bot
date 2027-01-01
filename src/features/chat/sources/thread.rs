use exact_runner::{Request, Store};
use serde_json::json;

use super::session::{Outgoing, Pick};
use crate::app::flow::{Need, Next, Reply};
use crate::app::App;
use crate::features::a2ui::{answer_body, approval_path};
use crate::features::chat::api::{bot_path, code_sessions_need, post_approval, stream_request, transcript_need};
use crate::features::chat::constants::STREAM_SILENT_MS;
use crate::features::chat::{ChatAction, Link};
use crate::features::files::{Picked, ScanReader, ScannedUpload};
use crate::shapes::ContractValue;
use crate::shared::infra::language::app_language;
mod leaving;
mod outcome;
mod resend;
mod step;
mod upload;
use leaving::upload_held;
pub use leaving::{keep_upload, take_aborted_uploads, upload_landed, upload_leaving, Upload};
pub use resend::{Resend, RetryAnswer};
mod controls;
pub use controls::{Clear, DismissNotice, Grant, Handover, Stop};
mod paging;
pub use paging::{PageBack, Paged};

fn answer(v: impl ContractValue) -> Reply {
    Reply::Answer(Ok(v.to_value()))
}

fn flush_sends(app: &mut App, bot: &str) {
    let diags = app.chat().sessions.of(bot).take_send_diags();
    for diag in diags {
        crate::app::diagnostics::note_send(app, diag.into());
    }
}

fn view_of(app: &mut App, bot: &str, now: f64, stop_error: &str) -> Reply {
    let language = app_language(app).to_string();
    let (mut view, last_event_at, last_byte_at) = {
        let s = app.chat().sessions.of(bot);
        (
            s.view(&language, now, stop_error),
            s.state.liveness.last_event_at,
            s.state.liveness.last_byte_at,
        )
    };
    view.diagnostics_pending = app.startup.send_dirty;
    view.last_event_at = last_event_at;
    view.last_byte_at = last_byte_at;
    answer(view)
}

enum Then {
    Follow { turn: Option<String>, after: Option<f64> },
    Resend { local: String },
    Send { body: Outgoing, stream: u64, send: u64, local: String },
}

struct Reread {
    body: Outgoing,
    stream: u64,
    send: u64,
    local: String,
    reading: String,
    reader: ScanReader,
}

enum Step {
    Start,
    Opening {
        reload: bool,
    },
    Codes,
    Token(Then),
    Streaming {
        mine: u64,
        send_seq: u64,
        sent: bool,
        local: Option<String>,
        body: Option<Outgoing>,
        key: String,
        resent: bool,
    },
    CheckingSend {
        local: String,
        body: Outgoing,
        status: u16,
    },
    AfterFile,
    Answering {
        pick: Pick,
        mine: u64,
    },
    Uploading {
        body: Outgoing,
        stream: u64,
        send: u64,
        local: String,
        scan: Option<ScannedUpload>,
    },
    CheckingScan {
        body: Outgoing,
        stream: u64,
        send: u64,
        local: String,
        file: Picked,
        scan: ScannedUpload,
    },
    Rereading(Reread),
    Discarding,
    UploadingCleanup {
        body: Outgoing,
        stream: u64,
        send: u64,
        local: String,
    },
}

pub struct Thread {
    bot: String,
    step: f64,
    at: Step,
}

impl Thread {
    pub fn new(bot: &str, step: f64) -> Thread {
        Thread {
            bot: bot.into(),
            step,
            at: Step::Start,
        }
    }

    fn done(&self, app: &mut App, now: f64) -> Next {
        Next::Done(view_of(app, &self.bot, now, ""))
    }

    fn token(&mut self, renew: bool, then: Then) -> Next {
        self.at = Step::Token(then);
        Next::Need(Need::Token(renew))
    }

    fn open(&mut self, reload: bool) -> Next {
        self.at = Step::Opening { reload };
        Next::Need(transcript_need(&self.bot, None))
    }

    fn finish(&mut self, app: &mut App, now: f64) -> Next {
        let waiting = {
            let s = app.chat().sessions.of(&self.bot);
            s.pending.is_some() || s.answer.is_some()
        };
        if waiting {
            return self.drain(app, now);
        }
        if app.chat().sessions.of(&self.bot).has_code_cards() {
            self.at = Step::Codes;
            return Next::Need(code_sessions_need());
        }
        self.done(app, now)
    }

    fn stream(&mut self, app: &mut App, request: Request, sent: bool, local: Option<String>) -> Next {
        let s = app.chat().sessions.of(&self.bot);
        s.stream += 1;
        let body = if sent { s.sending.clone() } else { None };
        let key = if sent { s.sending_key.clone() } else { String::new() };
        self.at = Step::Streaming {
            mine: s.stream,
            send_seq: s.send_seq,
            sent,
            local,
            body,
            key,
            resent: s.sending_retry,
        };
        Next::Need(Need::StreamTimed(request, STREAM_SILENT_MS))
    }

    fn begin(&mut self, app: &mut App, now: f64) -> Next {
        let step = self.step;
        let s = app.chat().sessions.of(&self.bot);
        if step == 0.0 || !s.loaded {
            return self.open(false);
        }
        if matches!(s.state.link, Link::Reload) {
            return self.open(true);
        }
        if s.state.liveness.reread_ms > 0.0 {
            return self.open(true);
        }
        self.drain(app, now)
    }

    fn drain(&mut self, app: &mut App, now: f64) -> Next {
        let held = upload_held(app, &self.bot);
        let s = app.chat().sessions.of(&self.bot);
        if !held && s.pending.is_none() && s.sending.is_some() && s.send_interrupted && s.consent.is_none() {
            let body = s.sending.clone().unwrap();
            s.sending_accept_at = body.accept_by(now);
            s.pending = Some(body);
            s.pending_local = s.sending_id.clone();
            s.retry_key = Some(s.sending_key.clone());
            s.send_interrupted = false;
            s.sending_started = false;
            s.dispatch(&ChatAction::Follow {
                turn: None,
                after: None,
                at: now,
                send: true,
            });
        }
        if let Some(pick) = s.answer.take() {
            let mine = s.stream;
            let body = answer_body(&pick.option_id, &pick.option_ids);
            let mut json = json!({ "optionId": body.option_id });
            if let Some(ids) = body.option_ids {
                json["optionIds"] = json!(ids);
            }
            let path = approval_path(&self.bot, &pick.surface_id);
            self.at = Step::Answering { pick, mine };
            return post_approval(path, json);
        }
        if matches!(s.state.link, Link::Resend) && s.inflight.is_some() {
            let local = s.inflight_local.clone();
            return self.token(true, Then::Resend { local });
        }
        if let Some(mut body) = s.pending.take() {
            s.rereading = None;
            if !matches!(s.state.link, Link::Open { .. }) {
                s.dispatch(&ChatAction::Follow {
                    turn: None,
                    after: None,
                    at: now,
                    send: true,
                });
            }
            s.send_seq += 1;
            let send = s.send_seq;
            let stream = s.stream;
            let local = s.pending_local.clone();
            body.chips = None;
            let scan = body.scan.take();
            s.uploading = body.file.is_some().then(|| local.clone());
            return match body.file.take() {
                Some(file) => match scan {
                    Some(scan) => {
                        let check = Need::Storage("fs.stat", json!({ "path": scan.body_path }));
                        self.at = Step::CheckingScan {
                            body,
                            stream,
                            send,
                            local,
                            file,
                            scan,
                        };
                        Next::Need(check)
                    }
                    None => {
                        let need = crate::features::files::keyed(crate::features::files::upload_need(&file), &body.upload_key);
                        self.at = Step::Uploading {
                            body,
                            stream,
                            send,
                            local,
                            scan: None,
                        };
                        Next::Need(need)
                    }
                },
                None => self.token(false, Then::Send { body, stream, send, local }),
            };
        }
        if let Link::Resume {
            turn, seq, refresh, reload, ..
        } = s.state.link.clone()
        {
            if reload {
                return self.open(true);
            }
            return self.token(refresh, Then::Follow { turn, after: Some(seq) });
        }
        self.finish(app, now)
    }

    fn after_token(&mut self, app: &mut App, store: &Store, now: f64, then: Then, token: Option<String>) -> Next {
        let bot = self.bot.clone();
        match then {
            Then::Follow { turn, after, .. } => {
                app.chat().sessions.of(&bot).dispatch(&ChatAction::Follow {
                    turn,
                    after,
                    at: now,
                    send: false,
                });
                app.chat().sessions.of(&bot).note_bytes(now);
                let query = after
                    .map(|a| vec![("after".to_string(), crate::shared::utils::number::js_text(a))])
                    .unwrap_or_default();
                let request = stream_request(app, &bot_path(&bot, "stream"), query, None, token.as_deref(), now);
                self.stream(app, request, false, None)
            }
            Then::Resend { local } => {
                let s = app.chat().sessions.of(&bot);
                if !matches!(s.state.link, Link::Resend) {
                    return self.finish(app, now);
                }
                s.dispatch(&ChatAction::Resent);
                let body = s.inflight.as_ref().map(Outgoing::body).unwrap_or_default();
                let key = s.inflight_key.clone();
                s.sending_started = true;
                s.sending_key = key.clone();
                s.state.liveness.last_byte_at = now;
                s.state.liveness.last_event_at = now;
                let request = stream_request(app, &bot_path(&bot, "messages/stream"), vec![], Some((&body, &key)), token.as_deref(), now);
                self.stream(app, request, true, Some(local))
            }
            Then::Send { mut body, stream, send, local } => {
                let retry = {
                    let s = app.chat().sessions.of(&bot);
                    if s.stream != stream || s.send_seq != send {
                        return self.finish(app, now);
                    }
                    if s.sending.is_none() || s.sending_id != local {
                        return self.finish(app, now);
                    }
                    s.uploading = None;
                    s.retry_key.take()
                };
                let stored = {
                    let s = app.chat().sessions.of(&bot);
                    if s.sending_key.is_empty() {
                        None
                    } else {
                        Some(s.sending_key.clone())
                    }
                };
                let key = retry.filter(|k| !k.is_empty()).or(stored).unwrap_or_else(|| app.auth.key(store));
                let s = app.chat().sessions.of(&bot);
                if !matches!(s.state.link, Link::Open { .. }) {
                    s.retry_key = Some(key);
                    s.pending = Some(body);
                    s.pending_local = local;
                    return self.drain(app, now);
                }
                s.mark_posted_turns();
                if let Some(sending) = &s.sending {
                    body.known_turns = sending.known_turns.clone();
                }
                let json = body.body();
                s.sending_key = key.clone();
                s.sending_started = true;
                s.inflight = Some(body);
                s.inflight_local = local.clone();
                s.inflight_key = key.clone();
                s.state.liveness.last_byte_at = now;
                s.state.liveness.last_event_at = now;
                let request = stream_request(app, &bot_path(&bot, "messages/stream"), vec![], Some((&json, &key)), token.as_deref(), now);
                self.stream(app, request, true, Some(local))
            }
        }
    }
}
