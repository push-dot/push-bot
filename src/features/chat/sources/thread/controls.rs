use super::{answer, view_of};
use crate::app::flow::{data_of, Got, Need, Next, Reply};
use crate::app::App;
use crate::features::chat::api::{allow_read_files, delete_transcript, post_cancel, post_operation_input, put_consents, put_transfer_declined, read_consents};
use crate::features::chat::sources::owned::ChatFlow;
use crate::features::chat::sources::session::stop_copy;
use crate::features::chat::{ChatAction, Link};
use crate::shapes::{self};
use crate::shared::api::contract::read::update_offered;
use crate::shared::api::errors::{failure_text, ErrorKind};
use crate::shared::infra::language::app_language;
use crate::shared::infra::secret::dismiss_transfer_notice;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::constants::{AI_NOTICE_FIRST, AI_NOTICE_NEWEST};
use exact_runner::{Request, Store};
use serde_json::{json, Value as Json};

pub struct Handover {
    bot: String,
    operation_id: String,
    sent: bool,
}

impl Handover {
    pub fn new(bot: &str, operation_id: &str) -> Handover {
        Handover {
            bot: bot.into(),
            operation_id: operation_id.into(),
            sent: false,
        }
    }

    fn done(&self, app: &mut App, now: f64) -> Next {
        Next::Done(view_of(app, &self.bot, now, ""))
    }
}

impl ChatFlow for Handover {
    fn bot(&self) -> Option<&str> {
        Some(&self.bot)
    }

    fn stale(&mut self, app: &mut App, now: f64) -> Next {
        self.done(app, now)
    }

    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        if !self.sent {
            self.sent = true;
            let s = app.chat().sessions.of(&self.bot);
            if !s.handover_waiting(&self.operation_id) {
                return self.done(app, now);
            }
            s.dispatch(&ChatAction::HandoverSend {
                operation_id: self.operation_id.clone(),
            });
            return post_operation_input(&self.operation_id);
        }
        let language = app_language(app).to_string();
        let s = app.chat().sessions.of(&self.bot);
        match data_of(got) {
            Ok(Some(data)) => {
                let status = data.get("status").and_then(Json::as_str).unwrap_or_default();
                if status == "SUCCEEDED" {
                    s.dispatch(&ChatAction::HandoverDone {
                        operation_id: self.operation_id.clone(),
                    });
                } else {
                    let error = data.get("error");
                    let code = error.and_then(|e| e.get("code")).and_then(Json::as_str).unwrap_or_default();
                    let message = error
                        .and_then(|e| e.get("userMessage"))
                        .and_then(Json::as_str)
                        .filter(|message| !message.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| catalog_text(&language, "chat.error.failed", &[]));
                    s.dispatch(&ChatAction::HandoverFailed {
                        operation_id: self.operation_id.clone(),
                        message,
                        expired: code == "HANDOVER_EXPIRED",
                    });
                }
            }
            Ok(None) => s.dispatch(&ChatAction::HandoverFailed {
                operation_id: self.operation_id.clone(),
                message: catalog_text(&language, "chat.error.failed", &[]),
                expired: false,
            }),
            Err(f) => s.dispatch(&ChatAction::HandoverFailed {
                operation_id: self.operation_id.clone(),
                message: failure_text(&language, &f, "chat.error.failed"),
                expired: f.code == "HANDOVER_EXPIRED",
            }),
        }
        self.done(app, now)
    }
}

pub struct Stop {
    bot: String,
    dropping: bool,
    server: bool,
}

impl Stop {
    pub fn new(bot: &str) -> Stop {
        Stop {
            bot: bot.into(),
            dropping: false,
            server: false,
        }
    }
}

impl Stop {
    fn unsent(&mut self, app: &mut App, now: f64) -> Next {
        if self.server {
            return post_cancel(&self.bot);
        }
        let language = app_language(app).to_string();
        let mut view = app.chat().sessions.of(&self.bot).view(&language, now, "");
        view.stopped_unsent = true;
        Next::Done(answer(view))
    }
}

impl ChatFlow for Stop {
    fn again(&mut self, app: &mut App, now: f64) -> Option<Next> {
        Some(Next::Done(view_of(app, &self.bot, now, "")))
    }

    fn bot(&self) -> Option<&str> {
        Some(&self.bot)
    }

