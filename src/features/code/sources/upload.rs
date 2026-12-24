use exact_runner::Store;
use serde_json::json;

use crate::app::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::app::App;
use crate::features::code::api::{upload_need, MAX_ATTACHMENT_BYTES};
use crate::features::code::constants::{
    UNREADABLE_SOURCE, UPLOAD_EMPTY_BODY, UPLOAD_EMPTY_TITLE, UPLOAD_FAILED_BODY, UPLOAD_FAILED_TITLE, UPLOAD_NO_BODY, UPLOAD_QUOTA_BODY, UPLOAD_QUOTA_TITLE,
    UPLOAD_TOO_BIG_BODY, UPLOAD_TOO_BIG_TITLE, UPLOAD_UNREADABLE_BODY, UPLOAD_UNREADABLE_TITLE, UPLOAD_UNSUPPORTED_BODY, UPLOAD_UNSUPPORTED_TITLE,
};
use crate::features::files::{joined_text, native_json, native_op, MAX_SCAN_PAGES, MIN_READABLE_CHARS, SCAN_TOPIC};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::ApiFailure;
use crate::shared::infra::language::app_text;
use crate::shared::utils::resident_number::{mask_resident_numbers, pieces_with_numbers, TextPiece};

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
    Posting,
    Cleanup,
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
        let posted = matches!(self.at, Step::Posting | Step::Cleanup);
        let mut next = self.advance(app, store, now, got);
        if !posted && app.code().reading_cancelled(&self.id) {
            let done = self.shape_value(false, String::new(), self.name.clone(), String::new(), self.size, String::new(), String::new());
            let reply = Reply::Answer(Ok(done.clone().to_value()));
            next = self.cleanup_with(reply, done);
        }
        if matches!(next, Next::Done(_)) {
            app.code().end_reading(&self.id);
        }
        next
    }
}

pub struct ReadingProgress {
    pub id: String,
}

impl Flow for ReadingProgress {
    fn step(&mut self, _app: &mut App, store: &mut Store, _now: f64, got: Got) -> Next {
        if matches!(got, Got::Start) && !self.id.is_empty() {
            store.observe_topic(SCAN_TOPIC);
            return Next::Need(native_op(json!({ "op": "scanState", "id": self.id })));
        }
        let value = native_json(got).unwrap_or_default();
        let number = |key: &str| value.get(key).and_then(serde_json::Value::as_f64).unwrap_or_default();
        let progress = shapes::ScanProgress {
            id: value.get("id").and_then(serde_json::Value::as_str).unwrap_or_default().to_string(),
            running: value.get("running").and_then(serde_json::Value::as_bool).unwrap_or_default(),
            page: number("page"),
            total: number("total"),
        };
        Next::Done(Reply::Answer(Ok(progress.to_value())))
    }
}

pub struct CancelReading {
    pub id: String,
}

impl Flow for CancelReading {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        if matches!(got, Got::Start) && app.code().cancel_reading(&self.id) {
            return Next::Need(native_op(json!({ "op": "cancelScan", "id": self.id })));
        }
        Next::Done(Reply::Answer(Ok(shapes::Done { ok: true }.to_value())))
    }
}

pub struct DropPicked {
    upload: Option<Upload>,
    path: String,
    held: Option<shapes::CodeUpload>,
}

fn dropped() -> Reply {
    Reply::Answer(Ok(shapes::Done { ok: true }.to_value()))
}

impl DropPicked {
    pub fn after(upload: Upload) -> DropPicked {
        DropPicked {
            path: upload.path.clone(),
            upload: Some(upload),
            held: None,
        }
    }

    pub fn only(path: &str) -> DropPicked {
        DropPicked {
            upload: None,
            path: path.into(),
            held: None,
        }
    }

    fn picked(&self) -> bool {
        self.path.starts_with("app:/tmp/picked/")
    }

    fn delete(&self) -> Next {
        Next::Need(native_op(json!({ "op": "deleteTemp", "path": self.path })))
    }
}

