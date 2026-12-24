use exact_runner::{Outcome, Request};
use serde_json::Value as Json;

use super::types::Picked;
use super::utils::mime_of;
use crate::app::flow::{Got, Need};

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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn page_texts_are_joined_with_a_blank_line_and_pages_with_little_text_are_counted() {
        let pages = [json!({ "text": "a", "chars": 1 }), json!({ "text": "b", "chars": 20 })];
        assert_eq!(joined_text(&pages), "a\n\nb");
        assert_eq!(scan_page_count(&pages), 1);
    }
}
