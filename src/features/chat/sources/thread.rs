use exact_runner::{Message, Outcome, Request, Store};
use serde_json::{json, Value as Json};

use super::owned::ChatFlow;
use super::session::{error_of, stop_copy, FailedSend, Outgoing, Pick};
use crate::app::flow::{data_of, Got, Need, Next, Reply};
use crate::app::App;
use crate::features::a2ui::{answer_body, approval_path};
use crate::features::chat::api::transcript;
use crate::features::chat::api::{
    allow_read_files, bot_path, code_sessions_need, delete_transcript, envelope, post_approval, post_cancel, post_operation_input, put_consents, reply_error,
    stream_request, transcript_need, with_status,
};
use crate::features::chat::constants::{NEEDS_PERSON, WANT_PAGES};
use crate::features::chat::{
    mark_row, parse_data, rows_of, CardContext, ChatAction, ChatItem, CloseReason, Link, ServerError, UPLOAD_FAILED, UPLOAD_QUOTA, UPLOAD_REJECTED,
    UPLOAD_TOO_LARGE,
};
use crate::features::files::{upload_failure_kind, UploadFailure};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use crate::shared::infra::language::app_language;

const HTTP_ACCEPTED: u16 = 202;
const HTTP_NO_CONTENT: u16 = 204;
const HTTP_UNAUTHORIZED: u16 = 401;

fn answer(v: impl ContractValue) -> Reply {
    Reply::Answer(Ok(v.to_value()))
}

fn view_of(app: &mut App, bot: &str, now: f64, stop_error: &str) -> Reply {
    let language = app_language(app).to_string();
    answer(app.chat().sessions.of(bot).view(&language, now, stop_error))
}

pub fn close_of(outcome: &Outcome) -> CloseReason {
    match outcome {
        Outcome::Response(r) if r.status == HTTP_NO_CONTENT => CloseReason::Idle,
        Outcome::Response(r) if r.status == HTTP_UNAUTHORIZED => CloseReason::Unauthorized,
        Outcome::Response(r) => CloseReason::Rejected(reply_error(r).unwrap_or(ServerError {
            code: format!("HTTP_{}", r.status),
            message: String::new(),
            user_message: String::new(),
            details: None,
        })),
        Outcome::Failed {
            kind: exact_runner::FailureKind::Refused,
            message,
        } => CloseReason::Rejected(ServerError {
            code: "REFUSED".into(),
            message: message.clone(),
            user_message: String::new(),
            details: None,
        }),
        _ => CloseReason::Ended,
    }
}

fn action_of(message: &Message) -> Option<ChatAction> {
    if message.head.is_some() {
        return None;
    }
    parse_data(&message.data).map(ChatAction::Frame)
}

fn settle_answer(app: &mut App, bot: &str, id: &str, data: Option<&Json>) {
    let Some(status) = data.and_then(|data| data.get("status")).and_then(Json::as_str) else {
        return;
    };
    app.chat().sessions.of(bot).dispatch(&ChatAction::AnswerStatus {
        id: id.into(),
        status: status.into(),
    });
}

fn upload_code(f: &ApiFailure) -> &'static str {
    match upload_failure_kind(f) {
        UploadFailure::TooBig => UPLOAD_TOO_LARGE,
        UploadFailure::Quota | UploadFailure::StorageQuota => UPLOAD_QUOTA,
        UploadFailure::Rejected => UPLOAD_REJECTED,
        UploadFailure::Failed => UPLOAD_FAILED,
    }
}

