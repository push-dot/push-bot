use exact_runner::{FailureKind, Message, Outcome, Request, Store};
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
use crate::features::chat::constants::{NEEDS_PERSON, STREAM_SILENT_MS, UNREADABLE_SOURCE, UPLOAD_NO_BODY, UPLOAD_PAGE_LIMIT, UPLOAD_TOO_LONG, WANT_PAGES};
use crate::features::chat::{
    mark_row, parse_data, rows_of, CardContext, ChatAction, ChatItem, CloseReason, Link, Run, ServerError, UPLOAD_FAILED, UPLOAD_QUOTA, UPLOAD_REJECTED,
    UPLOAD_TOO_LARGE,
};
use crate::features::files::{device_upload_need, upload_failure_kind, Picked, Read, ScanReader, ScannedUpload, UploadFailure};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::{failure_text, ApiFailure, ErrorKind};
use crate::shared::infra::language::app_language;
use crate::shared::utils::catalog::catalog_text;

const HTTP_ACCEPTED: u16 = 202;
const HTTP_NO_CONTENT: u16 = 204;
const HTTP_UNAUTHORIZED: u16 = 401;
const HTTP_NOT_FOUND: u16 = 404;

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

fn failure_kind(kind: exact_runner::FailureKind) -> &'static str {
    match kind {
        exact_runner::FailureKind::Network => "network",
        exact_runner::FailureKind::Refused => "refused",
        exact_runner::FailureKind::Unsupported => "unsupported",
        exact_runner::FailureKind::Aborted => "aborted",
        exact_runner::FailureKind::Timeout => "timeout",
        exact_runner::FailureKind::NotFound => "not_found",
    }
}

fn outcome_diag(outcome: &Outcome) -> (Option<u16>, Option<String>) {
    match outcome {
        Outcome::Response(response) => (Some(response.status), None),
        Outcome::Failed { kind, .. } => (None, Some(failure_kind(*kind).into())),
        _ => (None, None),
    }
}

fn idempotency_conflict(outcome: &Outcome) -> bool {
    matches!(
        outcome,
        Outcome::Response(response)
            if response.status == 409
                && reply_error(response).is_some_and(|error| error.code == "IDEMPOTENCY_CONFLICT")
    )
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
        UploadFailure::Unreadable => UNREADABLE_SOURCE,
        UploadFailure::NoBody => UPLOAD_NO_BODY,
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
    Rereading {
        body: Outgoing,
        stream: u64,
        send: u64,
        local: String,
        reading: String,
        reader: ScanReader,
    },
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
        let s = app.chat().sessions.of(&self.bot);
        if s.pending.is_none() && s.sending.is_some() && s.send_interrupted && s.consent.is_none() {
            let body = s.sending.clone().unwrap();
            s.pending = Some(body);
            s.pending_local = s.sending_id.clone();
            s.retry_key = Some(s.sending_key.clone());
            s.send_interrupted = false;
            s.sending_started = false;
            s.sending_accept_at = now + crate::features::chat::constants::SEND_ACCEPT_MS;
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
                s.sending_started = true;
                s.sending_key = key.clone();
                s.state.liveness.last_byte_at = now;
                s.state.liveness.last_event_at = now;
                let request = stream_request(app, &bot_path(&bot, "messages/stream"), vec![], Some((&body, &key)), token.as_deref());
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
                let request = stream_request(app, &bot_path(&bot, "messages/stream"), vec![], Some((&json, &key)), token.as_deref());
                self.stream(app, request, true, Some(local))
            }
        }
    }
}

impl ChatFlow for Thread {
    fn again(&mut self, app: &mut App, now: f64) -> Option<Next> {
        Some(Next::Done(view_of(app, &self.bot, now, "")))
    }

    fn bot(&self) -> Option<&str> {
        Some(&self.bot)
    }

    fn stale(&mut self, app: &mut App, now: f64) -> Next {
        self.done(app, now)
    }

