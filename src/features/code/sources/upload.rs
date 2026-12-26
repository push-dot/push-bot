use exact_runner::Store;
use serde_json::json;

use crate::app::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::app::App;
use crate::features::code::api::MAX_ATTACHMENT_BYTES;
use crate::features::code::constants::{
    UNREADABLE_SOURCE, UPLOAD_EMPTY_BODY, UPLOAD_EMPTY_TITLE, UPLOAD_FAILED_BODY, UPLOAD_FAILED_TITLE, UPLOAD_NO_BODY, UPLOAD_QUOTA_BODY, UPLOAD_QUOTA_TITLE,
    UPLOAD_TOO_BIG_BODY, UPLOAD_TOO_BIG_TITLE, UPLOAD_UNREADABLE_BODY, UPLOAD_UNREADABLE_TITLE, UPLOAD_UNSUPPORTED_BODY, UPLOAD_UNSUPPORTED_TITLE,
};
use crate::features::files::{joined_text, native_json, native_op, MAX_SCAN_PAGES, MIN_READABLE_CHARS};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::ApiFailure;
use crate::shared::infra::language::app_text;
use crate::shared::utils::resident_number::{mask_resident_numbers, pieces_with_numbers, TextPiece};

mod body;
mod picked;

pub use picked::{CancelReading, DropPicked, ReadingProgress};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Start,
    PdfInfo,
    PdfScan,
    Reading,
    ReadingText,
    PhotoRead,
    PhotoCover,
    ReadingCover,
    Writing(usize),
    Posting,
    Cleanup,
    Removing,
}

pub struct Upload {
    path: String,
    name: String,
    mime: String,
    size: f64,
    boundary: String,
    id: String,
    at: Step,
    covered_mime: String,
    covered_path: String,
    final_reply: Option<shapes::CodeUpload>,
    notice: String,
    sign_in: u64,
    body: Vec<u8>,
    body_path: String,
}

impl Upload {
    pub fn new(path: &str, name: &str, mime: &str, size: f64, boundary: String) -> Upload {
        Upload {
            path: path.into(),
            name: name.into(),
            mime: mime.into(),
            size,
            boundary,
            id: String::new(),
            at: Step::Start,
            covered_mime: String::new(),
            covered_path: String::new(),
            final_reply: None,
            notice: String::new(),
            sign_in: 0,
            body: Vec::new(),
            body_path: String::new(),
        }
    }

    fn shape_value(&self, ok: bool, id: String, name: String, kind: String, size: f64, title: String, body: String) -> shapes::CodeUpload {
        shapes::CodeUpload {
            ok,
            path: self.path.clone(),
            id,
            name,
            kind,
            size,
            error_title: title,
            error_body: body,
            notice: if ok { self.notice.clone() } else { String::new() },
        }
    }

    fn reply_value(&self, ok: bool, id: String, name: String, kind: String, size: f64, title: String, body: String) -> Reply {
        Reply::Answer(Ok(self.shape_value(ok, id, name, kind, size, title, body).to_value()))
    }

    fn reply(&self, ok: bool, id: String, name: String, kind: String, size: f64, title: String, body: String) -> Next {
        Next::Done(self.reply_value(ok, id, name, kind, size, title, body))
    }

    fn cleanup_with(&mut self, reply: Reply, done: shapes::CodeUpload) -> Next {
        if self.covered_path.is_empty() {
            return Next::Done(reply);
        }
        self.final_reply = Some(done);
        self.at = Step::Cleanup;
        Next::Need(native_op(json!({ "op": "deleteTemp", "path": self.covered_path })))
    }

    fn fail(&self, title: String, body: String) -> Next {
        self.reply(false, String::new(), self.name.clone(), String::new(), self.size, title, body)
    }

    fn fail_key(&self, app: &App, title_key: &str, body_key: &str) -> Next {
        self.fail(app_text(app, title_key, &[]), app_text(app, body_key, &[]))
    }