enum Then {
    Follow { turn: Option<String>, after: Option<f64> },
    Resend { local: String },
    Send { body: Outgoing, stream: u64, send: u64, local: String },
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
    },
    Answering {
        pick: Pick,
        mine: u64,
    },
    Uploading {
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
        self.at = Step::Streaming {
            mine: s.stream,
            send_seq: s.send_seq,
            sent,
            local,
        };
        Next::Need(Need::Stream(request))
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
        self.drain(app, now)
    }

    fn drain(&mut self, app: &mut App, now: f64) -> Next {
        let s = app.chat().sessions.of(&self.bot);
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
            return match body.file.take() {
                Some(file) => {
                    self.at = Step::Uploading { body, stream, send, local };
                    Next::Need(crate::features::files::upload_need(&file))
                }
                None => self.token(false, Then::Send { body, stream, send, local }),
            };
        }
        if let Link::Resume { turn, seq, refresh, .. } = s.state.link.clone() {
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
                let query = after
                    .map(|a| vec![("after".to_string(), crate::shared::utils::number::js_text(a))])
                    .unwrap_or_default();
                let request = stream_request(app, &bot_path(&bot, "stream"), query, None, token.as_deref());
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
                let request = stream_request(app, &bot_path(&bot, "messages/stream"), vec![], Some((&body, &key)), token.as_deref());
                self.stream(app, request, true, Some(local))
            }
            Then::Send { body, stream, send, local } => {
                let retry = {
                    let s = app.chat().sessions.of(&bot);
                    if s.stream != stream || s.send_seq != send {
                        return self.finish(app, now);
                    }
                    s.retry_key.take()
                };
                let key = retry.filter(|k| !k.is_empty()).unwrap_or_else(|| app.auth.key(store));
                let s = app.chat().sessions.of(&bot);
                if !matches!(s.state.link, Link::Open { .. }) {
                    s.retry_key = Some(key);
                    s.pending = Some(body);
                    s.pending_local = local;
                    return self.drain(app, now);
                }
                let json = body.body();
                s.inflight = Some(body);
                s.inflight_local = local.clone();
                app.chat().sessions.of(&bot).inflight_key = key.clone();
                let request = stream_request(app, &bot_path(&bot, "messages/stream"), vec![], Some((&json, &key)), token.as_deref());
                self.stream(app, request, true, Some(local))
            }
        }
    }
}

impl ChatFlow for Thread {
    fn bot(&self) -> Option<&str> {
        Some(&self.bot)
    }