    fn cancel(&mut self, app: &mut App) {
        self.cancel_send(app);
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
                        super::kept::restore(app, &bot);
                        let s = app.chat().sessions.of(&bot);
                        s.opened(page.turns, page.next_cursor, page.live.as_ref(), now);
                        let live = page.live;
                        if live.is_none() {
                            let s = app.chat().sessions.of(&bot);
                            s.state.liveness.stream_gone_turn = None;
                            s.state.liveness.reconnect_since = None;
                        }
                        flush_sends(app, &bot);
                        match live {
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
                        let s = app.chat().sessions.of(&bot);
                        if matches!(s.state.link, Link::Resume { reload: true, .. }) {
                            s.on_action(
                                ChatAction::Closed {
                                    reason: CloseReason::Ended,
                                    at: now,
                                },
                                now,
                            );
                            return self.finish(app, now);
                        }
                        s.fail_with(error_of(&f));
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
            (
                Step::Streaming {
                    mine,
                    send_seq,
                    sent,
                    local,
                    body,
                    key,
                    resent,
                },
                got,
            ) => {
                let current = {
                    let s = app.chat().sessions.of(&bot);
                    s.stream == mine && s.send_seq == send_seq
                };
                match got {
                    Got::Message(message) => {
                        let reread = {
                            let s = app.chat().sessions.of(&bot);
                            s.note_bytes(now);
                            if let (true, Some(action)) = (current, action_of(&message)) {
                                s.on_stream_action(action, local.as_deref(), now);
                            }
                            s.state.liveness.reread_ms > 0.0
                        };
                        flush_sends(app, &bot);
                        self.at = Step::Streaming {
                            mine,
                            send_seq,
                            sent,
                            local,
                            body,
                            key,
                            resent,
                        };
                        if reread || !current {
                            return Next::Halt(view_of(app, &bot, now, ""));
                        }
                        Next::Emit(view_of(app, &bot, now, ""))
                    }
                    Got::Silent => {
                        if current {
                            let s = app.chat().sessions.of(&bot);
                            if matches!(s.state.link, Link::Open { .. }) {
                                s.on_action(
                                    ChatAction::Closed {
                                        reason: CloseReason::Ended,
                                        at: now,
                                    },
                                    now,
                                );
                            }
                        }
                        Next::Halt(view_of(app, &bot, now, ""))
                    }
                    Got::Ended(outcome) => {
                        let (status, error_kind) = outcome_diag(&outcome);
                        let fresh_key = idempotency_conflict(&outcome);
                        if current {
                            let s = app.chat().sessions.of(&bot);
                            if sent && resent && local.as_ref().is_some_and(|id| !s.accepted.contains(id)) {
                                if let Some(status) = status.filter(|status| *status == 200 || *status == 204) {
                                    let local = local.clone().unwrap_or_default();
                                    let body = body.clone().or_else(|| s.sending.clone()).unwrap_or_default();
                                    self.at = Step::CheckingSend { local, body, status };
                                    return Next::Need(transcript_need(&self.bot, None));
                                }
                            }
                            if sent && status == Some(429) && local.as_ref().is_some_and(|id| !s.accepted.contains(id)) {
                                s.on_action(
                                    ChatAction::Closed {
                                        reason: close_of(&outcome),
                                        at: now,
                                    },
                                    now,
                                );
                                let local = local.clone().unwrap_or_default();
                                let body = body.clone().or_else(|| s.sending.clone()).unwrap_or_default();
                                self.at = Step::CheckingSend { local, body, status: 429 };
                                return Next::Need(transcript_need(&self.bot, None));
                            }
                            let gone = !sent
                                && (matches!(&outcome, Outcome::Response(r) if r.status == HTTP_NOT_FOUND)
                                    || matches!(
                                        &outcome,
                                        Outcome::Failed {
                                            kind: FailureKind::NotFound,
                                            ..
                                        }
                                    ));
                            let reason = if gone { CloseReason::Idle } else { close_of(&outcome) };
                            s.on_action(ChatAction::Closed { reason, at: now }, now);
                            if sent && s.consent.is_none() {
                                if let Some(local) = &local {
                                    let retryable = !matches!(s.state.items.last(), Some(ChatItem::Error { error, .. }) if error.code == NEEDS_PERSON);
                                    if !s.accepted.contains(local) && s.sending.is_some() && s.sending_id == *local && matches!(s.state.link, Link::Closed) {
                                        s.fail_sending(now, status, error_kind, false);
                                        if let Some(failed) = s.failed_sends.iter_mut().find(|failed| failed.id == *local) {
                                            failed.retryable = retryable;
                                            failed.fresh_key = fresh_key && !failed.body.restored;
                                        }
                                    }
                                }
                            }
                            let read_unread = match &s.state.link {
                                Link::Closed => {
                                    let read = s.unread_file_turn;
                                    s.unread_file_turn = false;
                                    read
                                }
                                Link::Reload => {
                                    s.unread_file_turn = false;
                                    false
                                }
                                _ => false,
                            };
                            flush_sends(app, &bot);
                            if read_unread {
                                self.at = Step::AfterFile;
                                return Next::Need(transcript_need(&self.bot, None));
                            }
                            return self.finish(app, now);
                        }
                        if sent {
                            if let (Some(local), Some(body)) = (local, body) {
                                app.chat()
                                    .sessions
                                    .of(&bot)
                                    .fail_unaccepted(local, body, key, now, status, error_kind, fresh_key);
                            }
                        }
                        flush_sends(app, &bot);
                        self.done(app, now)
                    }
                    _ => self.done(app, now),
                }
            }
            (Step::CheckingSend { local, body, status }, Got::Api(result)) => {
                let read = result
                    .and_then(|r| envelope(&r))
                    .and_then(|v| transcript(&v).ok_or_else(|| crate::shared::api::errors::malformed_failure(200)));
                let s = app.chat().sessions.of(&bot);
                match read {
                    Ok(page) => {
                        let mut used = s.claimed_turns.clone();
                        if super::session::claim_turn(&page.turns, &body, &mut used).is_some() {
                            s.claimed_turns = used;
                            s.accept_sending(&local, now, Some(status));
                            s.opened(page.turns, page.next_cursor, page.live.as_ref(), now);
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
                        } else {
                            s.fail_sending(now, Some(status), Some("not_accepted".into()), false);
                            self.finish(app, now)
                        }
                    }
                    Err(_) => {
                        s.fail_sending(now, Some(status), Some("transcript".into()), false);
                        self.finish(app, now)
                    }
                }
            }
            (Step::AfterFile, Got::Api(result)) => {
                if let Ok(page) = result
                    .and_then(|r| envelope(&r))
                    .and_then(|v| transcript(&v).ok_or_else(|| crate::shared::api::errors::malformed_failure(200)))
                {
                    app.chat().sessions.of(&bot).apply_unread(&page.turns);
                }
                flush_sends(app, &bot);
                self.finish(app, now)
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
            (
                Step::CheckingScan {
                    body,
                    stream,
                    send,
                    local,
                    file,
                    scan,
                },
                got,
            ) => {
                if send_over(app, &bot, stream, send) {
                    return self.done(app, now);
                }
                if !scan_is_gone(&got) {
                    return self.upload_scan(body, stream, send, local, scan);
                }
                let reading = app.library().files.next_id(now);
                app.chat().sessions.of(&bot).rereading = Some(reading.clone());
                let reader = ScanReader::new(file, reading.clone());
                self.reread(app, store, now, Got::Start, body, stream, send, local, reading, reader)
            }
            (
                Step::Rereading {
                    body,
                    stream,
                    send,
                    local,
                    reading,
                    reader,
                },
                got,
            ) => self.reread(app, store, now, got, body, stream, send, local, reading, reader),
            (
                Step::Uploading {
                    mut body,
                    stream,
                    send,
                    local,
                    scan,
                },
                got,
            ) => match data_of(got) {
                Ok(made) if send_over(app, &bot, stream, send) => {
                    let id = made.as_ref().and_then(|m| m.get("id")).and_then(Json::as_str).unwrap_or_default().to_string();
                    let s = app.chat().sessions.of(&bot);
                    let Some(failed) = s.failed_sends.iter_mut().find(|failed| failed.id == local) else {
                        return self.done(app, now);
                    };
                    failed.body.attachments.push(("file".into(), id));
                    let file = failed.body.file.take();
                    failed.body.scan = None;
                    s.orphan_file(file.as_ref());
                    match scan {
                        Some(scan) => {
                            self.at = Step::Discarding;
                            Next::Need(Need::Native(Request::native(
                                json!({ "op": "deleteTemp", "path": scan.body_path }).to_string().into_bytes(),
                            )))
                        }
                        None => self.done(app, now),
                    }
                }
                Err(_) if send_over(app, &bot, stream, send) => self.done(app, now),
                Ok(made) => {
                    if made.as_ref().and_then(|m| m.get("originalRemovedReason")).and_then(Json::as_str) == Some("RESIDENT_NUMBER") {
                        let text = catalog_text(app_language(app), "files.scan.masked", &[]);
                        app.chat().sessions.note(&bot, text);
                    }
                    let id = made.as_ref().and_then(|m| m.get("id")).and_then(Json::as_str).unwrap_or_default().to_string();
                    body.attachments.push(("file".into(), id));
                    let s = app.chat().sessions.of(&bot);
                    if s.sending_id == local {
                        let mut file = None;
                        if let Some(sending) = s.sending.as_mut() {
                            sending.attachments = body.attachments.clone();
                            file = sending.file.take();
                            sending.scan = None;
                        }
                        s.orphan_file(file.as_ref());
                        s.sending_accept_at = now + crate::features::chat::constants::SEND_ACCEPT_MS;
                    }
                    if let Some(scan) = scan {
                        self.at = Step::UploadingCleanup { body, stream, send, local };
                        return Next::Need(Need::Native(Request::native(
                            json!({ "op": "deleteTemp", "path": scan.body_path }).to_string().into_bytes(),
                        )));
                    }
                    self.token(false, Then::Send { body, stream, send, local })
                }
                Err(f) => {
                    let error = ServerError {
                        code: upload_code(&f).into(),
                        message: f.message.clone(),
                        user_message: f.user_message.clone().unwrap_or_default(),
                        details: f.details.as_ref().map(|d| Json::Object(d.clone())),
                    };
                    let refused = matches!(f.status, 400 | 413 | 415 | 422);
                    fail_upload(app, &bot, now, error, false, refused);
                    self.done(app, now)
                }
            },
            (Step::UploadingCleanup { body, stream, send, local }, _) => self.token(false, Then::Send { body, stream, send, local }),
            (_, _) => self.done(app, now),
        }
    }
}

impl Thread {
    fn upload_scan(&mut self, body: Outgoing, stream: u64, send: u64, local: String, scan: ScannedUpload) -> Next {
        let need = crate::features::files::keyed(device_upload_need(&scan.content_type, &scan.body_path), &body.upload_key);
        self.at = Step::Uploading {
            body,
            stream,
            send,
            local,
            scan: Some(scan),
        };
        Next::Need(need)
    }

