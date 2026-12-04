use exact_runner::{Message, Outcome, Request, Store};
use serde_json::{json, Value as Json};

use super::constants::{A2UI_VERSION, A2UI_VERSION_HEADER, EVENT_STREAM, TRANSCRIPT_PAGE_SIZE, WANT_PAGES};
use super::session::{error_of, stop_copy, Outgoing, Pick};
use super::wire::transcript;
use crate::app::App;
use crate::domain::a2ui::{answer_body, approval_path};
use crate::domain::chat::{
    mark_row, parse_data, rows_of, CardContext, ChatAction, CloseReason, Link, ServerError, UPLOAD_FAILED, UPLOAD_QUOTA, UPLOAD_REJECTED, UPLOAD_TOO_LARGE,
};
use crate::domain::errors::{ApiFailure, ErrorKind};
use crate::domain::files::{upload_failure_kind, UploadFailure};
use crate::domain::text::encode_uri_component;
use crate::infra::constants::{ACCEPT_HEADER, AUTHORIZATION_HEADER, CLIENT_APP, CLIENT_APP_HEADER, CONTENT_TYPE_HEADER, IDEMPOTENCY_KEY_HEADER, JSON_TYPE};
use crate::infra::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::infra::http::{envelope, url_of, with_status, Method, Options};
use crate::shapes::{self, ContractValue};

const HTTP_ACCEPTED: u16 = 202;
const HTTP_NO_CONTENT: u16 = 204;
const HTTP_UNAUTHORIZED: u16 = 401;

pub fn bot_path(bot: &str, rest: &str) -> String {
    format!("bots/{}/{rest}", encode_uri_component(bot))
}

fn answer(v: impl ContractValue) -> Reply {
    Reply::Answer(Ok(v.to_value()))
}

fn view_of(app: &mut App, bot: &str, now: f64, stop_error: &str) -> Reply {
    answer(app.chat().sessions.of(bot).view(now, stop_error))
}

pub fn transcript_need(bot: &str, cursor: Option<&str>) -> Need {
    let mut query = vec![("limit".to_string(), TRANSCRIPT_PAGE_SIZE.to_string())];
    if let Some(cursor) = cursor {
        query.push(("cursor".into(), cursor.into()));
    }
    Need::Api(
        Method::Get,
        bot_path(bot, "transcript"),
        Options {
            query,
            headers: vec![(A2UI_VERSION_HEADER.into(), A2UI_VERSION.into())],
            ..Options::default()
        },
    )
}

fn stream_request(app: &App, path: &str, query: Vec<(String, String)>, send: Option<(&Json, &str)>, token: Option<&str>) -> Request {
    let mut request = Request::get(&url_of(&app.auth.base, path, &query));
    let mut headers = vec![
        (ACCEPT_HEADER.to_string(), EVENT_STREAM.to_string()),
        (CLIENT_APP_HEADER.to_string(), CLIENT_APP.to_string()),
        (A2UI_VERSION_HEADER.to_string(), A2UI_VERSION.to_string()),
    ];
    if let Some((body, key)) = send {
        request.method = "POST".into();
        request.body = body.to_string().into_bytes();
        headers.push((CONTENT_TYPE_HEADER.into(), JSON_TYPE.into()));
        if !key.is_empty() {
            headers.push((IDEMPOTENCY_KEY_HEADER.into(), key.into()));
        }
    }
    if let Some(token) = token.filter(|t| !t.is_empty()) {
        headers.push((AUTHORIZATION_HEADER.into(), format!("Bearer {token}")));
    }
    request.headers = headers;
    request
}

fn reply_error(response: &exact_runner::Response) -> Option<ServerError> {
    let body: Json = serde_json::from_slice(&response.body).ok()?;
    let error = body.get("error")?;
    let code = error.get("code")?.as_str()?.to_string();
    let mut details = error.get("details").filter(|d| d.is_object()).cloned().unwrap_or_else(|| json!({}));
    let retry = response
        .headers
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case("retry-after"))
        .and_then(|(_, v)| v.trim().parse::<f64>().ok())
        .unwrap_or(f64::NAN);
    if details.get("retryAfterSec").is_none() && retry > 0.0 {
        details["retryAfterSec"] = json!(retry);
    }
    Some(ServerError {
        code,
        message: error.get("message").and_then(Json::as_str).unwrap_or_default().into(),
        details: Some(details),
    })
}

