use serde_json::Value as Json;

use crate::shared::api::contract::read::{flag, text};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginWire {
    pub id: String,
    pub name: String,
    pub description: String,
    pub kind: String,
    pub installed: bool,
    pub enabled: bool,
    pub ready: bool,
}

pub fn plugin(v: &Json) -> Option<PluginWire> {
    let id = text(v, "id");
    if id.is_empty() {
        return None;
    }
    Some(PluginWire {
        id,
        name: text(v, "name"),
        description: text(v, "description"),
        kind: text(v, "kind"),
        installed: flag(v, "installed"),
        enabled: flag(v, "enabled"),
        ready: flag(v, "ready"),
    })
}

pub fn plugins(body: &Json) -> Vec<PluginWire> {
    body.as_array().map(|items| items.iter().filter_map(plugin).collect()).unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionWire {
    pub id: String,
    pub title: String,
    pub status: String,
    pub model: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AttachmentWire {
    pub id: String,
    pub name: String,
    pub media_type: String,
    pub kind: String,
    pub size_bytes: f64,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MessageWire {
    pub id: String,
    pub role: String,
    pub body: String,
    pub attachments: Vec<AttachmentWire>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EventWire {
    pub seq: f64,
    pub kind: String,
    pub text: String,
}

pub fn session(v: &Json) -> Option<SessionWire> {
    let id = text(v, "id");
    if id.is_empty() {
        return None;
    }
    Some(SessionWire {
        id,
        title: text(v, "title"),
        status: text(v, "status"),
        model: v.get("model").and_then(Json::as_str).map(str::to_string),
    })
}

pub fn sessions(body: &Json) -> Vec<SessionWire> {
    body.as_array().map(|items| items.iter().filter_map(session).collect()).unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileWire {
    pub path: String,
    pub kind: String,
}

pub fn file(v: &Json) -> Option<FileWire> {
    let path = text(v, "path");
    if path.is_empty() {
        return None;
    }
    Some(FileWire { path, kind: text(v, "kind") })
}

pub fn files(body: &Json) -> Vec<FileWire> {
    body.as_array().map(|items| items.iter().filter_map(file).collect()).unwrap_or_default()
}

pub fn attachment(v: &Json) -> Option<AttachmentWire> {
    let id = text(v, "id");
    if id.is_empty() {
        return None;
    }
    Some(AttachmentWire {
        id,
        name: text(v, "name"),
        media_type: text(v, "mediaType"),
        kind: text(v, "kind"),
        size_bytes: v.get("sizeBytes").and_then(Json::as_f64).unwrap_or_default(),
        created_at: text(v, "createdAt"),
    })
}

pub fn message(v: &Json) -> Option<MessageWire> {
    let id = text(v, "id");
    if id.is_empty() {
        return None;
    }
    let attachments = v
        .get("attachments")
        .and_then(Json::as_array)
        .map(|items| items.iter().filter_map(attachment).collect())
        .unwrap_or_default();
    Some(MessageWire {
        id,
        role: text(v, "role"),
        body: text(v, "body"),
        attachments,
    })
}

pub fn messages(body: &Json) -> Vec<MessageWire> {
    body.get("messages")
        .and_then(Json::as_array)
        .map(|items| items.iter().filter_map(message).collect())
        .unwrap_or_default()
}

pub fn events(body: &Json) -> Vec<EventWire> {
    body.get("events")
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| {
                    let seq = v.get("seq").and_then(Json::as_f64)?;
                    let kind = text(v, "kind");
                    if kind.is_empty() {
                        return None;
                    }
                    let text = v
                        .get("payload")
                        .and_then(|p| p.get("text"))
                        .and_then(Json::as_str)
                        .unwrap_or_default()
                        .to_string();
                    Some(EventWire { seq, kind, text })
                })
                .collect()
        })
        .unwrap_or_default()
}
