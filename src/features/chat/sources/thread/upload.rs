use super::{flush_sends, Reread, Step, Then, Thread};
use crate::app::flow::{Got, Need, Next};
use crate::app::App;
use crate::features::chat::constants::{SEND_ACCEPT_MS, UNREADABLE_SOURCE, UPLOAD_NO_BODY, UPLOAD_PAGE_LIMIT, UPLOAD_TOO_LONG};
use crate::features::chat::sources::session::Outgoing;
use crate::features::chat::{ChatItem, ServerError, UPLOAD_FAILED, UPLOAD_QUOTA, UPLOAD_REJECTED, UPLOAD_TOO_LARGE};
use crate::features::files::{device_upload_need, unreadable_sentence, upload_failure_kind, Read, ScannedUpload, UploadFailure};
use crate::shared::api::errors::ApiFailure;
use crate::shared::infra::language::app_language;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::sensitive::{kinds_text, removed_reason};
use exact_runner::{Request, Store};
use serde_json::{json, Value as Json};

impl Outgoing {
    pub(in crate::features::chat::sources) fn accept_by(&self, now: f64) -> f64 {
        if self.file.is_some() {
            0.0
        } else {
            now + SEND_ACCEPT_MS
        }
    }
}

pub(super) fn upload_code(f: &ApiFailure) -> &'static str {
    match upload_failure_kind(f) {
        UploadFailure::TooBig => UPLOAD_TOO_LARGE,
        UploadFailure::Quota | UploadFailure::StorageQuota => UPLOAD_QUOTA,
        UploadFailure::Rejected => UPLOAD_REJECTED,
        UploadFailure::Unreadable => UNREADABLE_SOURCE,
        UploadFailure::NoBody => UPLOAD_NO_BODY,
        UploadFailure::Failed => UPLOAD_FAILED,
    }
}

pub(super) fn accept_upload(app: &mut App, bot: &str, local: &str, made: &Option<Json>) -> (String, Option<ScannedUpload>) {
    if let Some(reason) = made.as_ref().and_then(removed_reason) {
        let text = kinds_text(app_language(app), "files.scan.masked", &[&reason]);
        app.chat().sessions.note(bot, text);
    }
    let id = made.as_ref().and_then(|m| m.get("id")).and_then(Json::as_str).unwrap_or_default().to_string();
    let s = app.chat().sessions.of(bot);
    let mut scan = None;
    if s.sending_id == local {
        let mut file = None;
        if let Some(sending) = s.sending.as_mut() {
            sending.attachments.push(("file".into(), id.clone()));
            file = sending.file.take();
            scan = sending.scan.take();
        }
        s.orphan_file(file.as_ref());
    }
    (id, scan)
}

pub(super) fn fail_upload_reply(app: &mut App, bot: &str, now: f64, f: &ApiFailure) {
    let error = ServerError {
        code: upload_code(f).into(),
        message: f.message.clone(),
        user_message: match upload_code(f) {
            UNREADABLE_SOURCE => unreadable_sentence(f),
            _ => f.user_message.clone(),
        }
        .unwrap_or_default(),
        details: f.details.as_ref().map(|d| Json::Object(d.clone())),
    };
    let refused = matches!(f.status, 400 | 413 | 415 | 422);
    fail_upload(app, bot, now, error, false, refused);
}

impl Thread {
    pub(super) fn upload_scan(&mut self, body: Outgoing, stream: u64, send: u64, local: String, scan: ScannedUpload) -> Next {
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

    pub(super) fn reread(&mut self, app: &mut App, store: &Store, now: f64, got: Got, reread: Reread) -> Next {
        let Reread {
            body,
            stream,
            send,
            local,
            reading,
            mut reader,
        } = reread;
        let read = reader.step(now, got, app.web);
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
                self.at = Step::Rereading(Reread {
                    body,
                    stream,
                    send,
                    local,
                    reading,
                    reader,
                });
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
            Read::PageLimit(count) | Read::PicturePageLimit(count) => (UPLOAD_PAGE_LIMIT, Some(json!({ "count": count }))),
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

    pub(super) fn cancel_send(&mut self, app: &mut App) {
        if let Step::Token(Then::Send { stream, send, .. })
        | Step::CheckingScan { stream, send, .. }
        | Step::Rereading(Reread { stream, send, .. })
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
                | Step::Rereading(_)
                | Step::Uploading { .. }
        );
        if let Step::Uploading { local, .. } = &self.at {
            app.chat().leaving = Some((self.bot.clone(), local.clone()));
        }
        if active {
            let s = app.chat().sessions.of(&self.bot);
            if s.sending.is_some() {
                s.send_interrupted = true;
            }
        }
    }
}

pub(super) fn send_over(app: &mut App, bot: &str, stream: u64, send: u64) -> bool {
    let s = app.chat().sessions.of(bot);
    s.stream != stream || s.send_seq != send
}

pub(super) fn scan_is_gone(got: &Got) -> bool {
    match got {
        Got::Storage(Ok(stat)) => stat.get("size").and_then(Json::as_f64) == Some(0.0),
        Got::Storage(Err(message)) => !message.starts_with("denied"),
        _ => false,
    }
}

pub(super) fn fail_upload(app: &mut App, bot: &str, now: f64, error: ServerError, unreadable: bool, refused: bool) {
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
