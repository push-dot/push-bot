use super::outcome::{close_of, idempotency_conflict, outcome_diag};
use super::upload::{fail_upload, scan_is_gone, send_over, upload_code};
use super::{flush_sends, view_of, Reread, Step, Then, Thread};
use crate::app::flow::{data_of, Got, Need, Next, Reply};
use crate::app::App;
use crate::features::chat::api::transcript;
use crate::features::chat::api::{envelope, transcript_need, with_status};
use crate::features::chat::constants::NEEDS_PERSON;
use crate::features::chat::sources::owned::ChatFlow;
use crate::features::chat::sources::session::error_of;
use crate::features::chat::{parse_data, ChatAction, ChatItem, CloseReason, Link, ServerError};
use crate::features::files::ScanReader;
use crate::shared::infra::language::app_language;
use crate::shared::utils::catalog::catalog_text;
use exact_runner::{FailureKind, Message, Outcome, Request, Store};
use serde_json::{json, Value as Json};

const HTTP_ACCEPTED: u16 = 202;
const HTTP_NOT_FOUND: u16 = 404;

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
                        super::super::kept::restore(app, &bot, &page.turns, now);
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
                        if super::super::session::claim_turn(&page.turns, &body, &mut used).is_some() {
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
                let reread = Reread {
                    body,
                    stream,
                    send,
                    local,
                    reading,
                    reader,
                };
                self.reread(app, store, now, Got::Start, reread)
            }
            (Step::Rereading(reread), got) => self.reread(app, store, now, got, reread),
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