impl Flow for DropPicked {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        if let Some(done) = self.held.take() {
            return Next::Done(Reply::Answer(Ok(done.to_value())));
        }
        let Some(upload) = self.upload.as_mut() else {
            return match got {
                Got::Start if self.picked() => self.delete(),
                _ => Next::Done(dropped()),
            };
        };
        match upload.step(app, store, now, got) {
            Next::Done(Reply::Answer(Ok(value))) if self.picked() => match shapes::CodeUpload::from_value(&value) {
                Some(done) => {
                    self.held = Some(done);
                    self.upload = None;
                    self.delete()
                }
                None => Next::Done(Reply::Answer(Ok(value))),
            },
            next => next,
        }
    }

    fn cancel(&mut self, app: &mut App) {
        if let Some(upload) = self.upload.as_mut() {
            upload.cancel(app);
        }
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
                    self.at = Step::Posting;
                    return Next::Need(upload_need(&self.boundary, &name, "text/plain", masked.text.as_bytes()));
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
                self.at = Step::Posting;
                Next::Need(upload_need(&self.boundary, &self.name, &self.mime, &bytes))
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
                self.at = Step::Posting;
                if masked.found {
                    self.notice = app_text(app, "files.scan.masked", &[]);
                    Next::Need(upload_need(&self.boundary, &self.name, &self.mime, masked.text.as_bytes()))
                } else {
                    Next::Need(upload_need(&self.boundary, &self.name, &self.mime, &bytes))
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
                self.at = Step::Posting;
                let name = if self.covered_mime == "image/png" && self.extension() != "png" {
                    format!("{}.png", self.name.rsplit_once('.').map_or(self.name.as_str(), |(stem, _)| stem))
                } else {
                    self.name.clone()
                };
                Next::Need(upload_need(&self.boundary, &name, &self.covered_mime, &bytes))
            }
            (Step::Reading, Got::Storage(Err(_))) | (Step::ReadingText, Got::Storage(Err(_))) => self.fail_key(app, UPLOAD_FAILED_TITLE, UPLOAD_NO_BODY),
            (Step::ReadingCover, Got::Storage(Err(_))) => self.refuse_cover(app, UPLOAD_FAILED_TITLE, UPLOAD_NO_BODY),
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
            (Step::Cleanup, _) => {
                let fallback = self.shape_value(false, String::new(), self.name.clone(), String::new(), self.size, String::new(), String::new());
                Next::Done(Reply::Answer(Ok(self.final_reply.take().unwrap_or(fallback).to_value())))
            }
            _ => self.fail_key(app, UPLOAD_FAILED_TITLE, UPLOAD_FAILED_BODY),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::testing::{reply, store};

    fn app() -> App {
        App::new(
            "https://api.test/api/v1",
            |_| "key".to_string(),
            crate::shared::infra::expo::Expo {
                project_id: "p".into(),
                development: true,
            },
        )
    }

    fn delete_of(next: Next) -> serde_json::Value {
        match next {
            Next::Need(Need::Native(request)) => serde_json::from_slice(&request.body).unwrap(),
            _ => panic!("expected deleteTemp"),
        }
    }

    #[test]
    fn the_picked_copy_goes_after_the_upload_ends_and_the_reply_is_kept() {
        let mut app = app();
        let mut store = store(&[]);
        let path = "app:/tmp/picked/1.txt";
        let results = [Got::Storage(Ok(json!({ "base64": "" }))), Got::Storage(Err("gone".into()))];
        for result in results {
            let mut upload = DropPicked::after(Upload::new(path, "a.txt", "text/plain", 2.0, "B".into()));
            let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
            assert_eq!(
                delete_of(upload.step(&mut app, &mut store, 0.0, result)),
                json!({ "op": "deleteTemp", "path": path })
            );
            let Next::Done(Reply::Answer(Ok(value))) = upload.step(&mut app, &mut store, 0.0, Got::Start) else {
                panic!("expected the upload reply")
            };
            assert!(!shapes::CodeUpload::from_value(&value).unwrap().ok);
        }
    }

    #[test]
    fn only_a_picked_copy_is_dropped() {
        let mut app = app();
        let mut store = store(&[]);
        let picked = "app:/tmp/picked/2.heic";
        let call = delete_of(DropPicked::only(picked).step(&mut app, &mut store, 0.0, Got::Start));
        assert_eq!(call, json!({ "op": "deleteTemp", "path": picked }));
        assert!(matches!(
            DropPicked::only(picked).step(&mut app, &mut store, 0.0, Got::Storage(Err("x".into()))),
            Next::Done(_)
        ));
        let other = DropPicked::only("app:/data/drafts/a").step(&mut app, &mut store, 0.0, Got::Start);
        assert!(matches!(other, Next::Done(_)));
    }

    #[test]
    fn a_file_over_10_mib_is_refused_before_it_is_read() {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.png", "a.png", "image/png", MAX_ATTACHMENT_BYTES + 1.0, "B".into());
        let next = upload.step(&mut app, &mut store, 0.0, Got::Start);
        match next {
            Next::Done(Reply::Answer(Ok(value))) => {
                let shape = shapes::CodeUpload::from_value(&value).unwrap();
                assert!(!shape.ok);
                assert_eq!(shape.error_title, "10MB까지 올릴 수 있어요");
            }
            _ => panic!("expected a refusal"),
        }
    }

    #[test]
    fn empty_bytes_are_refused_before_the_post() {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.txt", "a.txt", "text/plain", 0.0, "B".into());
        let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
        let next = upload.step(&mut app, &mut store, 0.0, Got::Storage(Ok(json!({ "base64": "" }))));
        match next {
            Next::Done(Reply::Answer(Ok(value))) => {
                let shape = shapes::CodeUpload::from_value(&value).unwrap();
                assert!(!shape.ok);
                assert_eq!(shape.error_title, "파일을 올리지 못했어요");
            }
            _ => panic!("expected a refusal"),
        }
    }

    #[test]
    fn a_file_that_cannot_be_read_asks_to_try_again() {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.txt", "a.txt", "text/plain", 2.0, "B".into());
        let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
        let Next::Done(Reply::Answer(Ok(value))) = upload.step(&mut app, &mut store, 0.0, Got::Storage(Err("gone".into()))) else {
            panic!("expected an upload reply");
        };
        let shape = shapes::CodeUpload::from_value(&value).unwrap();
        assert_eq!((shape.ok, shape.error_body.as_str()), (false, "다시 시도해 주세요."));
    }

    #[test]
    fn a_read_file_is_posted_as_one_multipart_file_part() {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.txt", "a.txt", "text/plain", 2.0, "B".into());
        let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
        let next = upload.step(&mut app, &mut store, 0.0, Got::Storage(Ok(json!({ "base64": "aGk" }))));
        assert!(matches!(next, Next::Need(_)), "expected an upload request");
    }

    #[test]
    fn the_upload_reply_keeps_the_server_id_name_kind_and_size() {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.txt", "a.txt", "text/plain", 2.0, "B".into());
        let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
        let _ = upload.step(&mut app, &mut store, 0.0, Got::Storage(Ok(json!({ "base64": "aGk" }))));
        let body = json!({ "data": { "id": "att-1", "name": "a.txt", "mediaType": "text/plain", "kind": "text", "sizeBytes": 2, "createdAt": "now" } });
        let next = upload.step(
            &mut app,
            &mut store,
            0.0,
            Got::Api(Ok(match reply(201, body) {
                exact_runner::Outcome::Response(response) => response,
                _ => unreachable!(),
            })),
        );
        match next {
            Next::Done(Reply::Answer(Ok(value))) => {
                let shape = shapes::CodeUpload::from_value(&value).unwrap();
                assert!(shape.ok);
                assert_eq!(
                    (shape.id.as_str(), shape.name.as_str(), shape.kind.as_str(), shape.size),
                    ("att-1", "a.txt", "text", 2.0)
                );
            }
            _ => panic!("expected an upload reply"),
        }
    }

    #[test]
    fn an_unreadable_source_uses_the_code_text() {
        let failure = ApiFailure {
            kind: crate::shared::api::errors::ErrorKind::Invalid,
            status: 422,
            code: "UNREADABLE_SOURCE".into(),
            message: "no text".into(),
            user_message: None,
            details: json!({ "field": "file", "textQuality": "UNREADABLE" }).as_object().cloned(),
        };
        let upload = Upload::new("app:/tmp/picked/1.pdf", "a.pdf", "application/pdf", 2.0, "B".into());
        match upload.failure(&app(), &failure) {
            Next::Done(Reply::Answer(Ok(value))) => {
                let shape = shapes::CodeUpload::from_value(&value).unwrap();
                assert!(!shape.ok);
                assert_eq!(shape.error_title, "글자를 읽을 수 없는 파일이에요");
                assert_eq!(shape.error_body, "글자를 선택할 수 있는 PDF나 텍스트 파일로 올려 주세요.");
            }
            _ => panic!("expected a failure"),
        }
    }

    #[test]
    fn upload_errors_map_to_their_korean_text() {
        let failure = |status, reason: Option<&str>| ApiFailure {
            kind: crate::shared::api::errors::ErrorKind::Invalid,
            status,
            code: "ERR".into(),
            message: String::new(),
            user_message: None,
            details: reason.map(|r| json!({ "reason": r }).as_object().cloned().unwrap()),
        };
        let upload = Upload::new("app:/tmp/picked/1.txt", "a.txt", "text/plain", 2.0, "B".into());
        let app = app();
        let title = |f: &ApiFailure| match upload.failure(&app, f) {
            Next::Done(Reply::Answer(Ok(value))) => shapes::CodeUpload::from_value(&value).unwrap().error_title,
            _ => panic!("expected a failure"),
        };
        assert_eq!(title(&failure(415, None)), "올릴 수 없는 파일이에요");
        assert_eq!(title(&failure(413, None)), "10MB까지 올릴 수 있어요");
        assert_eq!(title(&failure(413, Some("UPLOAD_QUOTA"))), "파일을 더 올릴 수 없어요");
        assert_eq!(title(&failure(400, None)), "파일을 올리지 못했어요");
        assert_eq!(title(&failure(500, None)), "파일을 올리지 못했어요");
    }
}

