use serde_json::Value as Json;

use crate::shared::api::errors::ApiFailure;
use crate::shared::utils::number::js_number;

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

pub fn schedule_limit(failure: &ApiFailure) -> Option<f64> {
    failure
        .details
        .as_ref()
        .and_then(|d| d.get("limit"))
        .and_then(Json::as_f64)
        .filter(|l| l.fract() == 0.0)
}
