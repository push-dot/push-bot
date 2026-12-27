use exact_runner::{Outcome, Request};
use serde_json::{json, Value as Json};
use unicode_normalization::UnicodeNormalization;

use crate::app::flow::{Got, Need};
use crate::features::files::constants::SOURCE_UPLOAD_KIND;
use crate::features::files::types::{Picked, ScannedUpload};
use crate::features::files::utils::{mime_of, upload_name};
use crate::shared::utils::sensitive::mask;
use crate::shared::utils::text::js_trim;

pub const MIN_READABLE_CHARS: f64 = 20.0;
pub const MAX_SCAN_PAGES: usize = 20;
pub const MAX_PICTURE_PAGES: usize = 100;
pub const MAX_DEVICE_TEXT_CHARS: usize = 100_000;

pub fn native_json(got: Got) -> Option<Json> {
    match got {
        Got::Native(Outcome::Response(response)) if response.status == 200 => {
            let value: Json = serde_json::from_slice(&response.body).ok()?;
            value.get("ok").and_then(Json::as_bool)?;
            Some(value)
        }
        _ => None,
    }
}

fn unanswered(web: bool) -> Read {
    if web {
        Read::Raw
    } else {
        Read::Unreadable
    }
}

pub fn native_op(body: Json) -> Need {
    Need::Native(Request::native(body.to_string().into_bytes()))
}

pub fn is_pdf(picked: &Picked) -> bool {
    mime_of(picked) == "application/pdf"
}