#[cfg(test)]
mod scan_tests {
    use super::*;
    use crate::shared::testing::{reply, store};
    use exact_runner::Outcome;

    fn app() -> App {
        App::new(
            "https://api.test/api/v1",
            |_| "key".to_string(),
            crate::shared::infra::expo::Expo {
                project_id: "p".into(),
                development: true,
            },
        )
    }

    fn native(value: serde_json::Value) -> Got {
        Got::Native(Outcome::Response(exact_runner::Response {
            status: 200,
            headers: vec![],
            body: value.to_string().into_bytes(),
        }))
    }

    fn storage(bytes: &[u8]) -> Got {
        Got::Storage(Ok(json!({ "base64": exact_runner::agent::base64(bytes) })))
    }

    fn api_bytes(next: Next) -> (String, Vec<u8>) {
        match next {
            Next::Need(need) => (
                crate::features::code::api::path_of(&need).unwrap_or_default().to_string(),
                crate::features::code::api::body_of(&need).unwrap_or_default().to_vec(),
            ),
            _ => panic!("expected an API request"),
        }
    }

    fn body_text(bytes: &[u8]) -> String {
        String::from_utf8_lossy(bytes).to_string()
    }

    #[test]
    fn a_word_file_is_refused_before_any_request() {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new(
            "app:/tmp/picked/1.docx",
            "a.docx",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            3.0,
            "B".into(),
        );
        match upload.step(&mut app, &mut store, 0.0, Got::Start) {
            Next::Done(Reply::Answer(Ok(value))) => {
                let shape = shapes::CodeUpload::from_value(&value).unwrap();
                assert!(!shape.ok);
                assert_eq!(shape.error_body, "Code에서는 Word 파일을 읽을 수 없어요. PDF, 사진, 텍스트 파일로 올려 주세요.");
            }
            _ => panic!("expected a refusal"),
        }
    }