    fn failure(&self, app: &App, failure: &ApiFailure) -> Next {
        let reason = failure.details.as_ref().and_then(|d| d.get("reason")).and_then(serde_json::Value::as_str);
        let (title, body) = match failure.status {
            415 => (UPLOAD_UNSUPPORTED_TITLE, UPLOAD_UNSUPPORTED_BODY),
            413 if reason == Some("UPLOAD_QUOTA") => (UPLOAD_QUOTA_TITLE, UPLOAD_QUOTA_BODY),
            413 => (UPLOAD_TOO_BIG_TITLE, UPLOAD_TOO_BIG_BODY),
            422 if failure.code == UNREADABLE_SOURCE => (UPLOAD_UNREADABLE_TITLE, UPLOAD_UNREADABLE_BODY),
            400 => (UPLOAD_EMPTY_TITLE, UPLOAD_EMPTY_BODY),
            422 if failure.code == "UNREADABLE_SOURCE" => ("files.unreadable.title", "files.unreadable.body"),
            _ => (UPLOAD_FAILED_TITLE, UPLOAD_FAILED_BODY),
        };
        self.fail_key(app, title, body)
    }

    fn refuse_cover(&mut self, app: &App, title_key: &str, body_key: &str) -> Next {
        let (title, body) = (app_text(app, title_key, &[]), app_text(app, body_key, &[]));
        let done = self.shape_value(false, String::new(), self.name.clone(), String::new(), self.size, title, body);
        let reply = Reply::Answer(Ok(done.clone().to_value()));
        self.cleanup_with(reply, done)
    }

    pub fn reading(mut self, id: &str) -> Upload {
        self.id = id.into();
        self
    }

    fn extension(&self) -> String {
        self.name.rsplit('.').next().unwrap_or_default().to_ascii_lowercase()
    }

    fn is_pdf(&self) -> bool {
        self.mime == "application/pdf" || self.extension() == "pdf"
    }

    fn is_word(&self) -> bool {
        matches!(self.extension().as_str(), "doc" | "docx")
            || self.mime == "application/msword"
            || self.mime == "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
    }

    fn is_text(&self) -> bool {
        self.mime.starts_with("text/") || matches!(self.extension().as_str(), "txt" | "md")
    }

    fn is_image(&self) -> bool {
        self.mime.starts_with("image/") || matches!(self.extension().as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp")
    }

    fn text_name(&self) -> String {
        match self.name.rfind('.') {
            Some(dot) if dot > 0 && self.name.len() - dot <= 5 => format!("{}.txt", &self.name[..dot]),
            _ => format!("{}.txt", self.name),
        }
    }

    fn page_limit(&self, app: &App, count: usize) -> Next {
        let count = count.to_string();
        self.fail(
            app_text(app, "files.rejected.title", &[]),
            app_text(app, "files.scan.pageLimit", &[("count", &count)]),
        )
    }

    fn unreadable(&self, app: &App) -> Next {
        self.fail_key(app, "files.unreadable.title", "files.unreadable.body")
    }
}

fn utf16_text(bytes: &[u8]) -> Option<String> {
    let read: fn([u8; 2]) -> u16 = match bytes.get(..2)? {
        [0xFF, 0xFE] => u16::from_le_bytes,
        [0xFE, 0xFF] => u16::from_be_bytes,
        _ => return None,
    };
    let rest = &bytes[2..];
    if rest.len() % 2 != 0 {
        return None;
    }
    char::decode_utf16(rest.chunks_exact(2).map(|pair| read([pair[0], pair[1]])))
        .collect::<Result<_, _>>()
        .ok()
}

impl Flow for Upload {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        if matches!(self.at, Step::Start) && !self.id.is_empty() {
            app.code().begin_reading(&self.id);
        }
        let sign_in = app.auth.sessions.sign_in();
        if matches!(self.at, Step::Start) {
            self.sign_in = sign_in;
        }
        let ending = matches!(self.at, Step::Cleanup | Step::Removing);
        let posted = ending || matches!(self.at, Step::Posting);
        let writing = matches!(self.at, Step::Writing(_));
        let outlived = !ending && self.sign_in != sign_in;
        let mut next = if outlived { self.silently() } else { self.advance(app, store, now, got) };
        if !outlived && !posted && app.code().reading_cancelled(&self.id) {
            if !writing {
                self.body_path.clear();
            }
            next = self.silently();
        }
        next = self.without_body(next);
        if matches!(next, Next::Done(_)) {
            app.code().end_reading(&self.id);
        }
        next
    }
}