pub fn joined_text(pages: &[Json]) -> String {
    pages
        .iter()
        .map(|page| page.get("text").and_then(Json::as_str).unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub fn scan_page_count(pages: &[Json]) -> usize {
    pages
        .iter()
        .filter(|page| page.get("chars").and_then(Json::as_f64).unwrap_or_default() < MIN_READABLE_CHARS)
        .count()
}

pub fn page_needs_reading(page: &Json) -> bool {
    page.get("chars").and_then(Json::as_f64).unwrap_or_default() < MIN_READABLE_CHARS || page.get("picture").and_then(Json::as_bool).unwrap_or_default()
}

pub enum Read {
    Need(Need),
    Raw,
    Body(ScannedUpload),
    PageLimit(usize),
    PicturePageLimit(usize),
    TooLong,
    Unreadable,
    Cancelled,
    WriteFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReadStep {
    Start,
    Info,
    Scan,
    Write,
}

#[derive(Debug, Clone)]
pub struct ScanReader {
    picked: Picked,
    id: String,
    step: ReadStep,
    properties: String,
    attachments: bool,
}

impl ScanReader {
    pub fn new(picked: Picked, id: String) -> ScanReader {
        ScanReader {
            picked,
            id,
            step: ReadStep::Start,
            properties: String::new(),
            attachments: false,
        }
    }

    pub fn step(&mut self, now: f64, got: Got, web: bool) -> Read {
        match self.step {
            ReadStep::Start => {
                if !is_pdf(&self.picked) {
                    return Read::Raw;
                }
                self.step = ReadStep::Info;
                Read::Need(native_op(json!({ "op": "pdfText", "path": self.picked.path, "id": self.id, "texts": true })))
            }
            ReadStep::Info => {
                let Some(value) = native_json(got) else {
                    return unanswered(web);
                };
                if value.get("ok").and_then(Json::as_bool) != Some(true) {
                    return match value.get("error").and_then(Json::as_str) {
                        Some("cancelled") => Read::Cancelled,
                        Some("tooLarge") => Read::TooLong,
                        _ => Read::Unreadable,
                    };
                }
                let Some(pages) = value.get("pages").and_then(Json::as_array) else {
                    return Read::Unreadable;
                };
                let scans = scan_page_count(pages);
                if scans > MAX_SCAN_PAGES {
                    return Read::PageLimit(scans);
                }
                let reading = pages.iter().filter(|page| page_needs_reading(page)).count();
                if reading > MAX_PICTURE_PAGES {
                    return Read::PicturePageLimit(reading);
                }
                self.properties = value.get("properties").and_then(Json::as_str).unwrap_or_default().to_string();
                self.attachments = value.get("attachments").and_then(Json::as_bool).unwrap_or_default();
                if reading == 0 {
                    return self.send(now, pages, false);
                }
                self.step = ReadStep::Scan;
                Read::Need(native_op(json!({ "op": "readScan", "path": self.picked.path, "id": self.id, "texts": true })))
            }
            ReadStep::Scan => {
                let Some(value) = native_json(got) else {
                    return unanswered(web);
                };
                if value.get("ok").and_then(Json::as_bool) != Some(true) {
                    return match value.get("error").and_then(Json::as_str) {
                        Some("pageLimit") => Read::PageLimit(value.get("candidates").and_then(Json::as_u64).unwrap_or(21) as usize),
                        Some("cancelled") => Read::Cancelled,
                        Some("tooLarge") => Read::TooLong,
                        _ => Read::Unreadable,
                    };
                }
                let Some(pages) = value.get("pages").and_then(Json::as_array) else {
                    return Read::Unreadable;
                };
                self.send(now, pages, true)
            }
            ReadStep::Write => {
                let Some(value) = native_json(got) else {
                    return Read::WriteFailed;
                };
                if value.get("ok").and_then(Json::as_bool) != Some(true) {
                    return match value.get("error").and_then(Json::as_str) {
                        Some("cancelled") => Read::Cancelled,
                        Some("write") => Read::WriteFailed,
                        _ => Read::Unreadable,
                    };
                }
                let (Some(path), Some(content_type)) = (value.get("path").and_then(Json::as_str), value.get("contentType").and_then(Json::as_str)) else {
                    return Read::WriteFailed;
                };
                Read::Body(ScannedUpload {
                    body_path: path.to_string(),
                    content_type: content_type.to_string(),
                })
            }
        }
    }
}

impl ScanReader {
    fn send(&mut self, now: f64, pages: &[Json], pictures_read: bool) -> Read {
        let words = joined_text(pages);
        let checked = if self.properties.is_empty() {
            words.clone()
        } else {
            format!("{words}\n\n{}", self.properties)
        };
        let masked = mask(&checked, now);
        let found = masked.found();
        if self.attachments && !found {
            return Read::Unreadable;
        }
        let text = if found { masked.text } else { words };
        if text.chars().count() > MAX_DEVICE_TEXT_CHARS {
            return if found { Read::TooLong } else { Read::Raw };
        }
        let read = !js_trim(&text).is_empty();
        if !found && !pictures_read {
            return Read::Raw;
        }
        self.step = ReadStep::Write;
        let name = mask(&upload_name(&self.picked.name.nfc().collect::<String>()), now).text;
        let mut body = json!({
            "op": "writeUpload",
            "id": self.id,
            "kind": SOURCE_UPLOAD_KIND,
            "fileName": name,
        });
        if read {
            body["text"] = json!(text);
            body["textSource"] = json!("DEVICE");
            body["residentNumberFound"] = json!(if found { "true" } else { "false" });
            body["pageCount"] = json!(scan_page_count(pages).max(1));
            if found {
                body["maskedKinds"] = json!(masked.kinds.iter().map(|kind| kind.name()).collect::<Vec<_>>());
            } else {
                body["filePath"] = json!(self.picked.path);
            }
        } else {
            body["filePath"] = json!(self.picked.path);
        }
        Read::Need(native_op(body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_texts_are_joined_with_a_blank_line_and_pages_with_little_text_are_counted() {
        let pages = [json!({ "text": "a", "chars": 1 }), json!({ "text": "b", "chars": 20 })];
        assert_eq!(joined_text(&pages), "a\n\nb");
        assert_eq!(scan_page_count(&pages), 1);
    }
}