pub fn close_of(outcome: &Outcome) -> CloseReason {
    match outcome {
        Outcome::Response(r) if r.status == HTTP_NO_CONTENT => CloseReason::Idle,
        Outcome::Response(r) if r.status == HTTP_UNAUTHORIZED => CloseReason::Unauthorized,
        Outcome::Response(r) => CloseReason::Rejected(reply_error(r).unwrap_or(ServerError {
            code: format!("HTTP_{}", r.status),
            message: String::new(),
            details: None,
        })),
        Outcome::Failed {
            kind: exact_runner::FailureKind::Refused,
            message,
        } => CloseReason::Rejected(ServerError {
            code: "REFUSED".into(),
            message: message.clone(),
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

fn upload_code(f: &ApiFailure) -> &'static str {
    let reason = f.details.as_ref().and_then(|d| d.get("reason")).and_then(Json::as_str);
    match upload_failure_kind(f.status, reason) {
        UploadFailure::TooBig => UPLOAD_TOO_LARGE,
        UploadFailure::Quota => UPLOAD_QUOTA,
        UploadFailure::Rejected => UPLOAD_REJECTED,
        UploadFailure::Failed => UPLOAD_FAILED,
    }
}

enum From {
    Resume,
    Open { reload: bool },
    Answer { surface_id: String },
}

enum Then {
    Follow { turn: Option<String>, after: Option<f64>, from: From },
    Resend,
    Send { body: Outgoing, mine: u64, epoch: u64 },
}

enum Step {
    Start,
    Opening { reload: bool },
    Token(Then),
    Streaming { mine: u64, epoch: u64 },
    Answering { pick: Pick, mine: u64, epoch: u64 },
    Uploading { body: Outgoing, mine: u64, epoch: u64 },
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

    fn stream(&mut self, app: &mut App, request: Request) -> Next {
        let s = app.chat().sessions.of(&self.bot);
        s.stream += 1;
        self.at = Step::Streaming {
            mine: s.stream,
            epoch: s.epoch,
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
        if let Some(pick) = s.answer.take() {
            let (mine, epoch) = (s.stream, s.epoch);
            let body = answer_body(&pick.option_id, &pick.option_ids);
            let mut json = json!({ "optionId": body.option_id });
            if let Some(ids) = body.option_ids {
                json["optionIds"] = json!(ids);
            }
            let path = approval_path(&self.bot, &pick.surface_id);
            self.at = Step::Answering { pick, mine, epoch };
            return Next::Need(Need::Api(
                Method::Post,
                path,
                Options {
                    body: Some(json),
                    ..Options::default()
                },
            ));
        }
        if matches!(s.state.link, Link::Resend) && s.inflight.is_some() {
            return self.token(true, Then::Resend);
        }
        if let Some(mut body) = s.pending.take() {
            let (mine, epoch) = (s.stream, s.epoch);
            body.chips = None;
            return match body.file.take() {
                Some(file) => {
                    self.at = Step::Uploading { body, mine, epoch };
                    Next::Need(crate::files::upload_need(&file))
                }
                None => self.token(false, Then::Send { body, mine, epoch }),
            };
        }
        if let Link::Resume { turn, seq, refresh, .. } = s.state.link.clone() {
            return self.token(
                refresh,
                Then::Follow {
                    turn,
                    after: Some(seq),
                    from: From::Resume,
                },
            );
        }
        self.done(app, now)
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
                    .map(|a| vec![("after".to_string(), crate::domain::number::js_text(a))])
                    .unwrap_or_default();
                let request = stream_request(app, &bot_path(&bot, "stream"), query, None, token.as_deref());
                self.stream(app, request)
            }
            Then::Resend => {
                let s = app.chat().sessions.of(&bot);
                if !matches!(s.state.link, Link::Resend) {
                    return self.done(app, now);
                }
                s.dispatch(&ChatAction::Resent);
                let body = s.inflight.as_ref().map(Outgoing::body).unwrap_or_default();
                let key = s.inflight_key.clone();
                let request = stream_request(app, &bot_path(&bot, "messages/stream"), vec![], Some((&body, &key)), token.as_deref());
                self.stream(app, request)
            }
            Then::Send { body, mine, epoch } => {
                let sessions = &mut app.chat().sessions;
                let same = sessions.is(&bot, epoch);
                let s = sessions.of(&bot);
                if !same || s.stream != mine || !matches!(s.state.link, Link::Open { .. }) {
                    return self.done(app, now);
                }
                let json = body.body();
                s.inflight = Some(body);
                let key = app.auth.key(store);
                app.chat().sessions.of(&bot).inflight_key = key.clone();
                let request = stream_request(app, &bot_path(&bot, "messages/stream"), vec![], Some((&json, &key)), token.as_deref());
                self.stream(app, request)
            }
        }
    }
}

impl Flow for Thread {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let bot = self.bot.clone();
        match (std::mem::replace(&mut self.at, Step::Start), got) {
            (Step::Start, _) => self.begin(app, now),
            (Step::Opening { reload }, Got::Api(result)) => {
                let read = result
                    .and_then(|r| envelope(&r))
                    .and_then(|v| transcript(&v).ok_or_else(|| crate::domain::errors::malformed_failure(200)));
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
                                    from: From::Open { reload },
                                },
                            ),
                            None => self.done(app, now),
                        }
                    }
                    Err(f) if reload => {
                        app.chat().sessions.of(&bot).fail_with(error_of(&f));
                        self.done(app, now)
                    }
                    Err(f) => Next::Done(Reply::Answer(Err(f))),
                }
            }
            (Step::Token(then), Got::Access(Ok(token))) => self.after_token(app, store, now, then, token),
            (Step::Token(then), Got::Access(Err(message))) => {
                let lost = ServerError {
                    code: crate::domain::chat::STREAM_LOST.into(),
                    message,
                    details: None,
                };
                let s = app.chat().sessions.of(&bot);
                match then {
                    Then::Follow { from: From::Resume, .. } => s.on_action(ChatAction::Closed(CloseReason::Ended)),
                    Then::Follow {
                        from: From::Open { reload: false },
                        ..
                    } => return Next::Done(Reply::Answer(Err(crate::domain::errors::network_failure(&lost.message)))),
                    Then::Follow {
                        from: From::Answer { surface_id },
                        ..
                    } => s.dispatch(&ChatAction::Reopen { surface_id, error: lost }),
                    _ => s.fail_with(lost),
                }
                self.done(app, now)
            }
            (Step::Streaming { mine, epoch }, got) => {
                let current = {
                    let sessions = &mut app.chat().sessions;
                    sessions.is(&bot, epoch) && sessions.of(&bot).stream == mine
                };
                match got {
                    Got::Message(message) => {
                        if let (true, Some(action)) = (current, action_of(&message)) {
                            app.chat().sessions.of(&bot).on_action(action);
                        }
                        self.at = Step::Streaming { mine, epoch };
                        Next::Emit(view_of(app, &bot, now, ""))
                    }
                    Got::Ended(outcome) => {
                        if current {
                            app.chat().sessions.of(&bot).on_action(ChatAction::Closed(close_of(&outcome)));
                        }
                        self.done(app, now)
                    }
                    _ => self.done(app, now),
                }
            }
            (Step::Answering { pick, mine, epoch }, Got::Api(result)) => {
                let fresh = {
                    let sessions = &mut app.chat().sessions;
                    sessions.is(&bot, epoch) && sessions.of(&bot).stream == mine
                };
                if !fresh {
                    return self.done(app, now);
                }
                match result.and_then(|r| with_status(&r)) {
                    Ok((HTTP_ACCEPTED, _)) => {
                        let seen = app.chat().sessions.of(&bot).seen;
                        let surface_id = pick.surface_id.clone();
                        self.token(
                            false,
                            Then::Follow {
                                turn: None,
                                after: (seen > 0.0).then_some(seen),
                                from: From::Answer { surface_id },
                            },
                        )
                    }
                    Ok(_) => {
                        app.chat().sessions.of(&bot).dispatch(&ChatAction::AnswerDone);
                        self.done(app, now)
                    }
                    Err(f) => {
                        app.chat().sessions.of(&bot).dispatch(&ChatAction::Reopen {
                            surface_id: pick.surface_id,
                            error: error_of(&f),
                        });
                        self.done(app, now)
                    }
                }
            }
            (Step::Uploading { mut body, mine, epoch }, got) => match data_of(got) {
                Ok(made) => {
                    let id = made.as_ref().and_then(|m| m.get("id")).and_then(Json::as_str).unwrap_or_default().to_string();
                    body.attachments.push(("file".into(), id));
                    self.token(false, Then::Send { body, mine, epoch })
                }
                Err(f) => {
                    let error = ServerError {
                        code: upload_code(&f).into(),
                        message: f.message.clone(),
                        details: None,
                    };
                    app.chat().sessions.of(&bot).fail_with(error);
                    self.done(app, now)
                }
            },
            (_, _) => self.done(app, now),
        }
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

