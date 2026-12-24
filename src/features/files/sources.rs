use exact_runner::{Outcome, Request, Store, Value};
use serde_json::json;
use unicode_normalization::UnicodeNormalization;

use super::api::{device_upload_need, document, download, upload_need};
use super::constants::{PDF_FORMAT, PHOTO_ON, SOURCE_UPLOAD_KIND};
use super::utils::{api_path_of, mime_of, upload_name};

use crate::app::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::app::App;
use crate::features::auth::{PREVIEW_DIR, SHARE_DIR};
use crate::features::files::api::{created_id, title_of};
use crate::features::files::{file_name_of, pdf_name, refusal_of, share_error_of, upload_failure_of, Picked, ShareKind, UploadPurpose};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::ApiFailure;
use crate::shared::infra::language::app_language;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::resident_number::mask_resident_numbers;
use crate::shared::utils::text::encode_uri_component;

pub const SCAN_TOPIC: &str = "scan.progress";
const MIN_READABLE_CHARS: f64 = 20.0;
const MAX_SCAN_PAGES: usize = 20;
const MAX_DEVICE_TEXT_CHARS: usize = 100_000;

#[derive(Debug, Default)]
pub struct Shared {
    pub(super) last: Option<String>,
    pub(super) preview: Option<String>,
    count: u64,
}

pub(super) fn base36(mut n: u64) -> String {
    let mut digits = vec![];
    loop {
        digits.push(std::char::from_digit((n % 36) as u32, 36).unwrap_or('0'));
        n /= 36;
        if n == 0 {
            break;
        }
    }
    digits.iter().rev().collect()
}

impl Shared {
    fn slot(&mut self, preview: bool) -> &mut Option<String> {
        if preview {
            &mut self.preview
        } else {
            &mut self.last
        }
    }

    pub fn next_id(&mut self, now: f64) -> String {
        let id = format!("{}{}", base36(now.max(0.0) as u64), base36(self.count));
        self.count += 1;
        id
    }
}

fn answer(v: impl ContractValue) -> Next {
    Next::Done(Reply::Answer(Ok(v.to_value())))
}

fn storage(op: &'static str, path: &str) -> Next {
    Next::Need(Need::Storage(op, json!({ "path": path })))
}

fn share_kind(kind: &str) -> Option<ShareKind> {
    Some(match kind {
        "artifact" => ShareKind::Artifact,
        "source" => ShareKind::Source,
        "profile" => ShareKind::Profile,
        "document" => ShareKind::Document,
        _ => return None,
    })
}

struct Download {
    path: String,
    query: Vec<(String, String)>,
    name: String,
    target: String,
}

enum SaveStep {
    Start,
    Head,
    DropFile(Download),
    DropFolder(Download),
    Root(Download),
    Folder(Download),
    Get(Download),
}

pub struct Save {
    kind: String,
    reference: String,
    name: String,
    photo: bool,
    preview: bool,
    step: SaveStep,
}

impl Save {
    pub fn new(kind: &str, reference: &str, name: &str, photo: bool) -> Save {
        Save {
            kind: kind.into(),
            reference: reference.into(),
            name: name.into(),
            photo,
            preview: false,
            step: SaveStep::Start,
        }
    }

    pub fn for_preview(mut self) -> Save {
        self.preview = true;
        self
    }

    fn failed(&self, app: &App, code: &str) -> Next {
        let notice = share_error_of(app_language(app), share_kind(&self.kind).unwrap_or(ShareKind::Source), code);
        answer(shapes::SavedFile {
            ok: false,
            path: String::new(),
            name: self.name.clone(),
            error_title: notice.title,
            error_body: notice.body,
        })
    }

    fn download(&mut self, app: &mut App, now: f64, path: String, query: Vec<(String, String)>, name: String) -> Next {
        let mut d = Download {
            path,
            query,
            name: file_name_of(&name),
            target: String::new(),
        };
        let files = &mut app.library().files;
        if let Some(last) = files.slot(self.preview).clone() {
            d.target = last.clone();
            self.step = SaveStep::DropFile(d);
            return storage("fs.rm", &last);
        }
        self.root(app, now, d)
    }