    #[test]
    fn a_text_file_with_a_number_uploads_the_masked_text_under_the_same_name() {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.txt", "a.txt", "text/plain", 30.0, "B".into());
        let _ = upload.step(&mut app, &mut store, 1_797_916_800_000.0, Got::Start);
        let original = "주민번호 900101-1234567".as_bytes();
        let next = upload.step(&mut app, &mut store, 1_797_916_800_000.0, storage(original));
        let (path, body) = api_bytes(next);
        let text = body_text(&body);
        assert_eq!(path, "code/attachments");
        assert!(text.contains("a.txt"));
        assert!(text.contains("주민번호 900101-1******"));
        assert!(!text.contains("1234567"));
    }

    const NOW: f64 = 1_797_916_800_000.0;

    fn send_text(bytes: &[u8]) -> Next {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.txt", "a.txt", "text/plain", bytes.len() as f64, "B".into());
        let _ = upload.step(&mut app, &mut store, NOW, Got::Start);
        upload.step(&mut app, &mut store, NOW, storage(bytes))
    }

    fn sent(bytes: &[u8], expected: &[u8]) -> bool {
        api_bytes(send_text(bytes)).1.windows(expected.len()).any(|window| window == expected)
    }

    fn utf16(text: &str, little: bool) -> Vec<u8> {
        std::iter::once(0xFEFF)
            .chain(text.encode_utf16())
            .flat_map(|unit| if little { unit.to_le_bytes() } else { unit.to_be_bytes() })
            .collect()
    }

    const EUC_KR_WORDS: &[u8] = &[0xC8, 0xB8, 0xC0, 0xC7, 0xB7, 0xCF];

    #[test]
    fn a_utf8_korean_text_goes_as_it_is() {
        assert!(sent("회의록".as_bytes(), "회의록".as_bytes()));
    }

    #[test]
    fn a_utf16_text_with_a_number_goes_as_masked_utf8() {
        for little in [true, false] {
            let (_, body) = api_bytes(send_text(&utf16("주민번호 900101-1234567", little)));
            let text = body_text(&body);
            assert!(text.contains("\r\n\r\n주민번호 900101-1******\r\n"), "{text}");
            assert!(!text.contains("1234567"));
        }
    }

    #[test]
    fn a_utf16_text_without_a_number_keeps_its_bytes() {
        for little in [true, false] {
            let bytes = utf16("회의록", little);
            assert!(sent(&bytes, &bytes));
        }
    }

    #[test]
    fn another_encoding_without_a_number_keeps_its_bytes() {
        assert!(sent(EUC_KR_WORDS, EUC_KR_WORDS));
    }

    #[test]
    fn another_encoding_with_a_number_is_refused_without_a_request() {
        let bytes = [EUC_KR_WORDS, b" 900101-1234567"].concat();
        let Next::Done(Reply::Answer(Ok(value))) = send_text(&bytes) else {
            panic!("expected a refusal")
        };
        let shape = shapes::CodeUpload::from_value(&value).unwrap();
        assert_eq!((shape.ok, shape.error_title.as_str()), (false, "글자를 읽을 수 없는 파일이에요"));
    }

    fn unmarked_utf16(text: &str, little: bool) -> Vec<u8> {
        utf16(text, little).split_off(2)
    }

    #[test]
    fn an_unmarked_utf16_text_with_a_number_is_refused_without_a_request() {
        for little in [true, false] {
            let Next::Done(Reply::Answer(Ok(value))) = send_text(&unmarked_utf16("주민번호 900101-1234567", little)) else {
                panic!("little {little}: expected a refusal")
            };
            let shape = shapes::CodeUpload::from_value(&value).unwrap();
            assert_eq!((shape.ok, shape.error_title.as_str()), (false, "글자를 읽을 수 없는 파일이에요"));
        }
    }

