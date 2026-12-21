use serde_json::Value as Json;

use crate::features::my::Career;
use crate::shared::api::contract::read::{flag, list, list_counted, opt_number, opt_text, text};

pub fn careers(v: &Json) -> Vec<Career> {
    list(v.get("careers"), |c| {
        Some(Career {
            company: text(c, "company"),
            role: text(c, "role"),
            started_on: opt_text(c, "startedOn"),
            ended_on: opt_text(c, "endedOn"),
            description: text(c, "description"),
        })
    })
}

pub fn skills_counted(v: &Json) -> (Vec<String>, usize) {
    list_counted(v.get("skills"), |s| s.as_str().map(str::to_string))
}

pub fn tenure(v: &Json) -> Option<f64> {
    opt_number(v, "tenureYears")
}

pub fn has_avatar(v: &Json) -> bool {
    v.get("avatarUrl").and_then(Json::as_str).is_some_and(|a| !a.is_empty())
}

pub fn on(v: &Json, name: &str) -> bool {
    flag(v, name)
}

pub fn user_id(v: &Json) -> String {
    text(v, "userId")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoogleIntegrationWire {
    pub enabled: bool,
    pub connected: bool,
    pub gmail_status: String,
    pub calendar_status: String,
    pub needs_reauth: bool,
    pub last_synced_at: Option<String>,
}

pub fn google_integration(v: &Json) -> GoogleIntegrationWire {
    GoogleIntegrationWire {
        enabled: flag(v, "enabled"),
        connected: flag(v, "connected"),
        gmail_status: text(v, "gmailStatus"),
        calendar_status: text(v, "calendarStatus"),
        needs_reauth: flag(v, "needsReauth"),
        last_synced_at: opt_text(v, "lastSyncedAt"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotionIntegrationWire {
    pub enabled: bool,
    pub connected: bool,
    pub page_ids: Vec<String>,
}

pub fn notion_integration(v: &Json) -> NotionIntegrationWire {
    NotionIntegrationWire {
        enabled: flag(v, "enabled"),
        connected: flag(v, "connected"),
        page_ids: list(v.get("pageIds"), |id| id.as_str().map(str::to_string)),
    }
}