    fn root(&mut self, app: &mut App, now: f64, mut d: Download) -> Next {
        let dir = if self.preview { PREVIEW_DIR } else { SHARE_DIR };
        d.target = format!("{dir}/{}", app.library().files.next_id(now));
        self.step = SaveStep::Root(d);
        storage("fs.mkdir", dir)
    }
}

impl Flow for Save {
    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        match std::mem::replace(&mut self.step, SaveStep::Start) {
            SaveStep::Start => match share_kind(&self.kind) {
                None => self.failed(app, ""),
                Some(ShareKind::Artifact) => match api_path_of(&self.reference, &app.auth.base) {
                    Some((path, query)) => self.download(app, now, path, query, self.name.clone()),
                    None => self.failed(app, ""),
                },
                Some(ShareKind::Source) => self.download(
                    app,
                    now,
                    format!("sources/{}/content", encode_uri_component(&self.reference)),
                    vec![],
                    self.name.clone(),
                ),
                Some(ShareKind::Profile) => {
                    let query = if self.photo {
                        vec![("photo".to_string(), PHOTO_ON.to_string())]
                    } else {
                        vec![]
                    };
                    self.download(app, now, "me/profile/pdf".into(), query, pdf_name(&self.name))
                }
                Some(ShareKind::Document) => {
                    self.step = SaveStep::Head;
                    document(&self.reference)
                }
            },
            SaveStep::Head => match data_of(got) {
                Err(f) => self.failed(app, &f.code),
                Ok(doc) => {
                    let doc = doc.unwrap_or_default();
                    let id = |key: &str| doc.get(key).filter(|v| !v.is_null());
                    let version = id("finalizedVersionId")
                        .or_else(|| id("latestVersionId"))
                        .and_then(|v| v.as_str())
                        .unwrap_or_default();
                    if version.is_empty() {
                        return self.failed(app, "");
                    }
                    let path = format!(
                        "documents/{}/versions/{}/export",
                        encode_uri_component(&self.reference),
                        encode_uri_component(version)
                    );
                    let title = title_of(&doc);
                    let name = pdf_name(if self.name.is_empty() { title } else { &self.name });
                    self.download(app, now, path, vec![("format".into(), PDF_FORMAT.into())], name)
                }
            },
            SaveStep::DropFile(d) => {
                let folder = d.target.rsplit_once('/').map(|(f, _)| f.to_string()).unwrap_or_default();
                self.step = SaveStep::DropFolder(d);
                storage("fs.rm", &folder)
            }
            SaveStep::DropFolder(d) => self.root(app, now, d),
            SaveStep::Root(d) => {
                let folder = d.target.clone();
                self.step = SaveStep::Folder(d);
                storage("fs.mkdir", &folder)
            }
            SaveStep::Folder(mut d) => match got {
                Got::Storage(Err(_)) => self.failed(app, ""),
                _ => {
                    d.target = format!("{}/{}", d.target, d.name);
                    let next = download(d.path.clone(), std::mem::take(&mut d.query), d.target.clone());
                    self.step = SaveStep::Get(d);
                    next
                }
            },
            SaveStep::Get(d) => match got {
                Got::Api(Err(f)) => self.failed(app, &f.code),
                _ => {
                    *app.library().files.slot(self.preview) = Some(d.target.clone());
                    answer(shapes::SavedFile {
                        ok: true,
                        path: d.target,
                        name: d.name,
                        error_title: String::new(),
                        error_body: String::new(),
                    })
                }
            },
        }
    }
}

pub struct DropPreview {
    started: bool,
}