    #[test]
    fn an_unmarked_utf16_text_without_a_number_keeps_its_bytes() {
        for little in [true, false] {
            let bytes = unmarked_utf16("회의록 2026", little);
            assert!(sent(&bytes, &bytes));
        }
    }

    #[test]
    fn a_readable_pdf_without_a_number_uploads_the_pdf() {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.pdf", "a.pdf", "application/pdf", 3.0, "B".into());
        let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
        let next = upload.step(
            &mut app,
            &mut store,
            0.0,
            native(json!({
                "ok": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 100, "picture": false, "text": "회의록"}],
            })),
        );
        assert!(matches!(next, Next::Need(Need::Storage("fs.readFile", _))));
        let pdf = b"%PDF-1.4 made up";
        let next = upload.step(&mut app, &mut store, 0.0, storage(pdf));
        let (_, body) = api_bytes(next);
        assert!(body.windows(pdf.len()).any(|window| window == pdf));
    }

    #[test]
    fn a_readable_pdf_with_a_picture_number_uploads_text_and_never_the_pdf() {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.pdf", "a.pdf", "application/pdf", 3.0, "B".into());
        let _ = upload.step(&mut app, &mut store, 1_797_916_800_000.0, Got::Start);
        let next = upload.step(
            &mut app,
            &mut store,
            1_797_916_800_000.0,
            native(json!({
                "ok": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 100, "picture": true, "text": "회의록"}],
            })),
        );
        assert!(matches!(next, Next::Need(Need::Native(_))));
        let next = upload.step(
            &mut app,
            &mut store,
            1_797_916_800_000.0,
            native(json!({
                "ok": true,
                "scan": false,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 100, "picture": true, "scanned": false, "blank": false, "text": "주민번호 900101-1234567"}],
            })),
        );
        let (_, body) = api_bytes(next);
        let text = body_text(&body);
        assert!(text.contains("a.txt"));
        assert!(text.contains("주민번호 900101-1******"));
        assert!(!text.contains("%PDF"));
        assert!(!text.contains("1234567"));
    }

    #[test]
    fn a_readable_pdf_with_a_picture_without_a_number_stays_a_pdf() {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.pdf", "a.pdf", "application/pdf", 3.0, "B".into());
        let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
        let _ = upload.step(
            &mut app,
            &mut store,
            0.0,
            native(json!({
                "ok": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 100, "picture": true, "text": "회의록"}],
            })),
        );
        let next = upload.step(
            &mut app,
            &mut store,
            0.0,
            native(json!({
                "ok": true,
                "scan": false,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 100, "picture": true, "scanned": false, "blank": false, "text": "회의록"}],
            })),
        );
        assert!(matches!(next, Next::Need(Need::Storage("fs.readFile", _))));
    }

    #[test]
    fn a_scan_without_a_number_still_uploads_text() {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.pdf", "a.pdf", "application/pdf", 3.0, "B".into());
        let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
        let _ = upload.step(
            &mut app,
            &mut store,
            0.0,
            native(json!({
                "ok": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true, "text": ""}],
            })),
        );
        let next = upload.step(
            &mut app,
            &mut store,
            0.0,
            native(json!({
                "ok": true,
                "scan": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true, "scanned": true, "blank": false, "text": "지난주 회의에서 정한 일정과 담당자를 정리한 기록"}],
            })),
        );
        let (_, body) = api_bytes(next);
        let text = body_text(&body);
        assert!(text.contains("a.txt"));
        assert!(!text.contains("%PDF"));
    }

    #[test]
    fn a_scan_with_fewer_than_20_readable_characters_is_refused_without_a_request() {
        for (count, uploads) in [(0, false), (19, false), (20, true)] {
            let mut app = app();
            let mut store = store(&[]);
            let mut upload = Upload::new("app:/tmp/picked/1.pdf", "a.pdf", "application/pdf", 3.0, "B".into());
            let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
            let _ = upload.step(
                &mut app,
                &mut store,
                0.0,
                native(json!({"ok": true, "pageCount": 1, "pages": [{"index": 0, "chars": 0, "picture": true, "text": ""}]})),
            );
            let text = format!(" \n{}", "가".repeat(count));
            let next = upload.step(
                &mut app,
                &mut store,
                0.0,
                native(json!({"ok": true, "scan": true, "pageCount": 1, "pages": [{"index": 0, "text": text}]})),
            );
            if uploads {
                assert_eq!(api_bytes(next).0, "code/attachments");
                continue;
            }
            let Next::Done(Reply::Answer(Ok(value))) = next else {
                panic!("{count} characters: expected a refusal")
            };
            let shape = shapes::CodeUpload::from_value(&value).unwrap();
            assert_eq!((shape.ok, shape.error_title.as_str()), (false, "글자를 읽을 수 없는 파일이에요"));
        }
    }

    #[test]
    fn a_blank_page_between_text_pages_is_not_a_scan() {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.pdf", "a.pdf", "application/pdf", 3.0, "B".into());
        let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
        let _ = upload.step(
            &mut app,
            &mut store,
            0.0,
            native(json!({
                "ok": true,
                "pageCount": 3,
                "pages": [
                    {"index": 0, "chars": 100, "picture": false, "text": "가"},
                    {"index": 1, "chars": 0, "picture": false, "text": ""},
                    {"index": 2, "chars": 100, "picture": false, "text": "나"}
                ],
            })),
        );
        let next = upload.step(
            &mut app,
            &mut store,
            0.0,
            native(json!({
                "ok": true,
                "scan": false,
                "pageCount": 3,
                "pages": [
                    {"index": 0, "chars": 100, "picture": false, "scanned": false, "blank": false, "text": "가"},
                    {"index": 1, "chars": 0, "picture": false, "scanned": false, "blank": true, "text": ""},
                    {"index": 2, "chars": 100, "picture": false, "scanned": false, "blank": false, "text": "나"}
                ],
            })),
        );
        assert!(matches!(next, Next::Need(Need::Storage("fs.readFile", _))));
    }

    #[test]
    fn a_photo_with_a_number_uploads_only_the_covered_pixels() {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.png", "a.png", "image/png", 3.0, "B".into());
        let _ = upload.step(&mut app, &mut store, 1_797_916_800_000.0, Got::Start);
        let next = upload.step(
            &mut app,
            &mut store,
            1_797_916_800_000.0,
            native(json!({
                "ok": true,
                "pieces": [
                    {"index": 0, "text": "주민등록번호 900101-1234567", "box": [0.1, 0.6, 0.4, 0.1]}
                ],
                "width": 100,
                "height": 100,
            })),
        );
        let Next::Need(Need::Native(request)) = next else {
            panic!("expected coverPhoto")
        };
        let call: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
        assert_eq!(call["op"], "coverPhoto");
        assert_eq!(call["cover"], json!([0]));
        let next = upload.step(
            &mut app,
            &mut store,
            1_797_916_800_000.0,
            native(json!({"ok": true, "path": "app:/tmp/picked/cover-1.png", "type": "png", "width": 100, "height": 100})),
        );
        assert!(matches!(next, Next::Need(Need::Storage("fs.readFile", _))));
        let covered = b"COVERED PIXELS";
        let next = upload.step(&mut app, &mut store, 1_797_916_800_000.0, storage(covered));
        let (_, body) = api_bytes(next);
        assert!(body.windows(covered.len()).any(|window| window == covered));
    }

    #[test]
    fn a_covered_photo_that_cannot_be_read_is_deleted_before_the_refusal() {
        for read in [Got::Storage(Err("gone".into())), storage(b"")] {
            let mut app = app();
            let mut store = store(&[]);
            let mut upload = Upload::new("app:/tmp/picked/1.png", "a.png", "image/png", 3.0, "B".into());
            let _ = upload.step(&mut app, &mut store, NOW, Got::Start);
            let _ = upload.step(
                &mut app,
                &mut store,
                NOW,
                native(json!({"ok": true, "pieces": [{"index": 0, "text": "900101-1234567", "box": [0.1, 0.6, 0.4, 0.1]}]})),
            );
            let _ = upload.step(
                &mut app,
                &mut store,
                NOW,
                native(json!({"ok": true, "path": "app:/tmp/picked/cover-1.png", "type": "png"})),
            );
            let Next::Need(Need::Native(request)) = upload.step(&mut app, &mut store, NOW, read) else {
                panic!("expected deleteTemp")
            };
            let call: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
            assert_eq!(call, json!({"op": "deleteTemp", "path": "app:/tmp/picked/cover-1.png"}));
            let Next::Done(Reply::Answer(Ok(value))) = upload.step(&mut app, &mut store, NOW, native(json!({"ok": true}))) else {
                panic!("expected the refusal")
            };
            let shape = shapes::CodeUpload::from_value(&value).unwrap();
            assert_eq!(
                (shape.ok, shape.error_title.as_str(), shape.error_body.as_str()),
                (false, "파일을 올리지 못했어요", "다시 시도해 주세요.")
            );
        }
    }

    fn read_photo(name: &str, frames: u64, text: &str) -> (Upload, Next) {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1", name, "image/gif", 3.0, "B".into());
        let _ = upload.step(&mut app, &mut store, NOW, Got::Start);
        let next = upload.step(
            &mut app,
            &mut store,
            NOW,
            native(json!({"ok": true, "frames": frames, "pieces": [{"index": 0, "text": text, "box": [0.1, 0.6, 0.4, 0.1]}]})),
        );
        (upload, next)
    }

    fn send_cover(upload: &mut Upload, kind: &str) -> String {
        let mut app = app();
        let mut store = store(&[]);
        let _ = upload.step(
            &mut app,
            &mut store,
            NOW,
            native(json!({"ok": true, "path": "app:/tmp/picked/cover-1", "type": kind})),
        );
        let (_, body) = api_bytes(upload.step(&mut app, &mut store, NOW, storage(b"FIRST FRAME")));
        body_text(&body)
    }

    #[test]
    fn a_moving_picture_without_a_number_uploads_only_its_first_frame() {
        let (mut upload, next) = read_photo("photo.gif", 3, "회의록");
        let Next::Need(Need::Native(request)) = next else {
            panic!("expected coverPhoto")
        };
        let call: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
        assert_eq!((&call["firstFrame"], &call["cover"]), (&json!(true), &serde_json::Value::Null));
        let body = send_cover(&mut upload, "png");
        assert!(body.contains("filename=\"photo.png\"") && body.contains("FIRST FRAME"));
    }

    #[test]
    fn a_still_picture_without_a_number_uploads_the_original() {
        let (_, next) = read_photo("photo.gif", 1, "회의록");
        assert!(matches!(next, Next::Need(Need::Storage("fs.readFile", _))));
    }

    #[test]
    fn a_covered_picture_sent_as_png_gets_a_png_name() {
        for (name, kind, sent) in [
            ("photo.gif", "png", "photo.png"),
            ("photo.webp", "png", "photo.png"),
            ("photo.jpg", "jpeg", "photo.jpg"),
        ] {
            let (mut upload, _) = read_photo(name, 1, "900101-1234567");
            assert!(send_cover(&mut upload, kind).contains(&format!("filename=\"{sent}\"")), "{name}");
        }
    }

    #[test]
    fn a_covered_photo_that_is_too_big_is_deleted_and_not_sent() {
        let mut app = app();
        let mut store = store(&[]);
        let (mut upload, _) = read_photo("photo.gif", 1, "900101-1234567");
        let _ = upload.step(
            &mut app,
            &mut store,
            NOW,
            native(json!({"ok": true, "path": "app:/tmp/picked/cover-1.png", "type": "png"})),
        );
        let big = vec![0; MAX_ATTACHMENT_BYTES as usize + 1];
        let Next::Need(Need::Native(request)) = upload.step(&mut app, &mut store, NOW, storage(&big)) else {
            panic!("expected deleteTemp")
        };
        let call: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
        assert_eq!(call, json!({"op": "deleteTemp", "path": "app:/tmp/picked/cover-1.png"}));
        let Next::Done(Reply::Answer(Ok(value))) = upload.step(&mut app, &mut store, NOW, native(json!({"ok": true}))) else {
            panic!("expected the refusal")
        };
        let shape = shapes::CodeUpload::from_value(&value).unwrap();
        assert_eq!(
            (shape.ok, shape.error_title, shape.error_body),
            (false, app_text(&app, UPLOAD_TOO_BIG_TITLE, &[]), app_text(&app, UPLOAD_TOO_BIG_BODY, &[]))
        );
    }

    fn notice_of(upload: &mut Upload) -> String {
        let mut app = app();
        let mut store = store(&[]);
        let body = json!({ "data": { "id": "att-1", "name": "a", "mediaType": "text/plain", "kind": "text", "sizeBytes": 2, "createdAt": "now" } });
        let exact_runner::Outcome::Response(response) = reply(201, body) else {
            unreachable!()
        };
        let mut next = upload.step(&mut app, &mut store, NOW, Got::Api(Ok(response)));
        if matches!(next, Next::Need(Need::Native(_))) {
            next = upload.step(&mut app, &mut store, NOW, native(json!({"ok": true})));
        }
        let Next::Done(Reply::Answer(Ok(value))) = next else {
            panic!("expected an upload reply")
        };
        shapes::CodeUpload::from_value(&value).unwrap().notice
    }

    fn scanned_pdf(text: &str) -> Upload {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.pdf", "a.pdf", "application/pdf", 3.0, "B".into());
        let _ = upload.step(&mut app, &mut store, NOW, Got::Start);
        let pages = json!({"ok": true, "scan": true, "pageCount": 1, "pages": [{"index": 0, "chars": 0, "picture": true, "text": text}]});
        let _ = upload.step(&mut app, &mut store, NOW, native(pages.clone()));
        let _ = upload.step(&mut app, &mut store, NOW, native(pages));
        upload
    }

    #[test]
    fn a_covered_photo_says_that_a_number_was_hidden() {
        let (mut upload, _) = read_photo("a.png", 1, "900101-1234567");
        send_cover(&mut upload, "png");
        assert_eq!(notice_of(&mut upload), "사진에서 주민등록번호를 가렸어요.");
    }

    #[test]
    fn a_pdf_with_a_number_says_that_it_was_hidden() {
        let mut upload = scanned_pdf("주민번호 900101-1234567 확인 바랍니다 오늘 회의");
        assert_eq!(notice_of(&mut upload), "주민등록번호를 가리고 글자만 저장했어요.");
    }

    #[test]
    fn a_text_file_with_a_number_says_that_it_was_hidden() {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.txt", "a.txt", "text/plain", 2.0, "B".into());
        let _ = upload.step(&mut app, &mut store, NOW, Got::Start);
        let _ = upload.step(&mut app, &mut store, NOW, storage("900101-1234567".as_bytes()));
        assert_eq!(notice_of(&mut upload), "주민등록번호를 가리고 글자만 저장했어요.");
    }

    #[test]
    fn a_scan_without_a_number_says_nothing() {
        let mut upload = scanned_pdf("회의록 정리본입니다 다음 주 일정과 담당자를 확인해 주세요");
        assert_eq!(notice_of(&mut upload), "");
    }

    #[test]
    fn a_first_frame_without_a_number_says_nothing() {
        let (mut upload, _) = read_photo("a.gif", 3, "회의록");
        send_cover(&mut upload, "png");
        assert_eq!(notice_of(&mut upload), "");
    }

    fn cancel(app: &mut App, id: &str) -> Next {
        CancelReading { id: id.into() }.step(app, &mut store(&[]), NOW, Got::Start)
    }

    fn ends_silently(next: Next) {
        let Next::Done(Reply::Answer(Ok(value))) = next else {
            panic!("expected the end without a request")
        };
        let shape = shapes::CodeUpload::from_value(&value).unwrap();
        assert_eq!((shape.ok, shape.error_title.as_str(), shape.error_body.as_str()), (false, "", ""));
    }

    #[test]
    fn a_reading_cancelled_during_pdf_text_or_scan_sends_nothing() {
        let info = json!({"ok": true, "pageCount": 1, "pages": [{"index": 0, "chars": 0, "picture": true, "text": ""}]});
        for during_scan in [false, true] {
            let mut app = app();
            let mut store = store(&[]);
            let mut upload = Upload::new("app:/tmp/picked/1.pdf", "a.pdf", "application/pdf", 3.0, "B".into()).reading("r1");
            let _ = upload.step(&mut app, &mut store, NOW, Got::Start);
            if during_scan {
                let _ = upload.step(&mut app, &mut store, NOW, native(info.clone()));
            }
            let Next::Need(Need::Native(request)) = cancel(&mut app, "r1") else {
                panic!("expected cancelScan")
            };
            let call: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
            assert_eq!(call, json!({"op": "cancelScan", "id": "r1"}));
            ends_silently(upload.step(&mut app, &mut store, NOW, native(json!({"ok": false, "error": "cancelled"}))));
            assert!(matches!(cancel(&mut app, "r1"), Next::Done(_)));
        }
    }

    #[test]
    fn a_cancel_between_reading_and_sending_stops_the_upload() {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.txt", "a.txt", "text/plain", 2.0, "B".into()).reading("r1");
        let _ = upload.step(&mut app, &mut store, NOW, Got::Start);
        let _ = cancel(&mut app, "r1");
        ends_silently(upload.step(&mut app, &mut store, NOW, storage(b"hi")));
        assert!(!app.code().reading_cancelled("r1"));
    }

    #[test]
    fn a_cancel_after_a_covered_photo_deletes_it_and_sends_nothing() {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.png", "a.png", "image/png", 3.0, "B".into()).reading("r1");
        let _ = upload.step(&mut app, &mut store, NOW, Got::Start);
        let _ = upload.step(
            &mut app,
            &mut store,
            NOW,
            native(json!({"ok": true, "pieces": [{"index": 0, "text": "900101-1234567", "box": [0.1, 0.6, 0.4, 0.1]}]})),
        );
        let _ = cancel(&mut app, "r1");
        let Next::Need(Need::Native(request)) = upload.step(
            &mut app,
            &mut store,
            NOW,
            native(json!({"ok": true, "path": "app:/tmp/picked/cover-1.png", "type": "png"})),
        ) else {
            panic!("expected deleteTemp")
        };
        let call: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
        assert_eq!(call, json!({"op": "deleteTemp", "path": "app:/tmp/picked/cover-1.png"}));
        ends_silently(upload.step(&mut app, &mut store, NOW, native(json!({"ok": true}))));
    }

    #[test]
    fn a_photo_without_a_number_uploads_the_original() {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.png", "a.png", "image/png", 3.0, "B".into());
        let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
        let next = upload.step(
            &mut app,
            &mut store,
            0.0,
            native(json!({
                "ok": true,
                "pieces": [{"index": 0, "text": "회의록", "box": [0.1, 0.6, 0.4, 0.1]}],
                "width": 100,
                "height": 100,
            })),
        );
        assert!(matches!(next, Next::Need(Need::Storage("fs.readFile", _))));
        let original = b"ORIGINAL PIXELS";
        let next = upload.step(&mut app, &mut store, 0.0, storage(original));
        let (_, body) = api_bytes(next);
        assert!(body.windows(original.len()).any(|window| window == original));
    }
}
