use serde_json::Value as Json;

use crate::features::my::{Career, UsageBucket, UsageModel, UsageSummary};
use crate::shared::api::contract::read::{flag, list, list_counted, opt_number, opt_text, text};

fn usage_model(v: &Json) -> Option<UsageModel> {
    let object = v.as_object()?;
    Some(UsageModel {
        model: object.get("model")?.as_str()?.to_string(),
        input_tokens: object.get("inputTokens")?.as_f64()?,
        output_tokens: object.get("outputTokens")?.as_f64()?,
        settled_micro_credits: object.get("settledMicroCredits")?.as_f64()?,
        managed: object.get("managed").and_then(Json::as_bool).unwrap_or(true),
    })
}

fn usage_bucket(v: &Json) -> Option<(UsageBucket, usize)> {
    let object = v.as_object()?;
    let start = object.get("start")?.as_str()?.to_string();
    let settled_micro_credits = object.get("settledMicroCredits")?.as_f64()?;
    let write_off_micro_credits = object.get("writeOffMicroCredits")?.as_f64()?;
    let total_micro_credits = object.get("totalMicroCredits")?.as_f64()?;
    object.get("models")?.as_array()?;
    let (models, dropped) = list_counted(object.get("models"), usage_model);
    Some((
        UsageBucket {
            start,
            models,
            settled_micro_credits,
            write_off_micro_credits,
            total_micro_credits,
        },
        dropped,
    ))
}

pub fn usage_summary(v: &Json) -> Option<UsageSummary> {
    let items = v.get("buckets")?.as_array()?;
    let mut summary = UsageSummary::default();
    for item in items {
        match usage_bucket(item) {
            Some((bucket, dropped)) => {
                summary.buckets.push(bucket);
                summary.dropped += dropped;
            }
            None => summary.dropped += 1,
        }
    }
    Some(summary)
}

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

#[cfg(test)]
mod usage_tests {
    use serde_json::json;

    use super::usage_summary;

    #[test]
    fn a_summary_needs_a_buckets_array() {
        assert!(usage_summary(&json!({})).is_none());
        assert!(usage_summary(&json!({ "buckets": {} })).is_none());
        assert!(usage_summary(&json!({ "buckets": [] })).is_some());
    }

    #[test]
    fn a_broken_bucket_or_model_is_dropped_and_counted() {
        let summary = usage_summary(&serde_json::json!({
            "buckets": [
                {
                    "start": "2026-12-01T00:00:00Z",
                    "models": [
                        { "model": "gpt-5", "inputTokens": 1, "outputTokens": 2, "settledMicroCredits": 3 },
                        { "model": "broken", "inputTokens": "many" }
                    ],
                    "settledMicroCredits": 3,
                    "writeOffMicroCredits": 0,
                    "totalMicroCredits": 3
                },
                {
                    "start": "2026-12-02T00:00:00Z",
                    "models": "not a list",
                    "settledMicroCredits": 0,
                    "writeOffMicroCredits": 0,
                    "totalMicroCredits": 0
                }
            ]
        }))
        .expect("a summary");
        assert_eq!(summary.buckets.len(), 1);
        assert_eq!(summary.buckets[0].models.len(), 1);
        assert_eq!(summary.dropped, 2);
    }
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
    pub consent_required: bool,
    pub consent_version: String,
}

pub fn google_integration(v: &Json) -> GoogleIntegrationWire {
    GoogleIntegrationWire {
        enabled: flag(v, "enabled"),
        connected: flag(v, "connected"),
        gmail_status: text(v, "gmailStatus"),
        calendar_status: text(v, "calendarStatus"),
        needs_reauth: flag(v, "needsReauth"),
        last_synced_at: opt_text(v, "lastSyncedAt"),
        consent_required: flag(v, "consentRequired"),
        consent_version: text(v, "consentVersion"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotionIntegrationWire {
    pub enabled: bool,
    pub connected: bool,
    pub needs_reauth: bool,
    pub page_ids: Vec<String>,
    pub consent_required: bool,
    pub consent_version: String,
}

pub fn notion_integration(v: &Json) -> NotionIntegrationWire {
    NotionIntegrationWire {
        enabled: flag(v, "enabled"),
        connected: flag(v, "connected"),
        needs_reauth: flag(v, "needsReauth"),
        page_ids: list(v.get("pageIds"), |id| id.as_str().map(str::to_string)),
        consent_required: flag(v, "consentRequired"),
        consent_version: text(v, "consentVersion"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveFileWire {
    pub id: String,
    pub name: String,
    pub mime_type: String,
    pub status: String,
    pub source_id: String,
    pub picked_at: String,
}

fn drive_file(v: &Json) -> Option<DriveFileWire> {
    let object = v.as_object()?;
    let id = object.get("id")?.as_str()?.to_string();
    if id.is_empty() {
        return None;
    }
    Some(DriveFileWire {
        id,
        name: text(v, "name"),
        mime_type: text(v, "mimeType"),
        status: text(v, "status"),
        source_id: opt_text(v, "sourceId").unwrap_or_default(),
        picked_at: text(v, "pickedAt"),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveIntegrationWire {
    pub enabled: bool,
    pub connected: bool,
    pub needs_reauth: bool,
    pub files: Vec<DriveFileWire>,
    pub consent_required: bool,
    pub consent_version: String,
}

pub fn drive_integration(v: &Json) -> DriveIntegrationWire {
    DriveIntegrationWire {
        enabled: flag(v, "enabled"),
        connected: flag(v, "connected"),
        needs_reauth: flag(v, "needsReauth"),
        files: list(v.get("files"), drive_file),
        consent_required: flag(v, "consentRequired"),
        consent_version: text(v, "consentVersion"),
    }
}
