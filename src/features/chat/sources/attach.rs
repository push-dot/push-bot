use exact_runner::{Outcome, Request, Store, Value};
use serde_json::json;
use unicode_normalization::UnicodeNormalization;

use super::owned::ChatFlow;
use crate::app::flow::{Got, Need, Next, Reply};
use crate::app::App;
use crate::features::files::{mime_of, refusal_of, upload_name, Picked, ScannedUpload, UploadPurpose, SOURCE_UPLOAD_KIND};
use crate::features::materials::Staged;
use crate::shapes::{self, ContractValue};
use crate::shared::infra::language::app_language;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::resident_number::mask_resident_numbers;

const MIN_READABLE_CHARS: f64 = 20.0;
const MAX_SCAN_PAGES: usize = 20;
const MAX_DEVICE_TEXT_CHARS: usize = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AttachStep {
    Start,
    Info,
    Scan,
    Write,
}

pub struct Attach {
    bot: String,
    picked: Picked,
    id: String,
    step: AttachStep,
    found: bool,
    page_count: usize,
    text: String,
}

impl Attach {
    pub fn new(bot: String, picked: Picked) -> Attach {
        Attach {
            bot,
            picked,
            id: String::new(),
            step: AttachStep::Start,
            found: false,
            page_count: 1,
            text: String::new(),
        }
    }

    fn answer(&self, ok: bool, title: String, body: String, notice: String) -> Next {
        Next::Done(Reply::Answer(Ok(shapes::Uploaded {
            ok,
            id: String::new(),
            name: self.picked.name.clone(),
            error_title: title,
            error_body: body,
            notice,
        }
        .to_value())))
    }

    fn unreadable(&self, app: &App) -> Next {
        let language = app_language(app);
        self.answer(
            false,
            catalog_text(language, "files.unreadable.title", &[]),
            catalog_text(language, "files.unreadable.body", &[]),
            String::new(),
        )
    }

    fn page_limit(&self, app: &App, count: usize) -> Next {
        let language = app_language(app);
        let count = count.to_string();
        self.answer(
            false,
            catalog_text(language, "files.rejected.title", &[]),
            catalog_text(language, "files.scan.pageLimit", &[("count", &count)]),
            String::new(),
        )
    }

    fn too_long(&self, app: &App) -> Next {
        let language = app_language(app);
        self.answer(
            false,
            catalog_text(language, "files.rejected.title", &[]),
            catalog_text(language, "files.scan.tooLong", &[]),
            String::new(),
        )
    }

    fn write_failed(&self, app: &App) -> Next {
        let language = app_language(app);
        self.answer(
            false,
            catalog_text(language, "files.failed.title", &[]),
            catalog_text(language, "files.failed.retry", &[]),
            String::new(),
        )
    }

    fn cancelled(&self) -> Next {
        self.answer(false, String::new(), String::new(), String::new())
    }

    fn stage_raw(&self, app: &mut App) {
        app.library().stage.stage(
            &self.bot,
            Staged {
                kind: "picked".into(),
                id: "file".into(),
                title: self.picked.name.clone(),
                file: Some(self.picked.clone()),
                scan: None,
            },
        );
    }

    fn stage_scan(&self, app: &mut App, body_path: String, content_type: String) {
        app.library().stage.stage(
            &self.bot,
            Staged {
                kind: "picked".into(),
                id: "file".into(),
                title: self.picked.name.clone(),
                file: Some(self.picked.clone()),
                scan: Some(ScannedUpload { body_path, content_type }),
            },
        );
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

fn is_pdf(picked: &Picked) -> bool {
    mime_of(picked) == "application/pdf"
}

impl ChatFlow for Attach {
    fn bot(&self) -> Option<&str> {
        Some(&self.bot)
    }

    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        match self.step {
            AttachStep::Start => {
                self.id = app.library().files.next_id(now);
                if let Some(refusal) = refusal_of(app_language(app), &self.picked, UploadPurpose::Chat) {
                    return self.answer(false, refusal.title, refusal.body, String::new());
                }
                if is_pdf(&self.picked) {
                    self.step = AttachStep::Info;
                    return Next::Need(native_op(json!({
                        "op": "pdfText",
                        "path": self.picked.path,
                        "id": self.id,
                    })));
                }
                self.stage_raw(app);
                self.answer(true, String::new(), String::new(), String::new())
            }
            AttachStep::Info => {
                let Some(value) = native_json(got) else {
                    self.stage_raw(app);
                    return self.answer(true, String::new(), String::new(), String::new());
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
                    self.stage_raw(app);
                    return self.answer(true, String::new(), String::new(), String::new());
                }
                self.page_count = candidates;
                self.step = AttachStep::Scan;
                Next::Need(native_op(json!({
                    "op": "readScan",
                    "path": self.picked.path,
                    "id": self.id,
                })))
            }
            AttachStep::Scan => {
                let Some(value) = native_json(got) else {
                    self.stage_raw(app);
                    return self.answer(true, String::new(), String::new(), String::new());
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
                    self.stage_raw(app);
                    return self.answer(true, String::new(), String::new(), String::new());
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
                self.step = AttachStep::Write;
                let name = upload_name(&self.picked.name.nfc().collect::<String>());
                let mut body = json!({
                    "op": "writeUpload",
                    "id": self.id,
                    "kind": SOURCE_UPLOAD_KIND,
                    "fileName": name,
                    "text": self.text,
                    "textSource": "DEVICE",
                    "residentNumberFound": if self.found { "true" } else { "false" },
                    "pageCount": self.page_count,
                });
                if !self.found {
                    body["filePath"] = json!(self.picked.path);
                }
                Next::Need(native_op(body))
            }
            AttachStep::Write => {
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
                    return self.write_failed(app);
                };
                self.stage_scan(app, path.to_string(), content_type.to_string());
                self.answer(true, String::new(), String::new(), String::new())
            }
        }
    }
}
