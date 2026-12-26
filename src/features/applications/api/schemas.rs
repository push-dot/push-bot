use serde_json::Value;

use crate::features::applications::{applied_only, Application, ApplicationStage};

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

pub struct Detail {
    pub application: Application,
    pub stage: String,
    pub revision: f64,
    pub sent: bool,
}

pub fn application_detail(v: &Value) -> Option<Detail> {
    Some(Detail {
        revision: v.get("revision")?.as_f64()?,
        stage: text(v, "stage"),
        sent: v.get("sentToCompany").and_then(Value::as_bool).unwrap_or_default(),
        application: application(v),
    })
}

pub struct Page {
    pub items: Vec<Application>,
    pub next_cursor: Option<String>,
    pub total: Option<f64>,
}

pub fn page(body: &Value) -> Option<Page> {
    let list: Vec<Application> = body.get("data")?.as_array()?.iter().map(application).collect();
    let info = body.get("page").filter(|p| p.is_object())?;
    let has_more = info["hasMore"].as_bool().unwrap_or_default();
    Some(Page {
        items: applied_only(&list),
        next_cursor: if has_more { info["nextCursor"].as_str().map(str::to_string) } else { None },
        total: info["total"].as_f64(),
    })
}