    fn stale(&mut self, app: &mut App, now: f64) -> Next {
        self.done(app, now)
    }

    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let bot = self.bot.clone();
        match (std::mem::replace(&mut self.at, Step::Start), got) {
            (Step::Start, _) => self.begin(app, now),
            (Step::Opening { reload }, Got::Api(result)) => {
                let read = result
                    .and_then(|r| envelope(&r))
                    .and_then(|v| transcript(&v).ok_or_else(|| crate::shared::api::errors::malformed_failure(200)));
                match read {
                    Ok(page) => {
                        let s = app.chat().sessions.of(&bot);
                        s.opened(page.turns, page.next_cursor, page.live.as_ref());
                        match page.live {
                            Some(live) => self.token(
                                false,
                                Then::Follow {
                                    turn: Some(live.turn_id),
                                    after: Some(live.last_seq),
                                },
                            ),
                            None => self.drain(app, now),
                        }
                    }
                    Err(f) if reload => {
                        app.chat().sessions.of(&bot).fail_with(error_of(&f));
                        self.finish(app, now)
                    }
                    Err(f) => Next::Done(Reply::Answer(Err(f))),
                }
            }
            (Step::Codes, Got::Api(result)) => {
                if let Ok(list) = result.and_then(|r| envelope(&r)) {
                    app.chat().sessions.of(&bot).apply_code_statuses(&list);
                }
                self.done(app, now)
            }
            (Step::Token(then), Got::Access(token)) => self.after_token(app, store, now, then, token),
            (Step::Streaming { mine, send_seq, sent, local }, got) => {
                let current = {
                    let s = app.chat().sessions.of(&bot);
                    s.stream == mine && s.send_seq == send_seq
                };
                match got {
                    Got::Message(message) => {
                        if let (true, Some(action)) = (current, action_of(&message)) {
                            app.chat().sessions.of(&bot).on_stream_action(action, local.as_deref());
                        }
                        self.at = Step::Streaming { mine, send_seq, sent, local };
                        Next::Emit(view_of(app, &bot, now, ""))
                    }
                    Got::Ended(outcome) => {
                        if current {
                            let s = app.chat().sessions.of(&bot);
                            s.on_action(ChatAction::Closed(close_of(&outcome)));
                            if sent && matches!(s.state.link, Link::Closed) && s.consent.is_none() {
                                if let Some(body) = s.inflight.clone() {
                                    let retryable = !matches!(s.state.items.last(), Some(ChatItem::Error { error, .. }) if error.code == NEEDS_PERSON);
                                    s.failed_send = Some(FailedSend {
                                        id: format!("local-{}", s.sent),
                                        body,
                                        key: s.inflight_key.clone(),
                                        retryable,
                                    });
                                }
                            }
                            return self.finish(app, now);
                        }
                        self.done(app, now)
                    }
                    _ => self.done(app, now),
                }
            }
            (Step::Answering { pick, mine }, Got::Api(result)) => {
                if app.chat().sessions.of(&bot).stream != mine {
                    return self.finish(app, now);
                }
                match result.and_then(|r| with_status(&r)) {
                    Ok((HTTP_ACCEPTED, data)) => {
                        settle_answer(app, &bot, &pick.surface_id, data.as_ref());
                        app.chat().sessions.of(&bot).dispatch(&ChatAction::EvidenceAnswered {
                            id: pick.surface_id.clone(),
                            option: pick.option_id.clone(),
                        });
                        let seen = app.chat().sessions.of(&bot).seen;
                        self.token(
                            false,
                            Then::Follow {
                                turn: None,
                                after: (seen > 0.0).then_some(seen),
                            },
                        )
                    }
                    Ok((_, data)) => {
                        settle_answer(app, &bot, &pick.surface_id, data.as_ref());
                        app.chat().sessions.of(&bot).dispatch(&ChatAction::EvidenceAnswered {
                            id: pick.surface_id.clone(),
                            option: pick.option_id.clone(),
                        });
                        app.chat().sessions.of(&bot).dispatch(&ChatAction::AnswerDone);
                        self.finish(app, now)
                    }
                    Err(f) => {
                        app.chat().sessions.of(&bot).dispatch(&ChatAction::Reopen {
                            surface_id: pick.surface_id,
                            error: error_of(&f),
                        });
                        self.finish(app, now)
                    }
                }
            }
            (Step::Uploading { mut body, stream, send, local }, got) => match data_of(got) {
                Ok(made) => {
                    let id = made.as_ref().and_then(|m| m.get("id")).and_then(Json::as_str).unwrap_or_default().to_string();
                    body.attachments.push(("file".into(), id));
                    self.token(false, Then::Send { body, stream, send, local })
                }
                Err(f) => {
                    let error = ServerError {
                        code: upload_code(&f).into(),
                        message: f.message.clone(),
                        user_message: f.message.clone(),
                        details: f.details.as_ref().map(|d| Json::Object(d.clone())),
                    };
                    app.chat().sessions.of(&bot).fail_with(error);
                    self.done(app, now)
                }
            },
            (_, _) => self.done(app, now),
        }
    }
}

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
                        .and_then(|e| e.get("userMessage").or_else(|| e.get("message")))
                        .and_then(Json::as_str)
                        .unwrap_or_default();
                    s.dispatch(&ChatAction::HandoverFailed {
                        operation_id: self.operation_id.clone(),
                        message: message.into(),
                        expired: code == "HANDOVER_EXPIRED",
                    });
                }
            }
            Ok(None) => s.dispatch(&ChatAction::HandoverFailed {
                operation_id: self.operation_id.clone(),
                message: String::new(),
                expired: false,
            }),
            Err(f) => s.dispatch(&ChatAction::HandoverFailed {
                operation_id: self.operation_id.clone(),
                message: f.user_message.clone().unwrap_or(f.message),
                expired: f.code == "HANDOVER_EXPIRED",
            }),
        }
        self.done(app, now)
    }
}

pub struct Stop {
    bot: String,
}

impl Stop {
    pub fn new(bot: &str) -> Stop {
        Stop { bot: bot.into() }
    }
}

impl ChatFlow for Stop {
    fn bot(&self) -> Option<&str> {
        Some(&self.bot)
    }