    #[allow(clippy::too_many_arguments)]
    fn reread(
        &mut self,
        app: &mut App,
        store: &Store,
        now: f64,
        got: Got,
        body: Outgoing,
        stream: u64,
        send: u64,
        local: String,
        reading: String,
        mut reader: ScanReader,
    ) -> Next {
        let read = reader.step(now, got);
        let s = app.chat().sessions.of(&self.bot);
        if s.rereading.as_deref() != Some(reading.as_str()) {
            if let Read::Body(scan) = read {
                self.at = Step::Discarding;
                return Next::Need(Need::Native(Request::native(
                    json!({ "op": "deleteTemp", "path": scan.body_path }).to_string().into_bytes(),
                )));
            }
            return self.done(app, now);
        }
        if !matches!(read, Read::Need(_)) {
            s.rereading = None;
        }
        let (code, details) = match read {
            Read::Need(need) => {
                self.at = Step::Rereading {
                    body,
                    stream,
                    send,
                    local,
                    reading,
                    reader,
                };
                return Next::Need(need);
            }
            Read::Body(scan) => {
                let s = app.chat().sessions.of(&self.bot);
                if s.sending_id == local {
                    if let Some(sending) = s.sending.as_mut() {
                        s.orphans.extend(sending.scan.replace(scan.clone()).map(|old| old.body_path));
                    }
                }
                if let Some(failed) = s.failed_sends.iter_mut().find(|failed| failed.id == local) {
                    s.orphans.extend(failed.body.scan.replace(scan.clone()).map(|old| old.body_path));
                }
                let key = app.auth.key(store);
                let mut body = body;
                body.upload_key = key.clone();
                let s = app.chat().sessions.of(&self.bot);
                if let Some(sending) = s.sending.as_mut().filter(|_| s.sending_id == local) {
                    sending.upload_key = key.clone();
                }
                if let Some(failed) = s.failed_sends.iter_mut().find(|failed| failed.id == local) {
                    failed.body.upload_key = key;
                }
                return self.upload_scan(body, stream, send, local, scan);
            }
            Read::PageLimit(count) => (UPLOAD_PAGE_LIMIT, Some(json!({ "count": count }))),
            Read::TooLong => (UPLOAD_TOO_LONG, None),
            Read::Unreadable => (UNREADABLE_SOURCE, None),
            Read::Raw | Read::WriteFailed | Read::Cancelled => (UPLOAD_NO_BODY, None),
        };
        let error = ServerError {
            code: code.into(),
            message: String::new(),
            user_message: String::new(),
            details,
        };
        fail_upload(app, &self.bot, now, error, code == UNREADABLE_SOURCE, false);
        self.done(app, now)
    }