    fn stale(&mut self, app: &mut App, now: f64) -> Next {
        Next::Done(view_of(app, &self.bot, now, ""))
    }

    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        if got == Got::Start {
            let s = app.chat().sessions.of(&self.bot);
            let reading = s.rereading.take();
            let uploading = s.sending.is_some() && s.uploading.as_ref() == Some(&s.sending_id);
            if reading.is_none() && !uploading {
                return post_cancel(&self.bot);
            }
            self.server = matches!(s.state.link, Link::Open { turn: Some(_), .. });
            s.stream += 1;
            s.fail_sending(now, None, None, false);
            if let Some(reading) = reading {
                self.dropping = true;
                return Next::Need(Need::Native(Request::native(
                    json!({ "op": "cancelScan", "id": reading }).to_string().into_bytes(),
                )));
            }
            return self.unsent(app, now);
        }
        let language = app_language(app).to_string();
        let s = app.chat().sessions.of(&self.bot);
        if std::mem::take(&mut self.dropping) {
            return self.unsent(app, now);
        }
        match data_of(got) {
            Ok(done) => {
                let resumable = done.as_ref().and_then(|d| d.get("resumable")).and_then(Json::as_bool).unwrap_or_default();
                s.stream += 1;
                s.dispatch(&ChatAction::Stopped { resumable });
                Next::Done(answer(s.view(&language, now, "")))
            }
            Err(f) if f.kind == ErrorKind::Conflict => {
                s.stream += 1;
                s.dispatch(&ChatAction::Stopped { resumable: false });
                Next::Done(answer(s.view(&language, now, "")))
            }
            Err(f) => Next::Done(answer(s.view(&language, now, &stop_copy(&language, f.kind)))),
        }
    }
}

pub struct Clear {
    bot: String,
}

impl Clear {
    pub fn new(bot: &str) -> Clear {
        Clear { bot: bot.into() }
    }
}

impl ChatFlow for Clear {
    fn again(&mut self, app: &mut App, now: f64) -> Option<Next> {
        Some(Next::Done(view_of(app, &self.bot, now, "")))
    }

    fn bot(&self) -> Option<&str> {
        Some(&self.bot)
    }

    fn stale(&mut self, app: &mut App, now: f64) -> Next {
        Next::Done(view_of(app, &self.bot, now, ""))
    }

    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        if got == Got::Start {
            return delete_transcript(&self.bot);
        }
        match data_of(got) {
            Ok(_) => {
                let language = app_language(app).to_string();
                Next::Done(answer(app.chat().sessions.cleared(&self.bot).view(&language, now, "")))
            }
            Err(f) => Next::Done(Reply::Answer(Err(f))),
        }
    }
}

pub struct DismissNotice {
    decline: bool,
}

impl DismissNotice {
    pub fn new() -> DismissNotice {
        DismissNotice { decline: false }
    }
}

impl ChatFlow for DismissNotice {
    fn stale(&mut self, _app: &mut App, _now: f64) -> Next {
        Next::Done(answer(shapes::DoneShapes { ok: true }))
    }

    fn step(&mut self, _app: &mut App, store: &mut Store, _now: f64, got: Got) -> Next {
        let ok = Next::Done(answer(shapes::DoneShapes { ok: true }));
        if self.decline {
            return ok;
        }
        if got == Got::Start {
            return read_consents();
        }
        let consents = data_of(got).ok().flatten().unwrap_or(Json::Null);
        if update_offered(&consents) {
            self.decline = true;
            dismiss_transfer_notice(store, AI_NOTICE_NEWEST);
            return put_transfer_declined(AI_NOTICE_NEWEST);
        }
        dismiss_transfer_notice(store, AI_NOTICE_FIRST);
        ok
    }
}

pub struct Grant {
    bot: String,
    saved: bool,
    version: String,
}

impl Grant {
    pub fn new(bot: &str, version: &str) -> Grant {
        Grant {
            bot: bot.into(),
            saved: false,
            version: crate::shared::api::contract::read::known_notice(version).into(),
        }
    }
}

impl ChatFlow for Grant {
    fn bot(&self) -> Option<&str> {
        Some(&self.bot)
    }

    fn stale(&mut self, _app: &mut App, _now: f64) -> Next {
        Next::Done(answer(shapes::DoneShapes { ok: false }))
    }

    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        let ok = |ok: bool| Next::Done(answer(shapes::DoneShapes { ok }));
        if got == Got::Start {
            return put_consents(true, &self.version);
        }
        if data_of(got).is_err() {
            return ok(false);
        }
        if !self.saved {
            self.saved = true;
            return allow_read_files();
        }
        app.gate.clear_consent();
        let s = app.chat().sessions.of(&self.bot);
        match s.consent.take() {
            Some(held) => {
                s.dispatch(&ChatAction::Follow {
                    turn: None,
                    after: None,
                    at: now,
                    send: true,
                });
                s.pending_local = s.inflight_local.clone();
                s.pending = Some(held);
            }
            None => s.version += 1.0,
        }
        ok(true)
    }
}