impl Flow for Stop {
    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        if got == Got::Start {
            return Next::Need(Need::Api(Method::Post, bot_path(&self.bot, "stream/cancel"), Options::default()));
        }
        let s = app.chat().sessions.of(&self.bot);
        match data_of(got) {
            Ok(done) => {
                let resumable = done.as_ref().and_then(|d| d.get("resumable")).and_then(Json::as_bool).unwrap_or_default();
                s.stream += 1;
                s.dispatch(&ChatAction::Stopped { resumable });
                Next::Done(answer(s.view(now, "")))
            }
            Err(f) if f.kind == ErrorKind::Conflict => {
                s.stream += 1;
                s.dispatch(&ChatAction::Stopped { resumable: false });
                Next::Done(answer(s.view(now, "")))
            }
            Err(f) => Next::Done(answer(s.view(now, stop_copy(f.kind)))),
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

impl Flow for Clear {
    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        if got == Got::Start {
            return Next::Need(Need::Api(Method::Delete, bot_path(&self.bot, "transcript"), Options::default()));
        }
        match data_of(got) {
            Ok(_) => Next::Done(answer(app.chat().sessions.cleared(&self.bot).view(now, ""))),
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

impl Flow for Grant {
    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        let ok = |ok: bool| Next::Done(answer(shapes::DoneShapes { ok }));
        if got == Got::Start {
            return Next::Need(Need::Api(
                Method::Put,
                "me/consents".into(),
                Options {
                    body: Some(json!({ "referenceData": true })),
                    ..Options::default()
                },
            ));
        }
        if data_of(got).is_err() {
            return ok(false);
        }
        if !self.saved {
            self.saved = true;
            return Next::Need(Need::Api(
                Method::Patch,
                "me/settings".into(),
                Options {
                    body: Some(json!({ "allowAiReadMyFiles": true })),
                    ..Options::default()
                },
            ));
        }
        let s = app.chat().sessions.of(&self.bot);
        match s.consent.take() {
            Some(held) => {
                s.dispatch(&ChatAction::Follow {
                    turn: None,
                    after: None,
                    at: now,
                    send: true,
                });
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
        let s = app.chat().sessions.of(&self.bot);
        let mut rows = s.older_rows();
        rows.extend(rows_of(&s.state.items, &CardContext::default()));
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
        let s = app.chat().sessions.of(&self.bot);
        let older = s.older_rows();
        match &self.paged {
            Paged::Older => {
                let mut all = older.clone();
                all.extend(rows_of(&s.state.items, &CardContext::default()));
                answer(shapes::OlderView {
                    rows: super::view::rows(&older),
                    has_more: s.cursor.is_some(),
                    focus_id: s.focus_of(&all, &self.want),
                })
            }
            Paged::Marked { query, ordinal } => {
                let newest = s.live_rows(s.thread(now).rows);
                let mut all = older;
                all.extend(newest);
                let focus = s.focus_of(&all, &self.want);
                let mut rows: Vec<_> = all
                    .iter()
                    .map(|r| mark_row(r, query, if r.id == focus { *ordinal as i64 } else { -1 }))
                    .collect();
                rows.extend(s.queued_rows());
                let view = super::view::rows(&rows);
                answer(shapes::MarkedView { rows: view })
            }
        }
    }
}

impl Flow for PageBack {
    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        if let (Some(asked), Got::Api(result)) = (self.asked.take(), got) {
            let page = match result
                .and_then(|r| envelope(&r))
                .and_then(|v| transcript(&v).ok_or_else(|| crate::domain::errors::malformed_failure(200)))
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