impl Upload {
    fn advance(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        match (std::mem::replace(&mut self.at, Step::Start), got) {
            (Step::Start, _) => {
                if self.size > MAX_ATTACHMENT_BYTES {
                    return self.fail_key(app, UPLOAD_TOO_BIG_TITLE, UPLOAD_TOO_BIG_BODY);
                }
                if self.id.is_empty() {
                    self.id = app.library().files.next_id(now);
                }
                if self.is_word() {
                    return self.fail_key(app, UPLOAD_UNSUPPORTED_TITLE, "code.upload.wordBody");
                }
                if self.is_pdf() {
                    self.at = Step::PdfInfo;
                    return Next::Need(native_op(json!({
                        "op": "pdfText",
                        "path": self.path,
                        "id": self.id,
                        "texts": true,
                    })));
                }
                if self.is_text() {
                    self.at = Step::ReadingText;
                    return Next::Need(Need::Storage("fs.readFile", json!({ "path": self.path })));
                }
                if self.is_image() {
                    self.at = Step::PhotoRead;
                    return Next::Need(native_op(json!({
                        "op": "coverPhoto",
                        "path": self.path,
                        "id": self.id,
                    })));
                }
                self.at = Step::Reading;
                Next::Need(Need::Storage("fs.readFile", json!({ "path": self.path })))
            }
            (Step::PdfInfo, got) => {
                let Some(value) = native_json(got) else {
                    return self.unreadable(app);
                };
                if value.get("ok").and_then(serde_json::Value::as_bool) != Some(true) {
                    return match value.get("error").and_then(serde_json::Value::as_str) {
                        Some("pageLimit") => {
                            let count = value.get("candidates").and_then(serde_json::Value::as_u64).unwrap_or(21) as usize;
                            self.page_limit(app, count)
                        }
                        Some("cancelled") => self.fail(String::new(), String::new()),
                        _ => self.unreadable(app),
                    };
                }
                let Some(pages) = value.get("pages").and_then(serde_json::Value::as_array) else {
                    return self.unreadable(app);
                };
                let vision = pages
                    .iter()
                    .filter(|page| {
                        page.get("chars").and_then(serde_json::Value::as_f64).unwrap_or_default() < MIN_READABLE_CHARS
                            || page.get("picture").and_then(serde_json::Value::as_bool).unwrap_or_default()
                    })
                    .count();
                if vision > MAX_SCAN_PAGES {
                    return self.page_limit(app, vision);
                }
                if vision == 0 {
                    self.at = Step::Reading;
                    return Next::Need(Need::Storage("fs.readFile", json!({ "path": self.path })));
                }
                self.at = Step::PdfScan;
                Next::Need(native_op(json!({
                    "op": "readScan",
                    "path": self.path,
                    "id": self.id,
                    "code": true,
                    "texts": true,
                })))
            }
            (Step::PdfScan, got) => {
                let Some(value) = native_json(got) else {
                    return self.unreadable(app);
                };
                if value.get("ok").and_then(serde_json::Value::as_bool) != Some(true) {
                    return match value.get("error").and_then(serde_json::Value::as_str) {
                        Some("pageLimit") => {
                            let count = value.get("candidates").and_then(serde_json::Value::as_u64).unwrap_or(21) as usize;
                            self.page_limit(app, count)
                        }
                        Some("cancelled") => self.fail(String::new(), String::new()),
                        _ => self.unreadable(app),
                    };
                }
                let Some(pages) = value.get("pages").and_then(serde_json::Value::as_array) else {
                    return self.unreadable(app);
                };
                let text = joined_text(pages);
                let scan = value.get("scan").and_then(serde_json::Value::as_bool).unwrap_or_default();
                if scan && (text.chars().filter(|c| !c.is_whitespace()).count() as f64) < MIN_READABLE_CHARS {
                    return self.unreadable(app);
                }
                let masked = mask_resident_numbers(&text, now);
                if masked.found {
                    self.notice = app_text(app, "files.scan.masked", &[]);
                }
                if scan || masked.found {
                    let name = self.text_name();
                    return self.send(app, now, &name, "text/plain", masked.text.as_bytes());
                }
                self.at = Step::Reading;
                Next::Need(Need::Storage("fs.readFile", json!({ "path": self.path })))
            }
            (Step::PhotoRead, got) => {
                let Some(value) = native_json(got) else {
                    return self.unreadable(app);
                };
                if value.get("ok").and_then(serde_json::Value::as_bool) != Some(true) {
                    return self.unreadable(app);
                }
                let Some(pieces) = value.get("pieces").and_then(serde_json::Value::as_array) else {
                    return self.unreadable(app);
                };
                let pieces = pieces
                    .iter()
                    .filter_map(|piece| {
                        let index = piece.get("index").and_then(serde_json::Value::as_u64)? as usize;
                        let text = piece.get("text").and_then(serde_json::Value::as_str)?.to_string();
                        let bounds = piece.get("box").and_then(serde_json::Value::as_array)?;
                        let mut values = bounds.iter().filter_map(serde_json::Value::as_f64);
                        Some(TextPiece {
                            index,
                            text,
                            x: values.next()?,
                            y: values.next()?,
                            width: values.next()?,
                            height: values.next()?,
                        })
                    })
                    .collect::<Vec<_>>();
                let indexes = pieces_with_numbers(&pieces, now);
                let moving = value.get("frames").and_then(serde_json::Value::as_u64).is_some_and(|frames| frames > 1);
                if indexes.is_empty() && !moving {
                    self.at = Step::Reading;
                    return Next::Need(Need::Storage("fs.readFile", json!({ "path": self.path })));
                }
                self.at = Step::PhotoCover;
                let mut request = json!({ "op": "coverPhoto", "path": self.path, "id": self.id });
                if indexes.is_empty() {
                    request["firstFrame"] = json!(true);
                } else {
                    request["cover"] = json!(indexes);
                    self.notice = app_text(app, "code.upload.photoMasked", &[]);
                }
                Next::Need(native_op(request))
            }
            (Step::PhotoCover, got) => {
                let Some(value) = native_json(got) else {
                    return self.unreadable(app);
                };
                if value.get("ok").and_then(serde_json::Value::as_bool) != Some(true) {
                    return self.unreadable(app);
                }
                let (Some(path), Some(kind)) = (
                    value.get("path").and_then(serde_json::Value::as_str),
                    value.get("type").and_then(serde_json::Value::as_str),
                ) else {
                    return self.unreadable(app);
                };
                self.covered_path = path.to_string();
                self.covered_mime = if kind == "jpeg" { "image/jpeg".into() } else { "image/png".into() };
                self.at = Step::ReadingCover;
                Next::Need(Need::Storage("fs.readFile", json!({ "path": self.covered_path })))
            }
            (Step::Reading, Got::Storage(Ok(value))) => {
                let bytes = value
                    .get("base64")
                    .and_then(serde_json::Value::as_str)
                    .and_then(exact_runner::agent::unbase64)
                    .unwrap_or_default();
                if bytes.is_empty() {
                    return self.fail_key(app, UPLOAD_EMPTY_TITLE, UPLOAD_EMPTY_BODY);
                }
                if bytes.len() as f64 > MAX_ATTACHMENT_BYTES {
                    return self.fail_key(app, UPLOAD_TOO_BIG_TITLE, UPLOAD_TOO_BIG_BODY);
                }
                let (name, mime) = (self.name.clone(), self.mime.clone());
                self.send(app, now, &name, &mime, &bytes)
            }
            (Step::ReadingText, Got::Storage(Ok(value))) => {
                let bytes = value
                    .get("base64")
                    .and_then(serde_json::Value::as_str)
                    .and_then(exact_runner::agent::unbase64)
                    .unwrap_or_default();
                if bytes.is_empty() {
                    return self.fail_key(app, UPLOAD_EMPTY_TITLE, UPLOAD_EMPTY_BODY);
                }
                if bytes.len() as f64 > MAX_ATTACHMENT_BYTES {
                    return self.fail_key(app, UPLOAD_TOO_BIG_TITLE, UPLOAD_TOO_BIG_BODY);
                }
                let decoded = utf16_text(&bytes).or_else(|| std::str::from_utf8(&bytes).ok().filter(|text| !text.contains('\0')).map(str::to_string));
                let known = decoded.is_some();
                let text = decoded.unwrap_or_else(|| String::from_utf8_lossy(&bytes).replace('\0', ""));
                let masked = mask_resident_numbers(&text, now);
                if masked.found && !known {
                    return self.unreadable(app);
                }
                let (name, mime) = (self.name.clone(), self.mime.clone());
                if masked.found {
                    self.notice = app_text(app, "files.scan.masked", &[]);
                    self.send(app, now, &name, &mime, masked.text.as_bytes())
                } else {
                    self.send(app, now, &name, &mime, &bytes)
                }
            }
            (Step::ReadingCover, Got::Storage(Ok(value))) => {
                let bytes = value
                    .get("base64")
                    .and_then(serde_json::Value::as_str)
                    .and_then(exact_runner::agent::unbase64)
                    .unwrap_or_default();
                if bytes.is_empty() {
                    return self.refuse_cover(app, UPLOAD_FAILED_TITLE, UPLOAD_NO_BODY);
                }
                if bytes.len() as f64 > MAX_ATTACHMENT_BYTES {
                    return self.refuse_cover(app, UPLOAD_TOO_BIG_TITLE, UPLOAD_TOO_BIG_BODY);
                }
                let name = if self.covered_mime == "image/png" && self.extension() != "png" {
                    format!("{}.png", self.name.rsplit_once('.').map_or(self.name.as_str(), |(stem, _)| stem))
                } else {
                    self.name.clone()
                };
                let mime = self.covered_mime.clone();
                self.send(app, now, &name, &mime, &bytes)
            }
            (Step::Reading, Got::Storage(Err(_))) | (Step::ReadingText, Got::Storage(Err(_))) => self.fail_key(app, UPLOAD_FAILED_TITLE, UPLOAD_NO_BODY),
            (Step::ReadingCover, Got::Storage(Err(_))) => self.refuse_cover(app, UPLOAD_FAILED_TITLE, UPLOAD_NO_BODY),
            (Step::Writing(to), Got::Storage(Ok(_))) => self.written(to),
            (Step::Writing(_), _) => self.fail_key(app, UPLOAD_FAILED_TITLE, UPLOAD_NO_BODY),
            (Step::Posting, Got::Api(result)) => match data_of(Got::Api(result)) {
                Ok(Some(body)) => {
                    let id = body.get("id").and_then(serde_json::Value::as_str).unwrap_or_default().to_string();
                    if id.is_empty() {
                        return self.fail_key(app, UPLOAD_FAILED_TITLE, UPLOAD_FAILED_BODY);
                    }
                    let name = body.get("name").and_then(serde_json::Value::as_str).unwrap_or(self.name.as_str()).to_string();
                    let kind = body.get("kind").and_then(serde_json::Value::as_str).unwrap_or_default().to_string();
                    let size = body.get("sizeBytes").and_then(serde_json::Value::as_f64).unwrap_or(self.size);
                    let done = self.shape_value(true, id, name, kind, size, String::new(), String::new());
                    let reply = Reply::Answer(Ok(done.clone().to_value()));
                    self.cleanup_with(reply, done)
                }
                Ok(None) => {
                    let done = self.shape_value(
                        false,
                        String::new(),
                        self.name.clone(),
                        String::new(),
                        self.size,
                        app_text(app, UPLOAD_FAILED_TITLE, &[]),
                        app_text(app, UPLOAD_FAILED_BODY, &[]),
                    );
                    let reply = Reply::Answer(Ok(done.clone().to_value()));
                    self.cleanup_with(reply, done)
                }
                Err(failure) => {
                    let reason = failure.details.as_ref().and_then(|d| d.get("reason")).and_then(serde_json::Value::as_str);
                    let (title, body) = match failure.status {
                        415 => (UPLOAD_UNSUPPORTED_TITLE, UPLOAD_UNSUPPORTED_BODY),
                        413 if reason == Some("UPLOAD_QUOTA") => (UPLOAD_QUOTA_TITLE, UPLOAD_QUOTA_BODY),
                        413 => (UPLOAD_TOO_BIG_TITLE, UPLOAD_TOO_BIG_BODY),
                        400 => (UPLOAD_EMPTY_TITLE, UPLOAD_EMPTY_BODY),
                        422 if failure.code == "UNREADABLE_SOURCE" => (UPLOAD_UNREADABLE_TITLE, UPLOAD_UNREADABLE_BODY),
                        _ => (UPLOAD_FAILED_TITLE, UPLOAD_FAILED_BODY),
                    };
                    let done = self.shape_value(
                        false,
                        String::new(),
                        self.name.clone(),
                        String::new(),
                        self.size,
                        app_text(app, title, &[]),
                        app_text(app, body, &[]),
                    );
                    let reply = Reply::Answer(Ok(done.clone().to_value()));
                    self.cleanup_with(reply, done)
                }
            },
            (Step::Cleanup | Step::Removing, _) => {
                let fallback = self.shape_value(false, String::new(), self.name.clone(), String::new(), self.size, String::new(), String::new());
                Next::Done(Reply::Answer(Ok(self.final_reply.take().unwrap_or(fallback).to_value())))
            }
            _ => self.fail_key(app, UPLOAD_FAILED_TITLE, UPLOAD_FAILED_BODY),
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod scan_tests;
