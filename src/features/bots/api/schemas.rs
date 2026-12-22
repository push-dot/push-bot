use serde_json::Value as Json;

use crate::shared::api::contract::read::{flag, opt_text, text};
use crate::shared::api::errors::ApiFailure;
use crate::shared::utils::number::js_number;

pub const AGENDA_SECTIONS: [&str; 3] = ["needs_me", "in_progress", "done_today"];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AgendaTask {
    pub id: String,
    pub title: String,
    pub status: String,
    pub revision: f64,
    pub bot_id: String,
    pub conversation_id: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SuggestionAction {
    pub id: String,
    pub label: String,
    pub method: String,
    pub path: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Suggestion {
    pub id: String,
    pub item_key: String,
    pub title: String,
    pub body: String,
    pub bot_id: String,
    pub source_kind: String,
    pub source_id: String,
    pub created_at: String,
    pub updated_at: String,
    pub actions: Vec<SuggestionAction>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AgendaItem {
    pub id: String,
    pub target_id: String,
    pub source: String,
    pub title: String,
    pub section: String,
    pub at: String,
    pub bot_id: String,
    pub conversation_id: String,
    pub request_id: String,
    pub application_id: String,
    pub company: String,
    pub status: String,
    pub revision: f64,
    pub suggestion: Option<Suggestion>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AgendaSection {
    pub section: String,
    pub items: Vec<AgendaItem>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AgendaPage {
    pub needs_me: f64,
    pub in_progress: f64,
    pub done_today: f64,
    pub sections: Vec<AgendaSection>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TaskStatus {
    pub task: AgendaTask,
    pub unchanged: bool,
}

fn required_text(value: &Json, key: &str) -> Option<String> {
    value.get(key)?.as_str().map(str::to_string)
}

fn nullable_text(value: &Json, key: &str) -> Option<String> {
    match value.get(key)? {
        Json::Null => Some(String::new()),
        Json::String(text) => Some(text.clone()),
        _ => None,
    }
}

fn bot_task(value: &Json) -> Option<AgendaTask> {
    let object = value.as_object()?;
    for key in [
        "id",
        "title",
        "status",
        "revision",
        "botId",
        "conversationId",
        "applicationId",
        "dueAt",
        "waitingSince",
        "createdAt",
        "updatedAt",
    ] {
        object.get(key)?;
    }
    let status = object.get("status")?.as_str()?;
    if !["open", "waiting", "done", "canceled"].contains(&status) {
        return None;
    }
    Some(AgendaTask {
        id: required_text(value, "id")?,
        title: required_text(value, "title")?,
        status: status.into(),
        revision: object.get("revision")?.as_f64()?,
        bot_id: nullable_text(value, "botId")?,
        conversation_id: nullable_text(value, "conversationId")?,
    })
}

fn operation(value: &Json) -> Option<(String, String, String)> {
    let object = value.as_object()?;
    for key in [
        "id",
        "type",
        "applicationId",
        "status",
        "progress",
        "result",
        "error",
        "inputRequest",
        "outcome",
        "endedAt",
        "createdAt",
        "updatedAt",
    ] {
        object.get(key)?;
    }
    let status = object.get("status")?.as_str()?;
    if !["QUEUED", "RUNNING", "NEEDS_INPUT", "SUCCEEDED", "FAILED", "CANCELLED"].contains(&status) {
        return None;
    }
    let bot_id = match object.get("botId") {
        Some(Json::String(id)) => id.clone(),
        _ => String::new(),
    };
    let conversation_id = match object.get("conversationId") {
        Some(Json::String(id)) => id.clone(),
        _ => String::new(),
    };
    Some((required_text(value, "id")?, bot_id, conversation_id))
}

fn vault_frame(value: &Json) -> Option<(String, String)> {
    let object = value.as_object()?;
    let kind = object.get("type")?.as_str()?;
    if kind != "request_secure_input" && kind != "request_secret_use" {
        return None;
    }
    if object.get("status")?.as_str()? != "pending" {
        return None;
    }
    let request_id = required_text(value, "requestId")?;
    if request_id.is_empty() {
        return None;
    }
    let bot_id = match object.get("botId") {
        Some(Json::String(id)) => id.clone(),
        _ => String::new(),
    };
    Some((request_id, bot_id))
}

fn suggestion_action(value: &Json) -> Option<SuggestionAction> {
    Some(SuggestionAction {
        id: required_text(value, "id")?,
        label: required_text(value, "label")?,
        method: required_text(value, "method")?,
        path: required_text(value, "path")?,
    })
}

fn suggestion(value: &Json) -> Option<Suggestion> {
    let object = value.as_object()?;
    let id = required_text(value, "id")?;
    let item_key = required_text(value, "itemKey")?;
    if id.is_empty() || item_key.is_empty() {
        return None;
    }
    let actions = object.get("actions")?.as_array()?.iter().filter_map(suggestion_action).collect();
    Some(Suggestion {
        id,
        item_key,
        title: required_text(value, "title").unwrap_or_default(),
        body: required_text(value, "body").unwrap_or_default(),
        bot_id: nullable_text(value, "botId").unwrap_or_default(),
        source_kind: required_text(value, "sourceKind").unwrap_or_default(),
        source_id: required_text(value, "sourceId").unwrap_or_default(),
        created_at: required_text(value, "createdAt").unwrap_or_default(),
        updated_at: required_text(value, "updatedAt").unwrap_or_default(),
        actions,
    })
}

fn agenda_item(value: &Json) -> Option<AgendaItem> {
    let object = value.as_object()?;
    let source = object.get("source")?.as_str()?;
    let section = object.get("section")?.as_str()?;
    if !AGENDA_SECTIONS.contains(&section) {
        return None;
    }
    let mut item = AgendaItem {
        id: required_text(value, "id")?,
        source: source.into(),
        title: required_text(value, "title")?,
        section: section.into(),
        at: required_text(value, "at")?,
        ..Default::default()
    };
    match source {
        "task" => {
            let task = bot_task(object.get("task")?)?;
            item.target_id = task.id;
            item.status = task.status;
            item.revision = task.revision;
            item.bot_id = task.bot_id;
            item.conversation_id = task.conversation_id;
        }
        "operation" => {
            let (id, bot_id, conversation_id) = operation(object.get("operation")?)?;
            item.target_id = id;
            item.bot_id = bot_id;
            item.conversation_id = conversation_id;
        }
        "vault_request" => {
            match object.get("expiresAt")? {
                Json::Null | Json::String(_) => {}
                _ => return None,
            }
            let (request_id, bot_id) = vault_frame(object.get("frame")?)?;
            item.target_id = request_id.clone();
            item.request_id = request_id;
            item.bot_id = bot_id;
        }
        "application_check" => {
            let application_id = required_text(value, "applicationId")?;
            if application_id.is_empty() {
                return None;
            }
            item.target_id = application_id.clone();
            item.application_id = application_id;
            item.company = required_text(value, "company")?;
        }
        "suggestion" => {
            let suggestion = suggestion(object.get("suggestion")?)?;
            item.target_id = suggestion.id.clone();
            item.bot_id = suggestion.bot_id.clone();
            item.suggestion = Some(suggestion);
        }
        _ => return None,
    }
    Some(item)
}

pub fn agenda_page(data: &Json) -> Option<(AgendaPage, usize)> {
    let object = data.as_object()?;
    let counts = object.get("counts")?.as_object()?;
    let page = AgendaPage {
        needs_me: counts.get("needsMe")?.as_u64()? as f64,
        in_progress: counts.get("inProgress")?.as_u64()? as f64,
        done_today: counts.get("doneToday")?.as_u64()? as f64,
        sections: Vec::new(),
    };
    let mut sections = Vec::new();
    let mut dropped = 0;
    for raw in object.get("sections")?.as_array()? {
        let section = raw.as_object()?;
        let name = section.get("section")?.as_str()?;
        if !AGENDA_SECTIONS.contains(&name) {
            return None;
        }
        let next_cursor = match section.get("nextCursor")? {
            Json::Null => None,
            Json::String(cursor) => Some(cursor.clone()),
            _ => return None,
        };
        let mut items = Vec::new();
        for raw_item in section.get("items")?.as_array()? {
            match agenda_item(raw_item) {
                Some(item) => items.push(item),
                None => dropped += 1,
            }
        }
        sections.push(AgendaSection {
            section: name.into(),
            items,
            next_cursor,
        });
    }
    Some((AgendaPage { sections, ..page }, dropped))
}

pub fn task_status(data: &Json) -> Option<TaskStatus> {
    let object = data.as_object()?;
    Some(TaskStatus {
        task: bot_task(object.get("task")?)?,
        unchanged: object.get("unchanged")?.as_bool()?,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutineWire {
    pub id: String,
    pub kind: String,
    pub interval_minutes: f64,
    pub enabled: bool,
    pub next_run_at: Option<String>,
}

pub fn routines(body: &Json) -> Vec<RoutineWire> {
    body.get("routines")
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| {
                    let id = text(v, "id");
                    if id.is_empty() {
                        return None;
                    }
                    Some(RoutineWire {
                        id,
                        kind: text(v, "kind"),
                        interval_minutes: as_number(v.get("intervalMinutes")),
                        enabled: flag(v, "enabled"),
                        next_run_at: opt_text(v, "nextRunAt"),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn as_number(value: Option<&Json>) -> f64 {
    match value {
        Some(Json::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Json::String(s)) => js_number(s),
        Some(Json::Bool(b)) => f64::from(u8::from(*b)),
        Some(Json::Null) => 0.0,
        _ => f64::NAN,
    }
}

fn as_text(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => String::new(),
        Some(Json::String(s)) => s.clone(),
        Some(Json::Number(n)) => n.as_f64().map_or_else(|| n.to_string(), |f| f.to_string()),
        Some(other) => other.to_string(),
    }
}

pub fn plan_limit(failure: Option<&ApiFailure>) -> Option<(f64, String)> {
    let details = failure.and_then(|f| f.details.as_ref());
    let limit = as_number(details.and_then(|d| d.get("limit")));
    let plan = as_text(details.and_then(|d| d.get("plan")));
    (limit.is_finite() && limit.fract() == 0.0 && !plan.is_empty()).then_some((limit, plan))
}