    fn cancel_send(&mut self, app: &mut App) {
        if let Step::Token(Then::Send { stream, send, .. })
        | Step::CheckingScan { stream, send, .. }
        | Step::Rereading { stream, send, .. }
        | Step::Uploading { stream, send, .. } = &self.at
        {
            if send_over(app, &self.bot, *stream, *send) {
                return;
            }
        }
        let active = matches!(
            self.at,
            Step::Token(Then::Send { .. })
                | Step::Streaming { sent: true, .. }
                | Step::CheckingSend { .. }
                | Step::CheckingScan { .. }
                | Step::Rereading { .. }
                | Step::Uploading { .. }
        );
        if active {
            let s = app.chat().sessions.of(&self.bot);
            if s.sending.is_some() {
                s.send_interrupted = true;
            }
        }
    }
}

fn send_over(app: &mut App, bot: &str, stream: u64, send: u64) -> bool {
    let s = app.chat().sessions.of(bot);
    s.stream != stream || s.send_seq != send
}

fn scan_is_gone(got: &Got) -> bool {
    match got {
        Got::Storage(Ok(stat)) => stat.get("size").and_then(Json::as_f64) == Some(0.0),
        Got::Storage(Err(message)) => !message.starts_with("denied"),
        _ => false,
    }
}

fn fail_upload(app: &mut App, bot: &str, now: f64, error: ServerError, unreadable: bool, refused: bool) {
    let s = app.chat().sessions.of(bot);
    if unreadable {
        if let Some(sending) = s.sending.as_mut() {
            sending.chips = None;
        }
        let local = s.sending_id.clone();
        for item in s.state.items.iter_mut() {
            if let ChatItem::User { id, chips, .. } = item {
                if *id == local {
                    *chips = None;
                }
            }
        }
    }
    s.fail_with(error);
    let local = s.sending_id.clone();
    s.fail_sending(now, None, Some("upload".into()), false);
    if refused {
        app.chat().sessions.give_back(bot, &local);
    }
    flush_sends(app, bot);
}

fn move_failed_to_end(s: &mut super::session::Session, id: &str) {
    if let Some(at) = s.state.items.iter().position(|item| item.id() == id) {
        let item = s.state.items.remove(at);
        s.state.items.push(item);
    }
}

fn start_resend(s: &mut super::session::Session, failed: FailedSend, now: f64) {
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
        s.send_diag = Some(super::session::SendDiag {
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
    s.send_diag = Some(super::session::SendDiag {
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
                if super::session::claim_turn(&page.turns, &failed.body, &mut used).is_some() {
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
                app.chat().kept.forget(&self.bot);
                Next::Done(answer(app.chat().sessions.cleared(&self.bot).view(&language, now, "")))
            }
            Err(f) => Next::Done(Reply::Answer(Err(f))),
        }
    }
}

pub struct Grant {
    bot: String,
    saved: bool,
}

impl Grant {
    pub fn new(bot: &str) -> Grant {
        Grant { bot: bot.into(), saved: false }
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
            return put_consents(true);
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
                    rows: super::view::rows(&language, older),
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
                let view = super::view::rows(&language, rows);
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
