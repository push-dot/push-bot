use exact_runner::{Outcome, Request};
use serde_json::{json, Value as Json};
use unicode_normalization::UnicodeNormalization;

use crate::app::flow::{Got, Need};
use crate::features::files::constants::SOURCE_UPLOAD_KIND;
use crate::features::files::types::{Picked, ScannedUpload};
use crate::features::files::utils::{mime_of, upload_name};
use crate::shared::utils::resident_number::mask_resident_numbers;

pub const MIN_READABLE_CHARS: f64 = 20.0;
pub const MAX_SCAN_PAGES: usize = 20;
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

pub enum Read {
    Need(Need),
    Raw,
    Body(ScannedUpload),
    PageLimit(usize),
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
}

impl ScanReader {
    pub fn new(picked: Picked, id: String) -> ScanReader {
        ScanReader {
            picked,
            id,
            step: ReadStep::Start,
        }
    }

    pub fn step(&mut self, now: f64, got: Got, web: bool) -> Read {
        match self.step {
            ReadStep::Start => {
                if !is_pdf(&self.picked) {
                    return Read::Raw;
                }
                self.step = ReadStep::Info;
                Read::Need(native_op(json!({ "op": "pdfText", "path": self.picked.path, "id": self.id })))
            }
            ReadStep::Info => {
                let Some(value) = native_json(got) else {
                    return unanswered(web);
                };
                if value.get("ok").and_then(Json::as_bool) != Some(true) {
                    return match value.get("error").and_then(Json::as_str) {
                        Some("cancelled") => Read::Cancelled,
                        _ => Read::Unreadable,
                    };
                }
                let Some(pages) = value.get("pages").and_then(Json::as_array) else {
                    return Read::Unreadable;
                };
                let candidates = scan_page_count(pages);
                if candidates > MAX_SCAN_PAGES {
                    return Read::PageLimit(candidates);
                }
                if candidates == 0 {
                    return Read::Raw;
                }
                self.step = ReadStep::Scan;
                Read::Need(native_op(json!({ "op": "readScan", "path": self.picked.path, "id": self.id })))
            }
            ReadStep::Scan => {
                let Some(value) = native_json(got) else {
                    return unanswered(web);
                };
                if value.get("ok").and_then(Json::as_bool) != Some(true) {
                    return match value.get("error").and_then(Json::as_str) {
                        Some("pageLimit") => Read::PageLimit(value.get("candidates").and_then(Json::as_u64).unwrap_or(21) as usize),
                        Some("cancelled") => Read::Cancelled,
                        _ => Read::Unreadable,
                    };
                }
                if value.get("scan").and_then(Json::as_bool) != Some(true) {
                    return Read::Raw;
                }
                let Some(pages) = value.get("pages").and_then(Json::as_array) else {
                    return Read::Unreadable;
                };
                let text = joined_text(pages);
                if text.chars().count() > MAX_DEVICE_TEXT_CHARS {
                    return Read::TooLong;
                }
                let masked = mask_resident_numbers(&text, now);
                self.step = ReadStep::Write;
                let name = upload_name(&self.picked.name.nfc().collect::<String>());
                let mut body = json!({
                    "op": "writeUpload",
                    "id": self.id,
                    "kind": SOURCE_UPLOAD_KIND,
                    "fileName": name,
                    "text": masked.text,
                    "textSource": "DEVICE",
                    "residentNumberFound": if masked.found { "true" } else { "false" },
                    "pageCount": scan_page_count(pages).max(1),
                });
                if !masked.found {
                    body["filePath"] = json!(self.picked.path);
                }
                Read::Need(native_op(body))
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