impl Flow for DropPreview {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, _got: Got) -> Next {
        let gone = app.library().files.preview.take();
        match gone.filter(|_| !self.started) {
            Some(path) => {
                self.started = true;
                let folder = path.rsplit_once('/').map(|(f, _)| f.to_string()).unwrap_or(path);
                storage("fs.rm", &folder)
            }
            None => answer(shapes::SavedFile {
                ok: true,
                path: String::new(),
                name: String::new(),
                error_title: String::new(),
                error_body: String::new(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UploadStep {
    Start,
    Info,
    Scan,
    Write,
    Send,
    CheckCancel,
    Clean,
    Done,
}

#[derive(Debug, Clone)]
struct DoneUpload {
    ok: bool,
    id: String,
    name: String,
    title: String,
    body: String,
    notice: String,
}

pub struct Upload {
    purpose: UploadPurpose,
    picked: Picked,
    id: String,
    step: UploadStep,
    body_path: Option<String>,
    text: String,
    found: bool,
    page_count: usize,
    device_upload: bool,
    final_reply: Option<DoneUpload>,
}

impl Upload {
    pub fn new(purpose: &str, picked: Picked) -> Upload {
        Upload {
            purpose: if purpose == "chat" { UploadPurpose::Chat } else { UploadPurpose::Material },
            picked,
            id: String::new(),
            step: UploadStep::Start,
            body_path: None,
            text: String::new(),
            found: false,
            page_count: 1,
            device_upload: false,
            final_reply: None,
        }
    }

    fn made(&self, done: DoneUpload) -> Reply {
        Reply::Answer(Ok(shapes::Uploaded {
            ok: done.ok,
            id: done.id,
            name: done.name,
            error_title: done.title,
            error_body: done.body,
            notice: done.notice,
        }
        .to_value()))
    }

    fn reply(&self, ok: bool, id: &str, title: String, body: String, notice: String) -> Next {
        Next::Done(self.made(DoneUpload {
            ok,
            id: id.into(),
            name: self.picked.name.clone(),
            title,
            body,
            notice,
        }))
    }

    fn failed_done(&self, language: &str, f: &ApiFailure) -> DoneUpload {
        let notice = upload_failure_of(language, f, self.purpose);
        DoneUpload {
            ok: false,
            id: String::new(),
            name: self.picked.name.clone(),
            title: notice.title,
            body: notice.body,
            notice: String::new(),
        }
    }

    fn unreadable_done(&self, app: &App) -> DoneUpload {
        let language = app_language(app);
        DoneUpload {
            ok: false,
            id: String::new(),
            name: self.picked.name.clone(),
            title: catalog_text(language, "files.unreadable.title", &[]),
            body: catalog_text(language, "files.unreadable.body", &[]),
            notice: String::new(),
        }
    }

    fn unreadable(&self, app: &App) -> Next {
        Next::Done(self.made(self.unreadable_done(app)))
    }

    fn too_long(&self, app: &App) -> Next {
        let language = app_language(app);
        Next::Done(self.made(DoneUpload {
            ok: false,
            id: String::new(),
            name: self.picked.name.clone(),
            title: catalog_text(language, "files.rejected.title", &[]),
            body: catalog_text(language, "files.scan.tooLong", &[]),
            notice: String::new(),
        }))
    }

    fn write_failed(&self, app: &App) -> Next {
        let language = app_language(app);
        Next::Done(self.made(DoneUpload {
            ok: false,
            id: String::new(),
            name: self.picked.name.clone(),
            title: catalog_text(language, "files.failed.title", &[]),
            body: catalog_text(language, "files.failed.retry", &[]),
            notice: String::new(),
        }))
    }

    fn page_limit_done(&self, app: &App, count: usize) -> DoneUpload {
        let language = app_language(app);
        let count = count.to_string();
        DoneUpload {
            ok: false,
            id: String::new(),
            name: self.picked.name.clone(),
            title: catalog_text(language, "files.rejected.title", &[]),
            body: catalog_text(language, "files.scan.pageLimit", &[("count", &count)]),
            notice: String::new(),
        }
    }

    fn page_limit(&self, app: &App, count: usize) -> Next {
        Next::Done(self.made(self.page_limit_done(app, count)))
    }

    fn cancelled_done(&self) -> DoneUpload {
        DoneUpload {
            ok: false,
            id: String::new(),
            name: self.picked.name.clone(),
            title: String::new(),
            body: String::new(),
            notice: String::new(),
        }
    }

    fn cancelled(&self) -> Next {
        Next::Done(self.made(self.cancelled_done()))
    }

    fn uploaded_from(&self, language: &str, made: Option<&serde_json::Value>, response_name: bool) -> DoneUpload {
        let id = created_id(made);
        let name = if response_name {
            made.and_then(|value| value.get("fileName"))
                .and_then(serde_json::Value::as_str)
                .filter(|name| !name.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| self.picked.name.clone())
        } else {
            self.picked.name.clone()
        };
        let removed = made.and_then(|value| value.get("originalRemovedReason")).and_then(serde_json::Value::as_str);
        let notice = if removed == Some("RESIDENT_NUMBER") {
            catalog_text(language, "files.scan.masked", &[])
        } else {
            String::new()
        };
        DoneUpload {
            ok: true,
            id,
            name,
            title: String::new(),
            body: String::new(),
            notice,
        }
    }
}

fn native_json(got: Got) -> Option<serde_json::Value> {
    match got {
        Got::Native(Outcome::Response(response)) if response.status == 200 => {
            let value: serde_json::Value = serde_json::from_slice(&response.body).ok()?;
            value.get("ok").and_then(serde_json::Value::as_bool)?;
            Some(value)
        }
        _ => None,
    }
}

fn native_op(body: serde_json::Value) -> Need {
    Need::Native(Request::native(body.to_string().into_bytes()))
}

fn native_pdf_text(path: &str, id: &str) -> Need {
    native_op(json!({ "op": "pdfText", "path": path, "id": id }))
}

fn native_read_scan(path: &str, id: &str) -> Need {
    native_op(json!({ "op": "readScan", "path": path, "id": id }))
}

fn native_delete_temp(path: &str) -> Need {
    native_op(json!({ "op": "deleteTemp", "path": path }))
}

fn native_scan_state(id: &str) -> Need {
    native_op(json!({ "op": "scanState", "id": id }))
}

fn is_pdf(picked: &Picked) -> bool {
    mime_of(picked) == "application/pdf"
}

impl Flow for Upload {
    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        match self.step {
            UploadStep::Start => {
                if self.id.is_empty() {
                    self.id = app.library().files.next_id(now);
                }
                if let Some(refusal) = refusal_of(app_language(app), &self.picked, self.purpose) {
                    return self.reply(false, "", refusal.title, refusal.body, String::new());
                }
                if self.purpose == UploadPurpose::Material && is_pdf(&self.picked) {
                    self.step = UploadStep::Info;
                    return Next::Need(native_pdf_text(&self.picked.path, &self.id));
                }
                self.step = UploadStep::Send;
                Next::Need(upload_need(&self.picked))
            }
            UploadStep::Info => {
                let Some(value) = native_json(got) else {
                    self.step = UploadStep::Send;
                    return Next::Need(upload_need(&self.picked));
                };
                if value.get("ok").and_then(serde_json::Value::as_bool) != Some(true) {
                    return match value.get("error").and_then(serde_json::Value::as_str) {
                        Some("cancelled") => self.cancelled(),
                        _ => self.unreadable(app),
                    };
                }
                let Some(pages) = value.get("pages").and_then(serde_json::Value::as_array) else {
                    return self.unreadable(app);
                };
                let candidates = pages
                    .iter()
                    .filter(|page| page.get("chars").and_then(serde_json::Value::as_f64).unwrap_or_default() < MIN_READABLE_CHARS)
                    .count();
                if candidates > MAX_SCAN_PAGES {
                    return self.page_limit(app, candidates);
                }
                if candidates == 0 {
                    self.step = UploadStep::Send;
                    return Next::Need(upload_need(&self.picked));
                }
                self.page_count = candidates;
                self.step = UploadStep::Scan;
                Next::Need(native_read_scan(&self.picked.path, &self.id))
            }
            UploadStep::Scan => {
                let Some(value) = native_json(got) else {
                    self.step = UploadStep::Send;
                    return Next::Need(upload_need(&self.picked));
                };
                if value.get("ok").and_then(serde_json::Value::as_bool) != Some(true) {
                    return match value.get("error").and_then(serde_json::Value::as_str) {
                        Some("pageLimit") => {
                            let count = value.get("candidates").and_then(serde_json::Value::as_u64).unwrap_or(21) as usize;
                            self.page_limit(app, count)
                        }
                        Some("cancelled") => self.cancelled(),
                        _ => self.unreadable(app),
                    };
                }
                if value.get("scan").and_then(serde_json::Value::as_bool) != Some(true) {
                    self.step = UploadStep::Send;
                    return Next::Need(upload_need(&self.picked));
                }
                let Some(pages) = value.get("pages").and_then(serde_json::Value::as_array) else {
                    return self.unreadable(app);
                };
                let text = pages
                    .iter()
                    .map(|page| page.get("text").and_then(serde_json::Value::as_str).unwrap_or_default())
                    .collect::<Vec<_>>()
                    .join("\n\n");
                if text.chars().count() > MAX_DEVICE_TEXT_CHARS {
                    return self.too_long(app);
                }
                let masked = mask_resident_numbers(&text, now);
                self.found = masked.found;
                self.text = masked.text;
                self.page_count = pages
                    .iter()
                    .filter(|page| page.get("chars").and_then(serde_json::Value::as_f64).unwrap_or_default() < MIN_READABLE_CHARS)
                    .count()
                    .max(1);
                self.step = UploadStep::Write;
                let name = upload_name(&self.picked.name.nfc().collect::<String>());
                let mut body = json!({
                    "op": "writeUpload",
                    "kind": SOURCE_UPLOAD_KIND,
                    "fileName": name,
                    "text": self.text,
                    "textSource": "DEVICE",
                    "residentNumberFound": if self.found { "true" } else { "false" },
                    "pageCount": self.page_count,
                    "id": self.id,
                });
                if !self.found {
                    body["filePath"] = json!(self.picked.path);
                }
                Next::Need(native_op(body))
            }
            UploadStep::Write => {
                let Some(value) = native_json(got) else {
                    return self.write_failed(app);
                };
                if value.get("ok").and_then(serde_json::Value::as_bool) != Some(true) {
                    return match value.get("error").and_then(serde_json::Value::as_str) {
                        Some("cancelled") => self.cancelled(),
                        Some("write") => self.write_failed(app),
                        _ => self.unreadable(app),
                    };
                }
                let (Some(path), Some(content_type)) = (
                    value.get("path").and_then(serde_json::Value::as_str),
                    value.get("contentType").and_then(serde_json::Value::as_str),
                ) else {
                    return self.unreadable(app);
                };
                self.body_path = Some(path.to_string());
                self.device_upload = true;
                self.step = UploadStep::Send;
                Next::Need(device_upload_need(content_type, path))
            }
            UploadStep::Send => {
                let language = app_language(app);
                let done = match data_of(got) {
                    Ok(made) => self.uploaded_from(language, made.as_ref(), self.device_upload),
                    Err(f) if self.device_upload => {
                        self.final_reply = Some(self.failed_done(language, &f));
                        self.step = UploadStep::CheckCancel;
                        return Next::Need(native_scan_state(&self.id));
                    }
                    Err(f) => self.failed_done(language, &f),
                };
                if let Some(path) = self.body_path.take() {
                    self.final_reply = Some(done);
                    self.step = UploadStep::Clean;
                    return Next::Need(native_delete_temp(&path));
                }
                self.step = UploadStep::Done;
                Next::Done(self.made(done))
            }
            UploadStep::CheckCancel => {
                let cancelled = native_json(got)
                    .and_then(|value| value.get("error").and_then(serde_json::Value::as_str).map(|error| error == "cancelled"))
                    .unwrap_or_default();
                let fallback = self.cancelled_done();
                let done = if cancelled { fallback } else { self.final_reply.take().unwrap_or(fallback) };
                if let Some(path) = self.body_path.take() {
                    self.final_reply = Some(done);
                    self.step = UploadStep::Clean;
                    return Next::Need(native_delete_temp(&path));
                }
                self.step = UploadStep::Done;
                Next::Done(self.made(done))
            }
            UploadStep::Clean => {
                self.step = UploadStep::Done;
                let fallback = self.cancelled_done();
                let done = self.final_reply.take().unwrap_or(fallback);
                Next::Done(self.made(done))
            }
            UploadStep::Done => {
                let fallback = self.cancelled_done();
                let done = self.final_reply.take().unwrap_or(fallback);
                Next::Done(self.made(done))
            }
        }
    }
}

pub struct Progress;

impl Flow for Progress {
    fn step(&mut self, _app: &mut App, store: &mut Store, _now: f64, got: Got) -> Next {
        match got {
            Got::Start => {
                store.observe_topic(SCAN_TOPIC);
                Next::Need(Need::Native(Request::native(br#"{"op":"scanState"}"#.to_vec())))
            }
            Got::Native(Outcome::Response(response)) if response.status == 200 => {
                let value: serde_json::Value = serde_json::from_slice(&response.body).unwrap_or_default();
                answer(shapes::ScanProgress {
                    id: value.get("id").and_then(serde_json::Value::as_str).unwrap_or_default().to_string(),
                    running: value.get("running").and_then(serde_json::Value::as_bool).unwrap_or_default(),
                    page: value.get("page").and_then(serde_json::Value::as_f64).unwrap_or_default(),
                    total: value.get("total").and_then(serde_json::Value::as_f64).unwrap_or_default(),
                })
            }
            _ => answer(shapes::ScanProgress {
                id: String::new(),
                running: false,
                page: 0.0,
                total: 0.0,
            }),
        }
    }
}

pub struct CancelScan {
    id: String,
}

impl Flow for CancelScan {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match got {
            Got::Start => Next::Need(Need::Native(Request::native(
                json!({ "op": "cancelScan", "id": self.id }).to_string().into_bytes(),
            ))),
            _ => answer(shapes::Done { ok: true }),
        }
    }
}

fn text(args: &[Value], i: usize) -> String {
    args.get(i).and_then(Value::as_str).unwrap_or_default().to_string()
}

pub const SOURCES: [&str; 6] = ["saveFile", "previewFile", "dropPreview", "uploadFile", "scanProgress", "cancelScan"];

pub fn flow(source: &str, args: &[Value]) -> Option<Box<dyn Flow>> {
    Some(match source {
        "saveFile" => Box::new(Save::new(
            &text(args, 0),
            &text(args, 1),
            &text(args, 2),
            args.get(3).and_then(Value::as_bool).unwrap_or_default(),
        )),
        "previewFile" => Box::new(Save::new(&text(args, 0), &text(args, 1), &text(args, 2), false).for_preview()),
        "dropPreview" => Box::new(DropPreview { started: false }),
        "scanProgress" => Box::new(Progress),
        "cancelScan" => Box::new(CancelScan { id: text(args, 0) }),
        "uploadFile" => Box::new(Upload::new(
            &text(args, 0),
            Picked {
                path: text(args, 1),
                name: text(args, 2),
                mime_type: text(args, 3),
                size: args.get(4).and_then(Value::as_number).unwrap_or_default(),
            },
        )),
        _ => return None,
    })
}
