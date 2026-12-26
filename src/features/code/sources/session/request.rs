use crate::features::code::api::{outcome_failure, AttachmentWire};
use crate::features::code::constants::{ATTACHMENTS_REJECTED, ATTACHMENTS_TOO_BIG, ATTACHMENT_IN_USE_MESSAGE, SEND_FAILED};
use crate::features::code::sources::session::view::Slot;
use crate::shapes;
use crate::shared::api::errors::{failure_text, ApiFailure};
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::sensitive::kinds_text;
use serde_json::{json, Value as Json};

const TITLE_CHARS: usize = 40;

pub(super) fn title_of(text: &str) -> String {
    let line = text.lines().next().unwrap_or("").trim();
    let mut title: String = line.chars().take(TITLE_CHARS).collect();
    if line.chars().count() > TITLE_CHARS {
        if let Some(space) = title.rfind(' ').filter(|&at| title[..at].chars().count() >= TITLE_CHARS / 2) {
            title.truncate(space);
        }
        title.truncate(title.trim_end().len());
        title.push('…');
    }
    if title.is_empty() {
        "Code".into()
    } else {
        title
    }
}

pub(super) fn with_model(mut body: Json, model: &str) -> Json {
    if !model.is_empty() {
        body["model"] = json!(model);
    }
    body
}

pub(super) fn with_key_source(mut body: Json, key_source: &str) -> Json {
    if !key_source.is_empty() {
        body["keySource"] = json!(key_source);
    }
    body
}

pub(super) fn with_attachments(mut body: Json, ids: &[String]) -> Json {
    if !ids.is_empty() {
        body["attachments"] = json!(ids);
    }
    body
}

pub(super) fn model_rejection(code: &str) -> bool {
    code == "MODEL_NOT_ALLOWED" || code == "VALIDATION_ERROR"
}

fn detail<'a>(failure: &'a ApiFailure, key: &str) -> Option<&'a str> {
    failure.details.as_ref()?.get(key)?.as_str()
}

pub(super) fn is_attachment_failure(failure: &ApiFailure) -> bool {
    detail(failure, "field") == Some("attachments") || failure.code == "ATTACHMENT_IN_USE"
}

pub(super) fn send_failure(language: &str, failure: &ApiFailure) -> (String, String) {
    let id = detail(failure, "id").unwrap_or_default().to_string();
    if detail(failure, "field") == Some("attachments") {
        return (catalog_text(language, ATTACHMENTS_REJECTED, &[]), id);
    }
    if failure.code == "ATTACHMENT_IN_USE" {
        return (catalog_text(language, ATTACHMENT_IN_USE_MESSAGE, &[]), id);
    }
    if failure.code == "CODE_UNAVAILABLE" {
        return (catalog_text(language, "code.off", &[]), String::new());
    }
    if failure.status == 413 {
        return (catalog_text(language, ATTACHMENTS_TOO_BIG, &[]), String::new());
    }
    (failure_text(language, failure, SEND_FAILED), String::new())
}

pub(super) fn model_rejected_outcome(outcome: &exact_runner::Outcome) -> bool {
    if let Some(failure) = outcome_failure(outcome) {
        return (failure.status == 403 || failure.status == 400) && !is_attachment_failure(&failure) && model_rejection(&failure.code);
    }
    match outcome {
        exact_runner::Outcome::Failed { message, .. } => message.contains("MODEL_NOT_ALLOWED") || message.contains("VALIDATION_ERROR"),
        _ => false,
    }
}

pub(super) fn accept(slot: &mut Slot) {
    if !slot.accepted && !slot.unsure {
        slot.forget = slot.kept.is_some();
        if !slot.pending_key_source.is_empty() {
            slot.view.key_source = slot.pending_key_source.clone();
        }
        slot.view.used_own_key |= slot.view.key_source == "OWN_KEY";
        slot.accepted = true;
        slot.view.sent += 1.0;
        slot.view.bump();
    }
}

pub(super) fn kind_label(language: &str, kind: &str) -> String {
    match kind {
        "image" => catalog_text(language, "code.session.kind.image", &[]),
        "pdf" => "PDF".into(),
        "text" => catalog_text(language, "code.session.kind.text", &[]),
        other => other.into(),
    }
}

pub(super) fn size_label(bytes: f64) -> String {
    if bytes >= 1024.0 * 1024.0 {
        format!("{:.1}MB", bytes / (1024.0 * 1024.0))
    } else if bytes >= 1024.0 {
        format!("{}KB", (bytes / 1024.0).round() as i64)
    } else {
        format!("{}B", bytes.max(0.0).round() as i64)
    }
}

pub(super) fn attachment_shape_in(language: &str, attachment: &AttachmentWire) -> shapes::CodeAttachment {
    shapes::CodeAttachment {
        id: attachment.id.clone(),
        name: attachment.name.clone(),
        kind: kind_label(language, &attachment.kind),
        format: attachment.kind.to_ascii_lowercase(),
        size: size_label(attachment.size_bytes),
        notice: match attachment.original_removed_reason.as_deref() {
            Some(reason) if attachment.kind == "image" => kinds_text(language, "code.upload.photoMasked", &[reason]),
            Some(reason) => kinds_text(language, "upload.originalRemoved", &[reason]),
            None => String::new(),
        },
    }
}

pub(super) fn note_of(language: &str, kind: &str, text: &str, name: &str) -> String {
    if !text.is_empty() {
        return text.to_string();
    }
    match kind {
        "status" if name == "planning" => catalog_text(language, "code.session.note.planning", &[]),
        "status" if name == "plugins" => catalog_text(language, "code.session.note.plugins", &[]),
        "status" if name == "waiting_input" => catalog_text(language, "code.session.note.waiting", &[]),
        "tool" if !name.is_empty() => catalog_text(language, "code.session.tool", &[("name", name)]),
        _ => String::new(),
    }
}