    fn stale(&mut self, app: &mut App, now: f64) -> Next {
        Next::Done(view_of(app, &self.bot, now, ""))
    }

    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        if got == Got::Start {
            return post_cancel(&self.bot);
        }
        let language = app_language(app).to_string();
        let s = app.chat().sessions.of(&self.bot);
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

pub struct Grant {
    bot: String,
    reference: bool,
    saved: bool,
}

impl Grant {
    pub fn new(bot: &str, reference: bool) -> Grant {
        Grant {
            bot: bot.into(),
            reference,
            saved: false,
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
            return put_consents(true, self.reference);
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

pub enum Paged {
    Older,
    Marked { query: String, ordinal: f64 },
}

pub struct PageBack {
    bot: String,
    pages: usize,
    want: String,
    asked: Option<String>,
    paged: Paged,
}

impl PageBack {
    pub fn new(bot: &str, pages: f64, want: &str, paged: Paged) -> PageBack {
        PageBack {
            bot: bot.into(),
            pages: pages.max(0.0) as usize,
            want: want.into(),
            asked: None,
            paged,
        }
    }

    fn found(&self, app: &mut App) -> bool {
        let language = app_language(app).to_string();
        let s = app.chat().sessions.of(&self.bot);
        let mut rows = s.older_rows();
        rows.extend(rows_of(&language, &s.state.items, &CardContext::default()));
        !s.focus_of(&rows, &self.want).is_empty()
    }

    fn next(&mut self, app: &mut App, now: f64) -> Next {
        let wants_more = {
            let s = app.chat().sessions.of(&self.bot);
            let (pages, older) = (self.pages, s.older_pages);
            s.cursor
                .clone()
                .filter(|_| older < pages || (!self.want.is_empty() && older < pages + WANT_PAGES))
        };
        let need_found = {
            let s = app.chat().sessions.of(&self.bot);
            s.older_pages >= self.pages
        };
        match wants_more {
            Some(cursor) if !(need_found && self.found(app)) => {
                let need = transcript_need(&self.bot, Some(&cursor));
                self.asked = Some(cursor);
                Next::Need(need)
            }
            _ => Next::Done(self.answer(app, now)),
        }
    }

    fn answer(&self, app: &mut App, now: f64) -> Reply {
        let language = app_language(app).to_string();
        let s = app.chat().sessions.of(&self.bot);
        let older = s.older_rows();
        match &self.paged {
            Paged::Older => {
                let mut all = older.clone();
                all.extend(rows_of(&language, &s.state.items, &CardContext::default()));
                let focus = s.focus_of(&all, &self.want);
                answer(shapes::OlderView {
                    rows: super::view::rows(older),
                    has_more: s.cursor.is_some(),
                    focus_id: focus,
                })
            }
            Paged::Marked { query, ordinal } => {
                let newest = s.live_rows(s.thread(&language, now).rows);
                let mut all = older;
                all.extend(newest);
                let focus = s.focus_of(&all, &self.want);
                let mut rows: Vec<_> = all
                    .iter()
                    .map(|r| mark_row(r, query, if r.id == focus { *ordinal as i64 } else { -1 }))
                    .collect();
                rows.extend(s.queued_rows());
                let view = super::view::rows(rows);
                answer(shapes::MarkedView { rows: view })
            }
        }
    }
}

impl ChatFlow for PageBack {
    fn bot(&self) -> Option<&str> {
        Some(&self.bot)
    }

    fn stale(&mut self, app: &mut App, now: f64) -> Next {
        Next::Done(self.answer(app, now))
    }

    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        if let (Some(asked), Got::Api(result)) = (self.asked.take(), got) {
            let page = match result
                .and_then(|r| envelope(&r))
                .and_then(|v| transcript(&v).ok_or_else(|| crate::shared::api::errors::malformed_failure(200)))
            {
                Ok(page) => page,
                Err(f) => return Next::Done(Reply::Answer(Err(f))),
            };
            let s = app.chat().sessions.of(&self.bot);
            if s.cursor.as_deref() == Some(asked.as_str()) {
                s.older.extend(page.turns);
                s.cursor = page.next_cursor;
                s.older_pages += 1;
            }
        }
        self.next(app, now)
    }
}
