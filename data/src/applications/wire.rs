use serde_json::Value;

use crate::domain::applications::{applied_only, Application, ApplicationStage};

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn stage(v: &str) -> ApplicationStage {
    use ApplicationStage::*;
    match v {
        "DISCOVERED" => Discovered,
        "PREPARING" => Preparing,
        "READY" => Ready,
        "SCREENING" => Screening,
        "INTERVIEW" => Interview,
        "OFFER" => Offer,
        "ACCEPTED" => Accepted,
        "REJECTED" => Rejected,
        "WITHDRAWN" => Withdrawn,
        _ => Applied,
    }
}

pub fn application(v: &Value) -> Application {
    Application {
        id: text(v, "id"),
        job_id: text(v, "jobId"),
        posting_id: v.get("postingId").map(|p| p.as_str().map(str::to_string)),
        source_url: v.get("sourceUrl").and_then(Value::as_str).map(str::to_string),
        company: text(v, "company"),
        title: text(v, "title"),
        stage: stage(v.get("stage").and_then(Value::as_str).unwrap_or_default()),
        applied_at: v.get("appliedAt").and_then(Value::as_str).map(str::to_string),
        created_at: text(v, "createdAt"),
    }
}

pub struct Page {
    pub items: Vec<Application>,
    pub next_cursor: Option<String>,
    pub total: Option<f64>,
}

pub fn page(body: &Value) -> Page {
    let list: Vec<Application> = body["data"].as_array().into_iter().flatten().map(application).collect();
    let info = &body["page"];
    let has_more = info["hasMore"].as_bool().unwrap_or_default();
    Page {
        items: applied_only(&list),
        next_cursor: if has_more { info["nextCursor"].as_str().map(str::to_string) } else { None },
        total: info["total"].as_f64(),
    }
}
